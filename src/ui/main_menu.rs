use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MainMenuConfig {
    pub id: String,

    #[serde(default)]
    pub background: Option<String>,

    #[serde(default)]
    pub music: Option<String>,

    pub buttons: Vec<MenuButton>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuButton {
    pub id: String,
    pub text: String,
    pub action: String,
}

#[derive(Debug)]
pub struct MainMenu {
    pub config: MainMenuConfig,
}

impl MainMenu {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let config: MainMenuConfig =
            serde_json::from_str(json)
                .map_err(|error| format!("Error en menú JSON: {error}"))?;

        if config.id.trim().is_empty() {
            return Err("El menú necesita un ID".to_string());
        }

        if config.buttons.is_empty() {
            return Err("El menú necesita al menos un botón".to_string());
        }

        for button in &config.buttons {
            if button.id.trim().is_empty()
                || button.text.trim().is_empty()
                || button.action.trim().is_empty()
            {
                return Err(
                    "Todos los botones necesitan ID, texto y acción".to_string()
                );
            }
        }

        Ok(Self { config })
    }

    pub fn button_count(&self) -> usize {
        self.config.buttons.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carga_menu_desde_json() {
        let json = r#"
        {
            "id": "main-menu",
            "background": "images/menu-bg.png",
            "music": "music/menu.ogg",
            "buttons": [
                {
                    "id": "story",
                    "text": "STORY MODE",
                    "action": "story_mode"
                },
                {
                    "id": "freeplay",
                    "text": "FREEPLAY",
                    "action": "freeplay"
                }
            ]
        }
        "#;

        let menu = MainMenu::from_json(json).unwrap();

        assert_eq!(menu.config.id, "main-menu");
        assert_eq!(menu.button_count(), 2);
        assert_eq!(menu.config.buttons[0].action, "story_mode");
    }

    #[test]
    fn rechaza_menu_sin_botones() {
        let json = r#"
        {
            "id": "main-menu",
            "buttons": []
        }
        "#;

        assert!(MainMenu::from_json(json).is_err());
    }

    #[test]
    fn rechaza_botones_incompletos() {
        let json = r#"
        {
            "id": "main-menu",
            "buttons": [
                {
                    "id": "story",
                    "text": "",
                    "action": "story_mode"
                }
            ]
        }
        "#;

        assert!(MainMenu::from_json(json).is_err());
    }
}
