use std::fs;
use std::path::PathBuf;
use super::adapters::psych::PsychMod;
use super::adapters::vslice::VSliceMod;

#[derive(Debug, Clone)]
pub enum LoadedMod {
    Psych(PsychMod),
    VSlice(VSliceMod),
}

impl LoadedMod {
    pub fn from_location(location: ModLocation) -> Self {
        match location.format {
            ModFormat::PsychEngine => {
                Self::Psych(PsychMod::new(
                    location.id,
                    location.path,
                ))
            }

            ModFormat::VSlice => {
                Self::VSlice(VSliceMod::new(
                    location.id,
                    location.path,
                ))
            }
        }
    }

    pub fn format_name(&self) -> &str {
        match self {
            Self::Psych(mod_info) => mod_info.format_name(),
            Self::VSlice(mod_info) => mod_info.format_name(),
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Psych(mod_info) => &mod_info.id,
            Self::VSlice(mod_info) => &mod_info.id,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModFormat {
    PsychEngine,
    VSlice,
}

#[derive(Debug, Clone)]
pub struct ModLocation {
    pub id: String,
    pub format: ModFormat,
    pub path: PathBuf,
}

pub struct ModFormatDetector;

impl ModFormatDetector {
    pub fn discover(
        root: &str,
    ) -> Result<Vec<ModLocation>, String> {
        let root = PathBuf::from(root);
        let mut found = Vec::new();

        Self::scan_format(
            &root.join("Mods-PE"),
            ModFormat::PsychEngine,
            &mut found,
        )?;

        Self::scan_format(
            &root.join("Mods-Slice"),
            ModFormat::VSlice,
            &mut found,
        )?;

        Ok(found)
    }

    fn scan_format(
        folder: &PathBuf,
        format: ModFormat,
        found: &mut Vec<ModLocation>,
    ) -> Result<(), String> {
        if !folder.exists() {
            return Ok(());
        }

        let entries = fs::read_dir(folder)
            .map_err(|e| e.to_string())?;

        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();

            if !path.is_dir() {
                continue;
            }

            let id = match path.file_name() {
                Some(name) => name.to_string_lossy().to_string(),
                None => continue,
            };

            if id.is_empty()
                || !id.chars().all(|c| {
                    c.is_ascii_alphanumeric()
                        || c == '_'
                        || c == '-'
                })
            {
                continue;
            }

            found.push(ModLocation {
                id,
                format: format.clone(),
                path,
            });
        }

        Ok(())
    }
}