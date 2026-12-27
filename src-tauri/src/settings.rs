//! Your choices, kept in one small readable file.

use std::{fs, path::PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use voice::{cleanup::Taste, shortcut::Shortcuts};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub writing: Taste,
    pub shortcuts: Shortcuts,
    /// `None` chooses automatically.
    pub microphone: Option<String>,
    pub sounds: bool,
    pub mute_others: bool,
    pub always_show_pill: bool,
    pub show_in_dock: bool,
    pub theme: Theme,
    /// Folders to look in when you say "tag" and a file name.
    pub projects: Vec<PathBuf>,
    /// In coding apps, also tag file names said without the word "tag".
    pub tag_every_file: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            writing: Taste::default(),
            shortcuts: Shortcuts::default(),
            microphone: None,
            sounds: true,
            mute_others: false,
            always_show_pill: true,
            show_in_dock: false,
            theme: Theme::System,
            projects: vec![],
            tag_every_file: false,
        }
    }
}

fn file(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_config_dir().context("no folder for settings")?.join("settings.json"))
}

/// A missing or damaged file means the defaults.
pub fn load(app: &AppHandle) -> Settings {
    let Some(text) = file(app).ok().and_then(|file| fs::read_to_string(file).ok()) else {
        return Settings::default();
    };
    serde_json::from_str(&text).unwrap_or_else(|error| {
        eprintln!("settings: {error}. Using the defaults.");
        Settings::default()
    })
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<()> {
    let file = file(app)?;
    fs::create_dir_all(file.parent().context("no folder for settings")?)?;
    // Write a new file, then swap it in, so a crash cannot leave half a file.
    let fresh = file.with_extension("new");
    fs::write(&fresh, serde_json::to_string_pretty(settings)?)?;
    fs::rename(fresh, file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_shows_the_real_defaults() {
        let guide = include_str!("../../docs/SETTINGS.md");
        let shown = guide.split("```json").nth(1).unwrap().split("```").next().unwrap();
        let shown: serde_json::Value = serde_json::from_str(shown).unwrap();
        assert_eq!(shown, serde_json::to_value(Settings::default()).unwrap());
    }

    #[test]
    fn what_the_guide_says_you_can_write_is_understood() {
        let text = r#"{
            "writing": { "level": "high", "formality": "very-casual" },
            "shortcuts": { "talk": "AltRight", "handsFree": "Super+Shift+Space", "pasteLast": null },
            "projects": ["/Users/you/code/my-app"],
            "theme": "dark"
        }"#;
        let read: Settings = serde_json::from_str(text).unwrap();
        let shortcuts = &read.shortcuts;
        assert_eq!(shortcuts.talk.as_ref().unwrap().label(), "Right Option");
        assert_eq!(shortcuts.hands_free.as_ref().unwrap().label(), "Shift + Command + Space");
        assert_eq!(shortcuts.paste_last, None);
        // Left out, so it keeps its starting value.
        assert_eq!(shortcuts.open_settings, Settings::default().shortcuts.open_settings);
        assert!(read.sounds && read.theme == Theme::Dark);
    }
}
