use crate::graphics::atlas::SparrowAtlas;

#[derive(Debug, Clone)]
pub struct AnimationPlayer {
    frames: Vec<usize>,
    fps: f32,
    accumulator: f64,
    current: usize,
    looping: bool,
    paused: bool,
    finished: bool,
}

impl AnimationPlayer {
    pub fn new(
        atlas: &SparrowAtlas,
        prefix: &str,
        fps: f32,
        looping: bool,
    ) -> Result<Self, String> {
        if !fps.is_finite() || fps <= 0.0 {
            return Err("La velocidad de animación no es válida".into());
        }

        let frames: Vec<usize> = atlas
            .frames_for_prefix(prefix)
            .into_iter()
            .map(|index| index as usize)
            .collect();

        if frames.is_empty() {
            return Err(format!("No se encontraron cuadros para '{}'", prefix));
        }

        Ok(Self {
            frames,
            fps,
            accumulator: 0.0,
            current: 0,
            looping,
            paused: false,
            finished: false,
        })
    }

    pub fn update(&mut self, delta_seconds: f32) {
        if self.paused || self.finished || !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        let frame_duration = 1.0 / self.fps as f64;
        self.accumulator += delta_seconds as f64;

        let steps = (self.accumulator / frame_duration) as u64;
        if steps == 0 {
            return;
        }

        self.accumulator %= frame_duration;

        if self.looping {
            let advance = (steps % self.frames.len() as u64) as usize;
            self.current = (self.current + advance) % self.frames.len();
        } else {
            let remaining = self.frames.len() - 1 - self.current;

            if steps as u128 >= remaining as u128 {
                self.current = self.frames.len() - 1;
                self.finished = true;
            } else {
                self.current += steps as usize;
            }
        }
    }

    pub fn current_frame(&self) -> usize {
        self.frames[self.current]
    }

    pub fn pause(&mut self) {
        self.paused = true;
    }

    pub fn resume(&mut self) {
        self.paused = false;
    }

    pub fn reset(&mut self) {
        self.current = 0;
        self.accumulator = 0.0;
        self.finished = false;
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_atlas() -> SparrowAtlas {
        SparrowAtlas::from_xml(
            r#"<TextureAtlas>
                <SubTexture name="dance0000" x="0" y="0" width="10" height="10"/>
                <SubTexture name="dance0001" x="10" y="0" width="10" height="10"/>
                <SubTexture name="dance0002" x="20" y="0" width="10" height="10"/>
            </TextureAtlas>"#,
        )
        .unwrap()
    }

    #[test]
    fn avanza_y_repite_cuadros() {
        let mut player = AnimationPlayer::new(&test_atlas(), "dance", 10.0, true).unwrap();

        player.update(0.1);
        assert_eq!(player.current_frame(), 1);

        player.update(0.2);
        assert_eq!(player.current_frame(), 0);
    }

    #[test]
    fn respeta_pausa() {
        let mut player = AnimationPlayer::new(&test_atlas(), "dance", 10.0, true).unwrap();

        player.pause();
        player.update(0.2);
        assert_eq!(player.current_frame(), 0);
    }

    #[test]
    fn termina_si_no_se_repite() {
        let mut player = AnimationPlayer::new(&test_atlas(), "dance", 10.0, false).unwrap();

        player.update(0.5);
        assert_eq!(player.current_frame(), 2);
        assert!(player.is_finished());
    }
}
