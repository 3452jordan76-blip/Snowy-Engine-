pub mod adapters;
pub mod catalog;
pub mod formats;
pub mod importer;

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::input::InputManager;

use self::catalog::{ModCatalog, ModStatus};
use self::formats::{LoadedMod, ModFormat, ModLocation};
use self::importer::detect::ArchiveModFormat;

#[derive(Debug, Deserialize)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveMod {
    pub id: String,
    pub format: String,
}

pub struct ModManager {
    pub available_mods: Vec<String>,
    pub active_mod: Option<String>,
    pub active_mods: Vec<ActiveMod>,
}

impl ModManager {
    pub fn new() -> Self {
        Self {
            available_mods: Vec::new(),
            active_mod: None,
            active_mods: Vec::new(),
        }
    }

    // ADMINISTRADOR ANTIGUO

    pub fn discover_mods(&mut self, mods_path: &str) -> Result<usize, Box<dyn std::error::Error>> {
        self.available_mods.clear();

        for entry in fs::read_dir(mods_path)? {
            let entry = entry?;

            if !entry.file_type()?.is_dir() {
                continue;
            }

            let folder_id = entry.file_name().to_string_lossy().into_owned();

            if !Self::valid_id(&folder_id) {
                continue;
            }

            let manifest_path = entry.path().join("mod.json");

            let Ok(json) = fs::read_to_string(manifest_path) else {
                continue;
            };

            let Ok(manifest) = serde_json::from_str::<ModManifest>(&json) else {
                continue;
            };

            if manifest.id == folder_id
                && !manifest.name.trim().is_empty()
                && !manifest.version.trim().is_empty()
            {
                self.available_mods.push(manifest.id);
            }
        }

        self.available_mods.sort();

        Ok(self.available_mods.len())
    }

    pub fn get_manifest(
        &self,
        mod_id: &str,
        mods_path: &str,
    ) -> Result<ModManifest, Box<dyn std::error::Error>> {
        if !self.available_mods.iter().any(|id| id == mod_id) {
            return Err("Mod no registrado".into());
        }

        let path = Path::new(mods_path).join(mod_id).join("mod.json");

        let json = fs::read_to_string(path)?;
        let manifest = serde_json::from_str(&json)?;

        Ok(manifest)
    }

    pub fn inspect_content(
        &self,
        mod_id: &str,
        mods_path: &str,
    ) -> Result<Vec<(String, bool, usize)>, Box<dyn std::error::Error>> {
        if !self.available_mods.iter().any(|id| id == mod_id) {
            return Err("Mod no registrado".into());
        }

        let categories = [
            "characters",
            "stages",
            "songs",
            "weeks",
            "data",
            "scripts",
            "shaders",
            "images",
            "sounds",
        ];

        let mod_path = Path::new(mods_path).join(mod_id);
        let mut results = Vec::new();

        for category in categories {
            let folder = mod_path.join(category);
            let exists = folder.is_dir();

            let files = if exists {
                Self::count_files(&folder)?
            } else {
                0
            };

            results.push((category.to_string(), exists, files));
        }

        Ok(results)
    }

    fn count_files(folder: &Path) -> Result<usize, Box<dyn std::error::Error>> {
        let mut count = 0;

        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let file_type = entry.file_type()?;

            if file_type.is_file() {
                count += 1;
            } else if file_type.is_dir() {
                count += Self::count_files(&entry.path())?;
            }
        }

