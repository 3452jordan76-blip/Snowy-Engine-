use std::fs;
use std::path::{Path, PathBuf};

use super::importer::detect::ArchiveModFormat;

#[derive(Debug, Clone)]
pub enum ModStatus {
    Valid,
    Incomplete(String),
}

#[derive(Debug, Clone)]
pub struct InstalledMod {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub format: ArchiveModFormat,
    pub path: PathBuf,
    pub status: ModStatus,
}

pub struct ModCatalog;

impl ModCatalog {
    pub fn scan(engine_root: &Path) -> Vec<InstalledMod> {
        let mut mods = Vec::new();

        let sources = [
            ("Mods-PE", ArchiveModFormat::PsychEngine),
            ("Mods-VSlice", ArchiveModFormat::VSlice),
        ];

        for (folder, format) in sources {
            let mods_folder = engine_root.join(folder);

            let entries = match fs::read_dir(&mods_folder) {
                Ok(entries) => entries,
                Err(_) => continue,
            };

            for entry in entries.flatten() {
                let path = entry.path();

                if !path.is_dir() {
                    continue;
                }

                let id = match path.file_name().and_then(|n| n.to_str()) {
                    Some(id) => id.to_string(),
                    None => continue,
                };

                let metadata_file = match format {
                    ArchiveModFormat::PsychEngine => "pack.json",
                    ArchiveModFormat::VSlice => "_polymod_meta.json",
                    _ => continue,
                };

                let metadata_path = path.join(metadata_file);

                let (metadata, status) =
                    Self::read_metadata(&metadata_path, &format);

                let name = Self::read_text(
                    &metadata,
                    &["name", "title"],
                ).unwrap_or_else(|| id.clone());

                let version = Self::read_text(
                    &metadata,
                    &["version", "mod_version"],
                ).unwrap_or_else(|| "Desconocida".into());

                let description = Self::read_text(
                    &metadata,
                    &["description"],
                ).unwrap_or_else(|| "Sin descripcion".into());

                mods.push(InstalledMod {
                    id,
                    name,
                    version,
                    description,
                    format: format.clone(),
                    path,
                    status,
                });
            }
        }

        mods.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

        mods
    }

    fn read_metadata(
        path: &Path,
        format: &ArchiveModFormat,
    ) -> (serde_json::Value, ModStatus) {
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(_) => {
                return (
                    serde_json::Value::Null,
                    ModStatus::Incomplete("Faltan los metadatos".into()),
                );
            }
        };

        let metadata: serde_json::Value =
            match serde_json::from_str(&content) {
                Ok(data) => data,
                Err(_) => {
                    return (
                        serde_json::Value::Null,
                        ModStatus::Incomplete("Los metadatos tienen JSON invalido".into()),
                    );
                }
            };

        if !metadata.is_object() {
            return (
                metadata,
                ModStatus::Incomplete("Los metadatos no son un objeto JSON".into()),
            );
        }

        let has_name = Self::read_text(
            &metadata,
            &["name", "title"],
        ).is_some();

        if !has_name {
            return (
                metadata,
                ModStatus::Incomplete(match format {
                    ArchiveModFormat::PsychEngine =>
                        "Falta el campo name o title en pack.json".into(),
                    ArchiveModFormat::VSlice =>
                        "Falta el campo title o name en _polymod_meta.json".into(),
                    _ => "Falta el nombre del mod".into(),
                }),
            );
        }

        (metadata, ModStatus::Valid)
    }

    fn read_text(
        metadata: &serde_json::Value,
        keys: &[&str],
    ) -> Option<String> {
        for key in keys {
            if let Some(value) = metadata.get(*key).and_then(|v| v.as_str()) {
                if !value.trim().is_empty() {
                    return Some(value.to_string());
                }
            }
        }

        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn test_root(name: &str) -> PathBuf {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("test_packages")
            .join(format!("catalog_{}_{}", name, std::process::id()));

        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn detecta_mods_psych_y_vslice() {
        let root = test_root("validos");

        let psych = root.join("Mods-PE/PsychTest");
        let vslice = root.join("Mods-VSlice/VSliceTest");

        fs::create_dir_all(&psych).unwrap();
        fs::create_dir_all(&vslice).unwrap();

        fs::write(
            psych.join("pack.json"),
            r#"{"name":"Psych Test","version":"1.0.0","description":"Prueba"}"#,
        ).unwrap();

        fs::write(
            vslice.join("_polymod_meta.json"),
            r#"{"title":"VSlice Test","mod_version":"1.0.0","description":"Prueba"}"#,
        ).unwrap();

        let mods = ModCatalog::scan(&root);

        assert_eq!(mods.len(), 2);
        assert!(mods.iter().any(|m|
            m.name == "Psych Test"
                && matches!(m.format, ArchiveModFormat::PsychEngine)
                && matches!(m.status, ModStatus::Valid)
        ));
        assert!(mods.iter().any(|m|
            m.name == "VSlice Test"
                && matches!(m.format, ArchiveModFormat::VSlice)
                && matches!(m.status, ModStatus::Valid)
        ));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn identifica_mods_incompletos() {
        let root = test_root("incompletos");
        let base = root.join("Mods-PE");

        let missing = base.join("Missing");
        let invalid = base.join("Invalid");
        let no_name = base.join("NoName");

        fs::create_dir_all(&missing).unwrap();
        fs::create_dir_all(&invalid).unwrap();
        fs::create_dir_all(&no_name).unwrap();

        fs::write(invalid.join("pack.json"), "{json incorrecto").unwrap();
        fs::write(no_name.join("pack.json"), r#"{"version":"1.0.0"}"#).unwrap();

        let mods = ModCatalog::scan(&root);

        assert_eq!(mods.len(), 3);
        assert!(mods.iter().all(|m|
            matches!(m.status, ModStatus::Incomplete(_))
        ));

        fs::remove_dir_all(root).unwrap();
    }
}
