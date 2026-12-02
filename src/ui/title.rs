use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use miniquad::RenderingBackend;

use crate::graphics::{
    atlas::SparrowAtlas, json_atlas::JsonAtlas, renderer::SpriteRenderer,
    virtual_resolution::VirtualResolution,
};
use crate::resources::{
    ResourceCatalog, ResourceEntry, ResourceType, handoff::AssetHandoff, manager::ResourceManager,
    pipeline::ResourcePipeline, query::ResourceQuery, scope::ResourceScope,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitleLoadState {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Clone, Copy)]
struct BitmapGlyph {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    xoffset: i32,
    yoffset: i32,
    xadvance: i32,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
struct ElementLayout {
    visible: bool,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl Default for ElementLayout {
    fn default() -> Self {
        Self {
            visible: true,
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
struct TitleLayout {
    background: ElementLayout,
    logo: ElementLayout,
    gf: ElementLayout,
    mobile_text: ElementLayout,
}

impl Default for TitleLayout {
    fn default() -> Self {
        Self {
            background: ElementLayout {
                visible: false,
                ..Default::default()
            },
            logo: ElementLayout {
                x: 144.0,
                y: 22.0,
                height: 187.0,
                ..Default::default()
            },
            gf: ElementLayout {
                x: 783.0,
                y: 270.0,
                height: 324.0,
                ..Default::default()
            },
            mobile_text: ElementLayout {
                x: 176.0,
                y: 594.0,
                width: 928.0,
                ..Default::default()
            },
        }
    }
}

pub struct TitleScreen {
    pipeline: ResourcePipeline,
    handoff: AssetHandoff,
    scope: ResourceScope,
    paths: [PathBuf; 10],
    font: SpriteRenderer,
    font_glyphs: HashMap<u32, BitmapGlyph>,
    font_line_height: u32,
    intro_pair: Option<(String, String)>,
    intro_timer: f32,

    background: SpriteRenderer,
    logo: SpriteRenderer,
    mobile_text: SpriteRenderer,
    gf: SpriteRenderer,
    gf_atlas: Option<SparrowAtlas>,
    gf_frames: Vec<i32>,
    gf_frame_position: usize,
    gf_timer: f32,

    logo_atlas: Option<SparrowAtlas>,
    text_atlas: Option<JsonAtlas>,
    logo_frames: Vec<i32>,
    logo_frame_position: usize,
    logo_timer: f32,

    layout: TitleLayout,
    state: TitleLoadState,
}

impl TitleScreen {
    pub fn new(
        ctx: &mut dyn RenderingBackend,
        engine_root: &Path,
        manager: &mut ResourceManager,
    ) -> Result<Self, String> {
        let images = engine_root.join("Assets/FNF/preload/images");

        let paths = [
            images.join("menuBG.png"),
            images.join("logoBumpin.png"),
            images.join("logoBumpin.xml"),
            images.join("title-screen-text-mobile/spritemap1.png"),
            images.join("title-screen-text-mobile/spritemap1.json"),
            images.join("gfDanceTitle.png"),
            images.join("gfDanceTitle.xml"),
            engine_root.join("Assets/FNF/fonts/vcr-bmp.png"),
            engine_root.join("Assets/FNF/fonts/vcr-bmp.fnt"),
            engine_root.join("Assets/FNF/preload/data/introText.txt"),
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
                category: "title".into(),
                path: path.clone(),
                extension,
                resource_type,
            });

            query.add(path);
            scope.add(path);
        }

        let mut pipeline = ResourcePipeline::new();
        pipeline.request(&query, &catalog, manager)?;

        let layout_path = engine_root.join("Assets/Snowy/UI/title.json");
        let layout = match std::fs::read_to_string(&layout_path) {
            Ok(contents) => serde_json::from_str::<TitleLayout>(&contents)
                .map_err(|error| format!("Error en title.json: {error}"))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => TitleLayout::default(),
            Err(error) => {
                return Err(format!("No se pudo leer title.json: {error}"));
            }
        };

        Ok(Self {
            pipeline,
            handoff: AssetHandoff::new(),
            scope,
            paths,
            background: SpriteRenderer::new(ctx)?,
            logo: SpriteRenderer::new(ctx)?,
            mobile_text: SpriteRenderer::new(ctx)?,
            gf: SpriteRenderer::new(ctx)?,
            font: SpriteRenderer::new(ctx)?,
            font_glyphs: HashMap::new(),
            font_line_height: 18,
            intro_pair: None,
            intro_timer: 0.0,
            gf_atlas: None,
            gf_frames: Vec::new(),
            gf_frame_position: 0,
            gf_timer: 0.0,
            logo_atlas: None,
            text_atlas: None,
            logo_frames: Vec::new(),
            logo_frame_position: 0,
            logo_timer: 0.0,
            layout,
            state: TitleLoadState::Loading,
        })
    }

    pub fn update(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        manager: &mut ResourceManager,
        delta: f32,
        screen_width: f32,
        screen_height: f32,
    ) {
        if self.state == TitleLoadState::Loading {
            for (_, result) in self.pipeline.update(manager) {
                if let Err(error) = result {
                    self.state = TitleLoadState::Failed(error);
                    return;
                }
            }

            if self.paths.iter().all(|path| manager.is_loaded(path)) {
                if let Err(error) = self.finish_loading(ctx, manager, screen_width, screen_height) {
                    self.state = TitleLoadState::Failed(error);
                    return;
                }

                self.state = TitleLoadState::Ready;
            }
        }

        if self.state == TitleLoadState::Ready {
            self.intro_timer += delta.max(0.0);
        }

        if self.state == TitleLoadState::Ready && self.gf_frames.len() > 1 {
            self.gf_timer += delta.max(0.0);
            let frame_duration = 1.0 / 24.0;
            while self.gf_timer >= frame_duration {
                self.gf_timer -= frame_duration;
                self.gf_frame_position = (self.gf_frame_position + 1) % self.gf_frames.len();
                if let (Some(atlas), Some(frame)) = (
                    self.gf_atlas.as_ref(),
                    self.gf_frames.get(self.gf_frame_position),
                ) {
                    if let Err(error) = self.gf.set_frame(ctx, atlas, *frame as usize) {
                        self.state = TitleLoadState::Failed(error);
                        return;
                    }
                }
            }
        }

        if self.state == TitleLoadState::Ready && self.logo_frames.len() > 1 {
            self.logo_timer += delta.max(0.0);

            let frame_duration = 1.0 / 24.0;

            while self.logo_timer >= frame_duration {
                self.logo_timer -= frame_duration;

                self.logo_frame_position = (self.logo_frame_position + 1) % self.logo_frames.len();

                if let (Some(atlas), Some(frame)) = (
                    self.logo_atlas.as_ref(),
                    self.logo_frames.get(self.logo_frame_position),
                ) {
                    if let Err(error) = self.logo.set_frame(ctx, atlas, *frame as usize) {
                        self.state = TitleLoadState::Failed(error);
                        return;
                    }
                }
            }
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

        let background_bytes = manager
            .get(&self.paths[0])
            .ok_or("Falta menuBG.png")?
            .to_vec();

        let logo_bytes = manager
            .get(&self.paths[1])
            .ok_or("Falta logoBumpin.png")?
            .to_vec();

        let logo_xml = manager
            .get(&self.paths[2])
            .ok_or("Falta logoBumpin.xml")?
            .to_vec();

        let text_bytes = manager
            .get(&self.paths[3])
            .ok_or("Falta spritemap1.png")?
            .to_vec();

        let text_json = manager
            .get(&self.paths[4])
            .ok_or("Falta spritemap1.json")?
            .to_vec();
        let gf_bytes = manager
            .get(&self.paths[5])
            .ok_or("Falta gfDanceTitle.png")?
            .to_vec();
        let gf_xml = manager
            .get(&self.paths[6])
            .ok_or("Falta gfDanceTitle.xml")?
            .to_vec();

        let font_bytes = manager
            .get(&self.paths[7])
            .ok_or("Falta vcr-bmp.png")?
            .to_vec();
        let font_xml = manager
            .get(&self.paths[8])
            .ok_or("Falta vcr-bmp.fnt")?
            .to_vec();
        let intro_bytes = manager
            .get(&self.paths[9])
            .ok_or("Falta introText.txt")?
            .to_vec();

        self.background.load_png_bytes(ctx, &background_bytes)?;
        self.logo.load_png_bytes(ctx, &logo_bytes)?;
        self.mobile_text.load_png_bytes(ctx, &text_bytes)?;
        self.gf.load_png_bytes(ctx, &gf_bytes)?;
        self.font.load_png_bytes(ctx, &font_bytes)?;

        let font_xml = std::str::from_utf8(&font_xml)
            .map_err(|error| format!("Fuente bitmap inválida: {error}"))?;
        let (glyphs, line_height) = parse_bitmap_font(font_xml)?;
        if glyphs.is_empty() {
            return Err("La fuente bitmap no contiene glifos".into());
        }
        self.font_glyphs = glyphs;
        self.font_line_height = line_height;

        let intro_text = std::str::from_utf8(&intro_bytes)
            .map_err(|error| format!("introText.txt inválido: {error}"))?;
        self.intro_pair = choose_intro_pair(intro_text);
        self.intro_timer = 0.0;

        let xml = std::str::from_utf8(&logo_xml)
            .map_err(|error| format!("XML del logo inválido: {error}"))?;

        let logo_atlas = SparrowAtlas::from_xml(xml)
            .map_err(|error| format!("Error leyendo atlas del logo: {error}"))?;

        let logo_frames = logo_atlas.frames_for_prefix("logo bumpin");

        let gf_xml =
            std::str::from_utf8(&gf_xml).map_err(|error| format!("XML de GF inválido: {error}"))?;
        let gf_xml = gf_xml.trim_start_matches('\u{feff}');
        let gf_atlas = SparrowAtlas::from_xml(gf_xml)
            .map_err(|error| format!("Error leyendo atlas de GF: {error}"))?;
        let gf_frames = gf_atlas.frames_for_prefix("gfDance");
        if gf_frames.is_empty() {
            return Err("El XML de GF no contiene frames gfDance".into());
        }

        if logo_frames.is_empty() {
            return Err("El XML no contiene frames 'logo bumpin'".into());
        }

        let json = std::str::from_utf8(&text_json)
            .map_err(|error| format!("JSON del texto móvil inválido: {error}"))?;

        let text_atlas = JsonAtlas::from_json(json)?;

        if text_atlas.frames.is_empty() {
            return Err("El atlas del texto móvil no contiene frames".into());
        }

        self.logo_atlas = Some(logo_atlas);
        self.gf_atlas = Some(gf_atlas);
        self.gf_frames = gf_frames;
        self.gf_frame_position = 0;
        self.gf_timer = 0.0;
        if let (Some(atlas), Some(frame)) = (self.gf_atlas.as_ref(), self.gf_frames.first()) {
            self.gf.set_frame(ctx, atlas, *frame as usize)?;
        }
        self.text_atlas = Some(text_atlas);
        self.logo_frames = logo_frames;

        self.resize(ctx, screen_width, screen_height)?;

        // Las texturas ya están en GPU. Liberamos la memoria
        // de los archivos que estaban en el administrador.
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
        if !screen_width.is_finite()
            || !screen_height.is_finite()
            || screen_width <= 0.0
            || screen_height <= 0.0
        {
            return Ok(());
        }

        let resolution = VirtualResolution::FNF;

        if self.layout.background.visible {
            self.background.set_rect(ctx, 0.0, 0.0, 2.0, 2.0)?;
        }

        if self.layout.logo.visible {
            if let Some(atlas) = &self.logo_atlas {
                if let Some(index) = self.logo_frames.first() {
                    if let Some(frame) = atlas.get_frame(*index as usize) {
                        let aspect = frame.width as f32 / frame.height.max(1) as f32;
                        let height = if self.layout.logo.height > 0.0 {
                            self.layout.logo.height
                        } else {
                            187.0
                        };
                        let width = if self.layout.logo.width > 0.0 {
                            self.layout.logo.width
                        } else {
                            height * aspect
                        };

                        let rect = resolution
                            .to_ndc_rect(self.layout.logo.x, self.layout.logo.y, width, height)
                            .ok_or("Rectángulo virtual del logo inválido")?;

                        self.logo
                            .set_rect(ctx, rect[0], rect[1], rect[2], rect[3])?;
                        self.logo.set_frame(ctx, atlas, *index as usize)?;
                    }
                }
            }
        }

        if self.layout.gf.visible {
            if let Some(atlas) = &self.gf_atlas {
                if let Some(frame) = atlas.get_frame(0) {
                    let aspect = frame.width as f32 / frame.height.max(1) as f32;
                    let height = if self.layout.gf.height > 0.0 {
                        self.layout.gf.height
                    } else {
                        324.0
                    };
                    let width = if self.layout.gf.width > 0.0 {
                        self.layout.gf.width
                    } else {
                        height * aspect
                    };

                    let rect = resolution
                        .to_ndc_rect(self.layout.gf.x, self.layout.gf.y, width, height)
                        .ok_or("Rectángulo virtual de GF inválido")?;

                    self.gf.set_rect(ctx, rect[0], rect[1], rect[2], rect[3])?;
                    self.gf.set_frame(ctx, atlas, self.gf_frames[0] as usize)?;
                }
            }
        }

        if self.layout.mobile_text.visible {
            if let Some(atlas) = &self.text_atlas {
                if let Some(frame) = atlas.get_frame(0) {
                    let width = if self.layout.mobile_text.width > 0.0 {
                        self.layout.mobile_text.width
                    } else {
                        928.0
                    };
                    let height = if self.layout.mobile_text.height > 0.0 {
                        self.layout.mobile_text.height
                    } else {
                        width * frame.height as f32 / frame.width.max(1) as f32
                    };

                    let rect = resolution
                        .to_ndc_rect(
                            self.layout.mobile_text.x,
                            self.layout.mobile_text.y,
                            width,
                            height,
                        )
                        .ok_or("Rectángulo virtual del texto inválido")?;

                    self.mobile_text
                        .set_rect(ctx, rect[0], rect[1], rect[2], rect[3])?;
                    self.mobile_text.set_json_frame(ctx, atlas, 0)?;
                }
            }
        }

        Ok(())
    }

    pub fn draw(&mut self, ctx: &mut dyn RenderingBackend) {
        if self.state != TitleLoadState::Ready {
            return;
        }

        if self.layout.background.visible {
            self.background.draw(ctx);
        }
        if self.layout.logo.visible {
            self.logo.draw(ctx);
        }
        if self.layout.gf.visible {
            self.gf.draw(ctx);
        }
        if self.layout.mobile_text.visible {
            self.mobile_text.draw(ctx);
        }

        if self.intro_timer < 3.5 {
            if let Some((first, second)) = self.intro_pair.clone() {
                let first_result = self.draw_intro_line(ctx, &first, 0.12, 0.008);
                let second_result = self.draw_intro_line(ctx, &second, -0.08, 0.008);

                if self.intro_timer < 0.05 {
                    let debug = format!(
                        "SNOWY FONT DEBUG\\nFrase 1: {}\\nFrase 2: {}\\nGlifos cargados: {}\\nAltura de fuente: {}\\nResultado frase 1: {:?}\\nResultado frase 2: {:?}\\n",
                        first,
                        second,
                        self.font_glyphs.len(),
                        self.font_line_height,
                        first_result,
                        second_result
                    );

                    let dir = std::path::Path::new("/storage/emulated/0/SnowyEngine/Logs");
                    let _ = std::fs::create_dir_all(dir);
                    let _ = std::fs::write(dir.join("font-debug.txt"), debug);
                }
            } else if self.intro_timer < 0.05 {
                let dir = std::path::Path::new("/storage/emulated/0/SnowyEngine/Logs");
                let _ = std::fs::create_dir_all(dir);
                let _ = std::fs::write(
                    dir.join("font-debug.txt"),
                    "SNOWY FONT DEBUG: No se encontro un par de frases",
                );
            }
        }
    }

    fn draw_intro_line(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        text: &str,
        center_y: f32,
        scale: f32,
    ) -> Result<(), String> {
        let total_width: i32 = text
            .chars()
            .map(|character| {
                self.font_glyphs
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

        for character in text.chars() {
            let Some(glyph) = self.font_glyphs.get(&(character as u32)).copied() else {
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

    pub fn state(&self) -> &TitleLoadState {
        &self.state
    }
}

fn parse_bitmap_font(xml: &str) -> Result<(HashMap<u32, BitmapGlyph>, u32), String> {
    fn attribute(tag: &str, name: &str) -> Option<String> {
        let needle = format!("{name}=\"");
        let start = tag.find(&needle)? + needle.len();
        let rest = &tag[start..];
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    }

    let xml = xml.trim_start_matches('\u{feff}');
    let common = xml
        .split_once("<common ")
        .and_then(|(_, rest)| rest.split_once('>'))
        .map(|(tag, _)| tag)
        .ok_or("Falta la sección common en vcr-bmp.fnt")?;

    let line_height = attribute(common, "lineHeight")
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| *value > 0)
        .ok_or("lineHeight inválido en vcr-bmp.fnt")?;

    let mut glyphs = HashMap::new();

    for (index, _) in xml.match_indices("<char ") {
        let rest = &xml[index..];
        let tag = rest
            .split_once('>')
            .map(|(tag, _)| tag)
            .ok_or("Etiqueta char incompleta en vcr-bmp.fnt")?;

        let number = |name: &str| -> Result<u32, String> {
            attribute(tag, name)
                .and_then(|value| value.parse::<u32>().ok())
                .ok_or_else(|| format!("Atributo {name} inválido en fuente bitmap"))
        };

        let signed = |name: &str| -> Result<i32, String> {
            attribute(tag, name)
                .and_then(|value| value.parse::<i32>().ok())
                .ok_or_else(|| format!("Atributo {name} inválido en fuente bitmap"))
        };

        let id = number("id")?;
        glyphs.insert(
            id,
            BitmapGlyph {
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
        return Err("La fuente bitmap no contiene caracteres".to_string());
    }

    Ok((glyphs, line_height))
}

fn choose_intro_pair(contents: &str) -> Option<(String, String)> {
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
