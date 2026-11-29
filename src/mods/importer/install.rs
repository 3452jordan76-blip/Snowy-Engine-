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
    pub fn install(zip_path: &Path, engine_root: &Path) -> Result<InstallResult, String> {
        let info = ArchiveReader::inspect(zip_path)?;
        let format = super::detect::ArchiveFormatDetector::detect(&info);

        let folder = match format {
            ArchiveModFormat::PsychEngine => "Mods-PE",
            ArchiveModFormat::VSlice => "Mods-VSlice",
            ArchiveModFormat::Snowy => "Mods-Snowy",
            ArchiveModFormat::Unknown => {
                return Err("Formato de mod desconocido".into());
            }
            ArchiveModFormat::Ambiguous => {
                return Err("Formato ambiguo".into());
            }
        };

        let folder_name = Self::safe_name(zip_path)?;
        let mods_folder = engine_root.join(folder);

        fs::create_dir_all(&mods_folder).map_err(|e| format!("Error creando carpeta: {}", e))?;

        let destination = mods_folder.join(&folder_name);

        if destination.exists() {
            return Err("Este mod ya esta instalado".into());
        }

        let files_extracted = ArchiveReader::extract_to(zip_path, &destination)?;

        let metadata_file = match format {
            ArchiveModFormat::PsychEngine => "pack.json",
            ArchiveModFormat::VSlice => "_polymod_meta.json",
            ArchiveModFormat::Snowy => "snowy.json",
            _ => unreachable!(),
        };

        let metadata_result = Self::read_metadata(&destination.join(metadata_file), &format);

        let (name, version, description) = match metadata_result {
            Ok(data) => data,
            Err(error) => {
                let _ = fs::remove_dir_all(&destination);
                return Err(error);
            }
        };

        Ok(InstallResult {
            name,
            version,
            description,
            format,
            path: destination,
            files_extracted,
        })
    }

    fn read_metadata(
        path: &Path,
        format: &ArchiveModFormat,
    ) -> Result<(String, String, String), String> {
        let content = fs::read_to_string(path).map_err(|_| {
            format!(
                "No se encontro el archivo de metadatos: {}",
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("desconocido")
            )
        })?;

        let metadata: serde_json::Value = serde_json::from_str(&content)
            .map_err(|_| "Los metadatos contienen JSON invalido".to_string())?;

        if !metadata.is_object() {
            return Err("Los metadatos deben ser un objeto JSON".into());
        }

        if *format == ArchiveModFormat::Snowy {
            let id =
                Self::read_text(&metadata, &["id"]).ok_or("Falta el campo id en snowy.json")?;

            if !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Err("El id de snowy.json no es valido".into());
            }

            Self::read_text(&metadata, &["version"])
                .ok_or("Falta el campo version en snowy.json")?;

            let engine = Self::read_text(&metadata, &["engine"])
                .ok_or("Falta el campo engine en snowy.json")?;

            if engine != "Snowy" {
                return Err("El campo engine debe ser Snowy".into());
            }
        }

        let name = Self::read_text(&metadata, &["name", "title"]).ok_or_else(|| match format {
            ArchiveModFormat::PsychEngine => "Falta el campo name o title en pack.json".to_string(),
            ArchiveModFormat::VSlice => {
                "Falta el campo title o name en _polymod_meta.json".to_string()
            }
            _ => "Falta el nombre del mod".to_string(),
        })?;

        let version = Self::read_text(&metadata, &["version", "mod_version"])
            .unwrap_or_else(|| "Sin version".into());

        let description = Self::read_text(&metadata, &["description"])
            .unwrap_or_else(|| "Sin descripcion".into());

        Ok((name, version, description))
    }

    fn read_text(metadata: &serde_json::Value, keys: &[&str]) -> Option<String> {
        for key in keys {
            if let Some(value) = metadata.get(*key).and_then(|v| v.as_str()) {
                if !value.trim().is_empty() {
                    return Some(value.to_string());
                }
            }
        }

        None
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn instala_mod_psych_correctamente() {
        let project = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let root = project
            .join("test_packages")
            .join("installer_validation")
            .join("psych");

        let _ = fs::remove_dir_all(&root);

        let zip = project.join("test_packages/psych-test.zip");
        let result = ModInstaller::install(&zip, &root).expect("El mod Psych debería instalarse");

        assert_eq!(result.name, "Psych Test");
        assert_eq!(result.version, "1.0.0");
        assert_eq!(result.format, ArchiveModFormat::PsychEngine);
        assert_eq!(result.files_extracted, 2);
        assert!(result.path.join("pack.json").exists());
        assert!(result.path.join("characters/test.json").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn instala_mod_snowy_correctamente() {
        use std::io::Write;
        use zip::ZipWriter;
        use zip::write::SimpleFileOptions;

        let project = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let root = project
            .join("test_packages")
            .join("installer_validation")
            .join("snowy");

        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("No se pudo crear el directorio de prueba");

        let zip_path = root.join("snowy-test.zip");
        let file = fs::File::create(&zip_path).expect("No se pudo crear el ZIP");
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default();

        writer.start_file("snowy.json", options).unwrap();
        writer
            .write_all(
                br#"{
                "id": "snowy-test",
                "name": "Snowy Test",
                "version": "1.0.0",
                "engine": "Snowy",
                "description": "Mod de prueba"
            }"#,
            )
            .unwrap();

        writer.start_file("characters/test.json", options).unwrap();
        writer.write_all(br#"{"character":"test"}"#).unwrap();
        writer.finish().unwrap();

        let result =
            ModInstaller::install(&zip_path, &root).expect("El mod Snowy debería instalarse");

        assert_eq!(result.name, "Snowy Test");
        assert_eq!(result.version, "1.0.0");
        assert_eq!(result.format, ArchiveModFormat::Snowy);
        assert_eq!(result.files_extracted, 2);
        assert!(result.path.join("snowy.json").exists());
        assert!(result.path.join("characters/test.json").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn instala_mod_vslice_correctamente() {
        let project = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let root = project
            .join("test_packages")
            .join("installer_validation")
            .join("vslice");

        let _ = fs::remove_dir_all(&root);

        let zip = project.join("test_packages/vslice-test.zip");
        let result = ModInstaller::install(&zip, &root).expect("El mod V-Slice debería instalarse");

        assert_eq!(result.name, "VSlice Test");
        assert_eq!(result.version, "1.0.0");
        assert_eq!(result.format, ArchiveModFormat::VSlice);
        assert_eq!(result.files_extracted, 2);
        assert!(result.path.join("_polymod_meta.json").exists());
        assert!(result.path.join("data/test.json").exists());

        let _ = fs::remove_dir_all(&root);
    }
}
