mod core;
mod graphics;
mod audio;
mod gameplay;
mod input;
mod mods;
mod resources;
mod scripting;
mod platform;

fn main() {
    println!("================================");
    println!("         REYLI ENGINE");
    println!("================================");

    let mut engine = core::Engine::new();
    let mut mod_manager = mods::ModManager::new();

    engine.initialize();
    println!("\n--- PRUEBA PNG DESDE RESOURCE MANAGER ---");

    let png_path = std::path::Path::new(
        "Mods-PE/test-mod/characters/hero.png"
    );

    match engine.resources.load_png(png_path) {
        Ok(image) => {
            println!("PNG cargado desde Resource Manager");
            println!("Resolucion: {}x{}", image.width, image.height);
            println!("Pixeles: {}", image.pixel_count());
            println!("Memoria de pixeles: {} bytes", image.pixels.len());
        }
        Err(error) => {
            println!("Error: {}", error);
        }
    }

    println!("\n--- PRUEBA DEL LECTOR PNG ---");

    let image_path = std::path::Path::new(
        "Mods-PE/test-mod/characters/hero.png"
    );

    match graphics::image::ImageData::load_png(image_path) {
        Ok(image) => {
            println!("Imagen cargada correctamente");
            println!("Ancho: {} px", image.width);
            println!("Alto: {} px", image.height);
            println!("Pixeles: {}", image.pixel_count());
            println!("Bytes RGBA: {}", image.pixels.len());
        }
        Err(error) => {
            println!("Error cargando PNG: {}", error);
        }
    }
    println!("\n--- PREPARANDO MOTOR ---");

    match core::boot::prepare_active_mods(
        ".",
        &mut mod_manager,
        &mut engine,
    ) {
        Ok(loaded_mods) => {
            println!("\nMotor preparado correctamente");
            println!("Mods activos: {}", loaded_mods.len());
            println!(
                "Recursos registrados: {}",
                engine.resources.registered_count()
            );

            let mut game_loop = core::r#loop::GameLoop::new();
            game_loop.start(&mut engine, 120);
        }
        Err(error) => {
            println!("Error preparando el motor: {}", error);
        }
    }

    engine.show_status();
    engine.shutdown();

    println!("================================");
}
