use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameAction {
    Left,
    Down,
    Up,
    Right,
    Accept,
    Back,
    Pause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputDevice {
    Keyboard,
    Touch,
    Gamepad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputButton {
    A,
    J,
    S,
    W,
    D,
    Enter,
    Escape,
    Space,
    TouchLeft,
    TouchDown,
    TouchUp,
    TouchRight,
    TouchAccept,
    TouchBack,
    TouchPause,
    GamepadLeft,
    GamepadDown,
    GamepadUp,
    GamepadRight,
    GamepadA,
    GamepadB,
    GamepadStart,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct InputBinding {
    pub device: InputDevice,
    pub button: InputButton,
    pub action: GameAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputConfig {
    pub bindings: Vec<InputBinding>,
}

pub struct InputManager {
    pub left: bool,
    pub down: bool,
    pub up: bool,
    pub right: bool,
    pub accept: bool,
    pub back: bool,
    pub pause: bool,
    pub bindings: Vec<InputBinding>,
    pressed: Vec<(InputDevice, InputButton)>,
    previous_pressed: Vec<(InputDevice, InputButton)>,
}

impl InputManager {
    pub fn new() -> Self {
        let mut manager = Self {
            left: false,
            down: false,
            up: false,
            right: false,
            accept: false,
            back: false,
            pause: false,
            bindings: Vec::new(),
            pressed: Vec::new(),
            previous_pressed: Vec::new(),
        };

        manager.bind(InputDevice::Keyboard, InputButton::A, GameAction::Left);
        manager.bind(InputDevice::Keyboard, InputButton::S, GameAction::Down);
        manager.bind(InputDevice::Keyboard, InputButton::W, GameAction::Up);
        manager.bind(InputDevice::Keyboard, InputButton::D, GameAction::Right);
        manager.bind(
            InputDevice::Keyboard,
            InputButton::Enter,
            GameAction::Accept,
        );
        manager.bind(InputDevice::Keyboard, InputButton::Escape, GameAction::Back);
        manager.bind(InputDevice::Keyboard, InputButton::Space, GameAction::Pause);

        manager.bind(InputDevice::Touch, InputButton::TouchLeft, GameAction::Left);
        manager.bind(InputDevice::Touch, InputButton::TouchDown, GameAction::Down);
        manager.bind(InputDevice::Touch, InputButton::TouchUp, GameAction::Up);
        manager.bind(
            InputDevice::Touch,
            InputButton::TouchRight,
            GameAction::Right,
        );
        manager.bind(
            InputDevice::Touch,
            InputButton::TouchAccept,
            GameAction::Accept,
        );
        manager.bind(InputDevice::Touch, InputButton::TouchBack, GameAction::Back);
        manager.bind(
            InputDevice::Touch,
            InputButton::TouchPause,
            GameAction::Pause,
        );

        manager.bind(
            InputDevice::Gamepad,
            InputButton::GamepadLeft,
            GameAction::Left,
        );
        manager.bind(
            InputDevice::Gamepad,
            InputButton::GamepadDown,
            GameAction::Down,
        );
        manager.bind(InputDevice::Gamepad, InputButton::GamepadUp, GameAction::Up);
        manager.bind(
            InputDevice::Gamepad,
            InputButton::GamepadRight,
            GameAction::Right,
        );
        manager.bind(
            InputDevice::Gamepad,
            InputButton::GamepadA,
            GameAction::Accept,
        );
        manager.bind(
            InputDevice::Gamepad,
            InputButton::GamepadB,
            GameAction::Back,
        );
        manager.bind(
            InputDevice::Gamepad,
            InputButton::GamepadStart,
            GameAction::Pause,
        );

        manager
    }

    pub fn bind(&mut self, device: InputDevice, button: InputButton, action: GameAction) {
        self.bindings
            .retain(|binding| !(binding.device == device && binding.button == button));

        self.bindings.push(InputBinding {
            device,
            button,
            action,
        });
    }

    pub fn press_button(&mut self, device: InputDevice, button: InputButton) {
        if !self.pressed.contains(&(device, button)) {
            self.pressed.push((device, button));
        }

        self.update_actions();
    }

    pub fn release_button(&mut self, device: InputDevice, button: InputButton) {
        self.pressed.retain(|pressed| *pressed != (device, button));
        self.update_actions();
    }

    fn update_actions(&mut self) {
        self.left = self.is_action_pressed(GameAction::Left);
        self.down = self.is_action_pressed(GameAction::Down);
        self.up = self.is_action_pressed(GameAction::Up);
        self.right = self.is_action_pressed(GameAction::Right);
        self.accept = self.is_action_pressed(GameAction::Accept);
        self.back = self.is_action_pressed(GameAction::Back);
        self.pause = self.is_action_pressed(GameAction::Pause);
    }

    fn is_action_pressed(&self, action: GameAction) -> bool {
        self.pressed.iter().any(|(device, button)| {
            self.bindings.iter().any(|binding| {
                binding.device == *device && binding.button == *button && binding.action == action
            })
        })
    }

    pub fn save_config(&self, file_path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let config = InputConfig {
            bindings: self.bindings.clone(),
        };

        let json = serde_json::to_string_pretty(&config)?;

        if let Some(parent) = Path::new(file_path).parent() {
            fs::create_dir_all(parent)?;
        }

        fs::write(file_path, json)?;

        Ok(())
    }

    pub fn load_config(&mut self, file_path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let json = fs::read_to_string(file_path)?;
        let config: InputConfig = serde_json::from_str(&json)?;

        self.bindings.clear();

        for binding in config.bindings {
            self.bind(binding.device, binding.button, binding.action);
        }

        self.pressed.clear();
        self.update_actions();

        Ok(())
    }

    pub fn save_mod_config(&self, mod_id: &str) -> Result<(), Box<dyn std::error::Error>> {
        if mod_id.is_empty()
            || !mod_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err("Identificador de mod no valido".into());
        }

        let path = format!("config/mods/{}/controls.json", mod_id);
        self.save_config(&path)
    }

    pub fn load_mod_config(&mut self, mod_id: &str) -> Result<(), Box<dyn std::error::Error>> {
        if mod_id.is_empty()
            || !mod_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err("Identificador de mod no valido".into());
        }

        let path = format!("config/mods/{}/controls.json", mod_id);
        self.load_config(&path)
    }

    pub fn update_frame(&mut self) {
        self.previous_pressed = self.pressed.clone();
    }

    pub fn just_pressed(&self, device: InputDevice, button: InputButton) -> bool {
        self.pressed.contains(&(device, button))
            && !self.previous_pressed.contains(&(device, button))
    }

    pub fn just_released(&self, device: InputDevice, button: InputButton) -> bool {
        !self.pressed.contains(&(device, button))
            && self.previous_pressed.contains(&(device, button))
    }

    pub fn reset(&mut self) {
        self.pressed.clear();
        self.update_actions();
    }
}
