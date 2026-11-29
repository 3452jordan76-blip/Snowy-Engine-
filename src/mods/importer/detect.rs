use super::archive::ArchiveInfo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveModFormat {
    PsychEngine,
    VSlice,
    Snowy,
    Unknown,
    Ambiguous,
}

pub struct ArchiveFormatDetector;

impl ArchiveFormatDetector {
    pub fn detect(info: &ArchiveInfo) -> ArchiveModFormat {
        let has_snowy = info.entries.iter().any(|entry| {
            entry.path.file_name().and_then(|name| name.to_str())
                == Some("snowy.json")
        });

        let has_vslice = info.entries.iter().any(|entry| {
            entry.path.file_name().and_then(|name| name.to_str())
                == Some("_polymod_meta.json")
        });

        let has_psych_pack = info.entries.iter().any(|entry| {
            entry.path.file_name().and_then(|name| name.to_str())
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

        let psych_markers = markers
            .iter()
            .filter(|marker| {
                info.entries.iter().any(|entry| {
                    entry.path.components().any(|component| {
                        component.as_os_str() == **marker
                    })
                })
            })
            .count();

        let has_psych = has_psych_pack || psych_markers >= 2;

        let formats_found =
            has_snowy as u8 + has_vslice as u8 + has_psych as u8;

        if formats_found > 1 {
            return ArchiveModFormat::Ambiguous;
        }

        if has_snowy {
            ArchiveModFormat::Snowy
        } else if has_vslice {
            ArchiveModFormat::VSlice
        } else if has_psych {
            ArchiveModFormat::PsychEngine
        } else {
            ArchiveModFormat::Unknown
        }
    }
}
