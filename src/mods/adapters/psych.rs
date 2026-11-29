use std::fs;
use std::path::{Path, PathBuf};

use crate::gameplay::Character;
use crate::graphics::atlas::SparrowAtlas;
use crate::resources::{ResourceCatalog, ResourceEntry};

#[derive(Debug, Clone)]
pub struct PsychMod {
    pub id: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct PsychCharacterAsset {
    pub character: Character,
    pub image_path: Option<PathBuf>,
    pub atlas: Option<SparrowAtlas>,
}

impl PsychMod {
    pub fn new(id: String, path: PathBuf) -> Self {
        Self { id, path }
    }

    pub fn format_name(&self) -> &str {
        "Psych Engine"
    }

    pub fn discover_resources(&self) -> Result<Vec<ResourceEntry>, Box<dyn std::error::Error>> {
        ResourceCatalog::scan_path(&self.path)
    }

    pub fn discover_characters(&self) -> Result<Vec<Character>, Box<dyn std::error::Error>> {
        Ok(self
            .discover_character_assets()?
            .into_iter()
            .map(|asset| asset.character)
            .collect())
    }

    pub fn discover_character_assets(
        &self,
    ) -> Result<Vec<PsychCharacterAsset>, Box<dyn std::error::Error>> {
        let folder = self.path.join("characters");

        if !folder.is_dir() {
            return Ok(Vec::new());
        }

        let mut files = Vec::new();
        Self::find_json_files(&folder, &mut files)?;
        files.sort();

        let mut characters = Vec::new();

        for file in files {
            let mut character = Character::load_json(&file)?;

            let image_path = self.find_character_image(&character);
            let atlas_path = self.find_character_atlas(&character);

            let atlas = if let Some(path) = atlas_path {
                match fs::read_to_string(&path)
                    .map_err(|error| error.to_string())
                    .and_then(|xml| SparrowAtlas::from_xml(&xml).map_err(|error| error.to_string()))
                {
                    Ok(atlas) => {
                        for animation in &mut character.animations {
                            if animation.indices.is_empty() {
                                animation.indices = atlas.frames_for_prefix(&animation.name);
                            }
                        }

                        println!(
                            "  Atlas encontrado: {} ({} frames)",
                            path.display(),
                            atlas.frames.len()
                        );

                        Some(atlas)
                    }
                    Err(error) => {
                        println!(
                            "  Aviso: no se pudo leer el atlas {}: {}",
                            path.display(),
                            error
                        );
                        None
                    }
                }
            } else {
                println!("  Aviso: no se encontró atlas para {}", character.id);
                None
            };

            if let Some(path) = &image_path {
                println!("  Imagen encontrada: {}", path.display());
            } else {
                println!("  Aviso: no se encontró PNG para {}", character.id);
            }

            characters.push(PsychCharacterAsset {
                character,
                image_path,
                atlas,
            });
        }

        Ok(characters)
    }

    fn find_character_image(&self, character: &Character) -> Option<PathBuf> {
        let image = character.image.as_deref()?;
        let mut relative = PathBuf::from(image);
        relative.set_extension("png");

        let file_name = Path::new(image).file_stem()?;

        let candidates = [
            self.path.join("images").join(&relative),
            self.path.join(&relative),
            self.path
                .join("images/characters")
                .join(file_name)
                .with_extension("png"),
            self.path
                .join("characters")
                .join(file_name)
                .with_extension("png"),
        ];

        candidates.into_iter().find(|path| path.is_file())
    }

    fn find_character_atlas(&self, character: &Character) -> Option<PathBuf> {
        let image = character.image.as_deref()?;
        let image_path = Path::new(image);

        let mut relative = image_path.to_path_buf();
        relative.set_extension("xml");

        let file_name = image_path.file_stem()?;

        let candidates = [
            self.path.join("images").join(&relative),
            self.path.join(&relative),
            self.path
                .join("images/characters")
                .join(file_name)
                .with_extension("xml"),
            self.path
                .join("characters")
                .join(file_name)
                .with_extension("xml"),
        ];

        candidates.into_iter().find(|path| path.is_file())
    }

    fn find_json_files(
        folder: &Path,
        files: &mut Vec<PathBuf>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();

            if path.is_dir() {
                Self::find_json_files(&path, files)?;
            } else if path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            {
                files.push(path);
            }
        }

        Ok(())
    }
}
