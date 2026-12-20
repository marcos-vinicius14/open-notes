use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use open_notes_core::recent::RecentVaultsStore;
use rune::ColorScheme;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

pub const APP_CONFIG_DIR_NAME: &str = "open-notes";
pub const RECENT_VAULTS_FILE: &str = "recent_vaults.json";
pub const PREFERENCES_FILE: &str = "preferences.json";
const PREFERENCES_SCHEMA_VERSION: u32 = 1;

fn default_schema_version() -> u32 {
    PREFERENCES_SCHEMA_VERSION
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub fn cycle(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub fn to_color_scheme(self) -> ColorScheme {
        match self {
            Self::System => ColorScheme::System,
            Self::Light => ColorScheme::Light,
            Self::Dark => ColorScheme::Dark,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPreferences {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default)]
    pub last_system_dark: Option<bool>,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            schema_version: PREFERENCES_SCHEMA_VERSION,
            theme: ThemePreference::System,
            last_system_dark: None,
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join(APP_CONFIG_DIR_NAME);
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let trimmed = home.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed)
                    .join("Library")
                    .join("Application Support")
                    .join(APP_CONFIG_DIR_NAME);
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let trimmed = appdata.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed).join(APP_CONFIG_DIR_NAME);
            }
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join(".config")
                .join(APP_CONFIG_DIR_NAME);
        }
    }

    PathBuf::from(".").join(APP_CONFIG_DIR_NAME)
}

#[derive(Clone, Debug)]
pub struct PreferencesStore {
    path: PathBuf,
}

impl PreferencesStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn in_config_dir(dir: &Path) -> Self {
        Self::new(dir.join(PREFERENCES_FILE))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> AppPreferences {
        let Ok(raw) = fs::read_to_string(&self.path) else {
            return AppPreferences::default();
        };
        serde_json::from_str::<AppPreferences>(&raw).unwrap_or_default()
    }

    pub fn save(&self, prefs: &AppPreferences) -> std::io::Result<()> {
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let json = serde_json::to_string_pretty(prefs).map_err(std::io::Error::other)?;
        let mut tmp = NamedTempFile::new_in(parent)?;
        tmp.write_all(json.as_bytes())?;
        tmp.write_all(b"\n")?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path).map_err(|e| e.error)?;
        Ok(())
    }
}

pub fn recent_vaults_store(dir: &Path) -> RecentVaultsStore {
    RecentVaultsStore::new(dir.join(RECENT_VAULTS_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn preferences_store_round_trips_and_recovers_from_corruption() {
        let tmp = TempDir::new().expect("tempdir");
        let store = PreferencesStore::in_config_dir(tmp.path());

        assert_eq!(store.load(), AppPreferences::default());

        let prefs = AppPreferences {
            schema_version: 1,
            theme: ThemePreference::Dark,
            last_system_dark: Some(true),
        };
        store.save(&prefs).expect("save preferences");
        assert_eq!(store.load(), prefs);

        let raw = fs::read_to_string(store.path()).expect("read raw json");
        assert!(raw.contains("\"theme\": \"dark\""));
        assert!(raw.contains("\"lastSystemDark\": true"));

        fs::write(store.path(), "{not valid json").expect("corrupt file");
        assert_eq!(store.load(), AppPreferences::default());
    }

    #[test]
    fn theme_preference_cycles_system_light_dark() {
        assert_eq!(ThemePreference::System.cycle(), ThemePreference::Light);
        assert_eq!(ThemePreference::Light.cycle(), ThemePreference::Dark);
        assert_eq!(ThemePreference::Dark.cycle(), ThemePreference::System);
    }
}
