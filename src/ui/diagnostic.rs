use miniquad::*;

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    position: [f32; 2],
    color: [f32; 4],
}

pub struct Diagnostic {
    pipeline: Pipeline,
    vertex_buffer: BufferId,
    index_buffer: BufferId,
}

impl Diagnostic {
    pub fn new(ctx: &mut dyn RenderingBackend) -> Result<Self, String> {
        let shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: r#"
attribute vec2 position;
attribute vec4 color;
varying vec4 frag_color;
void main() {
    gl_Position = vec4(position, 0.0, 1.0);
    frag_color = color;
}
"#,
                    fragment: r#"
precision mediump float;
varying vec4 frag_color;
void main() {
    gl_FragColor = frag_color;
}
"#,
                },
                ShaderMeta {
                    uniforms: UniformBlockLayout { uniforms: vec![] },
                    images: vec![],
                },
            )
            .map_err(|e| format!("Error creando shader de diagnóstico: {e:?}"))?;

        let pipeline = ctx.new_pipeline(
            &[BufferLayout {
                stride: std::mem::size_of::<Vertex>() as i32,
                ..Default::default()
            }],
            &[
                VertexAttribute::new("position", VertexFormat::Float2),
                VertexAttribute::new("color", VertexFormat::Float4),
            ],
            shader,
            PipelineParams {
                primitive_type: PrimitiveType::Triangles,
                ..Default::default()
            },
        );

        let vertex_buffer = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Dynamic,
            BufferSource::empty::<Vertex>(43_000 * std::mem::size_of::<Vertex>()),
        );

        let index_buffer = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Dynamic,
            BufferSource::empty::<u16>(43_000 * std::mem::size_of::<u16>()),
        );

        Ok(Self {
            pipeline,
            vertex_buffer,
            index_buffer,
        })
    }

    fn glyph(character: char) -> [u8; 7] {
        match character.to_ascii_uppercase() {
            'A' => [14, 17, 17, 31, 17, 17, 17],
            'B' => [30, 17, 17, 30, 17, 17, 30],
            'C' => [14, 17, 16, 16, 16, 17, 14],
            'D' => [30, 17, 17, 17, 17, 17, 30],
            'E' => [31, 16, 16, 30, 16, 16, 31],
            'F' => [31, 16, 16, 30, 16, 16, 16],
            'G' => [14, 17, 16, 23, 17, 17, 15],
            'H' => [17, 17, 17, 31, 17, 17, 17],
            'I' => [14, 4, 4, 4, 4, 4, 14],
            'J' => [7, 2, 2, 2, 18, 18, 12],
            'K' => [17, 18, 20, 24, 20, 18, 17],
            'L' => [16, 16, 16, 16, 16, 16, 31],
            'M' => [17, 27, 21, 21, 17, 17, 17],
            'N' => [17, 25, 21, 19, 17, 17, 17],
            'O' => [14, 17, 17, 17, 17, 17, 14],
            'P' => [30, 17, 17, 30, 16, 16, 16],
            'Q' => [14, 17, 17, 17, 21, 18, 13],
            'R' => [30, 17, 17, 30, 20, 18, 17],
            'S' => [15, 16, 16, 14, 1, 1, 30],
            'T' => [31, 4, 4, 4, 4, 4, 4],
            'U' => [17, 17, 17, 17, 17, 17, 14],
            'V' => [17, 17, 17, 17, 17, 10, 4],
            'W' => [17, 17, 17, 21, 21, 21, 10],
            'X' => [17, 17, 10, 4, 10, 17, 17],
            'Y' => [17, 17, 10, 4, 4, 4, 4],
            'Z' => [31, 1, 2, 4, 8, 16, 31],
            '0' => [14, 17, 19, 21, 25, 17, 14],
            '1' => [4, 12, 4, 4, 4, 4, 14],
            '2' => [14, 17, 1, 2, 4, 8, 31],
            '3' => [30, 1, 1, 14, 1, 1, 30],
            '4' => [2, 6, 10, 18, 31, 2, 2],
            '5' => [31, 16, 16, 30, 1, 1, 30],
            '6' => [14, 16, 16, 30, 17, 17, 14],
            '7' => [31, 1, 2, 4, 8, 8, 8],
            '8' => [14, 17, 17, 14, 17, 17, 14],
            '9' => [14, 17, 17, 15, 1, 1, 14],
            ':' => [0, 4, 4, 0, 4, 4, 0],
            '.' => [0, 0, 0, 0, 0, 12, 12],
            '-' => [0, 0, 0, 31, 0, 0, 0],
            '/' => [1, 2, 2, 4, 8, 8, 16],
            ' ' => [0; 7],
            _ => [31, 17, 5, 4, 4, 0, 4],
        }
    }

    fn rect(vertices: &mut Vec<Vertex>, x: f32, y: f32, width: f32, height: f32, color: [f32; 4]) {
        let left = x * 2.0 - 1.0;
        let right = (x + width) * 2.0 - 1.0;
        let top = 1.0 - y * 2.0;
        let bottom = 1.0 - (y + height) * 2.0;

        let points = [
            [left, bottom],
            [right, bottom],
            [right, top],
            [left, bottom],
            [right, top],
            [left, top],
        ];

        for position in points {
            vertices.push(Vertex { position, color });
        }
    }

    pub fn draw(
        &self,
        ctx: &mut dyn RenderingBackend,
        screen_width: f32,
        screen_height: f32,
        message: &str,
    ) {
        if screen_width <= 0.0 || screen_height <= 0.0 {
            return;
        }

        let mut vertices = Vec::new();

        let scale = (screen_width.min(screen_height) / 180.0).clamp(1.0, 3.0);
        let cell = scale / screen_width.min(screen_height);
        let char_width = 6.0 * cell;
        let line_height = 9.0 * cell;
        let max_chars = ((0.82 / char_width).floor() as usize).clamp(1, 40);

        let mut lines = Vec::new();
        for source_line in message.lines() {
            let mut current = String::new();
            for source_word in source_line.split_whitespace() {
                let word: String = source_word.chars().take(max_chars).collect();
                let extra = if current.is_empty() { 0 } else { 1 };
                if current.chars().count() + word.chars().count() + extra > max_chars
                    && !current.is_empty()
                {
                    lines.push(current);
                    current = String::new();
                }
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(&word);
            }
            if !current.is_empty() {
                lines.push(current);
            }
        }

        lines.truncate(5);

        if lines.is_empty() {
            lines.push("ERROR TITLE".to_string());
        }

        let panel_height = (lines.len() as f32 + 2.0) * line_height;
        let panel_y = (1.0 - panel_height) * 0.5;

        Self::rect(
            &mut vertices,
            0.06,
            panel_y.max(0.05),
            0.88,
            panel_height.min(0.9),
            [0.12, 0.015, 0.035, 1.0],
        );

        for (line_index, line) in lines.iter().enumerate() {
            let text_width = line.chars().count() as f32 * char_width;
            let mut x = (1.0 - text_width) * 0.5;
            let y = panel_y + (line_index as f32 + 1.0) * line_height;

            for character in line.chars() {
                let glyph = Self::glyph(character);
                for (row, bits) in glyph.iter().enumerate() {
                    for column in 0..5 {
                        if bits & (1 << (4 - column)) != 0 {
                            Self::rect(
                                &mut vertices,
                                x + column as f32 * cell,
                                y + row as f32 * cell,
                                cell * 0.8,
                                cell * 0.8,
                                [1.0, 0.85, 0.85, 1.0],
                            );
                        }
                    }
                }
                x += char_width;
            }
        }

        if vertices.is_empty() {
            return;
        }

        let indices: Vec<u16> = (0..vertices.len() as u16).collect();

        ctx.buffer_update(self.vertex_buffer, BufferSource::slice(&vertices));
        ctx.buffer_update(self.index_buffer, BufferSource::slice(&indices));
        ctx.apply_pipeline(&self.pipeline);
        ctx.apply_bindings(&Bindings {
            vertex_buffers: vec![self.vertex_buffer],
            index_buffer: self.index_buffer,
            images: vec![],
        });
        ctx.draw(0, indices.len() as i32, 1);
    }
}
