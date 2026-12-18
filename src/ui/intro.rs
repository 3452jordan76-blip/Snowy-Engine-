use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use miniquad::RenderingBackend;

use crate::graphics::{
    alphabet::{Alphabet, AlphabetStyle},
    renderer::SpriteRenderer,
    virtual_resolution::VirtualResolution,
};
use crate::resources::{
    ResourceCatalog, ResourceEntry, ResourceType, handoff::AssetHandoff, manager::ResourceManager,
    pipeline::ResourcePipeline, query::ResourceQuery, scope::ResourceScope,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntroLoadState {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Clone, Copy)]
struct Glyph {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    xoffset: i32,
    yoffset: i32,
    xadvance: i32,
}

pub struct IntroScreen {
    pipeline: ResourcePipeline,
    handoff: AssetHandoff,
    scope: ResourceScope,
    paths: [PathBuf; 6],

    font: SpriteRenderer,
    logo: SpriteRenderer,
    alphabet_renderer: SpriteRenderer,
    alphabet: Option<Alphabet>,

    glyphs: HashMap<u32, Glyph>,
    intro_pair: Option<(String, String)>,

    elapsed: f32,
    bpm: f32,
    state: IntroLoadState,
}

impl IntroScreen {
    pub fn new(
        ctx: &mut dyn RenderingBackend,
        engine_root: &Path,
        manager: &mut ResourceManager,
    ) -> Result<Self, String> {
        let paths = [
            engine_root.join("Assets/PsychEngine/shared/images/newgrounds_logo.png"),
            engine_root.join("Assets/FNF/fonts/vcr-bmp.png"),
            engine_root.join("Assets/FNF/fonts/vcr-bmp.fnt"),
            engine_root.join("Assets/PsychEngine/shared/images/alphabet.png"),
            engine_root.join("Assets/PsychEngine/shared/images/alphabet.xml"),
            engine_root.join("Assets/PsychEngine/shared/images/alphabet.json"),
        ];

        let mut catalog = ResourceCatalog::new();
        let mut query = ResourceQuery::new();
        let mut scope = ResourceScope::new();

        for path in &paths {
            let extension = path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();

            let resource_type = if extension == "png" {
                ResourceType::Image
            } else {
                ResourceType::Data
            };

            catalog.resources.push(ResourceEntry {
                category: "intro".into(),
                path: path.clone(),
                extension,
                resource_type,
            });

            query.add(path);
            scope.add(path);
        }

        let mut pipeline = ResourcePipeline::new();
        pipeline.request(&query, &catalog, manager)?;

        Ok(Self {
            pipeline,
            handoff: AssetHandoff::new(),
            scope,
            paths,
            font: SpriteRenderer::new(ctx)?,
            logo: SpriteRenderer::new(ctx)?,
            alphabet_renderer: SpriteRenderer::new(ctx)?,
            alphabet: None,
            glyphs: HashMap::new(),
            intro_pair: choose_pair(
                &engine_root.join("Assets/PsychEngine/shared/data/introText.txt"),
            ),
            elapsed: 0.0,
            bpm: 102.0,
            state: IntroLoadState::Loading,
        })
    }

    pub fn update(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        manager: &mut ResourceManager,
        music_position_seconds: f64,
        screen_width: f32,
        screen_height: f32,
    ) {
        if self.state == IntroLoadState::Loading {
            for (_, result) in self.pipeline.update(manager) {
                if let Err(error) = result {
                    self.state = IntroLoadState::Failed(error);
                    return;
                }
            }

            if self.paths.iter().all(|path| manager.is_loaded(path)) {
                if let Err(error) = self.finish_loading(ctx, manager, screen_width, screen_height) {
                    self.state = IntroLoadState::Failed(error);
                    return;
                }

                self.state = IntroLoadState::Ready;
            }
        }

        if self.state == IntroLoadState::Ready {
            self.elapsed = music_position_seconds.max(0.0) as f32;
        }
    }

