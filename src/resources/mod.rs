
pub mod manager;

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceType {
    Image,
    Audio,
    Video,
    Script,
    Shader,
    Data,
    Other,
}

#[derive(Debug, Clone)]
pub struct ResourceEntry {
    pub category: String,
    pub path: PathBuf,
    pub extension: String,
    pub resource_type: ResourceType,
}

pub struct ResourceCatalog {
    pub resources: Vec<ResourceEntry>,
}

impl ResourceCatalog {
    pub fn new() -> Self {
        Self {
            resources: Vec::new(),
        }
    }

    pub fn scan_mod(
        &mut self,
        mod_id: &str,
        mods_path: &str,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        if mod_id.is_empty()
            || !mod_id.chars().all(|c| {
                c.is_ascii_alphanumeric() || c == '_' || c == '-'
            })
        {
            return Err("Identificador de mod no valido".into());
        }

        let root = Path::new(mods_path).join(mod_id);
        self.resources = Self::scan_path(&root)?;

        Ok(self.resources.len())
    }

    pub fn scan_path(
        root: &Path,
    ) -> Result<Vec<ResourceEntry>, Box<dyn std::error::Error>> {
        if !root.is_dir() {
            return Err("La carpeta del mod no existe".into());
        }

        let mut resources = Vec::new();

        Self::scan_directory(root, root, &mut resources)?;

        resources.sort_by(|a, b| a.path.cmp(&b.path));

        Ok(resources)
    }

    fn scan_directory(
        root: &Path,
        current: &Path,
        resources: &mut Vec<ResourceEntry>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        for entry in fs::read_dir(current)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let path = entry.path();

            if file_type.is_dir() {
                Self::scan_directory(root, &path, resources)?;
                continue;
            }

            if !file_type.is_file() {
                continue;
            }

            let filename = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();

            if matches!(
                filename.as_ref(),
                "mod.json" | "pack.json" | "_polymod_meta.json"
            ) {
                continue;
            }

            let relative = path.strip_prefix(root)?;

            let category = relative
                .components()
                .next()
                .map(|part| {
                    part.as_os_str().to_string_lossy().into_owned()
                })
                .unwrap_or_else(|| "root".to_string());

            let extension = path
                .extension()
                .map(|ext| ext.to_string_lossy().to_lowercase())
                .unwrap_or_default();

            let resource_type = Self::detect_type(&extension);

            resources.push(ResourceEntry {
                category,
                path,
                extension,
                resource_type,
            });
        }

        Ok(())
    }

    fn detect_type(extension: &str) -> ResourceType {
        match extension {
            "png" | "astc" | "jpg" | "jpeg" | "webp" => {
                ResourceType::Image
            }
            "ogg" | "mp3" | "wav" | "flac" => {
                ResourceType::Audio
            }
            "mp4" | "webm" | "mkv" => {
                ResourceType::Video
            }
            "lua" | "hx" | "hscript" => {
                ResourceType::Script
            }
            "wgsl" | "glsl" | "vert" | "frag" => {
                ResourceType::Shader
            }
            "json" | "xml" | "toml" => {
                ResourceType::Data
            }
            _ => ResourceType::Other,
        }
    }
}
