use std::collections::HashMap;

use serde::Deserialize;

use crate::graphics::atlas::{SparrowAtlas, SparrowFrame};

pub const DEFAULT_ALPHABET_FPS: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlphabetStyle {
    Normal,
    Bold,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CharacterOffset {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct AlphabetFile {
    allowed: String,
    characters: HashMap<String, CharacterData>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct CharacterData {
    animation: Option<String>,
    normal: Option<[i32; 2]>,
    bold: Option<[i32; 2]>,
}

#[derive(Debug, Clone)]
pub struct AlphabetCharacter {
    pub character: char,
    pub animation_prefix: String,
    pub frames: Vec<usize>,
    pub offset: CharacterOffset,
}

#[derive(Debug, Clone)]
pub struct Alphabet {
    allowed: String,
    characters: HashMap<String, CharacterData>,
    atlas: SparrowAtlas,
    fps: f32,
}

impl Alphabet {
    pub fn from_data(json: &str, xml: &str) -> Result<Self, String> {
        let file: AlphabetFile = serde_json::from_str(json)
            .map_err(|error| format!("alphabet.json inválido: {error}"))?;

        let atlas = SparrowAtlas::from_xml(xml)
            .map_err(|error| format!("alphabet.xml inválido: {error}"))?;

        if file.allowed.is_empty() {
            return Err("La lista de caracteres permitidos está vacía".into());
        }

        if atlas.frames.is_empty() {
            return Err("El atlas Alphabet no contiene frames".into());
        }

        Ok(Self {
            allowed: file.allowed,
            characters: file.characters,
            atlas,
            fps: DEFAULT_ALPHABET_FPS,
        })
    }

    pub fn set_fps(&mut self, fps: f32) -> Result<(), String> {
        if !fps.is_finite() || fps <= 0.0 {
            return Err("La velocidad Alphabet debe ser mayor que cero".into());
        }

        self.fps = fps;
        Ok(())
    }

    pub fn fps(&self) -> f32 {
        self.fps
    }

    pub fn allowed(&self) -> &str {
        &self.allowed
    }

    pub fn atlas(&self) -> &SparrowAtlas {
        &self.atlas
    }

    pub fn resolve(
        &self,
        character: char,
        style: AlphabetStyle,
    ) -> Result<AlphabetCharacter, String> {
        let lowercase = character.to_lowercase().next().unwrap_or('?');
        let key = lowercase.to_string();

        if !self.allowed.contains(lowercase) {
            return Err(format!(
                "El carácter '{}' no está permitido en alphabet.json",
                character
            ));
        }

        let data = self.characters.get(&key);

        let animation_name = data
            .and_then(|entry| entry.animation.as_deref())
            .unwrap_or(&key);

        let postfix = match style {
            AlphabetStyle::Bold => "bold",
            AlphabetStyle::Normal if character.is_alphabetic() => {
                if character.is_uppercase() {
                    "uppercase"
                } else {
                    "lowercase"
                }
            }
            AlphabetStyle::Normal => "normal",
        };

        let prefix = format!("{animation_name} {postfix} instance ");
        let mut frames = self.atlas.frames_for_prefix(&prefix);

        let mut resolved_prefix = prefix;

        if frames.is_empty() {
            let fallback_style = match style {
                AlphabetStyle::Bold => "bold",
                AlphabetStyle::Normal => "normal",
            };

            resolved_prefix = format!("question {fallback_style} instance ");
            frames = self.atlas.frames_for_prefix(&resolved_prefix);
        }

        if frames.is_empty() {
            return Err(format!(
                "No existe animación para '{}' ni para question",
                character
            ));
        }

        let offset = data
            .and_then(|entry| match style {
                AlphabetStyle::Normal => entry.normal,
                AlphabetStyle::Bold => entry.bold,
            })
            .unwrap_or([0, 0]);

        Ok(AlphabetCharacter {
            character,
            animation_prefix: resolved_prefix,
            frames: frames.into_iter().map(|index| index as usize).collect(),
            offset: CharacterOffset {
                x: offset[0],
                y: offset[1],
            },
        })
    }

    pub fn frame(
        &self,
        character: &AlphabetCharacter,
        animation_frame: usize,
    ) -> Option<&SparrowFrame> {
        let frame_index = *character
            .frames
            .get(animation_frame % character.frames.len().max(1))?;

        self.atlas.get_frame(frame_index)
    }

    pub fn character_count(&self) -> usize {
        self.allowed.chars().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"
    {
        "allowed": "aA?!'",
        "characters": {
            "'": {
                "animation": "apostrophe",
                "normal": [0, 32],
                "bold": [0, 40]
            },
            "?": {
                "animation": "question"
            }
        }
    }
    "#;

    const XML: &str = r#"
    <TextureAtlas imagePath="alphabet.png">
        <SubTexture name="a bold instance 10000" x="0" y="10" width="10" height="10"/>
        <SubTexture name="a lowercase instance 10000" x="0" y="0" width="10" height="10"/>
        <SubTexture name="a lowercase instance 10001" x="10" y="0" width="10" height="10"/>
        <SubTexture name="a uppercase instance 10000" x="20" y="0" width="10" height="10"/>
        <SubTexture name="apostrophe normal instance 10000" x="30" y="0" width="5" height="10"/>
        <SubTexture name="apostrophe bold instance 10000" x="35" y="0" width="5" height="10"/>
        <SubTexture name="question normal instance 10000" x="40" y="0" width="8" height="10"/>
    </TextureAtlas>
    "#;

    #[test]
    fn carga_metadata_y_atlas() {
        let alphabet = Alphabet::from_data(JSON, XML).unwrap();

        assert_eq!(alphabet.fps(), 24.0);
        assert_eq!(alphabet.character_count(), 5);
        assert_eq!(alphabet.atlas().image_path.as_deref(), Some("alphabet.png"));
    }

    #[test]
    fn resuelve_letra_minuscula() {
        let alphabet = Alphabet::from_data(JSON, XML).unwrap();
        let letter = alphabet.resolve('a', AlphabetStyle::Normal).unwrap();

        assert_eq!(letter.animation_prefix, "a lowercase instance ");
        assert_eq!(letter.frames.len(), 2);
    }

    #[test]
    fn resuelve_caracter_especial_normal_y_bold() {
        let alphabet = Alphabet::from_data(JSON, XML).unwrap();

        let normal = alphabet.resolve('\'', AlphabetStyle::Normal).unwrap();
        let bold = alphabet.resolve('\'', AlphabetStyle::Bold).unwrap();

        assert_eq!(normal.offset.y, 32);
        assert_eq!(bold.offset.y, 40);
        assert_eq!(normal.frames.len(), 1);
        assert_eq!(bold.frames.len(), 1);
    }

    #[test]
    fn rechaza_caracter_no_permitido() {
        let alphabet = Alphabet::from_data(JSON, XML).unwrap();

        assert!(alphabet.resolve('z', AlphabetStyle::Normal).is_err());
    }

    #[test]
    fn permite_configurar_fps() {
        let mut alphabet = Alphabet::from_data(JSON, XML).unwrap();

        alphabet.set_fps(30.0).unwrap();
        assert_eq!(alphabet.fps(), 30.0);
        assert!(alphabet.set_fps(0.0).is_err());
    }
}
