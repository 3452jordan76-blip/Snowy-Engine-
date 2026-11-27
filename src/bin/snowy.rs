use miniquad::*;

use ReyliEngine::core::{boot::prepare_active_mods, Engine};
use ReyliEngine::graphics::renderer::SpriteRenderer;
use ReyliEngine::mods::ModManager;
use ReyliEngine::platform::engine_data_dir;

struct SnowyApp {
    graphics: Box<dyn RenderingBackend>,
    renderer: SpriteRenderer,
    engine: Engine,
    last_update: f64,
}

impl SnowyApp {
    fn new() -> Self {
        let mut engine = Engine::new();
        engine.initialize();

        let mut mod_manager = ModManager::new();

        match engine_data_dir() {
            Ok(engine_root) => {
                println!("Carpeta de datos: {}", engine_root.display());

                let engine_root = engine_root.to_string_lossy();

                match prepare_active_mods(&engine_root, &mut mod_manager, &mut engine) {
                    Ok(mods) => {
                        println!("Mods preparados: {}", mods.len());
                        println!("Personajes: {}", engine.characters.count());
                    }
                    Err(error) => {
                        eprintln!("Error preparando mods: {}", error);
                    }
                }
            }
            Err(error) => {
                eprintln!("Error obteniendo la carpeta de datos: {}", error);
            }
        }

        let mut graphics = window::new_rendering_backend();

        let mut renderer =
            SpriteRenderer::new(graphics.as_mut()).expect("No se pudo iniciar el renderizador");

        if let Some(asset) = engine.character_assets.first() {
            if let Some(image_path) = asset.image_path.as_deref() {
                println!("Cargando personaje: {}", asset.character.id);

                if let Err(error) = renderer.load_png(graphics.as_mut(), image_path) {
                    eprintln!("Error cargando personaje: {}", error);
                } else if let Some([width, height]) = renderer.texture_size() {
                    let scale = asset.character.scale.max(0.01);

                    let display_width = (width as f32 / 1280.0) * 2.0 * scale;

                    let display_height = (height as f32 / 720.0) * 2.0 * scale;

                    let center_x = asset.character.position[0] / 640.0;

                    let center_y = -0.45 - asset.character.position[1] / 360.0;

                    if let Err(error) = renderer.set_rect(
                        graphics.as_mut(),
                        center_x,
                        center_y,
                        display_width,
                        display_height,
                    ) {
                        eprintln!("Error configurando sprite: {}", error);
                    } else {
                        println!("Sprite preparado: {}x{} | escala {}", width, height, scale);
                    }
                }
            } else {
                eprintln!("El personaje no tiene una imagen PNG localizada");
            }
        } else {
            eprintln!("No hay personajes gráficos en los mods activos");
        }

        Self {
            graphics,
            renderer,
            engine,
            last_update: date::now(),
        }
    }
}

impl EventHandler for SnowyApp {
    fn update(&mut self) {
        let now = date::now();
        let delta = (now - self.last_update) as f32;
        self.last_update = now;

        self.engine.graphics.update_frame_time(delta);
        self.engine.characters.update(delta);
    }

    fn draw(&mut self) {
        self.graphics
            .begin_default_pass(PassAction::clear_color(0.035, 0.020, 0.075, 1.0));

        self.renderer.draw(self.graphics.as_mut());

        self.graphics.end_render_pass();
        self.graphics.commit_frame();
    }
}

fn main() {
    let config = conf::Conf {
        window_title: "Snowy Engine".to_string(),
        ..Default::default()
    };

    miniquad::start(config, || Box::new(SnowyApp::new()));
}
