use std::error::Error;

use crate::core::Engine;
use crate::mods::formats::LoadedMod;
use crate::mods::ModManager;

pub fn prepare_active_mods(
    engine_root: &str,
    mod_manager: &mut ModManager,
    engine: &mut Engine,
) -> Result<Vec<LoadedMod>, Box<dyn Error>> {
    println!("\n--- ARRANQUE DE MODS ---");

    let restored = mod_manager
        .load_active_mods(engine_root)
        .map_err(|error| {
            std::io::Error::new(
                std::io::ErrorKind::Other,
                error.to_string(),
            )
        })?;

    println!("Mods activos recuperados: {}", restored);

    let loaded_mods = mod_manager.build_loaded_mods(engine_root);
    let mut registered = 0;

    for loaded_mod in &loaded_mods {
        let resources = match loaded_mod {
            LoadedMod::Psych(mod_info) => {
                let assets = mod_info.discover_character_assets()?;

                println!(
                    "Personajes Psych encontrados: {}",
                    assets.len()
                );

                for asset in assets {
                    let character = asset.character;
                    let character_id = character.id.clone();

                    println!("  Personaje: {}", character.id);
                    println!("    Imagen: {:?}", character.image);
                    println!("    Escala: {}", character.scale);
                    println!(
                        "    Animaciones: {}",
                        character.animations.len()
                    );

                    for animation in &character.animations {
                        println!(
                            "      {} | {} | {} FPS | offsets: {:?} | frames: {}",
                            animation.anim,
                            animation.name,
                            animation.fps,
                            animation.offsets,
                            animation.indices.len()
                        );
                    }

                    engine.characters.add(character);

                    if let Some(instance) =
                        engine.characters.get_mut(&character_id)
                    {
                        if instance.play_animation("idle") {
                            println!("    Animacion inicial: idle");
                        } else {
                            println!("    No se encontro animacion idle");
                        }
                    }

                    engine.character_assets.push(
                        crate::mods::adapters::psych::PsychCharacterAsset {
                            character: engine.characters
                                .get_mut(&character_id)
                                .map(|instance| instance.character.clone())
                                .ok_or("No se pudo recuperar el personaje")?,
                            image_path: asset.image_path,
                            atlas: asset.atlas,
                        }
                    );

                    println!("    Recursos graficos conservados");
                }

                mod_info.discover_resources()?
            }

            LoadedMod::VSlice(mod_info) => {
                mod_info.discover_resources()?
            }
        };

        println!(
            "Mod preparado: {} | {} | {} recursos",
            loaded_mod.id(),
            loaded_mod.format_name(),
            resources.len()
        );

        for resource in resources {
            engine.resources.register(resource.path);
            registered += 1;
        }
    }

    println!("Adaptadores preparados: {}", loaded_mods.len());
    println!("Recursos registrados: {}", registered);
    println!(
        "Personajes dentro del motor: {}",
        engine.characters.count()
    );
    println!(
        "Recursos graficos de personajes: {}",
        engine.character_assets.len()
    );

    Ok(loaded_mods)
}
