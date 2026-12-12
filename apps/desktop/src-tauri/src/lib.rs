use std::fs;
use std::path::Path;
use std::sync::Mutex;

use open_notes_core::attachment::SavedAttachment;
use open_notes_core::error::ErrorPayload;
use open_notes_core::recent::{RecentVault, RecentVaultsStore};
use open_notes_core::vault::{
    EntryLocation, NoteDocument, TreeEntry, Vault, VaultConfig, VaultInfo,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

/// Active Vault metadata, configuration, and file tree returned to the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultSession {
    pub info: VaultInfo,
    pub config: VaultConfig,
    pub tree: Vec<TreeEntry>,
}

/// Initial state loaded by the UI on startup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupState {
    pub active_vault: Option<VaultSession>,
    pub recent_vaults: Vec<RecentVault>,
}

/// Result of opening or creating a Vault.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultSwitchResult {
    pub vault: VaultSession,
    pub recent_vaults: Vec<RecentVault>,
}

/// Result of creating a new Note inside the active Vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateNoteResult {
    pub note: NoteDocument,
    pub tree: Vec<TreeEntry>,
}

/// Result of creating a folder, renaming an entry, or moving an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryMutationResult {
    pub entry: EntryLocation,
    pub tree: Vec<TreeEntry>,
}

/// Result of updating portable Vault configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultConfigResult {
    pub config: VaultConfig,
    pub tree: Vec<TreeEntry>,
}

/// Application state managed by Tauri and tested directly without a runtime.
pub struct AppState {
    active_vault: Mutex<Option<Vault>>,
    recent_store: RecentVaultsStore,
}

impl AppState {
    pub fn new(recent_store: RecentVaultsStore) -> Self {
        Self {
            active_vault: Mutex::new(None),
            recent_store,
        }
    }

    pub fn get_startup_state(&self) -> Result<StartupState, ErrorPayload> {
        let recent_vaults = self.recent_store.list().unwrap_or_default();
        let last_existing = recent_vaults
            .iter()
            .find(|entry| entry.exists)
            .map(|entry| std::path::PathBuf::from(&entry.path));

        let active_vault = match last_existing {
            Some(path) => match Vault::open(&path) {
                Ok(vault) => match build_session(&vault) {
                    Ok(session) => {
                        let mut guard = lock_vault(&self.active_vault)?;
                        *guard = Some(vault);
                        Some(session)
                    }
                    Err(_) => None,
                },
                Err(_) => None,
            },
            None => None,
        };

        Ok(StartupState {
            active_vault,
            recent_vaults,
        })
    }

    pub fn open_vault(&self, path: &str) -> Result<VaultSwitchResult, ErrorPayload> {
        let vault = Vault::open(path)?;
        self.activate_vault(vault)
    }

    pub fn create_vault(&self, path: &str) -> Result<VaultSwitchResult, ErrorPayload> {
        let vault = Vault::create(path)?;
        self.activate_vault(vault)
    }

    pub fn remove_recent_vault(&self, path: &str) -> Result<Vec<RecentVault>, ErrorPayload> {
        self.recent_store
            .remove(Path::new(path))
            .map_err(ErrorPayload::from)
    }

