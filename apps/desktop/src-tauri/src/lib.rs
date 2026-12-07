use std::fs;
use std::path::Path;
use std::sync::Mutex;

use open_notes_core::error::ErrorPayload;
use open_notes_core::recent::{RecentVault, RecentVaultsStore};
use open_notes_core::vault::{NoteDocument, TreeEntry, Vault, VaultInfo};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

/// Active Vault metadata and file tree returned to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultSession {
    pub info: VaultInfo,
    pub tree: Vec<TreeEntry>,
}

/// Initial state loaded by the UI on startup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupState {
    pub active_vault: Option<VaultSession>,
    pub recent_vaults: Vec<RecentVault>,
}

/// Result of opening or creating a Vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

    pub fn create_note(&self, name: &str) -> Result<CreateNoteResult, ErrorPayload> {
        let guard = lock_vault(&self.active_vault)?;
        let vault = require_active_vault(&guard)?;
        let note = vault.create_note(name)?;
        let tree = vault.list_tree()?;
        Ok(CreateNoteResult { note, tree })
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
    let tree = vault.list_tree()?;
    Ok(VaultSession {
        info: vault.info(),
        tree,
    })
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
fn get_startup_state(state: State<'_, AppState>) -> Result<StartupState, ErrorPayload> {
    state.get_startup_state()
}

#[tauri::command]
fn open_vault(path: String, state: State<'_, AppState>) -> Result<VaultSwitchResult, ErrorPayload> {
    state.open_vault(&path)
}

#[tauri::command]
fn create_vault(
    path: String,
    state: State<'_, AppState>,
) -> Result<VaultSwitchResult, ErrorPayload> {
    state.create_vault(&path)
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
fn create_note(name: String, state: State<'_, AppState>) -> Result<CreateNoteResult, ErrorPayload> {
    state.create_note(&name)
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
        assert!(created.vault.tree.is_empty());
        assert_eq!(created.recent_vaults.len(), 1);

        let note_result = state.create_note("Welcome").unwrap();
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
