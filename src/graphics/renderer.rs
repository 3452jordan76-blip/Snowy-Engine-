use miniquad::*;
use std::path::Path;

use crate::graphics::atlas::SparrowAtlas;
use crate::graphics::json_atlas::JsonAtlas;

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    position: [f32; 2],
    uv: [f32; 2],
}

const VERTEX_SHADER: &str = r#"
attribute vec2 position;
attribute vec2 texcoord;
varying vec2 uv;

void main() {
    gl_Position = vec4(position, 0.0, 1.0);
    uv = texcoord;
}
"#;

const FRAGMENT_SHADER: &str = r#"
precision mediump float;
varying vec2 uv;
uniform sampler2D tex;
uniform float alpha;

void main() {
    vec4 color = texture2D(tex, uv);
    gl_FragColor = vec4(color.rgb, color.a * alpha);
}
"#;

pub struct SpriteRenderer {
    pipeline: Pipeline,
    vertex_buffer: BufferId,
    index_buffer: BufferId,
    texture: Option<TextureId>,
    texture_size: [u32; 2],
    alpha: f32,
    rect: [f32; 4],
}

impl SpriteRenderer {
    pub fn new(ctx: &mut dyn RenderingBackend) -> Result<Self, String> {
        let shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: VERTEX_SHADER,
                    fragment: FRAGMENT_SHADER,
                },
                ShaderMeta {
                    uniforms: UniformBlockLayout {
                        uniforms: vec![UniformDesc::new("alpha", UniformType::Float1)],
                    },
                    images: vec!["tex".to_string()],
                },
            )
            .map_err(|e| format!("Error creando shader: {:?}", e))?;

        let pipeline = ctx.new_pipeline(
            &[BufferLayout {
                stride: std::mem::size_of::<Vertex>() as i32,
                ..Default::default()
            }],
            &[
                VertexAttribute::new("position", VertexFormat::Float2),
                VertexAttribute::new("texcoord", VertexFormat::Float2),
            ],
            shader,
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..Default::default()
            },
        );

        let rect = [0.0, 0.0, 1.0, 1.0];
        let vertices = Self::vertices(rect);
        let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];

        let vertex_buffer = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Dynamic,
            BufferSource::slice(&vertices),
        );

        let index_buffer = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&indices),
        );

        Ok(Self {
            pipeline,
            vertex_buffer,
            index_buffer,
            texture: None,
            texture_size: [0, 0],
            alpha: 1.0,
            rect,
        })
    }

    fn vertices(rect: [f32; 4]) -> [Vertex; 4] {
        let [center_x, center_y, width, height] = rect;

        let left = center_x - width / 2.0;
        let right = center_x + width / 2.0;
        let bottom = center_y - height / 2.0;
        let top = center_y + height / 2.0;

        [
            Vertex {
                position: [left, bottom],
                uv: [0.0, 1.0],
            },
            Vertex {
                position: [right, bottom],
                uv: [1.0, 1.0],
            },
            Vertex {
                position: [right, top],
                uv: [1.0, 0.0],
            },
            Vertex {
                position: [left, top],
                uv: [0.0, 0.0],
            },
        ]
    }

    pub fn set_rect(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        center_x: f32,
        center_y: f32,
        width: f32,
        height: f32,
    ) -> Result<(), String> {
        if !center_x.is_finite()
            || !center_y.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || width <= 0.0
            || height <= 0.0
        {
            return Err("La posición o el tamaño del sprite no son válidos".to_string());
        }

        self.rect = [center_x, center_y, width, height];

        let vertices = Self::vertices(self.rect);

        ctx.buffer_update(self.vertex_buffer, BufferSource::slice(&vertices));

        Ok(())
    }

    pub fn load_png(&mut self, ctx: &mut dyn RenderingBackend, path: &Path) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("No se pudo leer la imagen: {}", e))?;

        self.load_png_bytes(ctx, &bytes)
    }

    pub fn load_png_bytes(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        bytes: &[u8],
    ) -> Result<(), String> {
        let image = image::load_from_memory(bytes)
            .map_err(|e| format!("No se pudo decodificar la imagen: {}", e))?
            .to_rgba8();

        let (width, height) = image.dimensions();

        let gpu_width =
            u16::try_from(width).map_err(|_| "La imagen supera el ancho permitido".to_string())?;

        let gpu_height =
            u16::try_from(height).map_err(|_| "La imagen supera el alto permitido".to_string())?;

        let texture = ctx.new_texture_from_rgba8(gpu_width, gpu_height, image.as_raw());

        ctx.texture_set_filter(texture, FilterMode::Nearest, MipmapFilterMode::None);

        if let Some(old) = self.texture {
            ctx.delete_texture(old);
        }

        self.texture = Some(texture);
        self.texture_size = [width, height];

        Ok(())
    }

    pub fn set_frame(
        &self,
        ctx: &mut dyn RenderingBackend,
        atlas: &SparrowAtlas,
        frame_index: usize,
    ) -> Result<(), String> {
        if self.texture.is_none() {
            return Err("Primero debes cargar una imagen".to_string());
        }

        let frame = atlas
            .get_frame(frame_index)
            .ok_or_else(|| "Frame inexistente en el atlas".to_string())?;

        let right = frame
            .x
            .checked_add(frame.width)
            .ok_or_else(|| "Coordenada horizontal inválida".to_string())?;
        let bottom = frame
            .y
            .checked_add(frame.height)
            .ok_or_else(|| "Coordenada vertical inválida".to_string())?;

        let [texture_width, texture_height] = self.texture_size;

        if frame.width == 0 || frame.height == 0 || right > texture_width || bottom > texture_height
        {
            return Err("El frame supera los límites de la imagen".to_string());
        }

        let logical_width = frame.frame_width.unwrap_or(frame.width);
        let logical_height = frame.frame_height.unwrap_or(frame.height);

        if logical_width == 0 || logical_height == 0 {
            return Err("El tamaño lógico del frame no es válido".to_string());
        }

        let visible_rect = sparrow_visible_rect(
            self.rect,
            frame.frame_x.unwrap_or(0),
            frame.frame_y.unwrap_or(0),
            frame.width,
            frame.height,
            logical_width,
            logical_height,
        );

        let u0 = frame.x as f32 / texture_width as f32;
        let v0 = frame.y as f32 / texture_height as f32;
        let u1 = right as f32 / texture_width as f32;
        let v1 = bottom as f32 / texture_height as f32;

        let mut vertices = Self::vertices(visible_rect);
        vertices[0].uv = [u0, v1];
        vertices[1].uv = [u1, v1];
        vertices[2].uv = [u1, v0];
        vertices[3].uv = [u0, v0];

        ctx.buffer_update(self.vertex_buffer, BufferSource::slice(&vertices));

        Ok(())
    }

    pub fn set_json_frame(
        &self,
        ctx: &mut dyn RenderingBackend,
        atlas: &JsonAtlas,
        frame_index: usize,
    ) -> Result<(), String> {
        if self.texture.is_none() {
            return Err("Primero debes cargar una imagen".to_string());
        }

        let frame = atlas
            .get_frame(frame_index)
            .ok_or_else(|| "Frame inexistente en el atlas JSON".to_string())?;

        if frame.rotated {
            return Err("Este frame JSON está rotado y aún no es compatible".to_string());
        }

        let right = frame
            .x
            .checked_add(frame.width)
            .ok_or_else(|| "Coordenada horizontal inválida".to_string())?;

        let bottom = frame
            .y
            .checked_add(frame.height)
            .ok_or_else(|| "Coordenada vertical inválida".to_string())?;

        let [texture_width, texture_height] = self.texture_size;

        if frame.width == 0 || frame.height == 0 || right > texture_width || bottom > texture_height
        {
            return Err("El frame JSON supera los límites de la imagen".to_string());
        }

        let u0 = frame.x as f32 / texture_width as f32;
        let v0 = frame.y as f32 / texture_height as f32;
        let u1 = right as f32 / texture_width as f32;
        let v1 = bottom as f32 / texture_height as f32;

        let mut vertices = Self::vertices(self.rect);

        vertices[0].uv = [u0, v1];
        vertices[1].uv = [u1, v1];
        vertices[2].uv = [u1, v0];
        vertices[3].uv = [u0, v0];

        ctx.buffer_update(self.vertex_buffer, BufferSource::slice(&vertices));

        Ok(())
    }

    pub fn set_texture_region(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        center_x: f32,
        center_y: f32,
        width: f32,
        height: f32,
        source_x: u32,
        source_y: u32,
        source_width: u32,
        source_height: u32,
    ) -> Result<(), String> {
        if !center_x.is_finite()
            || !center_y.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || width <= 0.0
            || height <= 0.0
        {
            return Err("La posición o el tamaño de la región no son válidos".into());
        }

        if self.texture.is_none() {
            return Err("Primero debes cargar una imagen".into());
        }

        let right = source_x
            .checked_add(source_width)
            .ok_or("Coordenada horizontal inválida")?;
        let bottom = source_y
            .checked_add(source_height)
            .ok_or("Coordenada vertical inválida")?;

        let [texture_width, texture_height] = self.texture_size;

        if source_width == 0
            || source_height == 0
            || right > texture_width
            || bottom > texture_height
        {
            return Err("La región supera los límites de la textura".into());
        }

        self.rect = [center_x, center_y, width, height];

        let u0 = source_x as f32 / texture_width as f32;
        let v0 = source_y as f32 / texture_height as f32;
        let u1 = right as f32 / texture_width as f32;
        let v1 = bottom as f32 / texture_height as f32;

        let mut vertices = Self::vertices(self.rect);
        vertices[0].uv = [u0, v1];
        vertices[1].uv = [u1, v1];
        vertices[2].uv = [u1, v0];
        vertices[3].uv = [u0, v0];

        ctx.buffer_update(self.vertex_buffer, BufferSource::slice(&vertices));
        Ok(())
    }

    pub fn set_alpha(&mut self, alpha: f32) -> Result<(), String> {
        if !alpha.is_finite() {
            return Err("La opacidad no es válida".into());
        }
        self.alpha = alpha.clamp(0.0, 1.0);
        Ok(())
    }

    pub fn draw(&self, ctx: &mut dyn RenderingBackend) {
        let Some(texture) = self.texture else {
            return;
        };

        ctx.apply_pipeline(&self.pipeline);

        ctx.apply_bindings(&Bindings {
            vertex_buffers: vec![self.vertex_buffer],
            index_buffer: self.index_buffer,
            images: vec![texture],
        });

        ctx.apply_uniforms(UniformsSource::table(&self.alpha));
        ctx.draw(0, 6, 1);
    }

    pub fn texture_size(&self) -> Option<[u32; 2]> {
        if self.texture.is_some() {
            Some(self.texture_size)
        } else {
            None
        }
    }

    pub fn has_texture(&self) -> bool {
        self.texture.is_some()
    }
}

