use std::path::{Path, PathBuf};

use miniquad::RenderingBackend;

use crate::graphics::{
    atlas::SparrowAtlas,
    json_atlas::JsonAtlas,
    renderer::SpriteRenderer,
};
use crate::resources::{
    handoff::AssetHandoff,
    manager::ResourceManager,
    pipeline::ResourcePipeline,
    query::ResourceQuery,
    scope::ResourceScope,
    ResourceCatalog,
    ResourceEntry,
    ResourceType,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitleLoadState {
    Loading,
    Ready,
    Failed(String),
}

pub struct TitleScreen {
    pipeline: ResourcePipeline,
    handoff: AssetHandoff,
    scope: ResourceScope,
    paths: [PathBuf; 5],

    background: SpriteRenderer,
    logo: SpriteRenderer,
    mobile_text: SpriteRenderer,

    logo_atlas: Option<SparrowAtlas>,
    text_atlas: Option<JsonAtlas>,
    logo_frames: Vec<i32>,
    logo_frame_position: usize,
    logo_timer: f32,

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

        Ok(Self {
            pipeline,
            handoff: AssetHandoff::new(),
            scope,
            paths,
            background: SpriteRenderer::new(ctx)?,
            logo: SpriteRenderer::new(ctx)?,
            mobile_text: SpriteRenderer::new(ctx)?,
            logo_atlas: None,
            text_atlas: None,
            logo_frames: Vec::new(),
            logo_frame_position: 0,
            logo_timer: 0.0,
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
                if let Err(error) = self.finish_loading(
                    ctx,
                    manager,
                    screen_width,
                    screen_height,
                ) {
                    self.state = TitleLoadState::Failed(error);
                    return;
                }

                self.state = TitleLoadState::Ready;
            }
        }

        if self.state == TitleLoadState::Ready
            && self.logo_frames.len() > 1
        {
            self.logo_timer += delta.max(0.0);

            let frame_duration = 1.0 / 24.0;

            while self.logo_timer >= frame_duration {
                self.logo_timer -= frame_duration;

                self.logo_frame_position =
                    (self.logo_frame_position + 1)
                        % self.logo_frames.len();

                if let (Some(atlas), Some(frame)) = (
                    self.logo_atlas.as_ref(),
                    self.logo_frames.get(self.logo_frame_position),
                ) {
                    if let Err(error) =
                        self.logo.set_frame(ctx, atlas, *frame as usize)
                    {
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
        self.pipeline.transition(
            &mut self.handoff,
            &self.scope,
            manager,
        )?;

        let background_bytes =
            manager.get(&self.paths[0])
                .ok_or("Falta menuBG.png")?
                .to_vec();

        let logo_bytes =
            manager.get(&self.paths[1])
                .ok_or("Falta logoBumpin.png")?
                .to_vec();

        let logo_xml =
            manager.get(&self.paths[2])
                .ok_or("Falta logoBumpin.xml")?
                .to_vec();

        let text_bytes =
            manager.get(&self.paths[3])
                .ok_or("Falta spritemap1.png")?
                .to_vec();

        let text_json =
            manager.get(&self.paths[4])
                .ok_or("Falta spritemap1.json")?
                .to_vec();

        self.background.load_png_bytes(ctx, &background_bytes)?;
        self.logo.load_png_bytes(ctx, &logo_bytes)?;
        self.mobile_text.load_png_bytes(ctx, &text_bytes)?;

        let xml = std::str::from_utf8(&logo_xml)
            .map_err(|error| format!("XML del logo inválido: {error}"))?;

        let logo_atlas = SparrowAtlas::from_xml(xml)
            .map_err(|error| {
                format!("Error leyendo atlas del logo: {error}")
            })?;

        let logo_frames =
            logo_atlas.frames_for_prefix("logo bumpin");

        if logo_frames.is_empty() {
            return Err(
                "El XML no contiene frames 'logo bumpin'".into()
            );
        }

        let json = std::str::from_utf8(&text_json)
            .map_err(|error| {
                format!("JSON del texto móvil inválido: {error}")
            })?;

        let text_atlas = JsonAtlas::from_json(json)?;

        if text_atlas.frames.is_empty() {
            return Err(
                "El atlas del texto móvil no contiene frames".into()
            );
        }

        self.logo_atlas = Some(logo_atlas);
        self.text_atlas = Some(text_atlas);
        self.logo_frames = logo_frames;

        self.resize(ctx, screen_width, screen_height)?;

        // Las texturas ya están en GPU. Liberamos la memoria
        // de los archivos que estaban en el administrador.
        self.pipeline.transition(
            &mut self.handoff,
            &ResourceScope::new(),
            manager,
        )?;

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

        self.background.set_rect(ctx, 0.0, 0.0, 2.0, 2.0)?;

        if let Some(atlas) = &self.logo_atlas {
            if let Some(index) = self.logo_frames.first() {
                if let Some(frame) = atlas.get_frame(*index as usize) {
                    let height = 0.72;
                    let aspect =
                        frame.width as f32 / frame.height.max(1) as f32;
                    let width = (height * aspect).min(1.75);

                    self.logo.set_rect(
                        ctx,
                        0.0,
                        0.28,
                        width,
                        height,
                    )?;

                    self.logo.set_frame(
                        ctx,
                        atlas,
                        *index as usize,
                    )?;
                }
            }
        }

        if let Some(atlas) = &self.text_atlas {
            if let Some(frame) = atlas.get_frame(0) {
                let width = 1.45;
                let height =
                    width * frame.height as f32
                        / frame.width.max(1) as f32;

                self.mobile_text.set_rect(
                    ctx,
                    0.0,
                    -0.72,
                    width,
                    height,
                )?;

                self.mobile_text.set_json_frame(ctx, atlas, 0)?;
            }
        }

        Ok(())
    }

    pub fn draw(&self, ctx: &mut dyn RenderingBackend) {
        if self.state != TitleLoadState::Ready {
            return;
        }

        self.background.draw(ctx);
        self.logo.draw(ctx);
        self.mobile_text.draw(ctx);
    }

    pub fn state(&self) -> &TitleLoadState {
        &self.state
    }
}