    fn finish_loading(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        manager: &mut ResourceManager,
        screen_width: f32,
        screen_height: f32,
    ) -> Result<(), String> {
        self.pipeline
            .transition(&mut self.handoff, &self.scope, manager)?;

        let logo_bytes = manager
            .get(&self.paths[0])
            .ok_or("Falta newgrounds_logo.png")?
            .to_vec();

        let font_bytes = manager
            .get(&self.paths[1])
            .ok_or("Falta vcr-bmp.png")?
            .to_vec();

        let font_data = manager
            .get(&self.paths[2])
            .ok_or("Falta vcr-bmp.fnt")?
            .to_vec();

        self.logo.load_png_bytes(ctx, &logo_bytes)?;
        self.font.load_png_bytes(ctx, &font_bytes)?;

        let alphabet_png = manager
            .get(&self.paths[3])
            .ok_or("Falta alphabet.png")?
            .to_vec();
        let alphabet_xml = manager
            .get(&self.paths[4])
            .ok_or("Falta alphabet.xml")?
            .to_vec();
        let alphabet_json = manager
            .get(&self.paths[5])
            .ok_or("Falta alphabet.json")?
            .to_vec();

        let alphabet_xml = std::str::from_utf8(&alphabet_xml)
            .map_err(|error| format!("alphabet.xml inválido: {error}"))?;
        let alphabet_json = std::str::from_utf8(&alphabet_json)
            .map_err(|error| format!("alphabet.json inválido: {error}"))?;

        self.alphabet_renderer.load_png_bytes(ctx, &alphabet_png)?;
        self.alphabet = Some(Alphabet::from_data(alphabet_json, alphabet_xml)?);

        let font_xml = std::str::from_utf8(&font_data)
            .map_err(|error| format!("Fuente VCR inválida: {error}"))?;

        self.glyphs = parse_font(font_xml)?;

        self.resize(ctx, screen_width, screen_height)?;

        self.pipeline
            .transition(&mut self.handoff, &ResourceScope::new(), manager)?;

        Ok(())
    }

    pub fn resize(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        screen_width: f32,
        screen_height: f32,
    ) -> Result<(), String> {
        let virtual_resolution = VirtualResolution::FNF;

        let rect = virtual_resolution
            .to_ndc_rect(459.0, 185.0, 362.0, 350.0)
            .ok_or("No se pudo calcular la posición del logo")?;

        self.logo
            .set_rect(ctx, rect[0], rect[1], rect[2], rect[3])?;

        let _ = (screen_width, screen_height);
        Ok(())
    }

    pub fn draw(&mut self, ctx: &mut dyn RenderingBackend) {
        if self.state != IntroLoadState::Ready {
            return;
        }

        let beat = (self.elapsed * self.bpm / 60.0).floor() as u32;

        match beat {
            2..=3 => self.draw_intro_text(ctx, "Psych Engine by", 240.0, 2),
            4 => {
                self.draw_intro_text(ctx, "Shadow Mario", 240.0, 4);
                self.draw_intro_text(ctx, "Riveren", 300.0, 4);
            }
            6..=7 => {
                self.draw_intro_text(ctx, "Not associated", 160.0, 6);
                self.draw_intro_text(ctx, "with", 220.0, 6);
            }
            8 => {
                self.draw_intro_text(ctx, "newgrounds", 280.0, 8);
                self.logo.draw(ctx);
            }
            10..=11 => {
                if let Some((first, _)) = self.intro_pair.clone() {
                    self.draw_intro_text(ctx, &first, 200.0, 10);
                }
            }
            12 => {
                if let Some((_, second)) = self.intro_pair.clone() {
                    self.draw_intro_text(ctx, &second, 260.0, 12);
                }
            }
            14 => self.draw_intro_text(ctx, "Friday", 200.0, 14),
            15 => self.draw_intro_text(ctx, "Night", 260.0, 15),
            16 => self.draw_intro_text(ctx, "Funkin", 320.0, 16),
            _ => {}
        }
    }

    fn draw_intro_text(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        text: &str,
        y: f32,
        start_beat: u32,
    ) {
        if self.alphabet.is_some()
            && self
                .draw_alphabet_line(ctx, text, y, 1.3, start_beat)
                .is_ok()
        {
            return;
        }

        // Fuente VCR como respaldo.
        let _ = self.draw_line(ctx, text, y + 35.0, 0.00325);
    }

    fn draw_alphabet_line(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        text: &str,
        top_y: f32,
        scale: f32,
        start_beat: u32,
    ) -> Result<(), String> {
        let alphabet = self
            .alphabet
            .as_ref()
            .ok_or("El alfabeto Psych no está cargado")?;

        let phrase_elapsed = (self.elapsed - start_beat as f32 * 60.0 / self.bpm).max(0.0);
        let animation_frame = (phrase_elapsed * alphabet.fps()).floor() as usize;
        let mut placements = Vec::new();

        for (row, line) in text.split('\n').enumerate() {
            let mut cursor_x = 0.0_f32;
            let mut row_frames = Vec::new();

            for character in line.chars() {
                if character == ' ' || character == '_' {
                    cursor_x += 28.0 * scale;
                    continue;
                }

                let letter = alphabet.resolve(character, AlphabetStyle::Bold)?;
                let frame = alphabet
                    .frame(&letter, animation_frame)
                    .ok_or("No se encontró el frame de una letra")?
                    .clone();

                let logical_width = frame.frame_width.unwrap_or(frame.width) as f32;
                let logical_height = frame.frame_height.unwrap_or(frame.height) as f32;

                row_frames.push((frame, letter.offset, cursor_x, logical_height));

                cursor_x += (logical_width + letter.offset.x as f32) * scale;
            }

            let mut x = (1280.0 - cursor_x) * 0.5;

            for (frame, offset, advance_x, logical_height) in row_frames {
                let draw_x = x + advance_x - offset.x as f32 * scale
                    + frame.frame_x.unwrap_or(0) as f32 * scale;

                let draw_y = top_y + row as f32 * 85.0 * scale + 70.0 * scale
                    - logical_height * scale
                    - offset.y as f32 * scale
                    + frame.frame_y.unwrap_or(0) as f32 * scale;

                placements.push((frame.x, frame.y, frame.width, frame.height, draw_x, draw_y));
            }

            x += cursor_x;
            let _ = x;
        }

        for (source_x, source_y, width, height, x, y) in placements {
            let rect = VirtualResolution::FNF
                .to_ndc_rect(x, y, width as f32 * scale, height as f32 * scale)
                .ok_or("No se pudo calcular el rectángulo de una letra")?;

            self.alphabet_renderer.set_texture_region(
                ctx, rect[0], rect[1], rect[2], rect[3], source_x, source_y, width, height,
            )?;

            self.alphabet_renderer.draw(ctx);
        }

        Ok(())
    }

