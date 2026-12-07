use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::error::CoreError;

const OPEN_NOTES_DIR: &str = ".open-notes";
const LOCAL_DIR: &str = "local";
const GITIGNORE_FILE: &str = ".gitignore";
const CONFIG_FILE: &str = "config.json";
const DEFAULT_GITIGNORE: &str = "local/\n";

fn default_schema_version() -> u32 {
    1
}

/// Portable Vault configuration stored in `.open-notes/config.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for VaultConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            extra: BTreeMap::new(),
        }
    }
}

/// Public metadata describing an open Vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultInfo {
    pub name: String,
    pub path: String,
}

/// Entry in a Vault's file tree (either a folder or a Markdown Note).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TreeEntry {
    Folder {
        name: String,
        relative_path: String,
        children: Vec<TreeEntry>,
    },
    Note {
        name: String,
        relative_path: String,
    },
}

/// A Markdown Note loaded from a Vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDocument {
    pub relative_path: String,
    pub name: String,
    pub content: String,
}

/// A user-chosen directory on disk containing Notes, subfolders, and `.open-notes` metadata.
#[derive(Debug, Clone)]
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    /// Opens an existing directory as a Vault, initializing `.open-notes` metadata non-destructively.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, CoreError> {
        let root = root.as_ref();
        if !root.exists() {
            return Err(CoreError::VaultNotFound(root.to_path_buf()));
        }
        if !root.is_dir() {
            return Err(CoreError::NotADirectory(root.to_path_buf()));
        }

        let canonical_root = fs::canonicalize(root)?;
        initialize_open_notes_layout(&canonical_root)?;
        Ok(Self {
            root: canonical_root,
        })
    }

    /// Creates a new Vault directory if absent and initializes `.open-notes` metadata non-destructively.
    pub fn create(root: impl AsRef<Path>) -> Result<Self, CoreError> {
        let root = root.as_ref();
        if root.exists() && !root.is_dir() {
            return Err(CoreError::NotADirectory(root.to_path_buf()));
        }
        fs::create_dir_all(root)?;
        let canonical_root = fs::canonicalize(root)?;
        initialize_open_notes_layout(&canonical_root)?;
        Ok(Self {
            root: canonical_root,
        })
    }

    /// Canonical path of the Vault root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Basic display metadata for this Vault.
    pub fn info(&self) -> VaultInfo {
        let path_str = self.root.to_string_lossy().into_owned();
        let name = self
            .root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| path_str.clone());

        VaultInfo {
            name,
            path: path_str,
        }
    }

    /// Lists non-hidden folders and Markdown Notes recursively.
    /// Folders sort before Notes; within each group entries sort alphabetically
    /// case-insensitively with deterministic tie-breaking by exact name.
    pub fn list_tree(&self) -> Result<Vec<TreeEntry>, CoreError> {
        let mut visited_dirs = HashSet::new();
        visited_dirs.insert(self.root.clone());
        self.walk_dir(&self.root, "", &mut visited_dirs)
    }

    fn walk_dir(
        &self,
        dir: &Path,
        rel_prefix: &str,
        visited_dirs: &mut HashSet<PathBuf>,
    ) -> Result<Vec<TreeEntry>, CoreError> {
        let mut entries = Vec::new();

        for item in fs::read_dir(dir)? {
            let item = item?;
            let file_name_os = item.file_name();
            let Some(file_name) = file_name_os.to_str() else {
                continue;
            };

            if file_name.starts_with('.') {
                continue;
            }

            let path = item.path();
            let Ok(canonical) = fs::canonicalize(&path) else {
                // Skip broken symlinks or inaccessible entries.
                continue;
            };
            if !canonical.starts_with(&self.root) {
                // Skip symlinks escaping the Vault root.
                continue;
            }

            let relative_path = if rel_prefix.is_empty() {
                file_name.to_string()
            } else {
                format!("{rel_prefix}/{file_name}")
            };

            if canonical.is_dir() {
                if !visited_dirs.insert(canonical.clone()) {
                    // Prevent symlink cycles inside the Vault.
                    continue;
                }
                let children = self.walk_dir(&path, &relative_path, visited_dirs)?;
                visited_dirs.remove(&canonical);
                entries.push(TreeEntry::Folder {
                    name: file_name.to_string(),
                    relative_path,
                    children,
                });
            } else if canonical.is_file() {
                if let Some(stem) = strip_markdown_extension(file_name) {
                    entries.push(TreeEntry::Note {
                        name: stem.to_string(),
                        relative_path,
                    });
                }
            }
        }

        entries.sort_by(compare_tree_entries);
        Ok(entries)
    }

    /// Reads a Markdown Note by its Vault-relative forward-slash path without altering line endings.
    pub fn read_note(&self, relative_path: &str) -> Result<NoteDocument, CoreError> {
        let (target, stem) = self.resolve_note_path(relative_path)?;

        match fs::symlink_metadata(&target) {
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(CoreError::NoteNotFound(relative_path.to_string()));
            }
            Err(err) => return Err(CoreError::Io(err)),
        }

        let canonical = fs::canonicalize(&target)
            .map_err(|_| CoreError::InvalidPath(relative_path.to_string()))?;
        if !canonical.starts_with(&self.root) {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }
        if !canonical.is_file() {
            return Err(CoreError::NoteNotFound(relative_path.to_string()));
        }

        let bytes = fs::read(&canonical)?;
        let content = String::from_utf8(bytes)
            .map_err(|_| CoreError::InvalidUtf8(relative_path.to_string()))?;

        Ok(NoteDocument {
            relative_path: relative_path.to_string(),
            name: stem,
            content,
        })
    }

    /// Atomically writes UTF-8 Markdown content to a Vault-relative Note path.
    pub fn write_note(&self, relative_path: &str, content: &str) -> Result<(), CoreError> {
        let (target, _stem) = self.resolve_note_path(relative_path)?;

        let parent = target
            .parent()
            .ok_or_else(|| CoreError::InvalidPath(relative_path.to_string()))?;
        if !parent.is_dir() {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }
        let canonical_parent = fs::canonicalize(parent)
            .map_err(|_| CoreError::InvalidPath(relative_path.to_string()))?;
        if !canonical_parent.starts_with(&self.root) {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }

        if fs::symlink_metadata(&target).is_ok() {
            let canonical_target = fs::canonicalize(&target)
                .map_err(|_| CoreError::InvalidPath(relative_path.to_string()))?;
            if !canonical_target.starts_with(&self.root) || canonical_target.is_dir() {
                return Err(CoreError::InvalidPath(relative_path.to_string()));
            }
        }

        atomic_write(&target, content.as_bytes())
    }

    /// Validates `raw_name`, appends `.md` if missing, and atomically creates an empty Note at the Vault root.
    pub fn create_note(&self, raw_name: &str) -> Result<NoteDocument, CoreError> {
        let trimmed = raw_name.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('.')
            || trimmed.chars().any(is_illegal_note_name_char)
        {
            return Err(CoreError::InvalidNoteName(raw_name.to_string()));
        }

        let (file_name, stem) = if let Some(stem) = strip_markdown_extension(trimmed) {
            (trimmed.to_string(), stem.to_string())
        } else {
            (format!("{trimmed}.md"), trimmed.to_string())
        };

        if stem.trim().is_empty() {
            return Err(CoreError::InvalidNoteName(raw_name.to_string()));
        }

        let target = self.root.join(&file_name);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(CoreError::NoteAlreadyExists(file_name));
        }

        let temp = NamedTempFile::new_in(&self.root)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(&target).map_err(|err| {
            if err.error.kind() == std::io::ErrorKind::AlreadyExists {
                CoreError::NoteAlreadyExists(file_name.clone())
            } else {
                CoreError::Io(err.error)
            }
        })?;

        Ok(NoteDocument {
            relative_path: file_name,
            name: stem,
            content: String::new(),
        })
    }

    fn resolve_note_path(&self, relative_path: &str) -> Result<(PathBuf, String), CoreError> {
        if relative_path.is_empty()
            || relative_path.contains('\\')
            || relative_path.starts_with('/')
            || relative_path.ends_with('/')
        {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }

        let mut target = self.root.clone();
        let mut last_segment = "";
        for segment in relative_path.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(CoreError::InvalidPath(relative_path.to_string()));
            }
            target.push(segment);
            last_segment = segment;
        }

        let rel_path = Path::new(relative_path);
        if rel_path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }

        let stem = strip_markdown_extension(last_segment)
            .ok_or_else(|| CoreError::InvalidPath(relative_path.to_string()))?
            .to_string();

        Ok((target, stem))
    }
}

