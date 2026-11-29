use serde_json::Value;
use std::error::Error;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct CharacterAnimation {
    pub anim: String,
    pub name: String,
    pub fps: i32,
    pub looped: bool,
    pub indices: Vec<i32>,
    pub offsets: [i32; 2],
}

#[derive(Debug, Clone)]
pub struct Character {
    pub id: String,
    pub image: Option<String>,
    pub scale: f32,
    pub sing_duration: f32,
    pub healthicon: String,
    pub position: [f32; 2],
    pub camera_position: [f32; 2],
    pub flip_x: bool,
    pub no_antialiasing: bool,
    pub healthbar_colors: Vec<i32>,
    pub vocals_file: String,
    pub animations: Vec<CharacterAnimation>,
    pub original_data: Value,
}

impl Character {
    pub fn load_json(path: &Path) -> Result<Self, Box<dyn Error>> {
        let content = fs::read_to_string(path)?;
        let data: Value = serde_json::from_str(&content)?;

        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let image = data.get("image").and_then(Value::as_str).map(String::from);

        let scale = data.get("scale").and_then(Value::as_f64).unwrap_or(1.0) as f32;

        let sing_duration = data
            .get("sing_duration")
            .and_then(Value::as_f64)
            .unwrap_or(4.0) as f32;

        let healthicon = data
            .get("healthicon")
            .and_then(Value::as_str)
            .unwrap_or("face")
            .to_string();

        let position = Self::read_pair(&data, "position");
        let camera_position = Self::read_pair(&data, "camera_position");

        let flip_x = data.get("flip_x").and_then(Value::as_bool).unwrap_or(false);

        let no_antialiasing = data
            .get("no_antialiasing")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let healthbar_colors = data
            .get("healthbar_colors")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(Value::as_i64)
                    .map(|v| v as i32)
                    .collect()
            })
            .unwrap_or_default();

        let vocals_file = data
            .get("vocals_file")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        let mut animations = Vec::new();

        if let Some(values) = data.get("animations").and_then(Value::as_array) {
            for value in values {
                animations.push(CharacterAnimation {
                    anim: Self::read_string(value, "anim"),
                    name: Self::read_string(value, "name"),
                    fps: value.get("fps").and_then(Value::as_i64).unwrap_or(24) as i32,
                    looped: value.get("loop").and_then(Value::as_bool).unwrap_or(false),
                    indices: value
                        .get("indices")
                        .and_then(Value::as_array)
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(Value::as_i64)
                                .map(|v| v as i32)
                                .collect()
                        })
                        .unwrap_or_default(),
                    offsets: {
                        let pair = Self::read_pair(value, "offsets");
                        [pair[0] as i32, pair[1] as i32]
                    },
                });
            }
        }

        Ok(Self {
            id,
            image,
            scale,
            sing_duration,
            healthicon,
            position,
            camera_position,
            flip_x,
            no_antialiasing,
            healthbar_colors,
            vocals_file,
            animations,
            original_data: data,
        })
    }

    fn read_string(data: &Value, key: &str) -> String {
        data.get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    }

    fn read_pair(data: &Value, key: &str) -> [f32; 2] {
        let values = data.get(key).and_then(Value::as_array);

        [
            values
                .and_then(|v| v.first())
                .and_then(Value::as_f64)
                .unwrap_or(0.0) as f32,
            values
                .and_then(|v| v.get(1))
                .and_then(Value::as_f64)
                .unwrap_or(0.0) as f32,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct AnimationPlayer {
    pub current_animation: Option<String>,
    pub current_frame: usize,
    elapsed: f32,
    finished: bool,
    fps: i32,
    looped: bool,
    frame_sequence: Vec<i32>,
}

impl Default for AnimationPlayer {
    fn default() -> Self {
        Self {
            current_animation: None,
            current_frame: 0,
            elapsed: 0.0,
            finished: false,
            fps: 24,
            looped: false,
            frame_sequence: Vec::new(),
        }
    }
}

impl AnimationPlayer {
    pub fn play(&mut self, animation: &CharacterAnimation) -> bool {
        let sequence = animation.indices.clone();

        if sequence.is_empty() {
            self.current_animation = None;
            self.current_frame = 0;
            self.elapsed = 0.0;
            self.finished = true;
            self.frame_sequence.clear();
            return false;
        }

        self.current_animation = Some(animation.anim.clone());
        self.current_frame = 0;
        self.elapsed = 0.0;
        self.finished = false;
        self.fps = animation.fps.max(1);
        self.looped = animation.looped;
        self.frame_sequence = sequence;

        true
    }

    pub fn update(&mut self, delta_seconds: f32) -> Option<i32> {
        if self.frame_sequence.is_empty() {
            return None;
        }

        if !self.finished && delta_seconds.is_finite() && delta_seconds > 0.0 {
            self.elapsed += delta_seconds;

            let frame_duration = 1.0 / self.fps as f32;
            let steps = (self.elapsed / frame_duration).floor() as usize;

            if steps > 0 {
                self.elapsed -= steps as f32 * frame_duration;

                if self.looped {
                    self.current_frame = (self.current_frame + steps) % self.frame_sequence.len();
                } else {
                    let last = self.frame_sequence.len() - 1;
                    let next = self.current_frame.saturating_add(steps);

                    if next >= last {
                        self.current_frame = last;
                        self.finished = true;
                    } else {
                        self.current_frame = next;
                    }
                }
            }
        }

        self.current_frame()
    }

    pub fn current_frame(&self) -> Option<i32> {
        self.frame_sequence.get(self.current_frame).copied()
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }
}

#[derive(Debug, Clone)]
pub struct CharacterInstance {
    pub character: Character,
    pub animation: AnimationPlayer,
    pub visible: bool,
    pub active: bool,
    pub position: [f32; 2],
}

impl CharacterInstance {
    pub fn new(character: Character) -> Self {
        let position = character.position;

        Self {
            character,
            animation: AnimationPlayer::default(),
            visible: true,
            active: true,
            position,
        }
    }

    pub fn play_animation(&mut self, name: &str) -> bool {
        if let Some(animation) = self
            .character
            .animations
            .iter()
            .find(|animation| animation.anim == name)
        {
            self.animation.play(animation)
        } else {
            false
        }
    }

    pub fn update(&mut self, delta_seconds: f32) -> Option<i32> {
        if !self.active || !self.visible {
            return self.animation.current_frame();
        }

        self.animation.update(delta_seconds)
    }

    pub fn current_offsets(&self) -> [i32; 2] {
        self.character
            .animations
            .iter()
            .find(|animation| {
                Some(animation.anim.as_str()) == self.animation.current_animation.as_deref()
            })
            .map(|animation| animation.offsets)
            .unwrap_or([0, 0])
    }
}

#[derive(Debug, Default)]
pub struct CharacterManager {
    pub characters: Vec<CharacterInstance>,
}

impl CharacterManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, character: Character) {
        self.characters.push(CharacterInstance::new(character));
    }

    pub fn remove(&mut self, id: &str) {
        self.characters
            .retain(|instance| instance.character.id != id);
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut CharacterInstance> {
        self.characters
            .iter_mut()
            .find(|instance| instance.character.id == id)
    }

    pub fn update(&mut self, delta_seconds: f32) {
        for character in &mut self.characters {
            character.update(delta_seconds);
        }
    }

    pub fn count(&self) -> usize {
        self.characters.len()
    }
}

#[cfg(test)]
mod animation_tests {
    use super::*;

    fn test_animation(indices: Vec<i32>, looped: bool) -> CharacterAnimation {
        CharacterAnimation {
            anim: "idle".to_string(),
            name: "Hero idle".to_string(),
            fps: 10,
            looped,
            indices,
            offsets: [0, 0],
        }
    }

    #[test]
    fn reproduce_indices_reales() {
        let animation = test_animation(vec![4, 7, 9], false);
        let mut player = AnimationPlayer::default();

        assert!(player.play(&animation));
        assert_eq!(player.current_frame(), Some(4));

        assert_eq!(player.update(0.11), Some(7));
        assert_eq!(player.update(0.11), Some(9));
        assert!(player.is_finished());
    }

    #[test]
    fn rechaza_animaciones_sin_frames() {
        let animation = test_animation(Vec::new(), false);
        let mut player = AnimationPlayer::default();

        assert!(!player.play(&animation));
        assert_eq!(player.current_frame(), None);
    }

    #[test]
    fn repite_animaciones_con_bucle() {
        let animation = test_animation(vec![2, 5], true);
        let mut player = AnimationPlayer::default();

        assert!(player.play(&animation));
        assert_eq!(player.update(0.11), Some(5));
        assert_eq!(player.update(0.11), Some(2));
        assert!(!player.is_finished());
    }

    #[test]
    fn termina_animaciones_sin_bucle() {
        let animation = test_animation(vec![3, 8], false);
        let mut player = AnimationPlayer::default();

        assert!(player.play(&animation));
        assert_eq!(player.update(0.11), Some(8));
        assert!(player.is_finished());
        assert_eq!(player.current_frame(), Some(8));
    }
}