        Ok(count)
    }

    pub fn select_mod(
        &mut self,
        mod_id: &str,
        input: &mut InputManager,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !self.available_mods.iter().any(|id| id == mod_id) {
            return Err("El mod no esta registrado".into());
        }

        if let Some(current_mod) = &self.active_mod {
            input.save_mod_config(current_mod)?;
        }

        let config_path = format!("config/mods/{}/controls.json", mod_id);

        *input = InputManager::new();

        if Path::new(&config_path).exists() {
            input.load_mod_config(mod_id)?;
        } else {
            input.save_mod_config(mod_id)?;
        }

        self.active_mod = Some(mod_id.to_string());

        Ok(())
    }

    // NUEVO SISTEMA DE ACTIVACION MULTIPLE

    fn format_key(format: &ArchiveModFormat) -> &'static str {
        match format {
            ArchiveModFormat::PsychEngine => "PsychEngine",
            ArchiveModFormat::VSlice => "VSlice",
            ArchiveModFormat::Snowy => "Snowy",
            _ => "Unknown",
        }
    }

    fn active_file(engine_root: &str) -> std::path::PathBuf {
        Path::new(engine_root)
            .join("config")
            .join("mods")
            .join("active.json")
    }

    pub fn discover_installed_mods(&self, engine_root: &str) -> Vec<catalog::InstalledMod> {
        ModCatalog::scan(Path::new(engine_root))
    }

    pub fn activate_installed_mod(
        &mut self,
        engine_root: &str,
        format: &ArchiveModFormat,
        mod_id: &str,
    ) -> Result<(), String> {
        if !Self::valid_id(mod_id) {
            return Err("Identificador de mod no valido".into());
        }

        let installed = ModCatalog::scan(Path::new(engine_root));

        let found = installed.iter().find(|game_mod| {
            game_mod.id == mod_id && Self::format_key(&game_mod.format) == Self::format_key(format)
        });

        let game_mod = found.ok_or("Mod no encontrado")?;

        if let ModStatus::Incomplete(reason) = &game_mod.status {
            return Err(format!("No se puede activar: {}", reason));
        }

        let active = ActiveMod {
            id: mod_id.to_string(),
            format: Self::format_key(format).to_string(),
        };

        if self.active_mods.contains(&active) {
            return Ok(());
        }

        self.active_mods.push(active);

        if let Err(error) = self.save_active_mods(engine_root) {
            self.active_mods.pop();
            return Err(error);
        }

        Ok(())
    }

    pub fn deactivate_installed_mod(
        &mut self,
        engine_root: &str,
        format: &ArchiveModFormat,
        mod_id: &str,
    ) -> Result<(), String> {
        let key = Self::format_key(format);

        let previous = self.active_mods.len();

        self.active_mods
            .retain(|active| !(active.id == mod_id && active.format == key));

        if previous == self.active_mods.len() {
            return Ok(());
        }

        self.save_active_mods(engine_root)
    }

    pub fn save_active_mods(&self, engine_root: &str) -> Result<(), String> {
        let path = Self::active_file(engine_root);

        let parent = path.parent().ok_or("Ruta de configuracion invalida")?;

        fs::create_dir_all(parent).map_err(|e| e.to_string())?;

        let json = serde_json::to_string_pretty(&self.active_mods).map_err(|e| e.to_string())?;

        fs::write(path, json).map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn load_active_mods(&mut self, engine_root: &str) -> Result<usize, String> {
        let path = Self::active_file(engine_root);

        if !path.exists() {
            self.active_mods.clear();
            return Ok(0);
        }

        let json = fs::read_to_string(path).map_err(|e| e.to_string())?;

        let saved: Vec<ActiveMod> =
            serde_json::from_str(&json).map_err(|e| format!("Configuracion invalida: {}", e))?;

        let installed = ModCatalog::scan(Path::new(engine_root));

        let mut restored = Vec::new();

        for active in saved {
            if !Self::valid_id(&active.id) {
                continue;
            }

            let format = match active.format.as_str() {
                "PsychEngine" => ArchiveModFormat::PsychEngine,
                "VSlice" => ArchiveModFormat::VSlice,
                "Snowy" => ArchiveModFormat::Snowy,
                _ => continue,
            };

            let exists = installed.iter().any(|game_mod| {
                game_mod.id == active.id
                    && Self::format_key(&game_mod.format) == Self::format_key(&format)
                    && matches!(&game_mod.status, ModStatus::Valid)
            });

            if exists && !restored.contains(&active) {
                restored.push(active);
            }
        }

        self.active_mods = restored;
        self.save_active_mods(engine_root)?;

        Ok(self.active_mods.len())
    }

    // PREPARAR LOS ADAPTADORES DE LOS MODS ACTIVOS

    pub fn build_loaded_mods(&self, engine_root: &str) -> Vec<LoadedMod> {
        let installed = ModCatalog::scan(Path::new(engine_root));
        let mut loaded = Vec::new();

        for active in &self.active_mods {
            let format = match active.format.as_str() {
                "PsychEngine" => ArchiveModFormat::PsychEngine,
                "VSlice" => ArchiveModFormat::VSlice,
                "Snowy" => ArchiveModFormat::Snowy,
                _ => continue,
            };

            let found = installed.iter().find(|game_mod| {
                game_mod.id == active.id
                    && Self::format_key(&game_mod.format) == Self::format_key(&format)
                    && matches!(&game_mod.status, ModStatus::Valid)
            });

            let Some(game_mod) = found else {
                continue;
            };

            let adapter_format = match format {
                ArchiveModFormat::PsychEngine => ModFormat::PsychEngine,
                ArchiveModFormat::VSlice => ModFormat::VSlice,
                ArchiveModFormat::Snowy => ModFormat::Snowy,
                _ => continue,
            };

            let location = ModLocation {
                id: game_mod.id.clone(),
                format: adapter_format,
                path: game_mod.path.clone(),
            };

            loaded.push(LoadedMod::from_location(location));
        }

        loaded
    }

    fn valid_id(mod_id: &str) -> bool {
        !mod_id.is_empty()
            && mod_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }
}

