//! Player preferences that persist between runs (`saves/settings.toml`).

use serde::{Deserialize, Serialize};
#[cfg(not(test))]
use std::fs;
#[cfg(not(test))]
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    /// Visual set of the graphics-mode board (`sztabowy`, `bajkowy`, `realistyczny`).
    #[serde(default)]
    pub tileset: Option<String>,
    /// Computer opponent (`prosty`, `taktyczny`, `llm`).
    #[serde(default)]
    pub ai: Option<String>,
    /// Command line of an ACP agent for the language-model commander; none = the Claude API.
    #[serde(default)]
    pub ai_acp: Option<String>,
    /// Difficulty chosen for the last campaign (the start window's default).
    #[serde(default)]
    pub difficulty: Option<String>,
}

#[cfg(not(test))]
fn path() -> PathBuf {
    crate::save::saves_dir().join("settings.toml")
}

impl Settings {
    /// Loads the settings; a missing or unreadable file simply yields the defaults.
    /// Tests never read the player's settings: a chosen opponent such as the language-model
    /// commander would make them send real, paid requests.
    #[cfg(test)]
    pub fn load() -> Settings {
        Settings::default()
    }

    #[cfg(not(test))]
    pub fn load() -> Settings {
        fs::read_to_string(path())
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Tests never write the player's settings.
    #[cfg(test)]
    pub fn save(&self) -> Result<(), String> {
        Ok(())
    }

    /// Saves the settings; failures are reported to the caller as a message, never fatal.
    #[cfg(not(test))]
    pub fn save(&self) -> Result<(), String> {
        let p = path();
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&p, text).map_err(|e| e.to_string())
    }
}