    pub fn list_vault_tree(&self) -> Result<Vec<TreeEntry>, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        vault.list_tree().map_err(ErrorPayload::from)
    }

    pub fn read_note(&self, relative_path: &str) -> Result<NoteDocument, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        vault.read_note(relative_path).map_err(ErrorPayload::from)
    }

    pub fn write_note(&self, relative_path: &str, content: &str) -> Result<(), ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        vault
            .write_note(relative_path, content)
            .map_err(ErrorPayload::from)
    }

    pub fn create_note(
        &self,
        name: &str,
        parent_relative_path: Option<&str>,
    ) -> Result<CreateNoteResult, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        let note = vault.create_note_in(parent_relative_path, name)?;
        let tree = vault.list_tree()?;
        Ok(CreateNoteResult { note, tree })
    }

    pub fn create_folder(
        &self,
        name: &str,
        parent_relative_path: Option<&str>,
    ) -> Result<EntryMutationResult, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        let entry = vault.create_folder(parent_relative_path, name)?;
        let tree = vault.list_tree()?;
        Ok(EntryMutationResult { entry, tree })
    }

    pub fn rename_entry(
        &self,
        relative_path: &str,
        new_name: &str,
    ) -> Result<EntryMutationResult, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        let entry = vault.rename_entry(relative_path, new_name)?;
        let tree = vault.list_tree()?;
        Ok(EntryMutationResult { entry, tree })
    }

    pub fn move_entry(
        &self,
        relative_path: &str,
        destination_folder: Option<&str>,
    ) -> Result<EntryMutationResult, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        let entry = vault.move_entry(relative_path, destination_folder)?;
        let tree = vault.list_tree()?;
        Ok(EntryMutationResult { entry, tree })
    }

    pub fn delete_entry(
        &self,
        relative_path: &str,
        permanent: bool,
    ) -> Result<Vec<TreeEntry>, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        vault.delete_entry(relative_path, permanent)?;
        vault.list_tree().map_err(ErrorPayload::from)
    }

    pub fn update_vault_config(
        &self,
        attachments_folder: &str,
    ) -> Result<VaultConfigResult, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        let config = vault.update_attachments_folder(attachments_folder)?;
        let tree = vault.list_tree()?;
        Ok(VaultConfigResult { config, tree })
    }

    pub fn save_attachment_bytes(
        &self,
        note_relative_path: &str,
        bytes: &[u8],
        suggested_name: Option<&str>,
        mime_type: Option<&str>,
    ) -> Result<SavedAttachment, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        vault
            .save_attachment_bytes(note_relative_path, bytes, suggested_name, mime_type)
            .map_err(ErrorPayload::from)
    }

    pub fn save_attachment_from_path(
        &self,
        note_relative_path: &str,
        source_path: &str,
    ) -> Result<SavedAttachment, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        vault
            .save_attachment_from_path(note_relative_path, Path::new(source_path))
            .map_err(ErrorPayload::from)
    }

    fn activate_vault(&self, vault: Vault) -> Result<VaultSwitchResult, ErrorPayload> {
        let session = build_session(&vault)?;
        let recent_vaults = self.recent_store.record_open(vault.root())?;
        let mut guard = lock_vault(&self.active_vault)?;
        *guard = Some(vault);
        Ok(VaultSwitchResult {
            vault: session,
            recent_vaults,
        })
    }
}

fn build_session(vault: &Vault) -> Result<VaultSession, ErrorPayload> {
    let config = vault.config()?;
    let tree = vault.list_tree()?;
    Ok(VaultSession {
        info: vault.info(),
        config,
        tree,
    })
}

fn allow_vault_asset_scope(app: &AppHandle, vault_path: &str) {
    let _ = app
        .asset_protocol_scope()
        .allow_directory(Path::new(vault_path), true);
}

fn lock_vault(
    mutex: &Mutex<Option<Vault>>,
) -> Result<std::sync::MutexGuard<'_, Option<Vault>>, ErrorPayload> {
    mutex
        .lock()
        .map_err(|_| ErrorPayload::new("STATE_LOCKED", "failed to acquire vault state lock"))
}

fn require_active_vault(guard: &Option<Vault>) -> Result<&Vault, ErrorPayload> {
    guard
        .as_ref()
        .ok_or_else(|| ErrorPayload::new("NO_ACTIVE_VAULT", "no vault is currently open"))
}

