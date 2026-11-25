use std::fs;
use std::path::{Path, PathBuf};

use super::archive::ArchiveReader;
use super::detect::ArchiveModFormat;

#[derive(Debug)]
pub struct InstallResult {
    pub name: String,
    pub version: String,
    pub description: String,
    pub format: ArchiveModFormat,
    pub path: PathBuf,
    pub files_extracted: usize,
}

pub struct ModInstaller;

impl ModInstaller {
    pub fn install(
        zip_path: &Path,
        engine_root: &Path,
    ) -> Result<InstallResult, String> {
        // Revisar el ZIP
        let info = ArchiveReader::inspect(zip_path)?;

        // Detectar formato
        let format = super::detect::ArchiveFormatDetector::detect(&info);

        let folder = match format {
            ArchiveModFormat::PsychEngine => "Mods-PE",
            ArchiveModFormat::VSlice => "Mods-Slice",
            ArchiveModFormat::Unknown => {
                return Err("Formato de mod desconocido".into());
            }
            ArchiveModFormat::Ambiguous => {
                return Err("Formato ambiguo".into());
            }
        };

        // Nombre temporal para instalar
        let folder_name = Self::safe_name(zip_path)?;

        let mods_folder = engine_root.join(folder);

        fs::create_dir_all(&mods_folder)
            .map_err(|e| format!("Error creando carpeta: {}", e))?;

        let destination = mods_folder.join(&folder_name);

        if destination.exists() {
            return Err("Este mod ya esta instalado".into());
        }

        // Extraer archivos
        let files_extracted =
            ArchiveReader::extract_to(zip_path, &destination)?;

        // Leer metadatos
        let metadata_path = destination.join("pack.json");

        let metadata_content = match fs::read_to_string(&metadata_path) {
            Ok(content) => content,
            Err(_) => {
                let _ = fs::remove_dir_all(&destination);
                return Err("El mod no contiene pack.json".into());
            }
        };

        let metadata: serde_json::Value =
            match serde_json::from_str(&metadata_content) {
                Ok(data) => data,
                Err(_) => {
                    let _ = fs::remove_dir_all(&destination);
                    return Err("pack.json contiene JSON invalido".into());
                }
            };

        let name = match metadata["name"].as_str() {
            Some(name) if !name.trim().is_empty() => name.to_string(),
            _ => {
                let _ = fs::remove_dir_all(&destination);
                return Err("El mod no tiene un nombre valido".into());
            }
        };

        let version = metadata["version"]
            .as_str()
            .unwrap_or("Sin version")
            .to_string();

        let description = metadata["description"]
            .as_str()
            .unwrap_or("Sin descripcion")
            .to_string();

        Ok(InstallResult {
            name,
            version,
            description,
            format,
            path: destination,
            files_extracted,
        })
    }

    fn safe_name(zip_path: &Path) -> Result<String, String> {
        let raw_name = zip_path
            .file_stem()
            .and_then(|name| name.to_str())
            .ok_or("Nombre de ZIP invalido")?;

        let cleaned: String = raw_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .take(64)
            .collect();

        if cleaned.trim().is_empty() {
            return Err("Nombre vacio".into());
        }

        Ok(cleaned)
    }
}