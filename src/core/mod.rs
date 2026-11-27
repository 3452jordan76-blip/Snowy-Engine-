use crate::audio::AudioManager;
use crate::gameplay::CharacterManager;
use crate::graphics::GraphicsManager;
use crate::input::InputManager;
use crate::resources::manager::ResourceManager;
use crate::mods::adapters::psych::PsychCharacterAsset;

pub mod boot;
pub mod r#loop;

#[derive(Debug, PartialEq)]
pub enum EngineState {
    Created,
    Running,
    Stopped,
}

pub struct Engine {
    pub version: &'static str,
    pub platform: &'static str,
    pub state: EngineState,
    pub input: InputManager,
    pub resources: ResourceManager,
    pub graphics: GraphicsManager,
    pub audio: AudioManager,
    pub characters: CharacterManager,
    pub character_assets: Vec<PsychCharacterAsset>,
}

impl Engine {
    pub fn new() -> Self {
        Self {
            version: "0.0.1",
            platform: "Android",
            state: EngineState::Created,
            input: InputManager::new(),
            resources: ResourceManager::new(128 * 1024 * 1024),
            graphics: GraphicsManager::new(),
            audio: AudioManager::new(),
            characters: CharacterManager::new(),
            character_assets: Vec::new(),
        }
    }

    pub fn initialize(&mut self) {
        if self.state == EngineState::Created {
            self.state = EngineState::Running;
            self.graphics.start();

            println!("Reyli Engine Core iniciado");
            println!("Version: {}", self.version);
            println!("Plataforma: {}", self.platform);
            println!("Estado: {:?}", self.state);
            println!("Sistema grafico: {:?}", self.graphics.state);
            println!("FPS objetivo: {}", self.graphics.config.target_fps);
            println!("Sistema de audio: Preparado");
        } else {
            println!("No se puede inicializar: el motor ya fue iniciado o detenido");
        }
    }

    pub fn shutdown(&mut self) {
        if self.state == EngineState::Running {
            self.audio.stop_all();
            self.graphics.stop();
            self.state = EngineState::Stopped;

            println!("Reyli Engine detenido");
            println!("Estado: {:?}", self.state);
        } else {
            println!("No se puede detener: el motor no esta funcionando");
        }
    }

    pub fn show_status(&self) {
        match &self.state {
            EngineState::Created => {
                println!("Estado actual: El motor fue creado");
            }
            EngineState::Running => {
                println!("Estado actual: El motor esta funcionando");
            }
            EngineState::Stopped => {
                println!("Estado actual: El motor esta detenido");
            }
        }
    }
}
