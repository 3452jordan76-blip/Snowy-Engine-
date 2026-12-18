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
    handoff::AssetHandoff, manager::ResourceManager, pipeline::ResourcePipeline,
    query::ResourceQuery, scope::ResourceScope, ResourceCatalog, ResourceEntry, ResourceType,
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
#[serde(default, rename_all = "camelCase")]
struct ElementLayout {
    visible: bool,
    x: Option<f32>,
    y: Option<f32>,
    width: f32,
    height: f32,
    scale_x: f32,
    scale_y: f32,
    alpha: f32,
    antialiasing: bool,
}

impl Default for ElementLayout {
    fn default() -> Self {
        Self {
            visible: true,
            x: None,
            y: None,
            width: 0.0,
            height: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            alpha: 1.0,
            antialiasing: true,
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
struct PsychTitleData {
    titlex: f32,
    titley: f32,
    startx: f32,
    starty: f32,
    gfx: f32,
    gfy: f32,
    #[serde(rename = "backgroundSprite")]
    background_sprite: String,
    bpm: f32,
    animation: String,
    dance_left: Vec<i32>,
    dance_right: Vec<i32>,
    idle: bool,
    snowy: SnowyTitleData,
}

impl Default for PsychTitleData {
    fn default() -> Self {
        Self {
            titlex: -150.0,
            titley: -100.0,
            startx: 100.0,
            starty: 576.0,
            gfx: 512.0,
            gfy: 40.0,
            background_sprite: String::new(),
            bpm: 102.0,
            animation: "gfDance".into(),
            dance_left: (15..30).collect(),
            dance_right: vec![30, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
            idle: false,
            snowy: SnowyTitleData::default(),
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
struct SnowyTitleData {
    resolution: ResolutionLayout,
    background: ElementLayout,
    logo: ElementLayout,
    gf: ElementLayout,
    mobile_text: ElementLayout,
    enter: ElementLayout,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
struct ResolutionLayout {
    width: f32,
    height: f32,
}

impl Default for ResolutionLayout {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 720.0,
        }
    }
}

impl Default for SnowyTitleData {
    fn default() -> Self {
        Self {
            resolution: ResolutionLayout::default(),
            background: ElementLayout {
                visible: false,
                ..Default::default()
            },
            logo: ElementLayout {
                visible: true,
                height: 187.0,
                ..Default::default()
            },
            gf: ElementLayout {
                visible: true,
                height: 324.0,
                ..Default::default()
            },
            mobile_text: ElementLayout {
                visible: true,
                width: 928.0,
                ..Default::default()
            },
            enter: ElementLayout {
                visible: true,
                x: Some(100.0),
                y: Some(576.0),
                height: 55.0,
                ..Default::default()
            },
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
    enter: ElementLayout,
}

struct EnterAnimation {
    idle: Vec<usize>,
    pressed: Vec<usize>,
    freeze: Vec<usize>,
    state: EnterState,
    frame_position: usize,
    timer: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnterState {
    Idle,
    Pressed,
    Freeze,
}

impl Default for TitleLayout {
    fn default() -> Self {
        Self {
            background: ElementLayout {
                visible: false,
                ..Default::default()
            },
            logo: ElementLayout {
                x: Some(144.0),
                y: Some(22.0),
                height: 187.0,
                ..Default::default()
            },
            gf: ElementLayout {
                x: Some(783.0),
                y: Some(270.0),
                height: 324.0,
                ..Default::default()
            },
            mobile_text: ElementLayout {
                x: Some(176.0),
                y: Some(594.0),
                width: 928.0,
                ..Default::default()
            },
            enter: ElementLayout {
                x: Some(100.0),
                y: Some(576.0),
                height: 55.0,
                ..Default::default()
            },
        }
    }
}

pub struct TitleScreen {
    pipeline: ResourcePipeline,
    handoff: AssetHandoff,
    scope: ResourceScope,
    paths: [PathBuf; 12],
    font: SpriteRenderer,
    font_glyphs: HashMap<u32, BitmapGlyph>,
    font_line_height: u32,
    intro_pair: Option<(String, String)>,
    intro_timer: f32,

    background: SpriteRenderer,
    logo: SpriteRenderer,
    mobile_text: SpriteRenderer,
    enter: SpriteRenderer,
    gf: SpriteRenderer,
    gf_atlas: Option<SparrowAtlas>,
    gf_frames: Vec<i32>,
    gf_frame_position: usize,
    gf_timer: f32,
    gf_dance_left: Vec<usize>,
    gf_dance_right: Vec<usize>,
    gf_bpm: f32,
    gf_beat_timer: f32,
    gf_dance_right_active: bool,
    gf_idle: bool,

    logo_atlas: Option<SparrowAtlas>,
    text_atlas: Option<JsonAtlas>,
    logo_frames: Vec<i32>,
    logo_frame_position: usize,
    logo_timer: f32,
    enter_atlas: Option<SparrowAtlas>,
    enter_idle_frame: Option<usize>,

    layout: TitleLayout,
    psych: PsychTitleData,
    state: TitleLoadState,
}

impl TitleScreen {
    pub fn new(
        ctx: &mut dyn RenderingBackend,
        engine_root: &Path,
        manager: &mut ResourceManager,
    ) -> Result<Self, String> {
        let images = engine_root.join("Assets/PsychEngine/shared/images");

        let paths = [
            images.join("menuBG.png"),
            images.join("logoBumpin.png"),
            images.join("logoBumpin.xml"),
            engine_root.join("Assets/FNF/preload/images/title-screen-text-mobile/spritemap1.png"),
            engine_root.join("Assets/FNF/preload/images/title-screen-text-mobile/spritemap1.json"),
            images.join("gfDanceTitle.png"),
            images.join("gfDanceTitle.xml"),
            engine_root.join("Assets/FNF/fonts/vcr-bmp.png"),
            engine_root.join("Assets/FNF/fonts/vcr-bmp.fnt"),
            engine_root.join("Assets/PsychEngine/shared/data/introText.txt"),
            images.join("titleEnter.png"),
            images.join("titleEnter.xml"),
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
        let psych = match std::fs::read_to_string(&layout_path) {
            Ok(contents) => serde_json::from_str::<PsychTitleData>(&contents)
                .map_err(|error| format!("Error en title.json: {error}"))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => PsychTitleData::default(),
            Err(error) => {
                return Err(format!("No se pudo leer title.json: {error}"));
            }
        };

        let mut logo = psych.snowy.logo.clone();
        logo.x = logo.x.or(Some(psych.titlex));
        logo.y = logo.y.or(Some(psych.titley));

        let mut gf = psych.snowy.gf.clone();
        gf.x = gf.x.or(Some(psych.gfx));
        gf.y = gf.y.or(Some(psych.gfy));

        let mut mobile_text = psych.snowy.mobile_text.clone();
        mobile_text.x = mobile_text.x.or(Some(psych.startx));
        mobile_text.y = mobile_text.y.or(Some(psych.starty));

        let layout = TitleLayout {
            background: psych.snowy.background.clone(),
            logo,
            gf,
            mobile_text,
            enter: {
                let mut enter = psych.snowy.enter.clone();
                enter.x = enter.x.or(Some(psych.startx));
                enter.y = enter.y.or(Some(psych.starty));
                if enter.height <= 0.0 {
                    enter.height = 55.0;
                }
                enter
            },
        };

        Ok(Self {
            pipeline,
            handoff: AssetHandoff::new(),
            scope,
            paths,
            background: SpriteRenderer::new(ctx)?,
            logo: SpriteRenderer::new(ctx)?,
            mobile_text: SpriteRenderer::new(ctx)?,
            enter: SpriteRenderer::new(ctx)?,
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
            gf_dance_left: Vec::new(),
            gf_dance_right: Vec::new(),
            gf_bpm: 102.0,
            gf_beat_timer: 0.0,
            gf_dance_right_active: true,
            gf_idle: false,
            logo_atlas: None,
            text_atlas: None,
            logo_frames: Vec::new(),
            logo_frame_position: 0,
            logo_timer: 0.0,
            enter_atlas: None,
            enter_idle_frame: None,
            layout,
            psych,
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
            let dt = delta.max(0.0);

            if self.gf_idle {
                self.gf_timer += dt;

                while self.gf_timer >= 1.0 / 24.0 {
                    self.gf_timer -= 1.0 / 24.0;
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
            } else {
                let beat_duration = 60.0 / self.gf_bpm.max(1.0);
                self.gf_beat_timer += dt;

                let mut sequence_changed = false;

                while self.gf_beat_timer >= beat_duration {
                    self.gf_beat_timer -= beat_duration;
                    self.gf_dance_right_active = !self.gf_dance_right_active;
                    self.gf_frame_position = 0;
                    sequence_changed = true;
                }

                let sequence = if self.gf_dance_right_active {
                    &self.gf_dance_right
                } else {
                    &self.gf_dance_left
                };

                if !sequence.is_empty() {
                    let position =
                        ((self.gf_beat_timer * 24.0).floor() as usize).min(sequence.len() - 1);

                    if sequence_changed || position != self.gf_frame_position {
                        self.gf_frame_position = position;

                        if let (Some(atlas), Some(frame)) =
                            (self.gf_atlas.as_ref(), sequence.get(position))
                        {
                            if let Err(error) = self.gf.set_frame(ctx, atlas, *frame) {
                                self.state = TitleLoadState::Failed(error);
                                return;
                            }
                        }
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

        let enter_bytes = manager
            .get(&self.paths[10])
            .ok_or("Falta titleEnter.png")?
            .to_vec();

        let enter_xml = manager
            .get(&self.paths[11])
            .ok_or("Falta titleEnter.xml")?
            .to_vec();

        self.background.load_png_bytes(ctx, &background_bytes)?;
        self.logo.load_png_bytes(ctx, &logo_bytes)?;
        self.mobile_text.load_png_bytes(ctx, &text_bytes)?;
        self.gf.load_png_bytes(ctx, &gf_bytes)?;
        self.font.load_png_bytes(ctx, &font_bytes)?;
        self.enter.load_png_bytes(ctx, &enter_bytes)?;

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
        let gf_frames = gf_atlas.frames_for_prefix(&self.psych.animation);

        let enter_xml = std::str::from_utf8(&enter_xml)
            .map_err(|error| format!("XML de titleEnter inválido: {error}"))?;
        let enter_atlas = SparrowAtlas::from_xml(enter_xml)
            .map_err(|error| format!("Error leyendo atlas titleEnter: {error}"))?;
        let enter_idle_frame = enter_atlas
            .frames_for_prefix("ENTER IDLE")
            .first()
            .and_then(|frame| usize::try_from(*frame).ok())
            .ok_or("El atlas titleEnter no contiene ENTER IDLE")?;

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

        let map_indices = |indices: &[i32]| -> Vec<usize> {
            indices
                .iter()
                .filter_map(|index| {
                    usize::try_from(*index)
                        .ok()
                        .and_then(|position| gf_frames.get(position))
                        .map(|frame| *frame as usize)
                })
                .collect()
        };

        self.gf_dance_left = map_indices(&self.psych.dance_left);
        self.gf_dance_right = map_indices(&self.psych.dance_right);
        self.gf_bpm = if self.psych.bpm.is_finite() && self.psych.bpm > 0.0 {
            self.psych.bpm
        } else {
            102.0
        };
        self.gf_idle = self.psych.idle;
        self.gf_dance_right_active = true;

        if !self.gf_idle && (self.gf_dance_left.is_empty() || self.gf_dance_right.is_empty()) {
            return Err("dance_left o dance_right no contienen índices válidos".into());
        }

        self.logo_atlas = Some(logo_atlas);
        self.enter_atlas = Some(enter_atlas);
        self.enter_idle_frame = Some(enter_idle_frame);
        self.gf_atlas = Some(gf_atlas);
        self.gf_frames = gf_frames;
        self.gf_frame_position = 0;
        self.gf_timer = 0.0;
        self.gf_beat_timer = 0.0;

        let first_frame = if self.gf_idle {
            self.gf_frames.first().copied().map(|frame| frame as usize)
        } else {
            self.gf_dance_right.first().copied()
        };

        if let (Some(atlas), Some(frame)) = (self.gf_atlas.as_ref(), first_frame) {
            self.gf.set_frame(ctx, atlas, frame)?;
        }
        self.text_atlas = Some(text_atlas);
        self.logo_frames = logo_frames;
        if let Some(atlas) = self.enter_atlas.as_ref() {
            self.enter.set_frame(ctx, atlas, enter_idle_frame)?;
        }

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
                        let logical_width = frame.frame_width.unwrap_or(frame.width);
                        let logical_height = frame.frame_height.unwrap_or(frame.height);
                        let aspect = logical_width as f32 / logical_height.max(1) as f32;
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
                            .to_ndc_rect(
                                self.layout.logo.x.unwrap_or(0.0),
                                self.layout.logo.y.unwrap_or(0.0),
                                width,
                                height,
                            )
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
                let first_frame = if self.gf_idle {
                    self.gf_frames
                        .first()
                        .and_then(|frame| usize::try_from(*frame).ok())
                } else {
                    self.gf_dance_right.first().copied()
                };

                if let Some(frame_index) = first_frame {
                    if let Some(frame) = atlas.get_frame(frame_index) {
                        let logical_width = frame.frame_width.unwrap_or(frame.width);
                        let logical_height = frame.frame_height.unwrap_or(frame.height);
                        let aspect = logical_width as f32 / logical_height.max(1) as f32;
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
                            .to_ndc_rect(
                                self.layout.gf.x.unwrap_or(0.0),
                                self.layout.gf.y.unwrap_or(0.0),
                                width,
                                height,
                            )
                            .ok_or("Rectángulo virtual de GF inválido")?;

                        self.gf.set_rect(ctx, rect[0], rect[1], rect[2], rect[3])?;
                        self.gf.set_frame(ctx, atlas, frame_index as usize)?;
                    }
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
                            self.layout.mobile_text.x.unwrap_or(0.0),
                            self.layout.mobile_text.y.unwrap_or(0.0),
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

        if self.layout.enter.visible {
            if let (Some(atlas), Some(frame_index)) =
                (self.enter_atlas.as_ref(), self.enter_idle_frame)
            {
                if let Some(frame) = atlas.get_frame(frame_index) {
                    let logical_width = frame.frame_width.unwrap_or(frame.width);
                    let logical_height = frame.frame_height.unwrap_or(frame.height);
                    let aspect = logical_width as f32 / logical_height.max(1) as f32;
                    let height = if self.layout.enter.height > 0.0 {
                        self.layout.enter.height
                    } else {
                        55.0
                    };
                    let width = if self.layout.enter.width > 0.0 {
                        self.layout.enter.width
                    } else {
                        height * aspect
                    };

                    let rect = resolution
                        .to_ndc_rect(
                            self.layout.enter.x.unwrap_or(100.0),
                            self.layout.enter.y.unwrap_or(576.0),
                            width,
                            height,
                        )
                        .ok_or("Rectángulo virtual de titleEnter inválido")?;

                    self.enter
                        .set_rect(ctx, rect[0], rect[1], rect[2], rect[3])?;
                    self.enter.set_frame(ctx, atlas, frame_index)?;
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
        if self.layout.enter.visible {
            self.enter.draw(ctx);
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
