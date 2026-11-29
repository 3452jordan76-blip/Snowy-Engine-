use miniquad::*;

use ReyliEngine::core::{Engine, boot::prepare_active_mods};
use ReyliEngine::platform::engine_data_dir;
use ReyliEngine::ui::title::TitleScreen;
use ReyliEngine::mods::ModManager;

struct SnowyApp {
    graphics: Box<dyn RenderingBackend>,
    engine: Engine,
    title: Option<TitleScreen>,
    last_update: f64,
}

impl SnowyApp {
    fn new() -> Self {
        let mut engine = Engine::new();
        engine.initialize();

        let mut mod_manager = ModManager::new();

        let engine_root = match engine_data_dir() {
            Ok(root) => {
                println!("Carpeta de datos: {}", root.display());

                match prepare_active_mods(
                    &root.to_string_lossy(),
                    &mut mod_manager,
                    &mut engine,
                ) {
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

        let music_path = engine_root.as_ref().map(|root| {
            root.join("Assets/FNF/preload/music/freakyMenu/freakyMenu.ogg")
        });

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

        let title = engine_root.as_ref().and_then(|root| {
            match TitleScreen::new(
                graphics.as_mut(),
                root,
                &mut engine.resources,
            ) {
                Ok(title) => {
                    println!("Title Screen iniciado");
                    Some(title)
                }
                Err(error) => {
                    eprintln!("Error iniciando Title Screen: {error}");
                    None
                }
            }
        });

        let mut app = Self {
            graphics,
            engine,
            title,
            last_update: date::now(),
        };

        if let Some(title) = app.title.as_mut() {
            let (width, height) = (width, height);
            if let Err(error) = title.resize(
                app.graphics.as_mut(),
                width,
                height,
            ) {
                eprintln!("Error ajustando Title: {error}");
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
        }
    }

    fn draw(&mut self) {
        self.graphics.begin_default_pass(
            PassAction::clear_color(0.035, 0.020, 0.075, 1.0),
        );

        if let Some(title) = self.title.as_ref() {
            title.draw(self.graphics.as_mut());
        }

        self.graphics.end_render_pass();
        self.graphics.commit_frame();
    }

    fn resize_event(&mut self, width: f32, height: f32) {
        if let Some(title) = self.title.as_mut() {
            if let Err(error) = title.resize(
                self.graphics.as_mut(),
                width,
                height,
            ) {
                eprintln!("Error redimensionando Title: {error}");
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
