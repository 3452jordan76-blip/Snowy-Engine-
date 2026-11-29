use crate::graphics::image::ImageData;
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct JsonAtlasFrame {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rotated: bool,
}

#[derive(Debug, Clone)]
pub struct JsonAtlas {
    pub image_path: Option<String>,
    pub frames: Vec<JsonAtlasFrame>,
}

#[derive(Deserialize)]
struct JsonFile {
    #[serde(rename = "ATLAS")]
    atlas: JsonAtlasData,
    meta: Option<JsonMeta>,
}

#[derive(Deserialize)]
struct JsonAtlasData {
    #[serde(rename = "SPRITES")]
    sprites: Vec<JsonSpriteEntry>,
}

#[derive(Deserialize)]
struct JsonSpriteEntry {
    #[serde(rename = "SPRITE")]
    sprite: JsonSprite,
}

#[derive(Deserialize)]
struct JsonSprite {
    name: String,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    #[serde(default)]
    rotated: bool,
}

#[derive(Deserialize)]
struct JsonMeta {
    image: Option<String>,
}

impl JsonAtlas {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let data: JsonFile = serde_json::from_str(json).map_err(|e| e.to_string())?;

        let frames = data
            .atlas
            .sprites
            .into_iter()
            .map(|entry| JsonAtlasFrame {
                name: entry.sprite.name,
                x: entry.sprite.x,
                y: entry.sprite.y,
                width: entry.sprite.w,
                height: entry.sprite.h,
                rotated: entry.sprite.rotated,
            })
            .collect();

        Ok(Self {
            image_path: data.meta.and_then(|meta| meta.image),
            frames,
        })
    }

    pub fn get_frame(&self, index: usize) -> Option<&JsonAtlasFrame> {
        self.frames.get(index)
    }

    pub fn extract_frame(&self, source: &ImageData, index: usize) -> Result<ImageData, String> {
        let frame = self
            .frames
            .get(index)
            .ok_or_else(|| "Índice de frame inexistente en el atlas JSON".to_string())?;

        if frame.rotated {
            return Err("Este frame JSON está rotado y aún no es compatible".to_string());
        }

        source.crop(frame.x, frame.y, frame.width, frame.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_atlas_json() {
        let json = r#"
        {
            "ATLAS": {
                "SPRITES": [
                    {"SPRITE":{"name":"0","x":5,"y":5,"w":1480,"h":80,"rotated":false}},
                    {"SPRITE":{"name":"1","x":5,"y":89,"w":1480,"h":80,"rotated":false}},
                    {"SPRITE":{"name":"2","x":5,"y":173,"w":1480,"h":80,"rotated":false}},
                    {"SPRITE":{"name":"3","x":5,"y":257,"w":1480,"h":80,"rotated":false}}
                ]
            },
            "meta": {
                "image":"spritemap1.png"
            }
        }
        "#;

        let atlas = JsonAtlas::from_json(json).unwrap();

        assert_eq!(atlas.image_path.as_deref(), Some("spritemap1.png"));
        assert_eq!(atlas.frames.len(), 4);
        assert_eq!(atlas.frames[0].name, "0");
        assert_eq!(atlas.frames[0].width, 1480);
        assert_eq!(atlas.frames[3].y, 257);
    }

    #[test]
    fn extrae_frame_desde_png() {
        let json = r#"{
            "ATLAS":{"SPRITES":[
                {"SPRITE":{"name":"0","x":1,"y":0,"w":1,"h":2,"rotated":false}}
            ]}
        }"#;

        let atlas = JsonAtlas::from_json(json).unwrap();

        let source = ImageData {
            width: 2,
            height: 2,
            pixels: vec![1, 1, 1, 255, 2, 2, 2, 255, 3, 3, 3, 255, 4, 4, 4, 255],
        };

        let frame = atlas.extract_frame(&source, 0).unwrap();

        assert_eq!(frame.width, 1);
        assert_eq!(frame.height, 2);
        assert_eq!(frame.pixels, vec![2, 2, 2, 255, 4, 4, 4, 255]);
    }

    #[test]
    fn rechaza_json_invalido() {
        assert!(JsonAtlas::from_json("{}").is_err());
    }
}
