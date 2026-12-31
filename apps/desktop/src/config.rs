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
pub const DEFAULT_FONT_SIZE: u16 = 14;
pub const FONT_SIZE_PRESETS: &[u16] = &[12, 14, 16, 18];
pub const DEFAULT_INTERFACE_SCALE: u16 = 100;
pub const MIN_INTERFACE_SCALE: u16 = 70;
pub const MAX_INTERFACE_SCALE: u16 = 150;
pub const INTERFACE_SCALE_PRESETS: &[u16] = &[90, 100, 115];
const PREFERENCES_SCHEMA_VERSION: u32 = 1;

fn default_schema_version() -> u32 {
    PREFERENCES_SCHEMA_VERSION
}

fn default_true() -> bool {
    true
}

fn default_font_size() -> u16 {
    DEFAULT_FONT_SIZE
}

fn default_interface_scale() -> u16 {
    DEFAULT_INTERFACE_SCALE
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    #[default]
    OpenNotesDefault,
    OpenNotesDark,
    ForestSage,
    NordicSlate,
    MidnightInk,
    SepiaPaper,
}

impl ThemeId {
    pub fn key_slug(self) -> &'static str {
        match self {
            Self::OpenNotesDefault => "open-notes-default",
            Self::OpenNotesDark => "open-notes-dark",
            Self::ForestSage => "forest-sage",
            Self::NordicSlate => "nordic-slate",
            Self::MidnightInk => "midnight-ink",
            Self::SepiaPaper => "sepia-paper",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::OpenNotesDark | Self::MidnightInk)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccentColor {
    #[default]
    Terracotta,
    AmberGold,
    ForestGreen,
    SlateBlue,
    DeepRose,
    MonospaceBlack,
}

impl AccentColor {
    pub fn key_slug(self) -> &'static str {
        match self {
            Self::Terracotta => "terracotta",
            Self::AmberGold => "amber-gold",
            Self::ForestGreen => "forest-green",
            Self::SlateBlue => "slate-blue",
            Self::DeepRose => "deep-rose",
            Self::MonospaceBlack => "monospace-black",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Terracotta => "Terracotta",
            Self::AmberGold => "Amber Gold",
            Self::ForestGreen => "Forest Green",
            Self::SlateBlue => "Slate Blue",
            Self::DeepRose => "Deep Rose",
            Self::MonospaceBlack => "Monospace Black",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppFontFamily {
    #[default]
    Inter,
    SystemMono,
}

impl AppFontFamily {
    pub fn key_slug(self) -> &'static str {
        match self {
            Self::Inter => "inter",
            Self::SystemMono => "system-mono",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Inter => "Inter (System Sans)",
            Self::SystemMono => "System Monospace",
        }
    }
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
    #[serde(default)]
    pub theme_id: ThemeId,
    #[serde(default = "default_true")]
    pub sync_theme_with_os: bool,
    #[serde(default)]
    pub accent_color: AccentColor,
    #[serde(default)]
    pub font_family: AppFontFamily,
    #[serde(default = "default_font_size")]
    pub font_size: u16,
    #[serde(default = "default_interface_scale")]
    pub interface_scale: u16,
    #[serde(default = "default_true")]
    pub show_breadcrumbs: bool,
    #[serde(default)]
    pub inspector_open: bool,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            schema_version: PREFERENCES_SCHEMA_VERSION,
            theme: ThemePreference::System,
            last_system_dark: None,
            theme_id: ThemeId::OpenNotesDefault,
            sync_theme_with_os: true,
            accent_color: AccentColor::Terracotta,
            font_family: AppFontFamily::Inter,
            font_size: DEFAULT_FONT_SIZE,
            interface_scale: DEFAULT_INTERFACE_SCALE,
            show_breadcrumbs: true,
            inspector_open: false,
        }
    }
}

impl AppPreferences {
    pub fn reset_appearance_defaults(&mut self) {
        let last_system_dark = self.last_system_dark;
        let inspector_open = self.inspector_open;
        *self = Self {
            last_system_dark,
            inspector_open,
            ..Self::default()
        };
    }

    pub fn sync_legacy_theme(&mut self) {
        self.theme = if self.sync_theme_with_os {
            ThemePreference::System
        } else if self.theme_id.is_dark() {
            ThemePreference::Dark
        } else {
            ThemePreference::Light
        };
    }

