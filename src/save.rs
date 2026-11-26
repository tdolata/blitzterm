use crate::app::CampaignProgress;
use crate::game::SavedBattleState;
use crate::hex::Hex;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedScreen {
    CampaignHQ,
    InBattle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGame {
    pub version: u32,
    pub campaign_id: String,
    pub campaign_name: String,
    pub scenario_name: String,
    pub screen: SavedScreen,
    pub progress: CampaignProgress,
    pub battle: Option<SavedBattleState>,
    pub cursor: Option<Hex>,
    pub camera_col: i32,
    pub camera_row: i32,
}

pub fn default_save_path() -> PathBuf {
    PathBuf::from("saves").join("blitzterm_save.toml")
}

pub fn write_save(path: &Path, save: &SaveGame) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Nie można utworzyć katalogu zapisu: {}", parent.display()))?;
    }
    let text = toml::to_string_pretty(save).context("Błąd serializacji stanu gry")?;
    fs::write(path, text)
        .with_context(|| format!("Nie można zapisać pliku: {}", path.display()))?;
    Ok(())
}

pub fn read_save(path: &Path) -> Result<SaveGame> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("Nie można odczytać pliku zapisu: {}", path.display()))?;
    let save: SaveGame = toml::from_str(&text)
        .with_context(|| format!("Uszkodzony plik zapisu: {}", path.display()))?;
    Ok(save)
}

pub fn read_save_summary(path: &Path) -> Option<String> {
    let save = read_save(path).ok()?;
    let where_str = match (&save.screen, &save.battle) {
        (SavedScreen::InBattle, Some(b)) => {
            format!("Bitwa: {} (Tura {})", save.scenario_name, b.turn)
        }
        _ => format!("Sztab Kampanii (przed: {})", save.scenario_name),
    };
    Some(format!("{} — {}", save.campaign_name, where_str))
}
