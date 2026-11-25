use std::fs;
use std::path::{Path, PathBuf};

use crate::gameplay::Character;
use crate::resources::{ResourceCatalog, ResourceEntry};

#[derive(Debug, Clone)]
pub struct PsychMod {
    pub id: String,
    pub path: PathBuf,
}

impl PsychMod {
    pub fn new(id: String, path: PathBuf) -> Self {
        Self { id, path }
    }

    pub fn format_name(&self) -> &str {
        "Psych Engine"
    }

    pub fn discover_resources(
        &self,
    ) -> Result<Vec<ResourceEntry>, Box<dyn std::error::Error>> {
        ResourceCatalog::scan_path(&self.path)
    }

    pub fn discover_characters(
        &self,
    ) -> Result<Vec<Character>, Box<dyn std::error::Error>> {
        let folder = self.path.join("characters");

        if !folder.is_dir() {
            return Ok(Vec::new());
        }

        let mut files = Vec::new();
        Self::find_json_files(&folder, &mut files)?;
        files.sort();

        let mut characters = Vec::new();

        for file in files {
            characters.push(Character::load_json(&file)?);
        }

        Ok(characters)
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
