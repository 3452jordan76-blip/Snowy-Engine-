use quad_snd::{AudioContext, PlaySoundParams, Playback, Sound};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioState {
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone)]
pub struct AudioChannel {
    pub file: Option<String>,
    pub state: AudioState,
    pub volume: f32,
    pub looping: bool,
}

impl AudioChannel {
    pub fn new() -> Self {
        Self {
            file: None,
            state: AudioState::Stopped,
            volume: 1.0,
            looping: false,
        }
    }

    pub fn play(&mut self, file: &str, looping: bool) {
        self.file = Some(file.to_string());
        self.state = AudioState::Playing;
        self.looping = looping;
    }

    pub fn pause(&mut self) {
        if self.state == AudioState::Playing {
            self.state = AudioState::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.state == AudioState::Paused {
            self.state = AudioState::Playing;
        }
    }

    pub fn stop(&mut self) {
        self.state = AudioState::Stopped;
        self.file = None;
    }

    pub fn set_volume(&mut self, volume: f32) {
        if volume.is_finite() {
            self.volume = volume.clamp(0.0, 1.0);
        }
    }
}

pub struct AudioManager {
    pub music: AudioChannel,
    pub vocals: AudioChannel,
    pub sound_effects: AudioChannel,
    pub master_volume: f32,
    pub muted: bool,
    music_fade_volume: f32,

    context: Option<AudioContext>,
    music_sound: Option<Sound>,
    music_playback: Option<Playback>,
}

impl AudioManager {
    pub fn new() -> Self {
        Self {
            music: AudioChannel::new(),
            vocals: AudioChannel::new(),
            sound_effects: AudioChannel::new(),
            master_volume: 1.0,
            muted: false,
            music_fade_volume: 1.0,
            context: None,
            music_sound: None,
            music_playback: None,
        }
    }

    pub fn play_music_file(&mut self, path: &std::path::Path, looping: bool) -> Result<(), String> {
        let bytes =
            std::fs::read(path).map_err(|error| format!("No se pudo leer la música: {error}"))?;

        let context = self.context.get_or_insert_with(AudioContext::new);

        if let Some(old_sound) = self.music_sound.take() {
            old_sound.stop(context);
            old_sound.delete(context);
        }

        self.music_playback = None;
        let sound = Sound::load(context, &bytes);

        let playback = sound.play(
            context,
            PlaySoundParams {
                looped: looping,
                volume: if self.muted {
                    0.0
                } else {
                    self.music.volume * self.music_fade_volume * self.master_volume
                },
            },
        );

        self.music.play(&path.to_string_lossy(), looping);
        self.music_sound = Some(sound);
        self.music_playback = Some(playback);

        println!("Música reproduciéndose: {}", path.display());
        Ok(())
    }

    /// Posición de la reproducción actual de música, en segundos.
    pub fn music_position_seconds(&self) -> f64 {
        self.music_playback
            .as_ref()
            .map_or(0.0, Playback::position_seconds)
    }

    pub fn pause_music(&mut self) {
        if let Some(context) = self.context.as_mut() {
            context.pause();
            self.music.pause();
        }
    }

    pub fn resume_music(&mut self) {
        if let Some(context) = self.context.as_mut() {
            context.resume();
            self.music.resume();
        }
    }

    pub fn stop_music(&mut self) {
        if let (Some(context), Some(sound)) = (self.context.as_ref(), self.music_sound.as_ref()) {
            sound.stop(context);
        }

        self.music_sound = None;
        self.music_playback = None;
        self.music.stop();
    }

    pub fn set_master_volume(&mut self, volume: f32) {
        if volume.is_finite() {
            self.master_volume = volume.clamp(0.0, 1.0);
            self.update_music_volume();
        }
    }

    pub fn set_music_volume(&mut self, volume: f32) {
        self.music.set_volume(volume);
        self.update_music_volume();
    }

    pub fn set_music_fade_volume(&mut self, volume: f32) {
        if volume.is_finite() {
            self.music_fade_volume = volume.clamp(0.0, 1.0);
            self.update_music_volume();
        }
    }

    fn update_music_volume(&self) {
        if let (Some(context), Some(sound)) = (self.context.as_ref(), self.music_sound.as_ref()) {
            let volume = if self.muted {
                0.0
            } else {
                self.music.volume * self.music_fade_volume * self.master_volume
            };

            sound.set_volume(context, volume);
        }
    }

    pub fn mute(&mut self) {
        self.muted = true;
        self.update_music_volume();
    }

    pub fn unmute(&mut self) {
        self.muted = false;
        self.update_music_volume();
    }

    pub fn stop_all(&mut self) {
        self.stop_music();
        self.vocals.stop();
        self.sound_effects.stop();
    }
}
