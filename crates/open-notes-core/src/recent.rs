use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::vault::atomic_write;

const MAX_RECENT_VAULTS: usize = 20;

fn default_schema_version() -> u32 {
    1
}

/// Public representation of a recently opened Vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentVault {
    pub path: String,
    pub name: String,
    pub last_opened_ms: u64,
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedRecentVault {
    path: String,
    name: String,
    last_opened_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecentVaultsFile {
    #[serde(default = "default_schema_version")]
    schema_version: u32,
    #[serde(default)]
    vaults: Vec<PersistedRecentVault>,
}

impl Default for RecentVaultsFile {
    fn default() -> Self {
        Self {
            schema_version: 1,
            vaults: Vec::new(),
        }
    }
}

/// Persistent store for recently opened Vaults in the OS app config directory.
#[derive(Debug, Clone)]
pub struct RecentVaultsStore {
    store_path: PathBuf,
}

impl RecentVaultsStore {
    pub fn new(store_path: PathBuf) -> Self {
        Self { store_path }
    }

    pub fn store_path(&self) -> &Path {
        &self.store_path
    }

    /// Returns recent Vaults sorted most-recent-first, enriched with live `exists` status.
    pub fn list(&self) -> Result<Vec<RecentVault>, CoreError> {
        let mut data = self.load_file()?;
        data.vaults
            .sort_by_key(|entry| std::cmp::Reverse(entry.last_opened_ms));
        Ok(data.vaults.into_iter().map(enrich_entry).collect())
    }

    /// Records that `vault_path` was opened, moving it to the front, deduplicating, and capping at 20.
    pub fn record_open(&self, vault_path: &Path) -> Result<Vec<RecentVault>, CoreError> {
        let normalized = normalize_path(vault_path);
        let path_str = normalized.to_string_lossy().into_owned();
        let name = vault_display_name(&normalized, &path_str);

        let mut data = self.load_file()?;
        data.vaults.retain(|entry| entry.path != path_str);

        let now_ms = current_epoch_ms();
        let max_existing = data
            .vaults
            .iter()
            .map(|entry| entry.last_opened_ms)
            .max()
            .unwrap_or(0);
        let last_opened_ms = now_ms.max(max_existing);

        data.vaults.insert(
            0,
            PersistedRecentVault {
                path: path_str,
                name,
                last_opened_ms,
            },
        );
        data.vaults.truncate(MAX_RECENT_VAULTS);
        self.save_file(&data)?;

        Ok(data.vaults.into_iter().map(enrich_entry).collect())
    }

    /// Removes `vault_path` from the recent Vaults list and persists the change atomically.
    pub fn remove(&self, vault_path: &Path) -> Result<Vec<RecentVault>, CoreError> {
        let raw_str = vault_path.to_string_lossy().into_owned();
        let normalized_str = normalize_path(vault_path).to_string_lossy().into_owned();

        let mut data = self.load_file()?;
        data.vaults
            .retain(|entry| entry.path != raw_str && entry.path != normalized_str);
        self.save_file(&data)?;

        Ok(data.vaults.into_iter().map(enrich_entry).collect())
    }

    /// Returns the most recent Vault path whose directory still exists on disk.
    pub fn last_existing(&self) -> Result<Option<PathBuf>, CoreError> {
        let entries = self.list()?;
        Ok(entries
            .into_iter()
            .find(|entry| entry.exists)
            .map(|entry| PathBuf::from(entry.path)))
    }

    fn load_file(&self) -> Result<RecentVaultsFile, CoreError> {
        if !self.store_path.exists() {
            return Ok(RecentVaultsFile::default());
        }
        let raw = fs::read_to_string(&self.store_path)?;
        serde_json::from_str(&raw).map_err(|err| CoreError::ConfigCorrupted {
            path: self.store_path.clone(),
            reason: err.to_string(),
        })
    }

    fn save_file(&self, data: &RecentVaultsFile) -> Result<(), CoreError> {
        if let Some(parent) = self.store_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut serialized =
            serde_json::to_string_pretty(data).map_err(|err| CoreError::ConfigCorrupted {
                path: self.store_path.clone(),
                reason: err.to_string(),
            })?;
        serialized.push('\n');
        atomic_write(&self.store_path, serialized.as_bytes())
    }
}

fn enrich_entry(entry: PersistedRecentVault) -> RecentVault {
    let exists = Path::new(&entry.path).is_dir();
    RecentVault {
        path: entry.path,
        name: entry.name,
        last_opened_ms: entry.last_opened_ms,
        exists,
    }
}

fn normalize_path(path: &Path) -> PathBuf {
    if let Ok(canonical) = fs::canonicalize(path) {
        return canonical;
    }
    if let (Some(parent), Some(file_name)) = (path.parent(), path.file_name()) {
        if let Ok(canonical_parent) = fs::canonicalize(parent) {
            return canonical_parent.join(file_name);
        }
    }
    path.to_path_buf()
}

fn vault_display_name(path: &Path, fallback: &str) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}
