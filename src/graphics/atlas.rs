use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::{Error, ErrorKind};

use crate::graphics::image::ImageData;

#[derive(Debug, Clone)]
pub struct SparrowFrame {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub frame_x: Option<i32>,
    pub frame_y: Option<i32>,
    pub frame_width: Option<u32>,
    pub frame_height: Option<u32>,
}

pub struct SparrowSprite {
    pub image: ImageData,
    pub frame_x: i32,
    pub frame_y: i32,
    pub frame_width: u32,
    pub frame_height: u32,
}

#[derive(Debug, Clone)]
pub struct SparrowAtlas {
    pub image_path: Option<String>,
    pub frames: Vec<SparrowFrame>,
}

impl SparrowAtlas {
    pub fn from_xml(xml: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(true);

        let mut image_path = None;
        let mut frames = Vec::new();

        loop {
            match reader.read_event()? {
                Event::Start(event) | Event::Empty(event) => {
                    match event.name().as_ref() {
                        "TextureAtlas" => {
                            for attribute in event.attributes() {
                                let attribute = attribute?;

                                if attribute.key.as_ref() == "imagePath" {
                                    image_path =
                                        Some(attribute.value.as_ref().to_owned());
                                }
                            }
                        }
                        "SubTexture" => {
                            let mut name = None;
                            let mut x = None;
                            let mut y = None;
                            let mut width = None;
                            let mut height = None;
                            let mut frame_x = None;
                            let mut frame_y = None;
                            let mut frame_width = None;
                            let mut frame_height = None;

                            for attribute in event.attributes() {
                                let attribute = attribute?;
                                let value = attribute.value.as_ref();

                                match attribute.key.as_ref() {
                                    "name" => name = Some(value.to_owned()),
                                    "x" => x = Some(value.parse::<u32>()?),
                                    "y" => y = Some(value.parse::<u32>()?),
                                    "width" => width = Some(value.parse::<u32>()?),
                                    "height" => height = Some(value.parse::<u32>()?),
                                    "frameX" => frame_x = Some(value.parse::<i32>()?),
                                    "frameY" => frame_y = Some(value.parse::<i32>()?),
                                    "frameWidth" => frame_width = Some(value.parse::<u32>()?),
                                    "frameHeight" => frame_height = Some(value.parse::<u32>()?),
                                    _ => {}
                                }
                            }

                            let invalid = |field: &str| {
                                Error::new(
                                    ErrorKind::InvalidData,
                                    format!("Falta el atributo '{}' en SubTexture", field),
                                )
                            };

                            frames.push(SparrowFrame {
                                name: name.ok_or_else(|| invalid("name"))?,
                                x: x.ok_or_else(|| invalid("x"))?,
                                y: y.ok_or_else(|| invalid("y"))?,
                                width: width.ok_or_else(|| invalid("width"))?,
                                height: height.ok_or_else(|| invalid("height"))?,
                                frame_x,
                                frame_y,
                                frame_width,
                                frame_height,
                            });
                        }
                        _ => {}
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }

        Ok(Self { image_path, frames })
    }

    pub fn frames_for_prefix(&self, prefix: &str) -> Vec<i32> {
        if prefix.is_empty() {
            return Vec::new();
        }

        self.frames
            .iter()
            .enumerate()
            .filter_map(|(index, frame)| {
                let suffix = frame.name.strip_prefix(prefix)?;

                if !suffix.is_empty()
                    && suffix.chars().all(|c| c.is_ascii_digit())
                {
                    i32::try_from(index).ok()
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn get_frame(&self, index: usize) -> Option<&SparrowFrame> {
        self.frames.get(index)
    }

    pub fn extract_frame(
        &self,
        source: &ImageData,
        index: usize,
    ) -> Result<SparrowSprite, String> {
        let frame = self.frames.get(index)
            .ok_or_else(|| "Índice de frame inexistente en el atlas".to_string())?;

        let image = source.crop(
            frame.x,
            frame.y,
            frame.width,
            frame.height,
        )?;

        Ok(SparrowSprite {
            image,
            frame_x: frame.frame_x.unwrap_or(0),
            frame_y: frame.frame_y.unwrap_or(0),
            frame_width: frame.frame_width.unwrap_or(frame.width),
            frame_height: frame.frame_height.unwrap_or(frame.height),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encuentra_frames_por_prefijo() {
        let xml = r#"
        <TextureAtlas imagePath="hero.png">
            <SubTexture name="Hero idle0000" x="0" y="0" width="100" height="120"/>
            <SubTexture name="Hero idle0001" x="100" y="0" width="100" height="120"/>
            <SubTexture name="Hero singLEFT0000" x="200" y="0" width="90" height="110"/>
            <SubTexture name="Hero singLEFT0001" x="290" y="0" width="90" height="110"/>
        </TextureAtlas>
        "#;

        let atlas = SparrowAtlas::from_xml(xml).unwrap();

        assert_eq!(atlas.image_path.as_deref(), Some("hero.png"));
        assert_eq!(atlas.frames_for_prefix("Hero idle"), vec![0, 1]);
        assert_eq!(atlas.frames_for_prefix("Hero singLEFT"), vec![2, 3]);
        assert!(atlas.frames_for_prefix("Hero missing").is_empty());

        let frame = atlas.get_frame(0).unwrap();
        assert_eq!(frame.name, "Hero idle0000");
        assert_eq!(frame.width, 100);
        assert_eq!(frame.height, 120);
    }

    #[test]
    fn lee_desplazamientos_opcionales() {
        let xml = r#"
        <TextureAtlas imagePath="hero.png">
            <SubTexture name="Hero idle0000"
                x="10" y="20" width="80" height="90"
                frameX="-5" frameY="-8"
                frameWidth="100" frameHeight="110"/>
        </TextureAtlas>
        "#;

        let atlas = SparrowAtlas::from_xml(xml).unwrap();
        let frame = atlas.get_frame(0).unwrap();

        assert_eq!(frame.frame_x, Some(-5));
        assert_eq!(frame.frame_y, Some(-8));
        assert_eq!(frame.frame_width, Some(100));
        assert_eq!(frame.frame_height, Some(110));
    }

    #[test]
    fn extrae_sprite_con_sus_desplazamientos() {
        let xml = r#"
        <TextureAtlas imagePath="hero.png">
            <SubTexture name="Hero idle0000"
                x="1" y="0" width="1" height="2"
                frameX="-3" frameY="-4"
                frameWidth="5" frameHeight="6"/>
        </TextureAtlas>
        "#;

        let atlas = SparrowAtlas::from_xml(xml).unwrap();

        let source = ImageData {
            width: 2,
            height: 2,
            pixels: vec![
                1, 1, 1, 255, 2, 2, 2, 255,
                3, 3, 3, 255, 4, 4, 4, 255,
            ],
        };

        let sprite = atlas.extract_frame(&source, 0).unwrap();

        assert_eq!(sprite.image.width, 1);
        assert_eq!(sprite.image.height, 2);
        assert_eq!(
            sprite.image.pixels,
            vec![2, 2, 2, 255, 4, 4, 4, 255]
        );
        assert_eq!(sprite.frame_x, -3);
        assert_eq!(sprite.frame_y, -4);
        assert_eq!(sprite.frame_width, 5);
        assert_eq!(sprite.frame_height, 6);
    }

    #[test]
    fn rechaza_indice_inexistente() {
        let atlas = SparrowAtlas {
            image_path: None,
            frames: Vec::new(),
        };

        let source = ImageData {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
        };

        assert!(atlas.extract_frame(&source, 0).is_err());
    }
}