fn is_illegal_note_name_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

fn strip_markdown_extension(file_name: &str) -> Option<&str> {
    let bytes = file_name.as_bytes();
    if bytes.len() > 3 && bytes[bytes.len() - 3..].eq_ignore_ascii_case(b".md") {
        Some(&file_name[..file_name.len() - 3])
    } else {
        None
    }
}

fn compare_tree_entries(a: &TreeEntry, b: &TreeEntry) -> Ordering {
    let (a_is_folder, a_name) = match a {
        TreeEntry::Folder { name, .. } => (true, name.as_str()),
        TreeEntry::Note { name, .. } => (false, name.as_str()),
    };
    let (b_is_folder, b_name) = match b {
        TreeEntry::Folder { name, .. } => (true, name.as_str()),
        TreeEntry::Note { name, .. } => (false, name.as_str()),
    };

    match (a_is_folder, b_is_folder) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => a_name
            .to_lowercase()
            .cmp(&b_name.to_lowercase())
            .then_with(|| a_name.cmp(b_name)),
    }
}

fn initialize_open_notes_layout(root: &Path) -> Result<(), CoreError> {
    let meta_dir = root.join(OPEN_NOTES_DIR);
    let local_dir = meta_dir.join(LOCAL_DIR);
    fs::create_dir_all(&local_dir)?;

    let gitignore_path = meta_dir.join(GITIGNORE_FILE);
    if !gitignore_path.exists() {
        atomic_write(&gitignore_path, DEFAULT_GITIGNORE.as_bytes())?;
    }

    let config_path = meta_dir.join(CONFIG_FILE);
    if config_path.exists() {
        let raw = fs::read_to_string(&config_path).map_err(|err| CoreError::ConfigCorrupted {
            path: config_path.clone(),
            reason: err.to_string(),
        })?;
        let _parsed: VaultConfig =
            serde_json::from_str(&raw).map_err(|err| CoreError::ConfigCorrupted {
                path: config_path.clone(),
                reason: err.to_string(),
            })?;
    } else {
        let default_config = VaultConfig::default();
        let mut serialized = serde_json::to_string_pretty(&default_config).map_err(|err| {
            CoreError::ConfigCorrupted {
                path: config_path.clone(),
                reason: err.to_string(),
            }
        })?;
        serialized.push('\n');
        atomic_write(&config_path, serialized.as_bytes())?;
    }

    Ok(())
}

pub(crate) fn atomic_write(target: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let parent = target.parent().ok_or_else(|| {
        CoreError::InvalidPath(format!(
            "target has no parent directory: {}",
            target.display()
        ))
    })?;
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(target).map_err(|err| err.error)?;
    Ok(())
}
