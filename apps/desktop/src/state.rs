use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use open_notes_core::error::CoreError;
use open_notes_core::index::{
    resolve_link_action_without_index, BacklinkGroup, LinkResolution, LinkTargetInput,
    SearchResult, TagTreeNode, VaultIndex,
};
use open_notes_core::markdown::{
    extract_links, extract_relative_markdown_targets, is_markdown_note_href, link_at_offset,
    LinkKind, NotePropertyEntry,
};
use open_notes_core::recent::{RecentVault, RecentVaultsStore};
use open_notes_core::rewrite::{move_entry_with_rewrites, rename_entry_with_rewrites};
use open_notes_core::trash::{OsTrashProvider, TrashProvider};
use open_notes_core::vault::{EntryKind, NoteDocument, TreeEntry, Vault, VaultConfig};
use open_notes_core::watcher::{
    apply_change_batch, VaultChangeBatch, VaultWatcher, DEFAULT_DEBOUNCE,
};
use rune::{ClipboardContent, FileDialogOptions, Image, ImageCache, TextEdit, Tx, WakeKey, Waker};

pub const WIKILINK_URL_PREFIX: &str = "opennotes-wikilink:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewLinkInfo {
    pub is_resolved: bool,
    pub tooltip: String,
}

use crate::config::{
    config_dir, recent_vaults_store, AccentColor, AppFontFamily, AppPreferences, PreferencesStore,
    ThemeId, ThemePreference, DEFAULT_FONT_SIZE, FONT_SIZE_PRESETS, MAX_INTERFACE_SCALE,
    MIN_INTERFACE_SCALE,
};
use crate::markdown_utils::{
    apply_markdown_format, extract_markdown_image_urls, resolve_relative_vault_path,
    restore_line_endings, split_crlf, toggle_task_checkbox, FormatAction,
};