    fn normalize_after_load(&mut self, has_theme_id: bool, has_sync_flag: bool) {
        if !has_theme_id && !has_sync_flag {
            match self.theme {
                ThemePreference::Light => {
                    self.theme_id = ThemeId::OpenNotesDefault;
                    self.sync_theme_with_os = false;
                }
                ThemePreference::Dark => {
                    self.theme_id = ThemeId::OpenNotesDark;
                    self.sync_theme_with_os = false;
                }
                ThemePreference::System => {
                    self.sync_theme_with_os = true;
                }
            }
        } else if has_theme_id && !has_sync_flag {
            self.sync_theme_with_os = false;
            self.sync_legacy_theme();
        }
        if !FONT_SIZE_PRESETS.contains(&self.font_size) {
            self.font_size = DEFAULT_FONT_SIZE;
        }
        self.interface_scale = self
            .interface_scale
            .clamp(MIN_INTERFACE_SCALE, MAX_INTERFACE_SCALE);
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
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return AppPreferences::default();
        };
        let has_theme_id = value.get("themeId").is_some();
        let has_sync_flag = value.get("syncThemeWithOs").is_some();
        let Ok(mut prefs) = serde_json::from_value::<AppPreferences>(value) else {
            return AppPreferences::default();
        };
        prefs.normalize_after_load(has_theme_id, has_sync_flag);
        prefs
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
            theme_id: ThemeId::OpenNotesDark,
            sync_theme_with_os: false,
            ..AppPreferences::default()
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

    #[test]
    fn preferences_round_trip_extended_fields_and_reset_defaults() {
        let tmp = TempDir::new().expect("tempdir");
        let store = PreferencesStore::in_config_dir(tmp.path());

        let prefs = AppPreferences {
            schema_version: 1,
            theme: ThemePreference::Dark,
            last_system_dark: Some(true),
            theme_id: ThemeId::MidnightInk,
            sync_theme_with_os: false,
            accent_color: AccentColor::SlateBlue,
            font_family: AppFontFamily::SystemMono,
            font_size: 16,
            interface_scale: 115,
            show_breadcrumbs: false,
            inspector_open: true,
        };
        store.save(&prefs).expect("save extended prefs");
        let loaded = store.load();
        assert_eq!(loaded, prefs);

        let mut reset = loaded;
        reset.reset_appearance_defaults();
        assert_eq!(reset.theme_id, ThemeId::OpenNotesDefault);
        assert!(reset.sync_theme_with_os);
        assert_eq!(reset.accent_color, AccentColor::Terracotta);
        assert_eq!(reset.font_family, AppFontFamily::Inter);
        assert_eq!(reset.font_size, 14);
        assert_eq!(reset.interface_scale, 100);
        assert!(reset.show_breadcrumbs);
        assert!(reset.inspector_open);
        assert_eq!(reset.theme, ThemePreference::System);
        assert_eq!(reset.last_system_dark, Some(true));
    }

    #[test]
    fn preferences_migrate_legacy_json_without_new_fields() {
        let tmp = TempDir::new().expect("tempdir");
        let store = PreferencesStore::in_config_dir(tmp.path());

        fs::write(
            store.path(),
            r#"{ "schemaVersion": 1, "theme": "dark", "lastSystemDark": true }"#,
        )
        .expect("write legacy dark");
        let dark = store.load();
        assert_eq!(dark.theme, ThemePreference::Dark);
        assert_eq!(dark.theme_id, ThemeId::OpenNotesDark);
        assert!(!dark.sync_theme_with_os);

        fs::write(
            store.path(),
            r#"{ "schemaVersion": 1, "theme": "light", "lastSystemDark": false }"#,
        )
        .expect("write legacy light");
        let light = store.load();
        assert_eq!(light.theme, ThemePreference::Light);
        assert_eq!(light.theme_id, ThemeId::OpenNotesDefault);
        assert!(!light.sync_theme_with_os);

        fs::write(
            store.path(),
            r#"{ "schemaVersion": 1, "theme": "system", "lastSystemDark": false }"#,
        )
        .expect("write legacy system");
        let sys = store.load();
        assert_eq!(sys.theme, ThemePreference::System);
        assert!(sys.sync_theme_with_os);

        // Hand-edited file specifying only themeId must respect it instead of forcing OS sync
        fs::write(
            store.path(),
            r#"{ "schemaVersion": 1, "themeId": "forest-sage" }"#,
        )
        .expect("write themeId only");
        let manual = store.load();
        assert_eq!(manual.theme_id, ThemeId::ForestSage);
        assert!(!manual.sync_theme_with_os);
        assert_eq!(manual.theme, ThemePreference::Light);

        fs::write(
            store.path(),
            r#"{ "schemaVersion": 1, "themeId": "midnight-ink" }"#,
        )
        .expect("write dark themeId only");
        let manual_dark = store.load();
        assert_eq!(manual_dark.theme_id, ThemeId::MidnightInk);
        assert!(!manual_dark.sync_theme_with_os);
        assert_eq!(manual_dark.theme, ThemePreference::Dark);
    }

    #[test]
    fn preferences_clamp_invalid_font_size_and_interface_scale() {
        let tmp = TempDir::new().expect("tempdir");
        let store = PreferencesStore::in_config_dir(tmp.path());
        fs::write(
            store.path(),
            r#"{ "schemaVersion": 1, "fontSize": 99, "interfaceScale": 10 }"#,
        )
        .expect("write out-of-range values");
        let loaded = store.load();
        assert_eq!(loaded.font_size, 14);
        assert_eq!(loaded.interface_scale, MIN_INTERFACE_SCALE);
    }
}
