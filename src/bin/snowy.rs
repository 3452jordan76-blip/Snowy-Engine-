use miniquad::*;

use ReyliEngine::core::{Engine, boot::prepare_active_mods};
use ReyliEngine::mods::ModManager;
use ReyliEngine::platform::engine_data_dir;
use ReyliEngine::ui::diagnostic::Diagnostic;
use ReyliEngine::ui::title::{TitleLoadState, TitleScreen};

struct SnowyApp {
    graphics: Box<dyn RenderingBackend>,
    engine: Engine,
    title: Option<TitleScreen>,
    diagnostic: Option<Diagnostic>,
    diagnostic_message: Option<String>,
    last_update: f64,
    music_fade_elapsed: f32,
    title_error_reported: bool,
}

impl SnowyApp {
    fn new() -> Self {
        let mut engine = Engine::new();
        engine.initialize();

        let mut mod_manager = ModManager::new();

        let engine_root = match engine_data_dir() {
            Ok(root) => {
                println!("Carpeta de datos: {}", root.display());

                match prepare_active_mods(&root.to_string_lossy(), &mut mod_manager, &mut engine) {
                    Ok(mods) => {
                        println!("Mods preparados: {}", mods.len());
                        println!("Personajes: {}", engine.characters.count());
                    }
                    Err(error) => {
                        eprintln!("Error preparando mods: {error}");
                    }
                }

                Some(root)
            }
            Err(error) => {
                eprintln!("Error obteniendo carpeta de datos: {error}");
                None
            }
        };

        let music_path = engine_root
            .as_ref()
            .map(|root| root.join("Assets/FNF/preload/music/freakyMenu/freakyMenu.ogg"));

        engine.audio.set_music_volume(0.0);
        if let Some(path) = music_path {
            if path.is_file() {
                if let Err(error) = engine.audio.play_music_file(&path, true) {
                    eprintln!("Error reproduciendo música del menú: {error}");
                }
            } else {
                eprintln!("No se encontró la música: {}", path.display());
            }
        }

        let mut graphics = window::new_rendering_backend();

        let (width, height) = window::screen_size();

        let mut diagnostic_message = None;
        if engine_root.is_none() {
            diagnostic_message = Some("ERROR: NO SE PUDO OBTENER LA CARPETA DE DATOS".to_string());
        }

        let title = engine_root.as_ref().and_then(|root| {
            match TitleScreen::new(graphics.as_mut(), root, &mut engine.resources) {
                Ok(title) => {
                    println!("Title Screen iniciado");
                    Some(title)
                }
                Err(error) => {
                    eprintln!("Error iniciando Title Screen: {error}");
                    diagnostic_message = Some(format!("ERROR INICIANDO TITLE: {error}"));
                    None
                }
            }
        });

        let diagnostic = match Diagnostic::new(graphics.as_mut()) {
            Ok(diagnostic) => Some(diagnostic),
            Err(error) => {
                eprintln!("Error creando diagnóstico: {error}");
                None
            }
        };

        let mut app = Self {
            graphics,
            engine,
            title,
            diagnostic,
            diagnostic_message,
            last_update: date::now(),
            music_fade_elapsed: 0.0,
            title_error_reported: false,
        };

        if let Some(title) = app.title.as_mut() {
            let (width, height) = (width, height);
            if let Err(error) = title.resize(app.graphics.as_mut(), width, height) {
                eprintln!("Error ajustando Title: {error}");
                app.diagnostic_message = Some(format!("ERROR AJUSTANDO TITLE: {error}"));
            }
        }

        app
    }
}

impl EventHandler for SnowyApp {
    fn update(&mut self) {
        let now = date::now();
        let delta = (now - self.last_update) as f32;
        self.last_update = now;

        self.engine.graphics.update_frame_time(delta);
        self.music_fade_elapsed = (self.music_fade_elapsed + delta).min(2.0);
        self.engine
            .audio
            .set_music_volume(self.music_fade_elapsed / 2.0);
        self.engine.characters.update(delta);

        if let Some(title) = self.title.as_mut() {
            let (width, height) = window::screen_size();

            title.update(
                self.graphics.as_mut(),
                &mut self.engine.resources,
                delta,
                width,
                height,
            );

            if !self.title_error_reported {
                if let TitleLoadState::Failed(error) = title.state() {
                    eprintln!("ERROR CARGANDO TITLE SCREEN: {error}");
                    self.diagnostic_message = Some(format!("ERROR CARGANDO TITLE: {error}"));
                    self.title_error_reported = true;
                }
            }
        }
    }

    fn draw(&mut self) {
        self.graphics
            .begin_default_pass(PassAction::clear_color(0.0, 0.0, 0.0, 1.0));

        let (screen_w, screen_h) = window::screen_size();
        let target = 16.0 / 9.0;
        let aspect = screen_w / screen_h;
        let (vp_w, vp_h) = if aspect > target {
            (screen_h * target, screen_h)
        } else {
            (screen_w, screen_w / target)
        };
        let vp_x = (screen_w - vp_w) * 0.5;
        let vp_y = (screen_h - vp_h) * 0.5;
        self.graphics
            .apply_viewport(vp_x as i32, vp_y as i32, vp_w as i32, vp_h as i32);

        if let Some(title) = self.title.as_mut() {
            title.draw(self.graphics.as_mut());
        }

        if let (Some(diagnostic), Some(message)) =
            (self.diagnostic.as_ref(), self.diagnostic_message.as_ref())
        {
            diagnostic.draw(self.graphics.as_mut(), screen_w, screen_h, message);
        }

        self.graphics.end_render_pass();
        self.graphics.commit_frame();
    }

    fn resize_event(&mut self, width: f32, height: f32) {
        if let Some(title) = self.title.as_mut() {
            if let Err(error) = title.resize(self.graphics.as_mut(), width, height) {
                eprintln!("Error redimensionando Title: {error}");
                self.diagnostic_message = Some(format!("ERROR REDIMENSIONANDO TITLE: {error}"));
            }
        }
    }
}

fn main() {
    let config = conf::Conf {
        window_title: "Snowy Engine".to_string(),
        ..Default::default()
    };

    miniquad::start(config, || Box::new(SnowyApp::new()));
}
