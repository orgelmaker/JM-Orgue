//! Profile-wide choice of playing or editing controls.
use crate::{library::schrijf_atomair, state::AppState};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};
use tauri::State;

const FILE: &str = "interface_mode.json";

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceMode {
    Normal,
    Pro,
}

#[derive(Serialize, Deserialize)]
pub struct InterfacePreferences {
    pub mode: InterfaceMode,
    pub show_upgrade_hint: bool,
}

// Keep the lock separate from the file being atomically replaced. This also
// prevents a late hint dismissal in another app instance from reverting a choice.
fn writer(profile: &Path) -> io::Result<fs::File> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(profile.join("interface_mode.lock"))?;
    file.lock()?;
    Ok(file)
}

fn write(profile: &Path, prefs: &InterfacePreferences) -> io::Result<()> {
    schrijf_atomair(&profile.join(FILE), &serde_json::to_string_pretty(prefs)?)
}

/// Run before AppState creates the audio preferences on its first start.
/// A new profile can already contain a log and webview data at this point.
pub fn initialize(profile: &Path) -> io::Result<()> {
    let path = profile.join(FILE);
    if path.try_exists()? {
        return Ok(());
    }
    let _writer = writer(profile)?;
    if !path.try_exists()? {
        let upgraded = [
            "audio_config.json",
            "organ_library.json",
            "organ_library.json.bak",
            "midi_archive.json",
        ]
        .iter()
        .any(|name| profile.join(name).is_file());
        write(
            profile,
            &InterfacePreferences {
                mode: if upgraded {
                    InterfaceMode::Pro
                } else {
                    InterfaceMode::Normal
                },
                show_upgrade_hint: upgraded,
            },
        )?;
    }
    Ok(())
}

pub fn read(profile: &Path) -> io::Result<InterfacePreferences> {
    Ok(serde_json::from_slice(&fs::read(profile.join(FILE))?)?)
}

pub fn select(profile: &Path, mode: InterfaceMode) -> io::Result<InterfacePreferences> {
    let _writer = writer(profile)?;
    let prefs = InterfacePreferences {
        mode,
        show_upgrade_hint: false,
    };
    write(profile, &prefs)?;
    Ok(prefs)
}

pub fn dismiss_hint(profile: &Path) -> io::Result<InterfacePreferences> {
    let _writer = writer(profile)?;
    let mut prefs = read(profile)?;
    if prefs.show_upgrade_hint {
        prefs.show_upgrade_hint = false;
        write(profile, &prefs)?;
    }
    Ok(prefs)
}

#[tauri::command]
pub fn get_interface_mode(state: State<AppState>) -> Result<InterfacePreferences, String> {
    read(&state.app_data_dir).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn set_interface_mode(
    state: State<AppState>,
    mode: InterfaceMode,
) -> Result<InterfacePreferences, String> {
    select(&state.app_data_dir, mode).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn dismiss_interface_mode_hint(state: State<AppState>) -> Result<InterfacePreferences, String> {
    dismiss_hint(&state.app_data_dir).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::PathBuf, sync::Barrier, thread};

    fn new_profile() -> PathBuf {
        let path = std::env::temp_dir().join(format!("jm-mode-{}", rand::random::<u128>()));
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn startup_recognizes_profiles_before_new_audio_settings_are_written() {
        let fresh = new_profile();
        fs::write(fresh.join("jm-orgue.log"), "already open").unwrap();
        initialize(&fresh).unwrap();
        fs::write(fresh.join("audio_config.json"), "{}").unwrap();
        initialize(&fresh).unwrap();
        let prefs = read(&fresh).unwrap();
        assert!(prefs.mode == InterfaceMode::Normal && !prefs.show_upgrade_hint);
        fs::remove_dir_all(fresh).unwrap();

        let upgraded = new_profile();
        fs::write(upgraded.join("organ_library.json.bak"), "{}").unwrap();
        initialize(&upgraded).unwrap();
        let prefs = read(&upgraded).unwrap();
        assert!(prefs.mode == InterfaceMode::Pro && prefs.show_upgrade_hint);
        assert!(!dismiss_hint(&upgraded).unwrap().show_upgrade_hint);
        initialize(&upgraded).unwrap();
        assert!(!read(&upgraded).unwrap().show_upgrade_hint);
        fs::remove_dir_all(upgraded).unwrap();
    }

    #[test]
    fn acknowledging_upgrade_and_selecting_normal_can_race() {
        let profile = new_profile();
        fs::write(profile.join("audio_config.json"), "{}").unwrap();
        initialize(&profile).unwrap();
        let start = Barrier::new(2);
        thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                dismiss_hint(&profile).unwrap();
            });
            start.wait();
            select(&profile, InterfaceMode::Normal).unwrap();
        });
        let prefs = read(&profile).unwrap();
        assert!(prefs.mode == InterfaceMode::Normal && !prefs.show_upgrade_hint);
        fs::remove_dir_all(profile).unwrap();
    }
}