pub const AUTOSAVE_WAKE: WakeKey = WakeKey::new(1);
pub const AUTOSAVE_DELAY_SECS: f64 = 0.5;
pub const AUTOSAVE_DELAY: Duration = Duration::from_millis(500);
pub const QUICK_SWITCHER_LIMIT: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteCommand {
    OpenQuickSwitcher,
    NewNote,
    NewFolder,
    ToggleEditorMode,
    SaveNote,
    ToggleSidebar,
    ToggleBacklinksPanel,
    FollowLinkAtCursor,
    VaultSettings,
    SwitchOpenVault,
    ThemeLight,
    ThemeDark,
    ThemeSystem,
    ShortcutsHelp,
    RebuildIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct PaletteCommandDef {
    pub command: PaletteCommand,
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut_hint: Option<&'static str>,
}

pub const ALL_PALETTE_COMMANDS: &[PaletteCommandDef] = &[
    PaletteCommandDef {
        command: PaletteCommand::OpenQuickSwitcher,
        id: "open-quick-switcher",
        label: "Open Quick Switcher",
        shortcut_hint: Some("Ctrl/Cmd+K"),
    },
    PaletteCommandDef {
        command: PaletteCommand::NewNote,
        id: "new-note",
        label: "New Note",
        shortcut_hint: Some("Ctrl/Cmd+N"),
    },
    PaletteCommandDef {
        command: PaletteCommand::NewFolder,
        id: "new-folder",
        label: "New Folder",
        shortcut_hint: None,
    },
    PaletteCommandDef {
        command: PaletteCommand::ToggleEditorMode,
        id: "toggle-editor-mode",
        label: "Toggle Editor Mode (Source / Preview)",
        shortcut_hint: Some("Ctrl/Cmd+E"),
    },
    PaletteCommandDef {
        command: PaletteCommand::SaveNote,
        id: "save-note",
        label: "Save Note",
        shortcut_hint: Some("Ctrl/Cmd+S"),
    },
    PaletteCommandDef {
        command: PaletteCommand::ToggleSidebar,
        id: "toggle-sidebar",
        label: "Toggle Sidebar",
        shortcut_hint: Some("Ctrl/Cmd+\\"),
    },
    PaletteCommandDef {
        command: PaletteCommand::ToggleBacklinksPanel,
        id: "toggle-backlinks-panel",
        label: "Toggle Backlinks Panel",
        shortcut_hint: Some("Ctrl/Cmd+Shift+B"),
    },
    PaletteCommandDef {
        command: PaletteCommand::FollowLinkAtCursor,
        id: "follow-link-at-cursor",
        label: "Follow Link at Cursor",
        shortcut_hint: Some("Ctrl/Cmd+Enter"),
    },
    PaletteCommandDef {
        command: PaletteCommand::VaultSettings,
        id: "vault-settings",
        label: "Vault Settings",
        shortcut_hint: None,
    },
    PaletteCommandDef {
        command: PaletteCommand::SwitchOpenVault,
        id: "switch-vault",
        label: "Switch / Open Vault",
        shortcut_hint: None,
    },
    PaletteCommandDef {
        command: PaletteCommand::ThemeLight,
        id: "theme-light",
        label: "Theme: Light",
        shortcut_hint: None,
    },
    PaletteCommandDef {
        command: PaletteCommand::ThemeDark,
        id: "theme-dark",
        label: "Theme: Dark",
        shortcut_hint: None,
    },
    PaletteCommandDef {
        command: PaletteCommand::ThemeSystem,
        id: "theme-system",
        label: "Theme: System",
        shortcut_hint: None,
    },
    PaletteCommandDef {
        command: PaletteCommand::ShortcutsHelp,
        id: "shortcuts-help",
        label: "Keyboard Shortcuts Help",
        shortcut_hint: Some("?"),
    },
    PaletteCommandDef {
        command: PaletteCommand::RebuildIndex,
        id: "rebuild-index",
        label: "Rebuild Search Index",
        shortcut_hint: None,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorMode {
    Source,
    Split,
    Preview,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Appearance,
    Editor,
    VaultsAndSync,
    MarkdownAndKeybindings,
    PluginsAndCore,
    About,
}

impl SettingsTab {
    pub const ALL: &'static [SettingsTab] = &[
        SettingsTab::General,
        SettingsTab::Appearance,
        SettingsTab::Editor,
        SettingsTab::VaultsAndSync,
        SettingsTab::MarkdownAndKeybindings,
        SettingsTab::PluginsAndCore,
        SettingsTab::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance & Themes",
            Self::Editor => "Editor",
            Self::VaultsAndSync => "Vaults & Sync",
            Self::MarkdownAndKeybindings => "Markdown & Keybindings",
            Self::PluginsAndCore => "Plugins & Core",
            Self::About => "About",
        }
    }

    pub fn key_slug(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Appearance => "appearance",
            Self::Editor => "editor",
            Self::VaultsAndSync => "vaults-sync",
            Self::MarkdownAndKeybindings => "markdown-keybindings",
            Self::PluginsAndCore => "plugins-core",
            Self::About => "about",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsDropdown {
    FontFamily,
    FontSize,
    InterfaceScale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveStatus {
    Saved,
    Unsaved,
    Saving,
    Error,
}

impl SaveStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Saved => "Saved",
            Self::Unsaved => "Unsaved",
            Self::Saving => "Saving…",
            Self::Error => "Save failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalConflict {
    ModifiedOnDisk,
    DeletedOnDisk,
}

#[derive(Clone, Debug)]
pub struct ActiveNote {
    pub relative_path: String,
    pub name: String,
    pub uses_crlf: bool,
    pub last_saved_content: String,
}

#[derive(Clone, Debug)]
pub struct AppError {
    pub message: String,
    pub can_retry_save: bool,
}

#[derive(Clone, Debug)]
pub struct VisibleTreeRow {
    pub kind: EntryKind,
    pub name: String,
    pub relative_path: String,
    pub depth: usize,
    pub parent_path: Option<String>,
    pub expanded: bool,
    pub has_children: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveDestination {
    pub folder_path: Option<String>,
    pub label: String,
}

pub enum InlineTreeAction {
    None,
    CreateNote {
        parent: Option<String>,
        input: TextEdit,
        error: Option<String>,
    },
    CreateFolder {
        parent: Option<String>,
        input: TextEdit,
        error: Option<String>,
    },
    Rename {
        target_path: String,
        kind: EntryKind,
        input: TextEdit,
        error: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextMenuAction {
    NewNote,
    NewFolder,
    Rename,
    Move,
    Delete,
}

#[derive(Clone, Debug)]
pub struct ContextMenuState {
    pub target_path: String,
    pub kind: EntryKind,
    pub selected_index: usize,
}

impl ContextMenuState {
    pub fn actions(&self) -> Vec<ContextMenuAction> {
        let mut out = Vec::new();
        if self.kind == EntryKind::Folder {
            out.push(ContextMenuAction::NewNote);
            out.push(ContextMenuAction::NewFolder);
        }
        out.push(ContextMenuAction::Rename);
        out.push(ContextMenuAction::Move);
        out.push(ContextMenuAction::Delete);
        out
    }
}

pub enum ActiveModal {
    None,
    MoveEntry {
        target_path: String,
        target_name: String,
        destinations: Vec<MoveDestination>,
        selected_index: usize,
        error: Option<String>,
    },
    DeleteConfirm {
        target_path: String,
        target_name: String,
        kind: EntryKind,
        descendant_count: usize,
        trash_unavailable: bool,
        error: Option<String>,
    },
    Settings {
        tab: SettingsTab,
        attachments_input: Box<TextEdit>,
        error: Option<String>,
    },
    SyncComingSoon,
    ShortcutsHelp,
    QuickSwitcher {
        query: Box<TextEdit>,
        results: Vec<SearchResult>,
        selected_index: usize,
    },
    CommandPalette {
        query: Box<TextEdit>,
        selected_index: usize,
    },
}

pub struct AppState {
    pub prefs_store: PreferencesStore,
    pub recent_store: RecentVaultsStore,
    trash_provider: Box<dyn TrashProvider>,
    pub preferences: AppPreferences,
    pub recent_vaults: Vec<RecentVault>,
    pub vault: Option<Vault>,
    pub index: Option<VaultIndex>,
    pub index_error: Option<String>,
    pub vault_name: String,
    pub vault_path: String,
    pub vault_config: VaultConfig,
    pub tree: Vec<TreeEntry>,
    pub expanded_folders: HashSet<String>,
    pub focused_tree_path: Option<String>,
    pub active_note: Option<ActiveNote>,
    pub last_synced_hash: Option<[u8; 32]>,
    pub external_conflict: Option<ExternalConflict>,
    pub editor: TextEdit,
    pub editor_mode: EditorMode,
    pub save_status: SaveStatus,
    pub autosave_due_at: Option<f64>,
    pub sidebar_open: bool,
    pub vault_files_expanded: bool,
    pub vault_switcher_open: bool,
    pub theme_dropdown_open: bool,
    pub settings_dropdown_open: Option<SettingsDropdown>,
    pub last_saved_at: Option<Instant>,
    pub inline_action: InlineTreeAction,
    pub context_menu: Option<ContextMenuState>,
    pub active_modal: ActiveModal,
    pub active_properties: Vec<NotePropertyEntry>,
    pub active_backlinks: Vec<BacklinkGroup>,
    pub vault_tags: Vec<TagTreeNode>,
    pub collapsed_tag_nodes: HashSet<String>,
    pub status_notice: Option<String>,
    pub link_revision: u64,
    pub error: Option<AppError>,
    pub system_dark: bool,
    waker: Option<Waker>,
    watcher: Option<VaultWatcher>,
    watcher_debounce: Duration,
    image_cache: Option<ImageCache>,
    pub loaded_images: HashMap<String, Image>,
}

impl AppState {
    pub fn new() -> Self {
        let dir = config_dir();
        let prefs_store = PreferencesStore::in_config_dir(&dir);
        let recent_store = recent_vaults_store(&dir);
        Self::with_stores(prefs_store, recent_store, Box::new(OsTrashProvider), true)
    }

    pub fn with_stores(
        prefs_store: PreferencesStore,
        recent_store: RecentVaultsStore,
        trash_provider: Box<dyn TrashProvider>,
        auto_reopen: bool,
    ) -> Self {
        let preferences = prefs_store.load();
        let system_dark = preferences.last_system_dark.unwrap_or(false);
        let recent_vaults = recent_store.list().unwrap_or_default();

        let mut state = Self {
            prefs_store,
            recent_store,
            trash_provider,
            preferences,
            recent_vaults,
            vault: None,
            index: None,
            index_error: None,
            vault_name: String::new(),
            vault_path: String::new(),
            vault_config: VaultConfig::default(),
            tree: Vec::new(),
            expanded_folders: HashSet::new(),
            focused_tree_path: None,
            active_note: None,
            last_synced_hash: None,
            external_conflict: None,
            editor: new_note_editor(""),
            editor_mode: EditorMode::Source,
            save_status: SaveStatus::Saved,
            autosave_due_at: None,
            sidebar_open: true,
            vault_files_expanded: true,
            vault_switcher_open: false,
            theme_dropdown_open: false,
            settings_dropdown_open: None,
            last_saved_at: None,
            inline_action: InlineTreeAction::None,
            context_menu: None,
            active_modal: ActiveModal::None,
            active_properties: Vec::new(),
            active_backlinks: Vec::new(),
            vault_tags: Vec::new(),
            collapsed_tag_nodes: HashSet::new(),
            status_notice: None,
            link_revision: 0,
            error: None,
            system_dark,
            waker: None,
            watcher: None,
            watcher_debounce: DEFAULT_DEBOUNCE,
            image_cache: None,
            loaded_images: HashMap::new(),
        };

        if auto_reopen {
            if let Some(last_path) = state
                .recent_vaults
                .iter()
                .find(|entry| entry.exists)
                .map(|entry| PathBuf::from(&entry.path))
            {
                let _ = state.load_vault_inner(&last_path, false, true);
            }
        }

        state
    }

    pub fn set_waker(&mut self, waker: Waker) {
        self.image_cache = Some(ImageCache::new(waker.clone()));
        self.waker = Some(waker);
        if self.vault.is_some() {
            self.start_watcher_for_active_vault();
        }
        self.preload_active_images();
    }

    pub fn close_vault(&mut self, tx: Option<&mut Tx>) -> bool {
        if !self.flush_save(tx) {
            return false;
        }
        self.watcher = None;
        self.vault = None;
        self.index = None;
        self.index_error = None;
        self.vault_name.clear();
        self.vault_path.clear();
        self.vault_config = VaultConfig::default();
        self.tree.clear();
        self.expanded_folders.clear();
        self.focused_tree_path = None;
        self.active_note = None;
        self.last_synced_hash = None;
        self.external_conflict = None;
        self.editor = new_note_editor("");
        self.editor_mode = EditorMode::Source;
        self.save_status = SaveStatus::Saved;
        self.autosave_due_at = None;
        self.last_saved_at = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.settings_dropdown_open = None;
        self.inline_action = InlineTreeAction::None;
        self.context_menu = None;
        self.active_modal = ActiveModal::None;
        self.active_properties.clear();
        self.active_backlinks.clear();
        self.vault_tags.clear();
        self.collapsed_tag_nodes.clear();
        self.status_notice = None;
        self.loaded_images.clear();
        self.error = None;
        true
    }

    fn start_watcher_for_active_vault(&mut self) {
        self.watcher = None;
        let Some(vault) = &self.vault else {
            return;
        };
        let waker = self.waker.clone();
        match VaultWatcher::start(vault, self.watcher_debounce, move || {
            if let Some(w) = &waker {
                w();
            }
        }) {
            Ok(w) => {
                self.watcher = Some(w);
            }
            Err(e) => {
                self.status_notice = Some(format!("Filesystem watcher unavailable: {e}"));
            }
        }
    }

    pub fn record_system_dark(&mut self, is_dark: bool) {
        self.system_dark = is_dark;
        if self.preferences.last_system_dark != Some(is_dark) {
            self.preferences.last_system_dark = Some(is_dark);
            let _ = self.prefs_store.save(&self.preferences);
        }
    }

    pub fn theme_preference(&self) -> ThemePreference {
        self.preferences.theme
    }

    pub fn zoom_factor(&self) -> f32 {
        (self.preferences.interface_scale as f32 / 100.0).clamp(
            MIN_INTERFACE_SCALE as f32 / 100.0,
            MAX_INTERFACE_SCALE as f32 / 100.0,
        )
    }

    pub fn format_save_status_label(&self) -> String {
        if self.external_conflict.is_some() {
            return "Conflict · autosave paused".to_string();
        }
        match self.save_status {
            SaveStatus::Saved => match self.last_saved_at {
                None => "Saved".to_string(),
                Some(ts) => {
                    let secs = ts.elapsed().as_secs();
                    if secs < 60 {
                        "Saved · just now".to_string()
                    } else if secs < 3600 {
                        format!("Saved · {}m ago", secs / 60)
                    } else {
                        format!("Saved · {}h ago", secs / 3600)
                    }
                }
            },
            other => other.label().to_string(),
        }
    }

    pub fn set_theme_preference(&mut self, pref: ThemePreference, tx: &mut Tx) {
        self.preferences.theme = pref;
        match pref {
            ThemePreference::System => {
                self.preferences.sync_theme_with_os = true;
            }
            ThemePreference::Light => {
                self.preferences.sync_theme_with_os = false;
                self.preferences.theme_id = ThemeId::OpenNotesDefault;
            }
            ThemePreference::Dark => {
                self.preferences.sync_theme_with_os = false;
                self.preferences.theme_id = ThemeId::OpenNotesDark;
            }
        }
        let _ = self.prefs_store.save(&self.preferences);
        tx.set_color_scheme(self.preferences.theme.to_color_scheme());
    }

    pub fn select_theme(&mut self, theme_id: ThemeId, tx: Option<&mut Tx>) {
        self.preferences.theme_id = theme_id;
        self.preferences.sync_theme_with_os = false;
        self.preferences.sync_legacy_theme();
        self.theme_dropdown_open = false;
        let _ = self.prefs_store.save(&self.preferences);
        if let Some(tx) = tx {
            tx.set_color_scheme(self.preferences.theme.to_color_scheme());
        }
    }

    pub fn set_sync_theme_with_os(&mut self, enabled: bool, tx: Option<&mut Tx>) {
        self.preferences.sync_theme_with_os = enabled;
        self.preferences.sync_legacy_theme();
        let _ = self.prefs_store.save(&self.preferences);
        if let Some(tx) = tx {
            tx.set_color_scheme(self.preferences.theme.to_color_scheme());
        }
    }

    pub fn set_accent_color(&mut self, accent: AccentColor) {
        self.preferences.accent_color = accent;
        let _ = self.prefs_store.save(&self.preferences);
    }

    pub fn set_font_family(&mut self, family: AppFontFamily) {
        self.preferences.font_family = family;
        self.settings_dropdown_open = None;
        let _ = self.prefs_store.save(&self.preferences);
    }

    pub fn set_font_size(&mut self, size: u16) {
        self.preferences.font_size = if FONT_SIZE_PRESETS.contains(&size) {
            size
        } else {
            DEFAULT_FONT_SIZE
        };
        self.settings_dropdown_open = None;
        let _ = self.prefs_store.save(&self.preferences);
    }

    pub fn set_interface_scale(&mut self, scale: u16) {
        self.preferences.interface_scale = scale.clamp(MIN_INTERFACE_SCALE, MAX_INTERFACE_SCALE);
        self.settings_dropdown_open = None;
        let _ = self.prefs_store.save(&self.preferences);
    }

    pub fn step_zoom(&mut self, delta: i16) {
        let next = (self.preferences.interface_scale as i16 + delta)
            .clamp(MIN_INTERFACE_SCALE as i16, MAX_INTERFACE_SCALE as i16)
            as u16;
        self.set_interface_scale(next);
    }

    pub fn set_show_breadcrumbs(&mut self, show: bool) {
        self.preferences.show_breadcrumbs = show;
        let _ = self.prefs_store.save(&self.preferences);
    }

    pub fn reset_appearance_defaults(&mut self, tx: Option<&mut Tx>) {
        self.preferences.reset_appearance_defaults();
        self.settings_dropdown_open = None;
        let _ = self.prefs_store.save(&self.preferences);
        if let Some(tx) = tx {
            tx.set_color_scheme(self.preferences.theme.to_color_scheme());
        }
    }

    pub fn cycle_theme(&mut self, tx: &mut Tx) {
        self.set_theme_preference(self.preferences.theme.cycle(), tx);
    }

    pub fn open_vault(&mut self, path: &Path, tx: Option<&mut Tx>) -> bool {
        if !self.flush_save(tx) {
            return false;
        }
        self.load_vault_inner(path, false, false)
    }

    pub fn create_vault(&mut self, path: &Path, tx: Option<&mut Tx>) -> bool {
        if !self.flush_save(tx) {
            return false;
        }
        self.load_vault_inner(path, true, false)
    }

    fn load_vault_inner(&mut self, path: &Path, create: bool, silent_failure: bool) -> bool {
        let vault_res = if create {
            Vault::create(path)
        } else {
            Vault::open(path)
        };
        let vault = match vault_res {
            Ok(v) => v,
            Err(e) => {
                if !silent_failure {
                    self.set_error(e.to_string(), false);
                }
                return false;
            }
        };
        let config = match vault.config() {
            Ok(cfg) => cfg,
            Err(e) => {
                if !silent_failure {
                    self.set_error(e.to_string(), false);
                }
                return false;
            }
        };
        let tree = match vault.list_tree() {
            Ok(t) => t,
            Err(e) => {
                if !silent_failure {
                    self.set_error(e.to_string(), false);
                }
                return false;
            }
        };

        let info = vault.info();
        if let Ok(updated) = self.recent_store.record_open(vault.root()) {
            self.recent_vaults = updated;
        }

        self.watcher = None;
        self.vault_name = info.name;
        self.vault_path = info.path;
        self.vault_config = config;
        self.tree = tree;
        self.open_index_for_vault(&vault);
        self.vault = Some(vault);
        self.start_watcher_for_active_vault();
        self.expanded_folders.clear();
        self.focused_tree_path = self.visible_rows().first().map(|r| r.relative_path.clone());
        self.active_note = None;
        self.last_synced_hash = None;
        self.external_conflict = None;
        self.editor = new_note_editor("");
        self.editor_mode = EditorMode::Source;
        self.save_status = SaveStatus::Saved;
        self.autosave_due_at = None;
        self.last_saved_at = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.settings_dropdown_open = None;
        self.inline_action = InlineTreeAction::None;
        self.context_menu = None;
        self.active_modal = ActiveModal::None;
        self.collapsed_tag_nodes.clear();
        self.status_notice = None;
        self.loaded_images.clear();
        self.error = None;
        self.refresh_inspector_data();
        true
    }

    pub fn remove_recent_vault(&mut self, path: &str) {
        match self.recent_store.remove(Path::new(path)) {
            Ok(updated) => {
                self.recent_vaults = updated;
            }
            Err(e) => {
                self.set_error(e.to_string(), false);
            }
        }
    }

    pub fn refresh_tree(&mut self) {
        if let Some(vault) = &self.vault {
            if let Ok(tree) = vault.list_tree() {
                self.tree = tree;
                if let Some(focused) = &self.focused_tree_path {
                    if find_entry(&self.tree, focused).is_none() {
                        self.focused_tree_path =
                            self.visible_rows().first().map(|r| r.relative_path.clone());
                    }
                } else {
                    self.focused_tree_path =
                        self.visible_rows().first().map(|r| r.relative_path.clone());
                }
            }
        }
    }

    pub fn visible_rows(&self) -> Vec<VisibleTreeRow> {
        let mut out = Vec::new();
        collect_visible_rows(&self.tree, &self.expanded_folders, 0, None, &mut out);
        out
    }

    pub fn effective_focused_path(&self) -> Option<String> {
        if let Some(p) = &self.focused_tree_path {
            if find_entry(&self.tree, p).is_some() {
                return Some(p.clone());
            }
        }
        if let Some(note) = &self.active_note {
            if find_entry(&self.tree, &note.relative_path).is_some() {
                return Some(note.relative_path.clone());
            }
        }
        self.visible_rows().first().map(|r| r.relative_path.clone())
    }

    pub fn toggle_folder(&mut self, relative_path: &str) {
        if !self.expanded_folders.remove(relative_path) {
            self.expanded_folders.insert(relative_path.to_string());
        }
        self.focused_tree_path = Some(relative_path.to_string());
    }

    pub fn expand_ancestors(&mut self, relative_path: &str) {
        let mut parts: Vec<&str> = relative_path.split('/').collect();
        let _ = parts.pop();
        let mut acc = String::new();
        for part in parts {
            if !acc.is_empty() {
                acc.push('/');
            }
            acc.push_str(part);
            self.expanded_folders.insert(acc.clone());
        }
    }

    pub fn select_note(&mut self, relative_path: &str, tx: Option<&mut Tx>) -> bool {
        if self
            .active_note
            .as_ref()
            .is_some_and(|n| n.relative_path == relative_path)
        {
            self.focused_tree_path = Some(relative_path.to_string());
            return true;
        }
        if !self.flush_save(tx) {
            return false;
        }
        let Some(vault) = &self.vault else {
            return false;
        };
        match vault.read_note(relative_path) {
            Ok(doc) => {
                let (lf_text, uses_crlf) = split_crlf(&doc.content);
                let synced_hash = hash_bytes(doc.content.as_bytes());
                self.editor = new_note_editor(&lf_text);
                self.editor_mode = EditorMode::Source;
                self.save_status = SaveStatus::Saved;
                self.autosave_due_at = None;
                self.last_saved_at = Some(Instant::now());
                self.theme_dropdown_open = false;
                self.last_synced_hash = Some(synced_hash);
                self.external_conflict = None;
                self.active_note = Some(ActiveNote {
                    relative_path: doc.relative_path.clone(),
                    name: doc.name,
                    uses_crlf,
                    last_saved_content: doc.content,
                });
                self.focused_tree_path = Some(doc.relative_path.clone());
                self.expand_ancestors(&doc.relative_path);
                self.loaded_images.clear();
                self.preload_active_images();
                self.status_notice = None;
                self.error = None;
                self.refresh_inspector_data();
                true
            }
            Err(e) => {
                self.set_error(e.to_string(), false);
                false
            }
        }
    }

    pub fn on_editor_changed(&mut self, tx: &mut Tx) {
        if self.active_note.is_none() {
            return;
        }
        self.save_status = SaveStatus::Unsaved;
        self.status_notice = None;
        self.link_revision = self.link_revision.wrapping_add(1);
        self.schedule_autosave(tx);
    }

    pub fn schedule_autosave(&mut self, tx: &mut Tx) {
        if self.external_conflict.is_some() {
            self.autosave_due_at = None;
            tx.cancel_wake(AUTOSAVE_WAKE);
            return;
        }
        self.autosave_due_at = Some(tx.clock() + AUTOSAVE_DELAY_SECS);
        tx.wake_after_key(AUTOSAVE_WAKE, AUTOSAVE_DELAY);
    }

    pub fn poll(&mut self, now_s: f64, tx: &mut Tx) -> bool {
        let mut changed = self.process_watcher_events(Some(tx));
        if self.external_conflict.is_none() {
            if let Some(due) = self.autosave_due_at {
                if now_s >= due {
                    self.flush_save(Some(tx));
                    changed = true;
                }
            }
        }
        changed
    }

    /// Drains any queued filesystem watcher batches and reconciles the Index, tree,
    /// Inspector, attachments, and active Note state. Returns `true` if any batch was processed.
    pub fn process_watcher_events(&mut self, tx: Option<&mut Tx>) -> bool {
        let Some(batch) = self.watcher.as_ref().and_then(VaultWatcher::drain_merged) else {
            return false;
        };
        self.apply_watcher_batch(batch, tx);
        true
    }

    fn apply_watcher_batch(&mut self, batch: VaultChangeBatch, tx: Option<&mut Tx>) {
        if batch.is_empty() {
            return;
        }

        // 1. Reconcile SQLite Index incrementally (or via fallback scan).
        if let (Some(vault), Some(index)) = (&self.vault, &mut self.index) {
            match apply_change_batch(vault, index, &batch) {
                Ok(_) => self.index_error = None,
                Err(e) => {
                    self.record_index_error(e);
                }
            }
        }

        // 2. Refresh file tree if structure changed.
        if batch.tree_changed || batch.needs_full_rescan {
            self.refresh_tree();
        }

        // 3. Reconcile the currently open Note (auto-reload, rename-follow, delete-close, or conflict).
        self.reconcile_active_note_with_batch(&batch, tx);

        // 4. Reload active images when attachments changed.
        if batch.attachments_changed || batch.needs_full_rescan {
            self.loaded_images.clear();
            self.preload_active_images();
        }

        // 5. Refresh Inspector data and live Quick Switcher results.
        self.refresh_inspector_data();
        if matches!(self.active_modal, ActiveModal::QuickSwitcher { .. }) {
            self.update_quick_switcher_query();
        }
    }

    fn reconcile_active_note_with_batch(&mut self, batch: &VaultChangeBatch, tx: Option<&mut Tx>) {
        let (Some(vault), Some(active)) = (self.vault.clone(), self.active_note.clone()) else {
            return;
        };

        let active_rel = active.relative_path.clone();
        let local_serialized = restore_line_endings(&self.editor.text, active.uses_crlf);
        let local_hash = hash_bytes(local_serialized.as_bytes());
        let has_unsaved_edits = match self.last_synced_hash {
            Some(synced) => local_hash != synced,
            None => self.save_status != SaveStatus::Saved,
        };

        // Follow clean external rename pairs seamlessly.
        if !has_unsaved_edits && self.external_conflict.is_none() {
            if let Some((_, new_rel)) = batch
                .renamed_notes
                .iter()
                .find(|(from, _)| from == &active_rel)
            {
                if let Ok(doc) = vault.read_note(new_rel) {
                    let disk_hash = hash_bytes(doc.content.as_bytes());
                    let new_path = doc.relative_path.clone();
                    if Some(disk_hash) != self.last_synced_hash {
                        self.apply_reloaded_doc(doc, tx);
                    } else if let Some(active_mut) = self.active_note.as_mut() {
                        active_mut.relative_path = new_path.clone();
                        active_mut.name = doc.name;
                        self.last_synced_hash = Some(disk_hash);
                        self.save_status = SaveStatus::Saved;
                        self.external_conflict = None;
                        self.loaded_images.clear();
                        self.preload_active_images();
                    }
                    self.focused_tree_path = Some(new_path.clone());
                    self.expand_ancestors(&new_path);
                    return;
                }
            }
        }

        let affected = batch.needs_full_rescan
            || batch.upserted_notes.iter().any(|p| p == &active_rel)
            || batch.removed_notes.iter().any(|p| p == &active_rel);
        if !affected {
            return;
        }

        match vault.read_note(&active_rel) {
            Ok(doc) => {
                let disk_hash = hash_bytes(doc.content.as_bytes());

                // Self-write echo or unchanged disk bytes.
                if self.last_synced_hash == Some(disk_hash) && self.external_conflict.is_none() {
                    return;
                }

                // External content now matches our local buffer byte-for-byte.
                if local_hash == disk_hash {
                    self.mark_synced_with_disk(doc.content, disk_hash, tx);
                    return;
                }

                if !has_unsaved_edits {
                    // Clean open Note: auto-reload from disk preserving CRLF/LF.
                    self.apply_reloaded_doc(doc, tx);
                } else {
                    // Dirty open Note: pause autosave immediately and surface conflict banner.
                    self.pause_autosave_for_conflict(ExternalConflict::ModifiedOnDisk, tx);
                }
            }
            Err(CoreError::NoteNotFound(_)) => {
                if !has_unsaved_edits {
                    let removed_name = active.name;
                    self.clear_active_note(tx);
                    self.status_notice = Some(format!("\"{removed_name}\" was removed on disk"));
                } else {
                    self.pause_autosave_for_conflict(ExternalConflict::DeletedOnDisk, tx);
                }
            }
            Err(_) => {
                // Transient read failure (e.g. non-UTF-8 or lock mid-write); keep state intact.
            }
        }
    }

    fn pause_autosave_for_conflict(&mut self, conflict: ExternalConflict, tx: Option<&mut Tx>) {
        self.autosave_due_at = None;
        if let Some(tx) = tx {
            tx.cancel_wake(AUTOSAVE_WAKE);
        }
        self.external_conflict = Some(conflict);
    }

    fn mark_synced_with_disk(
        &mut self,
        disk_content: String,
        disk_hash: [u8; 32],
        tx: Option<&mut Tx>,
    ) {
        if let Some(active_mut) = self.active_note.as_mut() {
            active_mut.last_saved_content = disk_content;
        }
        self.last_synced_hash = Some(disk_hash);
        self.save_status = SaveStatus::Saved;
        self.autosave_due_at = None;
        self.external_conflict = None;
        self.last_saved_at = Some(Instant::now());
        if let Some(tx) = tx {
            tx.cancel_wake(AUTOSAVE_WAKE);
        }
        if self.error.as_ref().is_some_and(|e| e.can_retry_save) {
            self.error = None;
        }
    }

    fn apply_reloaded_doc(&mut self, doc: NoteDocument, tx: Option<&mut Tx>) {
        let disk_hash = hash_bytes(doc.content.as_bytes());
        let (lf_text, uses_crlf) = split_crlf(&doc.content);
        let prev_anchor = clamp_char_boundary(&lf_text, self.editor.anchor);
        let prev_focus = clamp_char_boundary(&lf_text, self.editor.focus);
        self.editor = new_note_editor(&lf_text);
        self.editor.set_selection(prev_anchor, prev_focus);
        self.save_status = SaveStatus::Saved;
        self.autosave_due_at = None;
        self.last_synced_hash = Some(disk_hash);
        self.external_conflict = None;
        self.active_note = Some(ActiveNote {
            relative_path: doc.relative_path,
            name: doc.name,
            uses_crlf,
            last_saved_content: doc.content,
        });
        if let Some(tx) = tx {
            tx.cancel_wake(AUTOSAVE_WAKE);
        }
        self.loaded_images.clear();
        self.preload_active_images();
    }

    fn clear_active_note(&mut self, tx: Option<&mut Tx>) {
        self.active_note = None;
        self.last_synced_hash = None;
        self.external_conflict = None;
        self.editor = new_note_editor("");
        self.editor_mode = EditorMode::Source;
        self.save_status = SaveStatus::Saved;
        self.autosave_due_at = None;
        self.last_saved_at = None;
        if let Some(tx) = tx {
            tx.cancel_wake(AUTOSAVE_WAKE);
        }
        self.loaded_images.clear();
    }

    pub fn resolve_conflict_reload(&mut self, tx: Option<&mut Tx>) {
        let (Some(vault), Some(active)) = (self.vault.clone(), self.active_note.clone()) else {
            return;
        };
        match vault.read_note(&active.relative_path) {
            Ok(doc) => {
                self.apply_reloaded_doc(doc, tx);
                self.last_saved_at = Some(Instant::now());
                if self.error.as_ref().is_some_and(|e| e.can_retry_save) {
                    self.error = None;
                }
                self.refresh_inspector_data();
            }
            Err(CoreError::NoteNotFound(_)) => {
                self.external_conflict = Some(ExternalConflict::DeletedOnDisk);
            }
            Err(e) => {
                self.set_error(e.to_string(), false);
            }
        }
    }

    pub fn resolve_conflict_keep_local(&mut self, tx: Option<&mut Tx>) {
        let (Some(vault), Some(active)) = (self.vault.clone(), self.active_note.clone()) else {
            return;
        };
        let disk_content = restore_line_endings(&self.editor.text, active.uses_crlf);
        match vault.write_note_creating_parents(&active.relative_path, &disk_content) {
            Ok(()) => {
                let synced_hash = hash_bytes(disk_content.as_bytes());
                self.mark_synced_with_disk(disk_content, synced_hash, tx);
                self.refresh_tree();
                self.preload_active_images();
                self.index_upsert(&active.relative_path);
                self.refresh_inspector_data();
            }
            Err(e) => {
                self.set_error(e.to_string(), false);
            }
        }
    }

    pub fn resolve_conflict_discard_close(&mut self, tx: Option<&mut Tx>) {
        self.clear_active_note(tx);
        self.refresh_tree();
        self.refresh_inspector_data();
    }

    pub fn flush_save(&mut self, mut tx: Option<&mut Tx>) -> bool {
        // Reconcile any queued external watcher events before attempting a disk write.
        let _ = self.process_watcher_events(tx.as_deref_mut());

        if self.external_conflict.is_some() {
            self.autosave_due_at = None;
            if let Some(tx) = tx {
                tx.cancel_wake(AUTOSAVE_WAKE);
            }
            return false;
        }

        let Some(note) = self.active_note.as_ref() else {
            self.autosave_due_at = None;
            if let Some(tx) = tx {
                tx.cancel_wake(AUTOSAVE_WAKE);
            }
            return true;
        };

        let disk_content = restore_line_endings(&self.editor.text, note.uses_crlf);
        if disk_content == note.last_saved_content && self.save_status != SaveStatus::Error {
            self.save_status = SaveStatus::Saved;
            self.autosave_due_at = None;
            if let Some(tx) = tx {
                tx.cancel_wake(AUTOSAVE_WAKE);
            }
            return true;
        }

        let Some(vault) = &self.vault else {
            return false;
        };

        let rel = note.relative_path.clone();

        // Synchronous pre-write hash guard: even if an external mutation happened inside the
        // watcher debounce window right before autosave, Ctrl/Cmd+S, or a retry after a transient
        // save error, never silently overwrite divergent disk content.
        if let Some(expected_hash) = self.last_synced_hash {
            match vault.read_note(&rel) {
                Ok(doc) => {
                    let disk_hash = hash_bytes(doc.content.as_bytes());
                    if disk_hash != expected_hash {
                        if hash_bytes(disk_content.as_bytes()) == disk_hash {
                            self.mark_synced_with_disk(doc.content, disk_hash, tx);
                            return true;
                        }
                        self.pause_autosave_for_conflict(ExternalConflict::ModifiedOnDisk, tx);
                        return false;
                    }
                }
                Err(CoreError::NoteNotFound(_)) => {
                    // Only allow proceeding on missing file when retrying from SaveStatus::Error
                    // (e.g. after recovering an unwritable path) or when a non-file entry sits at
                    // that path so write_note surfaces a retryable I/O error.
                    if self.save_status != SaveStatus::Error && !vault.root().join(&rel).exists() {
                        self.pause_autosave_for_conflict(ExternalConflict::DeletedOnDisk, tx);
                        return false;
                    }
                }
                Err(_) => {}
            }
        }

        self.save_status = SaveStatus::Saving;
        match vault.write_note(&rel, &disk_content) {
            Ok(()) => {
                let synced_hash = hash_bytes(disk_content.as_bytes());
                if let Some(active) = self.active_note.as_mut() {
                    active.last_saved_content = disk_content;
                }
                self.last_synced_hash = Some(synced_hash);
                self.save_status = SaveStatus::Saved;
                self.autosave_due_at = None;
                self.last_saved_at = Some(Instant::now());
                if let Some(tx) = tx {
                    tx.cancel_wake(AUTOSAVE_WAKE);
                }
                if self.error.as_ref().is_some_and(|e| e.can_retry_save) {
                    self.error = None;
                }
                self.preload_active_images();
                self.index_upsert(&rel);
                self.refresh_inspector_data();
                true
            }
            Err(e) => {
                self.save_status = SaveStatus::Error;
                self.autosave_due_at = None;
                if let Some(tx) = tx {
                    tx.cancel_wake(AUTOSAVE_WAKE);
                }
                self.set_error(e.to_string(), true);
                false
            }
        }
    }

    pub fn toggle_editor_mode(&mut self) {
        if self.active_note.is_none() {
            return;
        }
        self.editor_mode = match self.editor_mode {
            EditorMode::Source | EditorMode::Split => {
                self.preload_active_images();
                EditorMode::Preview
            }
            EditorMode::Preview => EditorMode::Source,
        };
    }

    pub fn set_editor_mode(&mut self, mode: EditorMode) {
        if self.active_note.is_none() {
            return;
        }
        self.editor_mode = mode;
        if matches!(mode, EditorMode::Preview | EditorMode::Split) {
            self.preload_active_images();
        }
    }

    pub fn apply_format_action(&mut self, action: FormatAction, tx: Option<&mut Tx>) {
        if self.active_note.is_none() || self.editor_mode == EditorMode::Preview {
            return;
        }
        let (updated, sel_start, sel_end) = apply_markdown_format(
            &self.editor.text,
            self.editor.anchor,
            self.editor.focus,
            action,
        );
        self.editor.replace_text_recorded(&updated);
        self.editor.set_selection(sel_start, sel_end);
        if let Some(tx) = tx {
            self.on_editor_changed(tx);
            tx.focus("note-editor", true);
        } else {
            self.save_status = SaveStatus::Unsaved;
        }
    }

    pub fn toggle_task_at(&mut self, marker_offset: usize, checked: bool) {
        let Some(updated) = toggle_task_checkbox(&self.editor.text, marker_offset, checked) else {
            return;
        };
        let prev_anchor = self.editor.anchor.min(updated.len());
        let prev_focus = self.editor.focus.min(updated.len());
        self.editor.replace_text_recorded(&updated);
        self.editor.set_selection(prev_anchor, prev_focus);
        self.save_status = SaveStatus::Unsaved;
        self.flush_save(None);
    }

    pub fn start_create_note(&mut self, parent: Option<String>, tx: Option<&mut Tx>) {
        self.sidebar_open = true;
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.inline_action = InlineTreeAction::CreateNote {
            parent,
            input: TextEdit::new(""),
            error: None,
        };
        if let Some(tx) = tx {
            tx.focus_when_shown("inline-tree-input", true);
        }
    }

    pub fn start_create_folder(&mut self, parent: Option<String>, tx: Option<&mut Tx>) {
        self.sidebar_open = true;
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.inline_action = InlineTreeAction::CreateFolder {
            parent,
            input: TextEdit::new(""),
            error: None,
        };
        if let Some(tx) = tx {
            tx.focus_when_shown("inline-tree-input", true);
        }
    }

    pub fn start_rename(&mut self, target_path: &str, tx: Option<&mut Tx>) {
        let Some(entry) = find_entry(&self.tree, target_path) else {
            return;
        };
        let (kind, display_name) = match entry {
            TreeEntry::Folder { name, .. } => (EntryKind::Folder, name.clone()),
            TreeEntry::Note { name, .. } => (
                EntryKind::Note,
                name.strip_suffix(".md").unwrap_or(name).to_string(),
            ),
        };
        let mut input = TextEdit::new(&display_name);
        input.set_selection(0, input.text.len());
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.inline_action = InlineTreeAction::Rename {
            target_path: target_path.to_string(),
            kind,
            input,
            error: None,
        };
        if let Some(tx) = tx {
            tx.focus_when_shown("inline-tree-input", true);
        }
    }

    pub fn commit_inline_action(&mut self, tx: Option<&mut Tx>) {
        let mut tx_opt = tx;
        match &self.inline_action {
            InlineTreeAction::None => {}
            InlineTreeAction::CreateNote { parent, input, .. } => {
                let raw_name = input.text.trim().to_string();
                let parent_clone = parent.clone();
                if !self.flush_save(tx_opt.as_deref_mut()) {
                    return;
                }
                let created = match &self.vault {
                    Some(v) => v.create_note_in(parent_clone.as_deref(), &raw_name),
                    None => return,
                };
                match created {
                    Ok(doc) => {
                        if let Some(p) = &parent_clone {
                            self.expanded_folders.insert(p.clone());
                        }
                        self.inline_action = InlineTreeAction::None;
                        self.refresh_tree();
                        let (lf_text, uses_crlf) = split_crlf(&doc.content);
                        let synced_hash = hash_bytes(doc.content.as_bytes());
                        self.editor = new_note_editor(&lf_text);
                        self.editor_mode = EditorMode::Source;
                        self.save_status = SaveStatus::Saved;
                        self.autosave_due_at = None;
                        self.last_saved_at = Some(Instant::now());
                        self.last_synced_hash = Some(synced_hash);
                        self.external_conflict = None;
                        self.active_note = Some(ActiveNote {
                            relative_path: doc.relative_path.clone(),
                            name: doc.name,
                            uses_crlf,
                            last_saved_content: doc.content,
                        });
                        let created_path = doc.relative_path;
                        self.focused_tree_path = Some(created_path.clone());
                        self.index_upsert(&created_path);
                        self.loaded_images.clear();
                        self.status_notice = None;
                        self.error = None;
                        self.refresh_inspector_data();
                        if let Some(tx) = tx_opt {
                            tx.focus_when_shown("note-editor", true);
                        }
                    }
                    Err(e) => {
                        if let InlineTreeAction::CreateNote { error, .. } = &mut self.inline_action
                        {
                            *error = Some(e.to_string());
                        }
                    }
                }
            }
            InlineTreeAction::CreateFolder { parent, input, .. } => {
                let raw_name = input.text.trim().to_string();
                let parent_clone = parent.clone();
                let created = match &self.vault {
                    Some(v) => v.create_folder(parent_clone.as_deref(), &raw_name),
                    None => return,
                };
                match created {
                    Ok(loc) => {
                        if let Some(p) = &parent_clone {
                            self.expanded_folders.insert(p.clone());
                        }
                        self.expanded_folders.insert(loc.relative_path.clone());
                        self.inline_action = InlineTreeAction::None;
                        self.refresh_tree();
                        self.focused_tree_path = Some(loc.relative_path.clone());
                        self.error = None;
                        if let Some(tx) = tx_opt {
                            tx.focus_when_shown(format!("tree-row-{}", loc.relative_path), true);
                        }
                    }
                    Err(e) => {
                        if let InlineTreeAction::CreateFolder { error, .. } =
                            &mut self.inline_action
                        {
                            *error = Some(e.to_string());
                        }
                    }
                }
            }
            InlineTreeAction::Rename {
                target_path, input, ..
            } => {
                let old_path = target_path.clone();
                let new_name = input.text.trim().to_string();

                // Always flush any unsaved edits in the active Note before link rewriting runs.
                if !self.flush_save(tx_opt.as_deref_mut()) {
                    return;
                }

                let renamed = match &self.vault {
                    Some(v) => {
                        rename_entry_with_rewrites(v, self.index.as_mut(), &old_path, &new_name)
                    }
                    None => return,
                };
                match renamed {
                    Ok(outcome) => {
                        let new_path = outcome.location.relative_path.clone();
                        self.inline_action = InlineTreeAction::None;
                        self.apply_rewrite_outcome(&old_path, outcome);
                        if let Some(tx) = tx_opt {
                            tx.focus_when_shown(format!("tree-row-{new_path}"), true);
                        }
                    }
                    Err(e) => {
                        if let InlineTreeAction::Rename { error, .. } = &mut self.inline_action {
                            *error = Some(e.to_string());
                        }
                    }
                }
            }
        }
    }

    pub fn open_move_modal(&mut self, target_path: &str) {
        let Some(entry) = find_entry(&self.tree, target_path) else {
            return;
        };
        let (kind, name) = match entry {
            TreeEntry::Folder { name, .. } => (EntryKind::Folder, name.clone()),
            TreeEntry::Note { name, .. } => (EntryKind::Note, name.clone()),
        };
        let destinations = self.valid_move_destinations(target_path, kind);
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.active_modal = ActiveModal::MoveEntry {
            target_path: target_path.to_string(),
            target_name: name,
            destinations,
            selected_index: 0,
            error: None,
        };
    }

    pub fn valid_move_destinations(
        &self,
        target_path: &str,
        kind: EntryKind,
    ) -> Vec<MoveDestination> {
        let current_parent = parent_of(target_path);
        let mut out = Vec::new();
        if current_parent.is_some() {
            out.push(MoveDestination {
                folder_path: None,
                label: "Vault root (/)".to_string(),
            });
        }
        let mut folders = Vec::new();
        collect_folder_paths(&self.tree, &mut folders);
        let descendant_prefix = format!("{target_path}/");
        for folder in folders {
            if current_parent.as_deref() == Some(folder.as_str()) {
                continue;
            }
            if folder == target_path {
                continue;
            }
            if kind == EntryKind::Folder && folder.starts_with(&descendant_prefix) {
                continue;
            }
            out.push(MoveDestination {
                label: format!("{folder}/"),
                folder_path: Some(folder),
            });
        }
        out
    }

    pub fn confirm_move(&mut self, tx: Option<&mut Tx>) {
        let (target_path, dest_folder) = match &self.active_modal {
            ActiveModal::MoveEntry {
                target_path,
                destinations,
                selected_index,
                ..
            } => {
                let Some(dest) = destinations.get(*selected_index) else {
                    return;
                };
                (target_path.clone(), dest.folder_path.clone())
            }
            _ => return,
        };

        // Always flush any unsaved edits in the active Note before link rewriting runs.
        if !self.flush_save(tx) {
            return;
        }

        let moved = match &self.vault {
            Some(v) => move_entry_with_rewrites(
                v,
                self.index.as_mut(),
                &target_path,
                dest_folder.as_deref(),
            ),
            None => return,
        };
        match moved {
            Ok(outcome) => {
                if let Some(dest) = &dest_folder {
                    self.expanded_folders.insert(dest.clone());
                }
                self.active_modal = ActiveModal::None;
                self.apply_rewrite_outcome(&target_path, outcome);
            }
            Err(e) => {
                if let ActiveModal::MoveEntry { error, .. } = &mut self.active_modal {
                    *error = Some(e.to_string());
                }
            }
        }
    }

    pub fn open_delete_modal(&mut self, target_path: &str) {
        let Some(entry) = find_entry(&self.tree, target_path) else {
            return;
        };
        let (kind, name, descendant_count) = match entry {
            TreeEntry::Folder { name, children, .. } => (
                EntryKind::Folder,
                name.clone(),
                count_all_children(children),
            ),
            TreeEntry::Note { name, .. } => (EntryKind::Note, name.clone(), 0),
        };
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.active_modal = ActiveModal::DeleteConfirm {
            target_path: target_path.to_string(),
            target_name: name,
            kind,
            descendant_count,
            trash_unavailable: false,
            error: None,
        };
    }

    pub fn confirm_delete(&mut self, permanent: bool, tx: Option<&mut Tx>) {
        let (target_path, target_kind) = match &self.active_modal {
            ActiveModal::DeleteConfirm {
                target_path, kind, ..
            } => (target_path.clone(), *kind),
            _ => return,
        };
        let res = match &self.vault {
            Some(v) => {
                v.delete_entry_with_trash(&target_path, permanent, self.trash_provider.as_ref())
            }
            None => return,
        };
        match res {
            Ok(()) => {
                let affects_active = self
                    .active_note
                    .as_ref()
                    .is_some_and(|n| path_affected(&n.relative_path, &target_path));
                if affects_active {
                    self.clear_active_note(tx);
                }
                self.expanded_folders
                    .retain(|p| !path_affected(p, &target_path));
                self.active_modal = ActiveModal::None;
                self.refresh_tree();
                if target_kind == EntryKind::Note {
                    self.index_remove(&target_path);
                } else {
                    self.index_scan();
                }
                self.status_notice = None;
                self.error = None;
                self.refresh_inspector_data();
            }
            Err(CoreError::TrashUnavailable(msg)) if !permanent => {
                if let ActiveModal::DeleteConfirm {
                    trash_unavailable,
                    error,
                    ..
                } = &mut self.active_modal
                {
                    *trash_unavailable = true;
                    *error = Some(msg);
                }
            }
            Err(e) => {
                if let ActiveModal::DeleteConfirm { error, .. } = &mut self.active_modal {
                    *error = Some(e.to_string());
                }
            }
        }
    }

    pub fn open_settings(&mut self, tab: SettingsTab) {
        let initial_attachments = if self.vault.is_some() {
            self.vault_config.attachments_folder.clone()
        } else {
            String::new()
        };
        let mut input = TextEdit::new(&initial_attachments);
        input.set_selection(input.text.len(), input.text.len());
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.settings_dropdown_open = None;
        self.active_modal = ActiveModal::Settings {
            tab,
            attachments_input: Box::new(input),
            error: None,
        };
    }

    pub fn open_vault_settings(&mut self) {
        if self.vault.is_none() {
            return;
        }
        self.open_settings(SettingsTab::VaultsAndSync);
    }

    pub fn open_sync_notice(&mut self) {
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.settings_dropdown_open = None;
        self.active_modal = ActiveModal::SyncComingSoon;
    }

    pub fn save_vault_settings(&mut self) {
        let raw_folder = match &self.active_modal {
            ActiveModal::Settings {
                attachments_input, ..
            } => attachments_input.text.clone(),
            _ => return,
        };
        let Some(vault) = &self.vault else {
            return;
        };
        match vault.update_attachments_folder(&raw_folder) {
            Ok(updated) => {
                self.vault_config = updated;
                self.active_modal = ActiveModal::None;
                self.settings_dropdown_open = None;
                self.refresh_tree();
                self.index_scan();
                self.error = None;
                self.refresh_inspector_data();
            }
            Err(e) => {
                if let ActiveModal::Settings { error, .. } = &mut self.active_modal {
                    *error = Some(e.to_string());
                }
            }
        }
    }

    pub fn open_shortcuts_help(&mut self) {
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.active_modal = ActiveModal::ShortcutsHelp;
    }

    fn record_index_error(&mut self, err: impl std::fmt::Display) -> String {
        let msg = format!("Search index unavailable: {err}");
        self.index_error = Some(msg.clone());
        msg
    }

    fn open_index_for_vault(&mut self, vault: &Vault) {
        self.index = None;
        match VaultIndex::open(vault).and_then(|mut idx| idx.scan(vault).map(|_| idx)) {
            Ok(idx) => {
                self.index = Some(idx);
                self.index_error = None;
            }
            Err(e) => {
                self.record_index_error(e);
            }
        }
    }

    fn index_upsert(&mut self, relative_path: &str) {
        let (Some(vault), Some(index)) = (&self.vault, &mut self.index) else {
            return;
        };
        match index.upsert_note(vault, relative_path) {
            Ok(_) => self.index_error = None,
            Err(e) => {
                self.record_index_error(e);
            }
        }
    }

    fn index_remove(&mut self, relative_path: &str) {
        let Some(index) = &mut self.index else {
            return;
        };
        match index.remove_note(relative_path) {
            Ok(()) => self.index_error = None,
            Err(e) => {
                self.record_index_error(e);
            }
        }
    }

    fn index_scan(&mut self) {
        let (Some(vault), Some(index)) = (&self.vault, &mut self.index) else {
            return;
        };
        match index.scan(vault) {
            Ok(_) => self.index_error = None,
            Err(e) => {
                self.record_index_error(e);
            }
        }
    }

    pub fn rebuild_index(&mut self) {
        let Some(vault) = self.vault.clone() else {
            return;
        };
        let result = match &mut self.index {
            Some(idx) => idx.rebuild(&vault).map(|_| None),
            None => {
                VaultIndex::open(&vault).and_then(|mut idx| idx.rebuild(&vault).map(|_| Some(idx)))
            }
        };
        match result {
            Ok(Some(new_idx)) => {
                self.index = Some(new_idx);
                self.index_error = None;
                self.refresh_inspector_data();
            }
            Ok(None) => {
                self.index_error = None;
                self.refresh_inspector_data();
            }
            Err(e) => {
                let msg = self.record_index_error(e);
                self.set_error(msg, false);
            }
        }
    }

    pub fn toggle_quick_switcher(&mut self, tx: Option<&mut Tx>) {
        if matches!(self.active_modal, ActiveModal::QuickSwitcher { .. }) {
            self.dismiss_overlay_with_focus(tx);
        } else {
            self.open_quick_switcher(tx);
        }
    }

    pub fn open_quick_switcher(&mut self, tx: Option<&mut Tx>) {
        self.open_quick_switcher_with_query("", tx);
    }

    pub fn open_quick_switcher_with_query(&mut self, initial_query: &str, tx: Option<&mut Tx>) {
        if self.vault.is_none() {
            return;
        }
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.inline_action = InlineTreeAction::None;
        let results = self.search_index_query(initial_query);
        let mut query_edit = TextEdit::new(initial_query);
        let end = query_edit.text.len();
        query_edit.set_selection(end, end);
        self.active_modal = ActiveModal::QuickSwitcher {
            query: Box::new(query_edit),
            results,
            selected_index: 0,
        };
        if let Some(tx) = tx {
            tx.focus_when_shown("input-quick-switcher", true);
        }
    }

    pub fn toggle_inspector(&mut self) {
        self.preferences.inspector_open = !self.preferences.inspector_open;
        let _ = self.prefs_store.save(&self.preferences);
        if self.preferences.inspector_open {
            self.refresh_inspector_data();
        }
    }

    pub fn toggle_tag_node(&mut self, full_tag: &str) {
        if !self.collapsed_tag_nodes.remove(full_tag) {
            self.collapsed_tag_nodes.insert(full_tag.to_string());
        }
    }

    pub fn refresh_inspector_data(&mut self) {
        self.link_revision = self.link_revision.wrapping_add(1);
        let Some(index) = &self.index else {
            self.active_properties.clear();
            self.active_backlinks.clear();
            self.vault_tags.clear();
            return;
        };

        self.vault_tags = index.list_tag_tree().unwrap_or_default();
        if let Some(active) = &self.active_note {
            self.active_properties = index
                .get_note_properties(&active.relative_path)
                .unwrap_or_default();
            self.active_backlinks = index
                .get_backlinks(&active.relative_path)
                .unwrap_or_default();
        } else {
            self.active_properties.clear();
            self.active_backlinks.clear();
        }
    }

    pub fn compute_preview_link_map(&self) -> HashMap<String, PreviewLinkInfo> {
        let mut map = HashMap::new();
        let (Some(vault), Some(active)) = (&self.vault, &self.active_note) else {
            return map;
        };
        let source_path = &active.relative_path;

        for link in extract_links(&self.editor.text) {
            if link.kind == LinkKind::Wikilink {
                let target_with_heading = match &link.heading {
                    Some(h) => format!("{}#{h}", link.raw_target),
                    None => link.raw_target.clone(),
                };
                let url_key = format!("{WIKILINK_URL_PREFIX}{target_with_heading}");
                let input = LinkTargetInput::Wikilink(target_with_heading);
                if let Some(info) = self.build_preview_link_info(vault, source_path, &input) {
                    map.insert(url_key, info);
                }
            }
        }

        for span in extract_relative_markdown_targets(&self.editor.text) {
            if span.is_image || !is_markdown_note_href(&span.decoded_path) {
                continue;
            }
            let input = LinkTargetInput::MarkdownHref(span.raw_href.clone());
            if let Some(info) = self.build_preview_link_info(vault, source_path, &input) {
                map.insert(span.raw_href, info);
            }
        }

        map
    }

    fn build_preview_link_info(
        &self,
        vault: &Vault,
        source_path: &str,
        input: &LinkTargetInput,
    ) -> Option<PreviewLinkInfo> {
        let resolution = match &self.index {
            Some(idx) => idx.resolve_link_action(vault, source_path, input),
            None => resolve_link_action_without_index(vault, source_path, input),
        };
        match resolution {
            LinkResolution::OpenExisting(path) => Some(PreviewLinkInfo {
                is_resolved: true,
                tooltip: path,
            }),
            LinkResolution::CreateNote(path) => Some(PreviewLinkInfo {
                is_resolved: false,
                tooltip: format!("Create Note: {path}"),
            }),
            LinkResolution::OpenExternal(url) => Some(PreviewLinkInfo {
                is_resolved: true,
                tooltip: url,
            }),
            LinkResolution::Invalid(reason) => Some(PreviewLinkInfo {
                is_resolved: false,
                tooltip: format!("Invalid link: {reason}"),
            }),
        }
    }

    pub fn follow_preview_link(&mut self, url: &str, tx: Option<&mut Tx>) {
        let input = if let Some(raw_wiki) = url.strip_prefix(WIKILINK_URL_PREFIX) {
            LinkTargetInput::Wikilink(raw_wiki.to_string())
        } else {
            LinkTargetInput::MarkdownHref(url.to_string())
        };
        self.follow_link_target(&input, tx);
    }

    pub fn follow_link_at_cursor(&mut self, tx: Option<&mut Tx>) {
        if self.active_note.is_none() {
            return;
        }
        let offset = self.editor.focus.min(self.editor.text.len());
        let Some(link) = link_at_offset(&self.editor.text, offset) else {
            return;
        };
        let input = match link.kind {
            LinkKind::Wikilink => {
                let target = match &link.heading {
                    Some(h) => format!("{}#{h}", link.raw_target),
                    None => link.raw_target,
                };
                LinkTargetInput::Wikilink(target)
            }
            LinkKind::MarkdownRelative => {
                let href = match &link.heading {
                    Some(h) => format!("{}#{h}", link.raw_target),
                    None => link.raw_target,
                };
                LinkTargetInput::MarkdownHref(href)
            }
        };
        self.follow_link_target(&input, tx);
    }

    pub fn follow_link_target(&mut self, input: &LinkTargetInput, mut tx: Option<&mut Tx>) {
        let (Some(vault), Some(active)) = (self.vault.clone(), self.active_note.clone()) else {
            return;
        };
        let resolution = match &self.index {
            Some(idx) => idx.resolve_link_action(&vault, &active.relative_path, input),
            None => resolve_link_action_without_index(&vault, &active.relative_path, input),
        };

        match resolution {
            LinkResolution::OpenExisting(target_path) => {
                self.select_note(&target_path, tx);
            }
            LinkResolution::CreateNote(target_path) => {
                if !self.flush_save(tx.as_deref_mut()) {
                    return;
                }
                match vault.create_note_at_path(&target_path) {
                    Ok(doc) => {
                        self.expand_ancestors(&doc.relative_path);
                        self.refresh_tree();
                        self.index_upsert(&doc.relative_path);
                        let path = doc.relative_path;
                        let opened = self.select_note(&path, tx.as_deref_mut());
                        if opened {
                            if let Some(tx_ref) = tx {
                                tx_ref.focus_when_shown("note-editor", true);
                            }
                        }
                    }
                    Err(e) => {
                        self.set_error(e.to_string(), false);
                    }
                }
            }
            LinkResolution::OpenExternal(url) => {
                if let Some(tx_ref) = tx {
                    if let Err(e) = tx_ref.open_url(&url) {
                        self.set_error(format!("Could not open URL: {e}"), false);
                    }
                }
            }
            LinkResolution::Invalid(reason) => {
                self.set_error(reason, false);
            }
        }
    }

    fn apply_rewrite_outcome(
        &mut self,
        old_path: &str,
        outcome: open_notes_core::rewrite::RewriteEntryOutcome,
    ) {
        let loc = outcome.location;
        let rewrite = outcome.rewrite;
        self.remap_paths_after_change(old_path, &loc.relative_path, loc.kind);
        self.reload_active_note_if_rewritten(&rewrite.rewritten_paths);
        self.refresh_tree();
        if self.index.is_none() {
            self.index_scan();
        }
        self.focused_tree_path = Some(loc.relative_path);
        self.loaded_images.clear();
        self.preload_active_images();
        self.status_notice = format_rewrite_notice(rewrite.updated_links, rewrite.updated_notes);
        self.error = None;
        self.refresh_inspector_data();
    }

    fn reload_active_note_if_rewritten(&mut self, rewritten_paths: &[String]) {
        let (Some(vault), Some(active)) = (&self.vault, &self.active_note) else {
            return;
        };
        if !rewritten_paths.iter().any(|p| p == &active.relative_path) {
            return;
        }
        let path = active.relative_path.clone();
        let doc = vault.read_note(&path).ok();
        if let Some(doc) = doc {
            self.apply_reloaded_doc(doc, None);
        }
    }

    fn search_index_query(&mut self, query: &str) -> Vec<SearchResult> {
        let Some(index) = &self.index else {
            return Vec::new();
        };
        match index.search(query, QUICK_SWITCHER_LIMIT) {
            Ok(results) => {
                self.index_error = None;
                results
            }
            Err(e) => {
                self.record_index_error(e);
                Vec::new()
            }
        }
    }

    pub fn update_quick_switcher_query(&mut self) {
        let query = match &self.active_modal {
            ActiveModal::QuickSwitcher { query, .. } => query.text.clone(),
            _ => return,
        };
        let results = self.search_index_query(&query);
        if let ActiveModal::QuickSwitcher {
            results: slot,
            selected_index,
            ..
        } = &mut self.active_modal
        {
            *slot = results;
            *selected_index = 0;
        }
    }

    pub fn toggle_quick_switcher_tag(&mut self, tag: &str, tx: Option<&mut Tx>) {
        let tag_lower = tag.to_lowercase();
        let updated_query = match &self.active_modal {
            ActiveModal::QuickSwitcher { query, .. } => {
                let tokens: Vec<&str> = query.text.split_whitespace().collect();
                let mut removed = false;
                let mut kept: Vec<&str> = Vec::with_capacity(tokens.len());
                for tok in tokens {
                    let is_match = tok
                        .strip_prefix('#')
                        .or_else(|| {
                            (tok.len() > 4 && tok[..4].eq_ignore_ascii_case("tag:"))
                                .then(|| &tok[4..])
                        })
                        .is_some_and(|t| t.eq_ignore_ascii_case(&tag_lower));
                    if is_match {
                        removed = true;
                    } else {
                        kept.push(tok);
                    }
                }
                if removed {
                    kept.join(" ")
                } else if kept.is_empty() {
                    format!("#{tag_lower} ")
                } else {
                    format!("#{tag_lower} {}", kept.join(" "))
                }
            }
            _ => return,
        };

        let results = self.search_index_query(&updated_query);
        if let ActiveModal::QuickSwitcher {
            query,
            results: slot,
            selected_index,
        } = &mut self.active_modal
        {
            let mut next_edit = TextEdit::new(&updated_query);
            let end = next_edit.text.len();
            next_edit.set_selection(end, end);
            **query = next_edit;
            *slot = results;
            *selected_index = 0;
        }
        if let Some(tx) = tx {
            tx.focus("input-quick-switcher", true);
        }
    }

    pub fn confirm_quick_switcher(&mut self, tx: Option<&mut Tx>) {
        let target = match &self.active_modal {
            ActiveModal::QuickSwitcher {
                results,
                selected_index,
                ..
            } => results
                .get(*selected_index)
                .map(|r| r.relative_path.clone()),
            _ => return,
        };
        if let Some(relative_path) = target {
            self.open_quick_switcher_entry(&relative_path, tx);
        }
    }

    pub fn open_quick_switcher_entry(&mut self, relative_path: &str, tx: Option<&mut Tx>) {
        self.active_modal = ActiveModal::None;
        let mut tx_opt = tx;
        if self.select_note(relative_path, tx_opt.as_deref_mut())
            && self.editor_mode == EditorMode::Source
        {
            if let Some(tx) = tx_opt {
                tx.focus_when_shown("note-editor", true);
            }
        }
    }

    pub fn toggle_command_palette(&mut self, tx: Option<&mut Tx>) {
        if matches!(self.active_modal, ActiveModal::CommandPalette { .. }) {
            self.dismiss_overlay_with_focus(tx);
        } else {
            self.open_command_palette(tx);
        }
    }

    pub fn open_command_palette(&mut self, tx: Option<&mut Tx>) {
        self.context_menu = None;
        self.vault_switcher_open = false;
        self.theme_dropdown_open = false;
        self.inline_action = InlineTreeAction::None;
        self.active_modal = ActiveModal::CommandPalette {
            query: Box::new(TextEdit::new("")),
            selected_index: 0,
        };
        if let Some(tx) = tx {
            tx.focus_when_shown("input-command-palette", true);
        }
    }

    pub fn filtered_palette_commands(&self, query: &str) -> Vec<&'static PaletteCommandDef> {
        let needle = query.trim().to_lowercase();
        let has_vault = self.vault.is_some();
        let has_note = self.active_note.is_some();
        ALL_PALETTE_COMMANDS
            .iter()
            .filter(|def| match def.command {
                PaletteCommand::OpenQuickSwitcher
                | PaletteCommand::NewNote
                | PaletteCommand::NewFolder
                | PaletteCommand::ToggleSidebar
                | PaletteCommand::ToggleBacklinksPanel
                | PaletteCommand::VaultSettings
                | PaletteCommand::RebuildIndex => has_vault,
                PaletteCommand::ToggleEditorMode | PaletteCommand::SaveNote => has_note,
                PaletteCommand::FollowLinkAtCursor => {
                    has_note && matches!(self.editor_mode, EditorMode::Source | EditorMode::Split)
                }
                PaletteCommand::SwitchOpenVault
                | PaletteCommand::ThemeLight
                | PaletteCommand::ThemeDark
                | PaletteCommand::ThemeSystem
                | PaletteCommand::ShortcutsHelp => true,
            })
            .filter(|def| needle.is_empty() || def.label.to_lowercase().contains(&needle))
            .collect()
    }

    pub fn move_overlay_selection(&mut self, delta: isize) {
        match &mut self.active_modal {
            ActiveModal::QuickSwitcher {
                results,
                selected_index,
                ..
            } => {
                let len = results.len();
                if len == 0 {
                    *selected_index = 0;
                    return;
                }
                let next = (*selected_index as isize + delta).clamp(0, len as isize - 1);
                *selected_index = next as usize;
            }
            ActiveModal::CommandPalette { query, .. } => {
                let q = query.text.clone();
                let len = self.filtered_palette_commands(&q).len();
                if let ActiveModal::CommandPalette { selected_index, .. } = &mut self.active_modal {
                    if len == 0 {
                        *selected_index = 0;
                        return;
                    }
                    let next = (*selected_index as isize + delta).clamp(0, len as isize - 1);
                    *selected_index = next as usize;
                }
            }
            _ => {}
        }
    }

    pub fn confirm_command_palette(&mut self, tx: &mut Tx) {
        let cmd = match &self.active_modal {
            ActiveModal::CommandPalette {
                query,
                selected_index,
            } => {
                let q = query.text.clone();
                let idx = *selected_index;
                self.filtered_palette_commands(&q)
                    .get(idx)
                    .map(|def| def.command)
            }
            _ => return,
        };
        let Some(cmd) = cmd else {
            return;
        };
        self.execute_palette_command(cmd, tx);
    }

    pub fn execute_palette_command(&mut self, cmd: PaletteCommand, tx: &mut Tx) {
        self.active_modal = ActiveModal::None;
        match cmd {
            PaletteCommand::OpenQuickSwitcher => self.open_quick_switcher(Some(tx)),
            PaletteCommand::NewNote => self.start_create_note(None, Some(tx)),
            PaletteCommand::NewFolder => self.start_create_folder(None, Some(tx)),
            PaletteCommand::ToggleEditorMode => self.toggle_editor_mode(),
            PaletteCommand::SaveNote => {
                self.flush_save(Some(tx));
            }
            PaletteCommand::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
            }
            PaletteCommand::ToggleBacklinksPanel => {
                self.toggle_inspector();
            }
            PaletteCommand::FollowLinkAtCursor => {
                self.follow_link_at_cursor(Some(tx));
            }
            PaletteCommand::VaultSettings => self.open_vault_settings(),
            PaletteCommand::SwitchOpenVault => {
                if self.vault.is_some() {
                    self.sidebar_open = true;
                    self.vault_switcher_open = true;
                } else {
                    let options = FileDialogOptions {
                        title: "Open Vault".into(),
                        ..Default::default()
                    };
                    tx.open_folder(options, |s: &mut AppState, result, tx| match result {
                        Ok(Some(folder)) => {
                            s.open_vault(&folder, Some(tx));
                        }
                        Ok(None) => {}
                        Err(e) => s.set_error(e.to_string(), false),
                    });
                }
            }
            PaletteCommand::ThemeLight => self.set_theme_preference(ThemePreference::Light, tx),
            PaletteCommand::ThemeDark => self.set_theme_preference(ThemePreference::Dark, tx),
            PaletteCommand::ThemeSystem => self.set_theme_preference(ThemePreference::System, tx),
            PaletteCommand::ShortcutsHelp => self.open_shortcuts_help(),
            PaletteCommand::RebuildIndex => self.rebuild_index(),
        }
    }

    pub fn attach_paths(&mut self, paths: &[PathBuf], tx: Option<&mut Tx>) -> bool {
        let (Some(vault), Some(note)) = (&self.vault, &self.active_note) else {
            self.set_error("Open a Vault and Note before attaching files.", false);
            return false;
        };
        let note_path = note.relative_path.clone();
        let mut snippets = Vec::new();
        for path in paths {
            match vault.save_attachment_from_path(&note_path, path) {
                Ok(saved) => snippets.push(saved.markdown),
                Err(e) => {
                    self.set_error(e.to_string(), false);
                    return false;
                }
            }
        }
        if !snippets.is_empty() {
            let insertion = snippets.join("\n");
            self.editor.insert(&insertion);
            self.save_status = SaveStatus::Unsaved;
            let ok = self.flush_save(tx);
            self.refresh_tree();
            self.preload_active_images();
            return ok;
        }
        true
    }

    pub fn attach_clipboard_image(
        &mut self,
        content: &ClipboardContent,
        tx: Option<&mut Tx>,
    ) -> bool {
        let Some(img) = content.image() else {
            return false;
        };
        let (Some(vault), Some(note)) = (&self.vault, &self.active_note) else {
            return false;
        };
        let note_path = note.relative_path.clone();
        match vault.save_attachment_bytes(&note_path, img.png(), None, Some("image/png")) {
            Ok(saved) => {
                self.editor.insert(&saved.markdown);
                self.save_status = SaveStatus::Unsaved;
                self.flush_save(tx);
                self.refresh_tree();
                self.preload_active_images();
                true
            }
            Err(e) => {
                self.set_error(e.to_string(), false);
                false
            }
        }
    }

    pub fn preload_active_images(&mut self) {
        let (Some(vault), Some(note)) = (&self.vault, &self.active_note) else {
            return;
        };
        let Some(cache) = &self.image_cache else {
            return;
        };
        for raw_src in extract_markdown_image_urls(&self.editor.text) {
            if self.loaded_images.contains_key(&raw_src) {
                continue;
            }
            if let Some(rel) = resolve_relative_vault_path(&note.relative_path, &raw_src) {
                let full_path = vault.root().join(rel);
                if let Ok(bytes) = fs::read(&full_path) {
                    let img = cache.load(Arc::<[u8]>::from(bytes));
                    self.loaded_images.insert(raw_src, img);
                }
            }
        }
    }

    pub fn trigger_context_menu_action(&mut self, action: ContextMenuAction, tx: Option<&mut Tx>) {
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        let target = menu.target_path;
        match action {
            ContextMenuAction::NewNote => {
                let parent = if menu.kind == EntryKind::Folder {
                    Some(target)
                } else {
                    parent_of(&target)
                };
                self.start_create_note(parent, tx);
            }
            ContextMenuAction::NewFolder => {
                let parent = if menu.kind == EntryKind::Folder {
                    Some(target)
                } else {
                    parent_of(&target)
                };
                self.start_create_folder(parent, tx);
            }
            ContextMenuAction::Rename => self.start_rename(&target, tx),
            ContextMenuAction::Move => self.open_move_modal(&target),
            ContextMenuAction::Delete => self.open_delete_modal(&target),
        }
    }

    pub fn set_error(&mut self, message: impl Into<String>, can_retry_save: bool) {
        self.error = Some(AppError {
            message: message.into(),
            can_retry_save,
        });
    }

    fn remap_paths_after_change(&mut self, old_path: &str, new_path: &str, _kind: EntryKind) {
        if let Some(active) = self.active_note.as_mut() {
            if active.relative_path == old_path {
                active.relative_path = new_path.to_string();
                active.name = file_name_of(new_path);
            } else if let Some(rest) = active.relative_path.strip_prefix(&format!("{old_path}/")) {
                active.relative_path = format!("{new_path}/{rest}");
                active.name = file_name_of(&active.relative_path);
            }
        }

        let mut new_expanded = HashSet::new();
        for p in &self.expanded_folders {
            if p == old_path {
                new_expanded.insert(new_path.to_string());
            } else if let Some(rest) = p.strip_prefix(&format!("{old_path}/")) {
                new_expanded.insert(format!("{new_path}/{rest}"));
            } else {
                new_expanded.insert(p.clone());
            }
        }
        self.expanded_folders = new_expanded;
    }

    pub fn dismiss_overlay_with_focus(&mut self, tx: Option<&mut Tx>) -> bool {
        if self.context_menu.is_some() {
            self.context_menu = None;
            return true;
        }
        if self.theme_dropdown_open {
            self.theme_dropdown_open = false;
            return true;
        }
        if self.settings_dropdown_open.is_some() {
            self.settings_dropdown_open = None;
            return true;
        }
        if self.vault_switcher_open {
            self.vault_switcher_open = false;
            return true;
        }
        if !matches!(self.inline_action, InlineTreeAction::None) {
            self.inline_action = InlineTreeAction::None;
            return true;
        }
        let restore_editor = matches!(
            self.active_modal,
            ActiveModal::QuickSwitcher { .. } | ActiveModal::CommandPalette { .. }
        );
        if !matches!(self.active_modal, ActiveModal::None) {
            self.active_modal = ActiveModal::None;
            self.settings_dropdown_open = None;
            if restore_editor {
                if let Some(tx) = tx {
                    if self.active_note.is_some()
                        && matches!(self.editor_mode, EditorMode::Source | EditorMode::Split)
                    {
                        tx.focus("note-editor", true);
                    } else {
                        tx.focus("root", true);
                    }
                }
            }
            return true;
        }
        false
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

fn new_note_editor(initial: &str) -> TextEdit {
    TextEdit::new(initial).with_return_inserts_newline(true)
}

fn hash_bytes(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}

fn clamp_char_boundary(text: &str, byte_idx: usize) -> usize {
    let mut idx = byte_idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn format_rewrite_notice(updated_links: usize, updated_notes: usize) -> Option<String> {
    if updated_links == 0 {
        return None;
    }
    let link_word = if updated_links == 1 { "link" } else { "links" };
    let note_word = if updated_notes == 1 { "Note" } else { "Notes" };
    Some(format!(
        "Updated {updated_links} {link_word} in {updated_notes} {note_word}"
    ))
}

pub fn parent_of(relative_path: &str) -> Option<String> {
    relative_path
        .rsplit_once('/')
        .map(|(parent, _)| parent.to_string())
        .filter(|p| !p.is_empty())
}

fn file_name_of(relative_path: &str) -> String {
    relative_path
        .rsplit_once('/')
        .map_or(relative_path, |(_, name)| name)
        .to_string()
}

fn path_affected(candidate: &str, target: &str) -> bool {
    candidate == target
        || candidate
            .strip_prefix(target)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub fn find_entry<'a>(entries: &'a [TreeEntry], relative_path: &str) -> Option<&'a TreeEntry> {
    for entry in entries {
        match entry {
            TreeEntry::Folder {
                relative_path: p,
                children,
                ..
            } => {
                if p == relative_path {
                    return Some(entry);
                }
                if let Some(found) = find_entry(children, relative_path) {
                    return Some(found);
                }
            }
            TreeEntry::Note {
                relative_path: p, ..
            } => {
                if p == relative_path {
                    return Some(entry);
                }
            }
        }
    }
    None
}

fn collect_visible_rows(
    entries: &[TreeEntry],
    expanded: &HashSet<String>,
    depth: usize,
    parent: Option<&str>,
    out: &mut Vec<VisibleTreeRow>,
) {
    for entry in entries {
        match entry {
            TreeEntry::Folder {
                name,
                relative_path,
                children,
            } => {
                let is_expanded = expanded.contains(relative_path);
                out.push(VisibleTreeRow {
                    kind: EntryKind::Folder,
                    name: name.clone(),
                    relative_path: relative_path.clone(),
                    depth,
                    parent_path: parent.map(str::to_string),
                    expanded: is_expanded,
                    has_children: !children.is_empty(),
                });
                if is_expanded {
                    collect_visible_rows(children, expanded, depth + 1, Some(relative_path), out);
                }
            }
            TreeEntry::Note {
                name,
                relative_path,
            } => {
                out.push(VisibleTreeRow {
                    kind: EntryKind::Note,
                    name: name.clone(),
                    relative_path: relative_path.clone(),
                    depth,
                    parent_path: parent.map(str::to_string),
                    expanded: false,
                    has_children: false,
                });
            }
        }
    }
}

fn collect_folder_paths(entries: &[TreeEntry], out: &mut Vec<String>) {
    for entry in entries {
        if let TreeEntry::Folder {
            relative_path,
            children,
            ..
        } = entry
        {
            out.push(relative_path.clone());
            collect_folder_paths(children, out);
        }
    }
}

fn count_all_children(entries: &[TreeEntry]) -> usize {
    let mut total = 0;
    for entry in entries {
        total += 1;
        if let TreeEntry::Folder { children, .. } = entry {
            total += count_all_children(children);
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    struct FailingTrashProvider;

    impl TrashProvider for FailingTrashProvider {
        fn trash_path(&self, _path: &Path) -> Result<(), CoreError> {
            Err(CoreError::TrashUnavailable(
                "OS Trash is unavailable in this environment".to_string(),
            ))
        }
    }

    fn make_test_state(tmp: &TempDir, trash: Box<dyn TrashProvider>) -> AppState {
        let cfg = tmp.path().join("config");
        AppState::with_stores(
            PreferencesStore::in_config_dir(&cfg),
            recent_vaults_store(&cfg),
            trash,
            false,
        )
    }

    #[test]
    fn delete_falls_back_to_permanent_when_trash_unavailable() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_test_state(&tmp, Box::new(FailingTrashProvider));
        assert!(state.create_vault(&vault_dir, None));

        let note = state
            .vault
            .as_ref()
            .unwrap()
            .create_note("scratch")
            .expect("create note");
        state.refresh_tree();
        assert!(state.select_note(&note.relative_path, None));

        state.open_delete_modal(&note.relative_path);
        state.confirm_delete(false, None);

        match &state.active_modal {
            ActiveModal::DeleteConfirm {
                trash_unavailable,
                error,
                ..
            } => {
                assert!(*trash_unavailable);
                assert!(error.is_some());
            }
            _ => panic!("expected DeleteConfirm modal to remain open"),
        }
        assert!(vault_dir.join(&note.relative_path).exists());

        state.confirm_delete(true, None);
        assert!(!vault_dir.join(&note.relative_path).exists());
        assert!(matches!(state.active_modal, ActiveModal::None));
        assert!(state.active_note.is_none());
    }

    #[test]
    fn move_destinations_exclude_self_parent_and_descendants() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_test_state(&tmp, Box::new(OsTrashProvider));
        assert!(state.create_vault(&vault_dir, None));

        let v = state.vault.as_ref().unwrap();
        v.create_folder(None, "work").expect("work");
        v.create_folder(Some("work"), "specs").expect("work/specs");
        v.create_folder(None, "archive").expect("archive");
        state.refresh_tree();

        let dests = state.valid_move_destinations("work", EntryKind::Folder);
        let paths: Vec<_> = dests.iter().map(|d| d.folder_path.as_deref()).collect();
        assert_eq!(paths, vec![Some("archive")]);

        let spec_dests = state.valid_move_destinations("work/specs", EntryKind::Folder);
        let spec_paths: Vec<_> = spec_dests
            .iter()
            .map(|d| d.folder_path.as_deref())
            .collect();
        assert_eq!(spec_paths, vec![None, Some("archive")]);
    }

    #[test]
    fn save_error_sets_retry_banner_and_blocks_note_switch() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_test_state(&tmp, Box::new(OsTrashProvider));
        assert!(state.create_vault(&vault_dir, None));

        let v = state.vault.as_ref().unwrap();
        let a = v.create_note("alpha").expect("alpha");
        let b = v.create_note("beta").expect("beta");
        state.refresh_tree();
        assert!(state.select_note(&a.relative_path, None));

        // Corrupt the target path by replacing alpha.md with a directory so write_note fails.
        let alpha_path = vault_dir.join(&a.relative_path);
        fs::remove_file(&alpha_path).expect("remove alpha file");
        fs::create_dir(&alpha_path).expect("replace alpha with dir");

        state.editor.insert("Unsaved draft");
        state.save_status = SaveStatus::Unsaved;

        assert!(!state.select_note(&b.relative_path, None));
        assert_eq!(state.save_status, SaveStatus::Error);
        assert!(state.error.as_ref().is_some_and(|e| e.can_retry_save));
        assert_eq!(
            state.active_note.as_ref().unwrap().relative_path,
            a.relative_path
        );

        // Restore file and verify Retry succeeds.
        fs::remove_dir(&alpha_path).expect("remove dir");
        assert!(state.flush_save(None));
        assert_eq!(state.save_status, SaveStatus::Saved);
        assert!(state.error.is_none());
        assert_eq!(fs::read_to_string(&alpha_path).unwrap(), "Unsaved draft");
    }

    #[test]
    fn startup_recovers_gracefully_from_corrupted_preferences_and_missing_vault() {
        let tmp = TempDir::new().expect("tempdir");
        let cfg = tmp.path().join("config");
        fs::create_dir_all(&cfg).expect("mkdir cfg");
        fs::write(cfg.join("preferences.json"), "not-json").expect("corrupt prefs");
        let recent = recent_vaults_store(&cfg);
        let missing_dir = tmp.path().join("missing-vault");
        fs::create_dir_all(&missing_dir).expect("mkdir temp");
        recent.record_open(&missing_dir).expect("record missing");
        fs::remove_dir_all(&missing_dir).expect("delete temp");

        let state = AppState::with_stores(
            PreferencesStore::in_config_dir(&cfg),
            recent,
            Box::new(OsTrashProvider),
            true,
        );
        assert!(state.vault.is_none());
        assert_eq!(state.theme_preference(), ThemePreference::System);
        assert_eq!(state.recent_vaults.len(), 1);
        assert!(!state.recent_vaults[0].exists);
    }

    #[test]
    fn manual_theme_and_reset_defaults_preserve_vault_config_and_recent_vaults() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_test_state(&tmp, Box::new(OsTrashProvider));
        assert!(state.create_vault(&vault_dir, None));

        // Save custom attachments folder in Vaults & Sync tab
        state.open_settings(SettingsTab::VaultsAndSync);
        if let ActiveModal::Settings {
            tab,
            attachments_input,
            ..
        } = &mut state.active_modal
        {
            assert_eq!(*tab, SettingsTab::VaultsAndSync);
            attachments_input.replace_text_recorded("assets/media");
        } else {
            panic!("expected Settings modal");
        }
        state.save_vault_settings();
        assert_eq!(state.vault_config.attachments_folder, "assets/media");

        // Customize appearance prefs manually
        state.select_theme(ThemeId::ForestSage, None);
        assert!(!state.preferences.sync_theme_with_os);
        assert_eq!(state.preferences.theme_id, ThemeId::ForestSage);
        state.set_accent_color(AccentColor::SlateBlue);
        state.set_font_family(AppFontFamily::SystemMono);
        state.set_font_size(16);
        state.step_zoom(10);
        assert_eq!(state.preferences.interface_scale, 110);
        state.step_zoom(100);
        assert_eq!(state.preferences.interface_scale, MAX_INTERFACE_SCALE);
        state.step_zoom(-200);
        assert_eq!(state.preferences.interface_scale, MIN_INTERFACE_SCALE);
        state.set_show_breadcrumbs(false);

        // Reset appearance defaults must NOT touch Vault attachments folder or recent Vaults
        state.reset_appearance_defaults(None);
        assert!(state.preferences.sync_theme_with_os);
        assert_eq!(state.preferences.theme_id, ThemeId::OpenNotesDefault);
        assert_eq!(state.preferences.accent_color, AccentColor::Terracotta);
        assert_eq!(state.preferences.font_family, AppFontFamily::Inter);
        assert_eq!(state.preferences.font_size, 14);
        assert_eq!(state.preferences.interface_scale, 100);
        assert!(state.preferences.show_breadcrumbs);
        assert_eq!(state.vault_config.attachments_folder, "assets/media");
        assert_eq!(state.recent_vaults.len(), 1);
    }

    #[test]
    fn sync_notice_and_relative_save_label_work() {
        let tmp = TempDir::new().expect("tempdir");
        let mut state = make_test_state(&tmp, Box::new(OsTrashProvider));
        state.open_sync_notice();
        assert!(matches!(state.active_modal, ActiveModal::SyncComingSoon));
        assert!(state.dismiss_overlay_with_focus(None));
        assert!(matches!(state.active_modal, ActiveModal::None));

        state.save_status = SaveStatus::Saved;
        state.last_saved_at = Some(Instant::now());
        assert_eq!(state.format_save_status_label(), "Saved · just now");
        state.last_saved_at = Some(Instant::now() - Duration::from_secs(125));
        assert_eq!(state.format_save_status_label(), "Saved · 2m ago");
        state.save_status = SaveStatus::Unsaved;
        assert_eq!(state.format_save_status_label(), "Unsaved");
    }

    #[test]
    fn toggle_editor_mode_switches_split_and_source_to_preview() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_test_state(&tmp, Box::new(OsTrashProvider));
        assert!(state.create_vault(&vault_dir, None));
        let note = state
            .vault
            .as_ref()
            .unwrap()
            .create_note("demo")
            .expect("create note");
        state.refresh_tree();
        assert!(state.select_note(&note.relative_path, None));

        state.set_editor_mode(EditorMode::Split);
        assert_eq!(state.editor_mode, EditorMode::Split);
        state.toggle_editor_mode();
        assert_eq!(state.editor_mode, EditorMode::Preview);
        state.toggle_editor_mode();
        assert_eq!(state.editor_mode, EditorMode::Source);
    }

    #[test]
    fn apply_format_action_mutates_editor_and_persists_on_save() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_test_state(&tmp, Box::new(OsTrashProvider));
        assert!(state.create_vault(&vault_dir, None));
        let note = state
            .vault
            .as_ref()
            .unwrap()
            .create_note("fmt")
            .expect("create note");
        state
            .vault
            .as_ref()
            .unwrap()
            .write_note(&note.relative_path, "# Plain\n\nNo tags here.\n")
            .expect("seed");
        state.refresh_tree();
        assert!(state.select_note(&note.relative_path, None));
        state.apply_format_action(FormatAction::Bold, None);
        assert!(
            state.editor.text.contains("**bold**"),
            "got: {:?}",
            state.editor.text
        );
        state.apply_format_action(FormatAction::Checklist, None);
        assert!(
            state.editor.text.contains("- [ ] "),
            "got: {:?}",
            state.editor.text
        );
        assert!(state.flush_save(None));
        let saved = fs::read_to_string(vault_dir.join(&note.relative_path)).expect("read");
        assert!(saved.contains("**bold**") && saved.contains("- [ ] "));
    }

    fn wait_until(timeout: Duration, mut cond: impl FnMut() -> bool) {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if cond() {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("timed out after {timeout:?} waiting for condition");
    }

    fn make_fast_watcher_state(tmp: &TempDir) -> AppState {
        let mut state = make_test_state(tmp, Box::new(OsTrashProvider));
        state.watcher_debounce = Duration::from_millis(40);
        state
    }

    #[test]
    fn watcher_self_write_echo_does_not_reload_or_show_conflict() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_fast_watcher_state(&tmp);
        assert!(state.create_vault(&vault_dir, None));
        let note = state
            .vault
            .as_ref()
            .unwrap()
            .create_note("echo")
            .expect("create note");
        state.refresh_tree();
        assert!(state.select_note(&note.relative_path, None));

        state.editor.insert("Local saved content");
        state.save_status = SaveStatus::Unsaved;
        assert!(state.flush_save(None));
        assert_eq!(state.save_status, SaveStatus::Saved);

        // Wait for our own atomic write to flow through notify -> debouncer -> poll.
        let mut processed = false;
        wait_until(Duration::from_secs(3), || {
            if state.process_watcher_events(None) {
                processed = true;
            }
            processed
        });

        assert!(state.external_conflict.is_none());
        assert_eq!(state.save_status, SaveStatus::Saved);
        assert_eq!(state.editor.text, "Local saved content");
    }

    #[test]
    fn watcher_clean_open_note_auto_reloads_preserving_crlf_and_multibyte_caret() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_fast_watcher_state(&tmp);
        assert!(state.create_vault(&vault_dir, None));
        fs::write(vault_dir.join("note.md"), "Line 1\r\nLine 2\r\n").expect("seed crlf");
        state.refresh_tree();
        assert!(state.select_note("note.md", None));
        assert!(state.active_note.as_ref().unwrap().uses_crlf);

        // Place caret beyond the length of the upcoming shorter multibyte replacement.
        state.editor.set_selection(12, 12);

        fs::write(vault_dir.join("note.md"), "Olá\r\nMundo\r\n").expect("external write");
        wait_until(Duration::from_secs(3), || {
            state.process_watcher_events(None);
            state.editor.text == "Olá\nMundo\n"
        });

        assert!(state.external_conflict.is_none());
        assert_eq!(state.save_status, SaveStatus::Saved);
        assert!(state.active_note.as_ref().unwrap().uses_crlf);
        assert!(state.editor.text.is_char_boundary(state.editor.focus));
    }

    #[test]
    fn watcher_clean_open_note_follows_external_rename_and_closes_on_delete_with_notice() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_fast_watcher_state(&tmp);
        assert!(state.create_vault(&vault_dir, None));
        fs::write(vault_dir.join("orig.md"), "# Original\n").expect("seed");
        state.refresh_tree();
        assert!(state.select_note("orig.md", None));

        // External rename on clean Note follows new path seamlessly.
        fs::rename(vault_dir.join("orig.md"), vault_dir.join("moved.md")).expect("rename");
        wait_until(Duration::from_secs(3), || {
            state.process_watcher_events(None);
            state
                .active_note
                .as_ref()
                .is_some_and(|n| n.relative_path == "moved.md")
        });
        assert!(state.external_conflict.is_none());
        assert_eq!(state.save_status, SaveStatus::Saved);

        // External delete on clean Note closes Note with discreet status notice.
        fs::remove_file(vault_dir.join("moved.md")).expect("delete");
        wait_until(Duration::from_secs(3), || {
            state.process_watcher_events(None);
            state.active_note.is_none()
        });
        assert!(state.external_conflict.is_none());
        assert!(state
            .status_notice
            .as_deref()
            .is_some_and(|msg| msg.contains("moved") && msg.contains("removed on disk")));
    }

    #[test]
    fn watcher_dirty_external_modify_blocks_flush_and_resolves_both_choices() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_fast_watcher_state(&tmp);
        assert!(state.create_vault(&vault_dir, None));
        fs::write(vault_dir.join("shared.md"), "Initial\n").expect("seed");
        fs::write(vault_dir.join("other.md"), "Other\n").expect("seed other");
        state.refresh_tree();
        assert!(state.select_note("shared.md", None));

        // Make unsaved local edit + armed autosave timer.
        state.editor.replace_text_recorded("Local unsaved draft\n");
        state.save_status = SaveStatus::Unsaved;
        state.autosave_due_at = Some(10.0);

        // External modification arrives on disk.
        fs::write(vault_dir.join("shared.md"), "External disk edit\n").expect("external write");
        wait_until(Duration::from_secs(3), || {
            state.process_watcher_events(None);
            state.external_conflict == Some(ExternalConflict::ModifiedOnDisk)
        });

        // Autosave paused, flush_save blocked, switching notes blocked, disk untouched.
        assert!(state.autosave_due_at.is_none());
        assert!(!state.flush_save(None));
        assert!(!state.select_note("other.md", None));
        assert_eq!(
            fs::read_to_string(vault_dir.join("shared.md")).unwrap(),
            "External disk edit\n"
        );
        assert_eq!(state.editor.text, "Local unsaved draft\n");

        // Choice 1: Reload from Disk.
        state.resolve_conflict_reload(None);
        assert!(state.external_conflict.is_none());
        assert_eq!(state.save_status, SaveStatus::Saved);
        assert_eq!(state.editor.text, "External disk edit\n");

        // Trigger a second conflict and choose Keep Local.
        state
            .editor
            .replace_text_recorded("My winning local edit\n");
        state.save_status = SaveStatus::Unsaved;
        fs::write(vault_dir.join("shared.md"), "External edit v2\n").expect("external write 2");
        wait_until(Duration::from_secs(3), || {
            state.process_watcher_events(None);
            state.external_conflict == Some(ExternalConflict::ModifiedOnDisk)
        });

        state.resolve_conflict_keep_local(None);
        assert!(state.external_conflict.is_none());
        assert_eq!(state.save_status, SaveStatus::Saved);
        assert_eq!(
            fs::read_to_string(vault_dir.join("shared.md")).unwrap(),
            "My winning local edit\n"
        );
    }

    #[test]
    fn watcher_dirty_external_matching_bytes_resolves_without_conflict() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_fast_watcher_state(&tmp);
        assert!(state.create_vault(&vault_dir, None));
        fs::write(vault_dir.join("same.md"), "Start\n").expect("seed");
        state.refresh_tree();
        assert!(state.select_note("same.md", None));

        state.editor.replace_text_recorded("Converged text\n");
        state.save_status = SaveStatus::Unsaved;
        state.autosave_due_at = Some(10.0);

        fs::write(vault_dir.join("same.md"), "Converged text\n").expect("matching write");
        wait_until(Duration::from_secs(3), || {
            state.process_watcher_events(None);
            state.save_status == SaveStatus::Saved
        });

        assert!(state.external_conflict.is_none());
        assert!(state.autosave_due_at.is_none());
    }

    #[test]
    fn watcher_dirty_external_delete_supports_keep_local_and_discard_close() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_fast_watcher_state(&tmp);
        assert!(state.create_vault(&vault_dir, None));
        fs::create_dir_all(vault_dir.join("sub/dir")).expect("mkdir");
        fs::write(vault_dir.join("sub/dir/draft.md"), "Old\n").expect("seed");
        state.refresh_tree();
        assert!(state.select_note("sub/dir/draft.md", None));

        state
            .editor
            .replace_text_recorded("Important unsaved note\n");
        state.save_status = SaveStatus::Unsaved;
        state.autosave_due_at = Some(10.0);

        // Delete the entire parent folder externally.
        fs::remove_dir_all(vault_dir.join("sub")).expect("rm sub");
        wait_until(Duration::from_secs(3), || {
            state.process_watcher_events(None);
            state.external_conflict == Some(ExternalConflict::DeletedOnDisk)
        });

        assert!(state.autosave_due_at.is_none());
        assert!(!state.flush_save(None));
        assert_eq!(state.editor.text, "Important unsaved note\n");

        // Keep Local recreates missing parent directories and writes local buffer.
        state.resolve_conflict_keep_local(None);
        assert!(state.external_conflict.is_none());
        assert_eq!(state.save_status, SaveStatus::Saved);
        assert_eq!(
            fs::read_to_string(vault_dir.join("sub/dir/draft.md")).unwrap(),
            "Important unsaved note\n"
        );

        // Delete again while dirty, then choose Discard & Close.
        state.editor.replace_text_recorded("Throwaway edit\n");
        state.save_status = SaveStatus::Unsaved;
        fs::remove_file(vault_dir.join("sub/dir/draft.md")).expect("rm file");
        wait_until(Duration::from_secs(3), || {
            state.process_watcher_events(None);
            state.external_conflict == Some(ExternalConflict::DeletedOnDisk)
        });

        state.resolve_conflict_discard_close(None);
        assert!(state.external_conflict.is_none());
        assert!(state.active_note.is_none());
        assert!(!vault_dir.join("sub/dir/draft.md").exists());
    }

    #[test]
    fn watcher_stops_on_vault_switch_and_close() {
        let tmp = TempDir::new().expect("tempdir");
        let v1 = tmp.path().join("Vault1");
        let v2 = tmp.path().join("Vault2");
        let mut state = make_fast_watcher_state(&tmp);

        assert!(state.create_vault(&v1, None));
        assert!(state.watcher.is_some());

        assert!(state.create_vault(&v2, None));
        assert!(state.watcher.is_some());

        // Writing to v1 after switching to v2 must not affect v2's tree or emit events.
        fs::write(v1.join("stale.md"), "# Stale\n").expect("write v1");
        std::thread::sleep(Duration::from_millis(120));
        assert!(!state.process_watcher_events(None));
        assert!(find_entry(&state.tree, "stale.md").is_none());

        assert!(state.close_vault(None));
        assert!(state.watcher.is_none());
        assert!(state.vault.is_none());
    }

    #[test]
    fn retry_after_save_error_still_detects_external_modification_conflict() {
        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_fast_watcher_state(&tmp);
        assert!(state.create_vault(&vault_dir, None));
        fs::write(vault_dir.join("note.md"), "Initial\n").expect("seed");
        state.refresh_tree();
        assert!(state.select_note("note.md", None));

        // Simulate a prior transient save error while local edits are dirty, and an external
        // editor concurrently modifies note.md on disk before the user clicks Retry.
        state
            .editor
            .replace_text_recorded("Local draft after error\n");
        state.save_status = SaveStatus::Error;
        state.set_error("transient disk error", true);
        fs::write(vault_dir.join("note.md"), "External edit during error\n").expect("ext write");

        assert!(!state.flush_save(None));
        assert_eq!(
            state.external_conflict,
            Some(ExternalConflict::ModifiedOnDisk)
        );
        assert_eq!(
            fs::read_to_string(vault_dir.join("note.md")).unwrap(),
            "External edit during error\n"
        );
    }

    #[test]
    fn watcher_external_attachment_edit_refreshes_loaded_images_live() {
        // Two valid 1x1 PNGs with distinct pixel payloads (red vs green).
        const RED_PNG: &[u8] = &[
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99,
            0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        const BLUE_PNG: &[u8] = &[
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0b, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9c, 0x63, 0x60, 0x60, 0xf8, 0xff, 0x1f, 0x00, 0x03, 0x03, 0x01, 0xfe, 0x80, 0x7a,
            0x8a, 0x5e, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];

        let tmp = TempDir::new().expect("tempdir");
        let vault_dir = tmp.path().join("Vault");
        let mut state = make_fast_watcher_state(&tmp);
        state.set_waker(Arc::new(|| {}));
        assert!(state.create_vault(&vault_dir, None));

        fs::create_dir_all(vault_dir.join("attachments")).expect("mkdir attachments");
        fs::write(vault_dir.join("attachments/pic.png"), RED_PNG).expect("write red png");
        fs::write(
            vault_dir.join("visual.md"),
            "# Visual\n\n![diagram](attachments/pic.png)\n",
        )
        .expect("write note");
        state.refresh_tree();
        assert!(state.select_note("visual.md", None));

        let initial_id = state
            .loaded_images
            .get("attachments/pic.png")
            .expect("initial image loaded")
            .id();

        // Externally overwrite the referenced Attachment image with different bytes.
        fs::write(vault_dir.join("attachments/pic.png"), BLUE_PNG).expect("write blue png");

        wait_until(Duration::from_secs(3), || {
            state.process_watcher_events(None);
            state
                .loaded_images
                .get("attachments/pic.png")
                .is_some_and(|img| img.id() != initial_id)
        });
    }
}
