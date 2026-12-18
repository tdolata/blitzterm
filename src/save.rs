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

/// Directory for saves and settings, next to the campaigns the game plays: `./saves` when the
/// game runs from its folder (where `./campaigns` is), otherwise `saves` beside the executable —
/// so starting the game from another directory still finds the same save.
pub fn saves_dir() -> PathBuf {
    if Path::new("campaigns").exists() {
        return PathBuf::from("saves");
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        if dir.join("campaigns").exists() {
            return dir.join("saves");
        }
    }
    PathBuf::from("saves")
}

pub fn default_save_path() -> PathBuf {
    saves_dir().join("blitzterm_save.toml")
}

/// Writes the save atomically: to a temporary file first, then renamed over the old save, so an
/// interrupted write never leaves a damaged save behind (the previous one stays intact).
pub fn write_save(path: &Path, save: &SaveGame) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Nie można utworzyć katalogu zapisu: {}", parent.display()))?;
    }
    let text = toml::to_string_pretty(save).context("Błąd serializacji stanu gry")?;
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, text).with_context(|| format!("Nie można zapisać pliku: {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("Nie można zastąpić pliku zapisu: {}", path.display()))?;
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
