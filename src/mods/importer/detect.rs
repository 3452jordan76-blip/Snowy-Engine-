use super::archive::ArchiveInfo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveModFormat {
    PsychEngine,
    VSlice,
    Unknown,
    Ambiguous,
}

pub struct ArchiveFormatDetector;

impl ArchiveFormatDetector {
    pub fn detect(info: &ArchiveInfo) -> ArchiveModFormat {
        let has_vslice = info.entries.iter().any(|entry| {
            entry.path.file_name()
                .and_then(|name| name.to_str())
                == Some("_polymod_meta.json")
        });

        let has_psych_pack = info.entries.iter().any(|entry| {
            entry.path.file_name()
                .and_then(|name| name.to_str())
                == Some("pack.json")
        });

        let markers = [
            "characters",
            "custom_events",
            "custom_notetypes",
            "stages",
            "weeks",
            "data",
        ];

        let psych_markers = markers.iter().filter(|marker| {
            info.entries.iter().any(|entry| {
                entry.path.components().any(|component| {
                    component.as_os_str() == **marker
                })
            })
        }).count();

        let has_psych = has_psych_pack || psych_markers >= 2;

        match (has_psych, has_vslice) {
            (true, true) => ArchiveModFormat::Ambiguous,
            (true, false) => ArchiveModFormat::PsychEngine,
            (false, true) => ArchiveModFormat::VSlice,
            (false, false) => ArchiveModFormat::Unknown,
        }
    }
}