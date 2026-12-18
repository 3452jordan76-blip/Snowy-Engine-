pub mod alphabet;
pub mod animation;
pub mod atlas;
pub mod image;
pub mod json_atlas;
pub mod renderer;
pub mod virtual_resolution;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsState {
    Ready,
    Rendering,
    Paused,
    Stopped,
}

#[derive(Debug, Clone)]
pub struct GraphicsConfig {
    pub width: u32,
    pub height: u32,
    pub target_fps: u32,
    pub vsync: bool,
    pub antialiasing: bool,
}

impl Default for GraphicsConfig {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            target_fps: 60,
            vsync: true,
            antialiasing: true,
        }
    }
}

#[derive(Debug)]
pub struct GraphicsManager {
    pub config: GraphicsConfig,
    pub state: GraphicsState,
    pub current_fps: f32,
    pub frame_time: f32,
}

impl Default for GraphicsManager {
    fn default() -> Self {
        Self {
            config: GraphicsConfig::default(),
            state: GraphicsState::Ready,
            current_fps: 0.0,
            frame_time: 0.0,
        }
    }
}

impl GraphicsManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_resolution(&mut self, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
    }

    pub fn set_target_fps(&mut self, fps: u32) {
        self.config.target_fps = fps.max(1);
    }

    pub fn update_frame_time(&mut self, delta_seconds: f32) {
        if delta_seconds.is_finite() && delta_seconds > 0.0 {
            self.frame_time = delta_seconds;
            self.current_fps = 1.0 / delta_seconds;
        }
    }

    pub fn start(&mut self) {
        self.state = GraphicsState::Rendering;
    }

    pub fn pause(&mut self) {
        self.state = GraphicsState::Paused;
    }

    pub fn stop(&mut self) {
        self.state = GraphicsState::Stopped;
    }
}