#[cfg(test)]
mod activation_tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn prepare_root(test_name: &str) -> PathBuf {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("test_packages")
            .join(format!("activation_{}_{}", test_name, std::process::id()));

        let _ = fs::remove_dir_all(&root);

        let psych = root.join("Mods-PE/PsychTest");
        let vslice = root.join("Mods-VSlice/VSliceTest");
        let snowy = root.join("Mods-Snowy/SnowyTest");
        let incomplete = root.join("Mods-PE/Incomplete");

        fs::create_dir_all(&psych).unwrap();
        fs::create_dir_all(&vslice).unwrap();
        fs::create_dir_all(&snowy).unwrap();
        fs::create_dir_all(&incomplete).unwrap();

        fs::write(
            psych.join("pack.json"),
            r#"{"name":"Psych Test","version":"1.0.0"}"#,
        )
        .unwrap();

        fs::write(
            vslice.join("_polymod_meta.json"),
            r#"{"title":"VSlice Test","mod_version":"1.0.0"}"#,
        )
        .unwrap();

        fs::write(
            snowy.join("snowy.json"),
            r#"{"id":"snowy-test","name":"Snowy Test","version":"1.0.0","engine":"Snowy"}"#,
        )
        .unwrap();

        fs::write(incomplete.join("pack.json"), r#"{"version":"1.0.0"}"#).unwrap();

        root
    }