#[tauri::command]
fn get_startup_state(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StartupState, ErrorPayload> {
    let result = state.get_startup_state()?;
    if let Some(vault) = &result.active_vault {
        allow_vault_asset_scope(&app, &vault.info.path);
    }
    Ok(result)
}

#[tauri::command]
fn open_vault(
    app: AppHandle,
    path: String,
    state: State<'_, AppState>,
) -> Result<VaultSwitchResult, ErrorPayload> {
    let result = state.open_vault(&path)?;
    allow_vault_asset_scope(&app, &result.vault.info.path);
    Ok(result)
}

#[tauri::command]
fn create_vault(
    app: AppHandle,
    path: String,
    state: State<'_, AppState>,
) -> Result<VaultSwitchResult, ErrorPayload> {
    let result = state.create_vault(&path)?;
    allow_vault_asset_scope(&app, &result.vault.info.path);
    Ok(result)
}

#[tauri::command]
fn remove_recent_vault(
    path: String,
    state: State<'_, AppState>,
) -> Result<Vec<RecentVault>, ErrorPayload> {
    state.remove_recent_vault(&path)
}

#[tauri::command]
fn list_vault_tree(state: State<'_, AppState>) -> Result<Vec<TreeEntry>, ErrorPayload> {
    state.list_vault_tree()
}

#[tauri::command]
fn read_note(
    relative_path: String,
    state: State<'_, AppState>,
) -> Result<NoteDocument, ErrorPayload> {
    state.read_note(&relative_path)
}

#[tauri::command]
fn write_note(
    relative_path: String,
    content: String,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    state.write_note(&relative_path, &content)
}

#[tauri::command]
fn create_note(
    name: String,
    parent_relative_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<CreateNoteResult, ErrorPayload> {
    state.create_note(&name, parent_relative_path.as_deref())
}

#[tauri::command]
fn create_folder(
    name: String,
    parent_relative_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<EntryMutationResult, ErrorPayload> {
    state.create_folder(&name, parent_relative_path.as_deref())
}

#[tauri::command]
fn rename_entry(
    relative_path: String,
    new_name: String,
    state: State<'_, AppState>,
) -> Result<EntryMutationResult, ErrorPayload> {
    state.rename_entry(&relative_path, &new_name)
}

#[tauri::command]
fn move_entry(
    relative_path: String,
    destination_folder: Option<String>,
    state: State<'_, AppState>,
) -> Result<EntryMutationResult, ErrorPayload> {
    state.move_entry(&relative_path, destination_folder.as_deref())
}

#[tauri::command]
fn delete_entry(
    relative_path: String,
    permanent: Option<bool>,
    state: State<'_, AppState>,
) -> Result<Vec<TreeEntry>, ErrorPayload> {
    state.delete_entry(&relative_path, permanent.unwrap_or(false))
}

#[tauri::command]
fn update_vault_config(
    attachments_folder: String,
    state: State<'_, AppState>,
) -> Result<VaultConfigResult, ErrorPayload> {
    state.update_vault_config(&attachments_folder)
}

#[tauri::command]
fn save_attachment_bytes(
    note_relative_path: String,
    bytes: Vec<u8>,
    suggested_name: Option<String>,
    mime_type: Option<String>,
    state: State<'_, AppState>,
) -> Result<SavedAttachment, ErrorPayload> {
    state.save_attachment_bytes(
        &note_relative_path,
        &bytes,
        suggested_name.as_deref(),
        mime_type.as_deref(),
    )
}

#[tauri::command]
fn save_attachment_from_path(
    note_relative_path: String,
    source_path: String,
    state: State<'_, AppState>,
) -> Result<SavedAttachment, ErrorPayload> {
    state.save_attachment_from_path(&note_relative_path, &source_path)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            fs::create_dir_all(&config_dir)?;
            let store = RecentVaultsStore::new(config_dir.join("recent_vaults.json"));
            app.manage(AppState::new(store));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_startup_state,
            open_vault,
            create_vault,
            remove_recent_vault,
            list_vault_tree,
            read_note,
            write_note,
            create_note,
            create_folder,
            rename_entry,
            move_entry,
            delete_entry,
            update_vault_config,
            save_attachment_bytes,
            save_attachment_from_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Open Notes");
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn test_state(temp: &TempDir) -> AppState {
        let store_path = temp.path().join("app_config/recent_vaults.json");
        AppState::new(RecentVaultsStore::new(store_path))
    }

    #[test]
    fn startup_without_recent_vaults_returns_empty_and_guards_note_commands() {
        let temp = TempDir::new().unwrap();
        let state = test_state(&temp);

        let startup = state.get_startup_state().unwrap();
        assert!(startup.active_vault.is_none());
        assert!(startup.recent_vaults.is_empty());

        let err = state.list_vault_tree().unwrap_err();
        assert_eq!(err.code, "NO_ACTIVE_VAULT");
    }

    #[test]
    fn create_open_note_lifecycle_and_auto_reopen_on_startup() {
        let temp = TempDir::new().unwrap();
        let vault_path = temp.path().join("StudyVault");
        let state = test_state(&temp);

        let created = state.create_vault(vault_path.to_str().unwrap()).unwrap();
        assert_eq!(created.vault.info.name, "StudyVault");
        assert_eq!(created.vault.config.attachments_folder, "attachments");
        assert!(created.vault.tree.is_empty());
        assert_eq!(created.recent_vaults.len(), 1);

        let note_result = state.create_note("Welcome", None).unwrap();
        assert_eq!(note_result.note.relative_path, "Welcome.md");
        assert_eq!(note_result.tree.len(), 1);

        state
            .write_note("Welcome.md", "# Welcome\n\nFirst line.\n")
            .unwrap();
        let loaded = state.read_note("Welcome.md").unwrap();
        assert_eq!(loaded.content, "# Welcome\n\nFirst line.\n");

        // Simulate app restart with a fresh AppState pointing at the same recent store.
        let restarted = test_state(&temp);
        let startup = restarted.get_startup_state().unwrap();
        let active = startup.active_vault.expect("should auto-open last vault");
        assert_eq!(active.info.name, "StudyVault");
        assert_eq!(active.tree.len(), 1);
        assert_eq!(startup.recent_vaults.len(), 1);

        let remaining = restarted
            .remove_recent_vault(vault_path.to_str().unwrap())
            .unwrap();
        assert!(remaining.is_empty());
    }

    #[test]
    fn folder_rename_move_delete_config_and_attachment_commands_work_end_to_end() {
        let temp = TempDir::new().unwrap();
        let vault_path = temp.path().join("KnowledgeVault");
        let state = test_state(&temp);
        state.create_vault(vault_path.to_str().unwrap()).unwrap();

        let folder = state.create_folder("Study", None).unwrap();
        assert_eq!(folder.entry.relative_path, "Study");

        let note = state.create_note("Draft", Some("Study")).unwrap();
        assert_eq!(note.note.relative_path, "Study/Draft.md");

        let renamed = state.rename_entry("Study/Draft.md", "Final").unwrap();
        assert_eq!(renamed.entry.relative_path, "Study/Final.md");

        let moved = state.move_entry("Study/Final.md", None).unwrap();
        assert_eq!(moved.entry.relative_path, "Final.md");

        let cfg = state.update_vault_config("media").unwrap();
        assert_eq!(cfg.config.attachments_folder, "media");

        let saved = state
            .save_attachment_bytes(
                "Final.md",
                b"png-bytes",
                Some("shot.png"),
                Some("image/png"),
            )
            .unwrap();
        assert_eq!(saved.relative_path, "media/shot.png");
        assert_eq!(saved.markdown, "![shot](media/shot.png)");

        let after_delete = state.delete_entry("Study", true).unwrap();
        assert_eq!(after_delete.len(), 1);
    }

    #[test]
    fn startup_falls_back_gracefully_when_last_vault_config_is_corrupted() {
        let temp = TempDir::new().unwrap();
        let vault_path = temp.path().join("BrokenVault");
        let state = test_state(&temp);
        state.create_vault(vault_path.to_str().unwrap()).unwrap();

        fs::write(vault_path.join(".open-notes/config.json"), "{ broken").unwrap();

        let restarted = test_state(&temp);
        let startup = restarted.get_startup_state().unwrap();
        assert!(startup.active_vault.is_none());
        assert_eq!(startup.recent_vaults.len(), 1);
    }
}