    fn draw_line(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        text: &str,
        center_y: f32,
        scale: f32,
    ) -> Result<(), String> {
        let total_width: i32 = text
            .chars()
            .map(|character| {
                self.glyphs
                    .get(&(character as u32))
                    .map(|glyph| glyph.xadvance)
                    .unwrap_or(10)
            })
            .sum();

        if total_width <= 0 {
            return Ok(());
        }

        let scale = scale.min(1.65 / total_width as f32);
        let mut cursor_x = -(total_width as f32 * scale) / 2.0;

        let center_y = VirtualResolution::FNF
            .to_ndc_rect(0.0, center_y, 1280.0, 1.0)
            .ok_or("Posición de texto inválida")?[1];

        for character in text.chars() {
            let Some(glyph) = self.glyphs.get(&(character as u32)).copied() else {
                cursor_x += 10.0 * scale;
                continue;
            };

            if glyph.width > 0 && glyph.height > 0 {
                let x = cursor_x + (glyph.xoffset as f32 + glyph.width as f32 / 2.0) * scale;
                let y = center_y - (glyph.yoffset as f32 + glyph.height as f32 / 2.0) * scale;

                self.font.set_texture_region(
                    ctx,
                    x,
                    y,
                    glyph.width as f32 * scale,
                    glyph.height as f32 * scale,
                    glyph.x,
                    glyph.y,
                    glyph.width,
                    glyph.height,
                )?;

                self.font.draw(ctx);
            }

            cursor_x += glyph.xadvance as f32 * scale;
        }

        Ok(())
    }

    pub fn is_finished(&self) -> bool {
        self.state == IntroLoadState::Ready && self.elapsed * self.bpm / 60.0 >= 17.0
    }

    pub fn state(&self) -> &IntroLoadState {
        &self.state
    }
}

fn parse_font(xml: &str) -> Result<HashMap<u32, Glyph>, String> {
    fn attribute(tag: &str, name: &str) -> Option<String> {
        let needle = format!("{name}=\"");
        let start = tag.find(&needle)? + needle.len();
        let rest = &tag[start..];
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    }

    let xml = xml.trim_start_matches('\u{feff}');
    let mut glyphs = HashMap::new();

    for (index, _) in xml.match_indices("<char ") {
        let rest = &xml[index..];
        let tag = rest
            .split_once('>')
            .map(|(tag, _)| tag)
            .ok_or("Etiqueta char incompleta en vcr-bmp.fnt")?;

        let number = |name: &str| -> Result<u32, String> {
            attribute(tag, name)
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| format!("Atributo {name} inválido"))
        };

        let signed = |name: &str| -> Result<i32, String> {
            attribute(tag, name)
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| format!("Atributo {name} inválido"))
        };

        glyphs.insert(
            number("id")?,
            Glyph {
                x: number("x")?,
                y: number("y")?,
                width: number("width")?,
                height: number("height")?,
                xoffset: signed("xoffset")?,
                yoffset: signed("yoffset")?,
                xadvance: signed("xadvance")?,
            },
        );
    }

    if glyphs.is_empty() {
        return Err("La fuente VCR no contiene caracteres".into());
    }

    Ok(glyphs)
}

fn choose_pair(path: &Path) -> Option<(String, String)> {
    let contents = std::fs::read_to_string(path).ok()?;

    let pairs: Vec<(String, String)> = contents
        .lines()
        .filter_map(|line| {
            let (first, second) = line.split_once("--")?;
            let first = first.trim();
            let second = second.trim();

            if first.is_empty() || second.is_empty() {
                return None;
            }

            Some((first.to_string(), second.to_string()))
        })
        .collect();

    if pairs.is_empty() {
        return None;
    }

    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos() as usize)
        .unwrap_or(0);

    Some(pairs[seed % pairs.len()].clone())
}
