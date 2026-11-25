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

#[derive(Debug)]
pub struct AudioManager {
    pub music: AudioChannel,
    pub vocals: AudioChannel,
    pub sound_effects: AudioChannel,
    pub master_volume: f32,
    pub muted: bool,
}

impl AudioManager {
    pub fn new() -> Self {
        Self {
            music: AudioChannel::new(),
            vocals: AudioChannel::new(),
            sound_effects: AudioChannel::new(),
            master_volume: 1.0,
            muted: false,
        }
    }

    pub fn set_master_volume(&mut self, volume: f32) {
        if volume.is_finite() {
            self.master_volume = volume.clamp(0.0, 1.0);
        }
    }

    pub fn mute(&mut self) {
        self.muted = true;
    }

    pub fn unmute(&mut self) {
        self.muted = false;
    }

    pub fn stop_all(&mut self) {
        self.music.stop();
        self.vocals.stop();
        self.sound_effects.stop();
    }
}