fn sparrow_visible_rect(
    base: [f32; 4],
    frame_x: i32,
    frame_y: i32,
    frame_width: u32,
    frame_height: u32,
    logical_width: u32,
    logical_height: u32,
) -> [f32; 4] {
    let [base_x, base_y, base_width, base_height] = base;

    let scale_x = base_width / logical_width as f32;
    let scale_y = base_height / logical_height as f32;

    let visible_width = frame_width as f32 * scale_x;
    let visible_height = frame_height as f32 * scale_y;

    let visible_x =
        base_x - base_width * 0.5 + (frame_x as f32 + frame_width as f32 * 0.5) * scale_x;

    let visible_y =
        base_y + base_height * 0.5 - (frame_y as f32 + frame_height as f32 * 0.5) * scale_y;

    [visible_x, visible_y, visible_width, visible_height]
}

#[cfg(test)]
mod sparrow_frame_tests {
    use super::sparrow_visible_rect;

    #[test]
    fn conserva_rectangulo_de_frame_normal() {
        let rect = sparrow_visible_rect([10.0, 20.0, 200.0, 100.0], 0, 0, 100, 50, 100, 50);

        assert_eq!(rect, [10.0, 20.0, 200.0, 100.0]);
    }

    #[test]
    fn aplica_offsets_negativos_de_sparrow() {
        let rect = sparrow_visible_rect([0.0, 0.0, 200.0, 100.0], -10, -5, 80, 40, 100, 50);

        assert_eq!(rect, [-40.0, 20.0, 160.0, 80.0]);
    }

    #[test]
    fn aplica_offsets_positivos_de_sparrow() {
        let rect = sparrow_visible_rect([0.0, 0.0, 200.0, 100.0], 10, 5, 80, 40, 100, 50);

        assert_eq!(rect, [0.0, 0.0, 160.0, 80.0]);
    }
}
