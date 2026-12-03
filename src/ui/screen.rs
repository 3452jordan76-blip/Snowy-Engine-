#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Intro,
    Title,
    MainMenu,
    StoryMode,
    Freeplay,
    Credits,
    Options,
}

pub struct ScreenManager {
    current: Screen,
}

impl ScreenManager {
    pub fn new() -> Self {
        Self {
            current: Screen::Intro,
        }
    }

    pub fn current(&self) -> Screen {
        self.current
    }

    pub fn change(&mut self, screen: Screen) {
        self.current = screen;
    }
}