    #[test]
    fn activa_guarda_recupera_y_desactiva_mods() {
        let root = prepare_root("ciclo");
        let engine_root = root.to_str().unwrap();

        let mut manager = ModManager::new();

        manager
            .activate_installed_mod(engine_root, &ArchiveModFormat::PsychEngine, "PsychTest")
            .unwrap();

        manager
            .activate_installed_mod(engine_root, &ArchiveModFormat::VSlice, "VSliceTest")
            .unwrap();

        manager
            .activate_installed_mod(engine_root, &ArchiveModFormat::Snowy, "SnowyTest")
            .unwrap();

        assert_eq!(manager.active_mods.len(), 3);

        manager
            .activate_installed_mod(engine_root, &ArchiveModFormat::PsychEngine, "PsychTest")
            .unwrap();

        assert_eq!(manager.active_mods.len(), 3);

        let mut restored = ModManager::new();

        let count = restored.load_active_mods(engine_root).unwrap();

        assert_eq!(count, 3);

        restored
            .deactivate_installed_mod(engine_root, &ArchiveModFormat::PsychEngine, "PsychTest")
            .unwrap();

        assert_eq!(restored.active_mods.len(), 2);
        assert!(restored.active_mods.iter().any(|m| m.id == "VSliceTest"));
        assert!(restored.active_mods.iter().any(|m| m.id == "SnowyTest"));

        let mut reloaded = ModManager::new();

        assert_eq!(reloaded.load_active_mods(engine_root).unwrap(), 2);
        assert!(reloaded.active_mods.iter().any(|m| m.id == "VSliceTest"));
        assert!(reloaded.active_mods.iter().any(|m| m.id == "SnowyTest"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rechaza_mods_invalidos_o_incompletos() {
        let root = prepare_root("rechazos");
        let engine_root = root.to_str().unwrap();

        let mut manager = ModManager::new();

        assert!(manager.activate_installed_mod(
            engine_root,
            &ArchiveModFormat::PsychEngine,
            "../PsychTest",
        ).is_err());

        assert!(
            manager
                .activate_installed_mod(engine_root, &ArchiveModFormat::PsychEngine, "NoExiste",)
                .is_err()
        );

        assert!(
            manager
                .activate_installed_mod(engine_root, &ArchiveModFormat::PsychEngine, "Incomplete",)
                .is_err()
        );

        assert!(manager.active_mods.is_empty());

        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod loaded_mods_tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn construye_adaptadores_de_mods_activos() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("test_packages")
            .join(format!("loaded_mods_{}", std::process::id()));

        let _ = fs::remove_dir_all(&root);

        let psych = root.join("Mods-PE/PsychTest");
        let vslice = root.join("Mods-VSlice/VSliceTest");
        let snowy = root.join("Mods-Snowy/SnowyTest");
        let inactive = root.join("Mods-PE/Inactive");

        fs::create_dir_all(&psych).unwrap();
        fs::create_dir_all(&vslice).unwrap();
        fs::create_dir_all(&snowy).unwrap();
        fs::create_dir_all(&inactive).unwrap();

        fs::write(
            psych.join("pack.json"),
            r#"{"name":"Psych Test","version":"1.0.0"}"#,
        )
        .unwrap();

        fs::write(
            vslice.join("_polymod_meta.json"),
            r#"{"title":"VSlice Test","mod_version":"1.0.0"}"#,
        )
        .unwrap();

        fs::write(
            snowy.join("snowy.json"),
            r#"{"id":"snowy-test","name":"Snowy Test","version":"1.0.0","engine":"Snowy"}"#,
        )
        .unwrap();

        fs::write(
            inactive.join("pack.json"),
            r#"{"name":"Inactive","version":"1.0.0"}"#,
        )
        .unwrap();

        let engine_root = root.to_str().unwrap();
        let mut manager = ModManager::new();

        manager
            .activate_installed_mod(engine_root, &ArchiveModFormat::PsychEngine, "PsychTest")
            .unwrap();

        manager
            .activate_installed_mod(engine_root, &ArchiveModFormat::VSlice, "VSliceTest")
            .unwrap();

        manager
            .activate_installed_mod(engine_root, &ArchiveModFormat::Snowy, "SnowyTest")
            .unwrap();

        let loaded = manager.build_loaded_mods(engine_root);

        assert_eq!(loaded.len(), 3);
        assert!(
            loaded
                .iter()
                .any(|m| m.id() == "PsychTest" && m.format_name() == "Psych Engine")
        );
        assert!(
            loaded
                .iter()
                .any(|m| m.id() == "VSliceTest" && m.format_name() == "V-Slice")
        );
        assert!(
            loaded
                .iter()
                .any(|m| m.id() == "SnowyTest" && m.format_name() == "Snowy Engine")
        );
        assert!(!loaded.iter().any(|m| m.id() == "Inactive"));

        fs::remove_dir_all(root).unwrap();
    }
}
