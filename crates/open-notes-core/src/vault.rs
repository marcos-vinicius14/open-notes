use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::attachment::{
    save_attachment_bytes, save_attachment_from_path, validate_attachments_folder,
    validate_relative_config_path, SavedAttachment, DEFAULT_ATTACHMENTS_FOLDER,
};
use crate::error::CoreError;
use crate::trash::{OsTrashProvider, TrashProvider};

pub(crate) const OPEN_NOTES_DIR: &str = ".open-notes";
pub(crate) const LOCAL_DIR: &str = "local";
const GITIGNORE_FILE: &str = ".gitignore";
const CONFIG_FILE: &str = "config.json";
const DEFAULT_GITIGNORE: &str = "local/\n";

fn default_schema_version() -> u32 {
    1
}

fn default_attachments_folder() -> String {
    DEFAULT_ATTACHMENTS_FOLDER.to_string()
}

/// Portable Vault configuration stored in `.open-notes/config.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "default_attachments_folder")]
    pub attachments_folder: String,
    #[serde(default)]
    pub protected_paths: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for VaultConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            attachments_folder: default_attachments_folder(),
            protected_paths: Vec::new(),
            extra: BTreeMap::new(),
        }
    }
}

pub fn validate_protected_paths(raw_paths: &[String]) -> Result<Vec<String>, CoreError> {
    let mut normalized = Vec::with_capacity(raw_paths.len());
    let mut seen = HashSet::with_capacity(raw_paths.len());
    for raw in raw_paths {
        let clean = validate_relative_config_path("protectedPaths", raw)?;
        if seen.insert(clean.clone()) {
            normalized.push(clean);
        }
    }
    Ok(normalized)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    Folder,
    Note,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryLocation {
    pub kind: EntryKind,
    pub relative_path: String,
    pub name: String,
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

    /// Reads portable Vault configuration from `.open-notes/config.json`.
    pub fn config(&self) -> Result<VaultConfig, CoreError> {
        let config_path = self.root.join(OPEN_NOTES_DIR).join(CONFIG_FILE);
        let raw = fs::read_to_string(&config_path).map_err(|err| CoreError::ConfigCorrupted {
            path: config_path.clone(),
            reason: err.to_string(),
        })?;
        serde_json::from_str(&raw).map_err(|err| CoreError::ConfigCorrupted {
            path: config_path,
            reason: err.to_string(),
        })
    }

    /// Validates and persists the `attachmentsFolder` setting in `.open-notes/config.json`.
    pub fn update_attachments_folder(&self, raw_folder: &str) -> Result<VaultConfig, CoreError> {
        let normalized = validate_attachments_folder(raw_folder)?;
        let mut config = self.config()?;
        config.attachments_folder = normalized;
        let config_path = self.root.join(OPEN_NOTES_DIR).join(CONFIG_FILE);
        let mut serialized =
            serde_json::to_string_pretty(&config).map_err(|err| CoreError::ConfigCorrupted {
                path: config_path.clone(),
                reason: err.to_string(),
            })?;
        serialized.push('\n');
        atomic_write(&config_path, serialized.as_bytes())?;
        Ok(config)
    }

    /// Lists non-hidden folders and Markdown Notes recursively, excluding the configured attachments folder.
    /// Folders sort before Notes; within each group entries sort alphabetically
    /// case-insensitively with deterministic tie-breaking by exact name.
    pub fn list_tree(&self) -> Result<Vec<TreeEntry>, CoreError> {
        let excluded_folder = self
            .config()
            .ok()
            .and_then(|cfg| validate_attachments_folder(&cfg.attachments_folder).ok());
        let mut visited_dirs = HashSet::new();
        visited_dirs.insert(self.root.clone());
        self.walk_dir(
            &self.root,
            "",
            excluded_folder.as_deref(),
            &mut visited_dirs,
        )
    }

    fn walk_dir(
        &self,
        dir: &Path,
        rel_prefix: &str,
        excluded_folder: Option<&str>,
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
                if excluded_folder == Some(relative_path.as_str()) {
                    continue;
                }
                if !visited_dirs.insert(canonical.clone()) {
                    // Prevent symlink cycles inside the Vault.
                    continue;
                }
                let children =
                    self.walk_dir(&path, &relative_path, excluded_folder, visited_dirs)?;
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

    /// Atomically writes UTF-8 Markdown content to a Vault-relative Note path, safely creating
    /// any missing non-hidden intermediate directories inside the Vault root.
    pub fn write_note_creating_parents(
        &self,
        relative_path: &str,
        content: &str,
    ) -> Result<(), CoreError> {
        let _ = self.resolve_note_path(relative_path)?;
        if let Some(parent_rel) = parent_relative(relative_path) {
            let folder_segs: Vec<String> = parent_rel
                .split('/')
                .map(validate_folder_segment)
                .collect::<Result<Vec<_>, _>>()?;
            let _ = self.ensure_folder_chain(&folder_segs, relative_path)?;
        }
        self.write_note(relative_path, content)
    }

    /// Validates `raw_name`, appends `.md` if missing, and atomically creates an empty Note at the Vault root.
    pub fn create_note(&self, raw_name: &str) -> Result<NoteDocument, CoreError> {
        self.create_note_in(None, raw_name)
    }

    /// Validates `raw_name`, appends `.md` if missing, and atomically creates an empty Note
    /// inside `parent_relative_path` (or the Vault root when `None`).
    pub fn create_note_in(
        &self,
        parent_relative_path: Option<&str>,
        raw_name: &str,
    ) -> Result<NoteDocument, CoreError> {
        let (file_name, stem) = validate_note_segment(raw_name)?;
        let (parent_dir, parent_rel) = self.resolve_existing_folder(parent_relative_path)?;

        let target = parent_dir.join(&file_name);
        let relative_path = join_relative_path(parent_rel.as_deref(), &file_name);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(CoreError::NoteAlreadyExists(relative_path));
        }

        let temp = NamedTempFile::new_in(&parent_dir)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(&target).map_err(|err| {
            if err.error.kind() == std::io::ErrorKind::AlreadyExists {
                CoreError::NoteAlreadyExists(relative_path.clone())
            } else {
                CoreError::Io(err.error)
            }
        })?;

        Ok(NoteDocument {
            relative_path,
            name: stem,
            content: String::new(),
        })
    }

    /// Validates a full Vault-relative Note path (creating missing intermediate folders inside
    /// the Vault) and atomically creates an empty `.md` Note without clobbering existing files.
    pub fn create_note_at_path(&self, raw_relative_path: &str) -> Result<NoteDocument, CoreError> {
        let trimmed = raw_relative_path.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('/')
            || trimmed.ends_with('/')
            || trimmed.contains('\\')
        {
            return Err(CoreError::InvalidPath(raw_relative_path.to_string()));
        }

        let segments: Vec<&str> = trimmed.split('/').collect();
        let (last_seg, folder_segs) = segments
            .split_last()
            .ok_or_else(|| CoreError::InvalidPath(raw_relative_path.to_string()))?;

        if last_seg.to_ascii_lowercase().ends_with(".md.enc") {
            return Err(CoreError::InvalidPath(raw_relative_path.to_string()));
        }

        let mut clean_folders = Vec::with_capacity(folder_segs.len());
        for seg in folder_segs {
            clean_folders.push(validate_folder_segment(seg)?);
        }
        let (file_name, stem) = validate_note_segment(last_seg)?;

        let parent_rel = if clean_folders.is_empty() {
            None
        } else {
            Some(clean_folders.join("/"))
        };
        let relative_path = join_relative_path(parent_rel.as_deref(), &file_name);

        if let Ok(cfg) = self.config() {
            if let Ok(att) = validate_attachments_folder(&cfg.attachments_folder) {
                if relative_path == att
                    || relative_path
                        .strip_prefix(&att)
                        .is_some_and(|rest| rest.starts_with('/'))
                {
                    return Err(CoreError::InvalidPath(relative_path));
                }
            }
        }

        let canonical_parent = self.ensure_folder_chain(&clean_folders, &relative_path)?;

        let target = canonical_parent.join(&file_name);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(CoreError::NoteAlreadyExists(relative_path));
        }

        let temp = NamedTempFile::new_in(&canonical_parent)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(&target).map_err(|err| {
            if err.error.kind() == std::io::ErrorKind::AlreadyExists {
                CoreError::NoteAlreadyExists(relative_path.clone())
            } else {
                CoreError::Io(err.error)
            }
        })?;

        Ok(NoteDocument {
            relative_path,
            name: stem,
            content: String::new(),
        })
    }

    /// Creates a new folder inside `parent_relative_path` (or the Vault root when `None`).
    pub fn create_folder(
        &self,
        parent_relative_path: Option<&str>,
        raw_name: &str,
    ) -> Result<EntryLocation, CoreError> {
        let folder_name = validate_folder_segment(raw_name)?;
        let (parent_dir, parent_rel) = self.resolve_existing_folder(parent_relative_path)?;

        let target = parent_dir.join(&folder_name);
        let relative_path = join_relative_path(parent_rel.as_deref(), &folder_name);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(CoreError::EntryAlreadyExists(relative_path));
        }

        fs::create_dir(&target).map_err(|err| {
            if err.kind() == std::io::ErrorKind::AlreadyExists {
                CoreError::EntryAlreadyExists(relative_path.clone())
            } else {
                CoreError::Io(err)
            }
        })?;

        Ok(EntryLocation {
            kind: EntryKind::Folder,
            relative_path,
            name: folder_name,
        })
    }

    /// Renames a Note or folder in place, auto-appending `.md` for Notes and rejecting collisions.
    pub fn rename_entry(
        &self,
        relative_path: &str,
        new_name: &str,
    ) -> Result<EntryLocation, CoreError> {
        let (source, kind) = self.resolve_existing_entry(relative_path)?;
        let parent_dir = source
            .parent()
            .ok_or_else(|| CoreError::InvalidPath(relative_path.to_string()))?;
        let parent_rel = parent_relative(relative_path);

        let (new_segment, display_name) = match kind {
            EntryKind::Note => validate_note_segment(new_name)?,
            EntryKind::Folder => {
                let name = validate_folder_segment(new_name)?;
                (name.clone(), name)
            }
        };

        let new_relative_path = join_relative_path(parent_rel, &new_segment);
        if new_relative_path == relative_path {
            return Ok(EntryLocation {
                kind,
                relative_path: new_relative_path,
                name: display_name,
            });
        }

        let target = parent_dir.join(&new_segment);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(CoreError::EntryAlreadyExists(new_relative_path));
        }

        fs::rename(&source, &target)?;

        Ok(EntryLocation {
            kind,
            relative_path: new_relative_path,
            name: display_name,
        })
    }

    /// Moves a Note or folder into `destination_folder` (or the Vault root when `None`).
    pub fn move_entry(
        &self,
        relative_path: &str,
        destination_folder: Option<&str>,
    ) -> Result<EntryLocation, CoreError> {
        let (source, kind) = self.resolve_existing_entry(relative_path)?;
        let (dest_dir, dest_rel) = self.resolve_existing_folder(destination_folder)?;

        if kind == EntryKind::Folder {
            if let Some(dest) = dest_rel.as_deref() {
                if dest == relative_path || dest.starts_with(&format!("{relative_path}/")) {
                    return Err(CoreError::InvalidMoveDestination(format!(
                        "cannot move folder '{relative_path}' into '{dest}'"
                    )));
                }
            }
        }

        let file_name = relative_path
            .rsplit('/')
            .next()
            .ok_or_else(|| CoreError::InvalidPath(relative_path.to_string()))?;
        let new_relative_path = join_relative_path(dest_rel.as_deref(), file_name);
        let display_name = match kind {
            EntryKind::Note => strip_markdown_extension(file_name)
                .unwrap_or(file_name)
                .to_string(),
            EntryKind::Folder => file_name.to_string(),
        };

        if new_relative_path == relative_path {
            return Ok(EntryLocation {
                kind,
                relative_path: new_relative_path,
                name: display_name,
            });
        }

        let target = dest_dir.join(file_name);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(CoreError::EntryAlreadyExists(new_relative_path));
        }

        fs::rename(&source, &target)?;

        Ok(EntryLocation {
            kind,
            relative_path: new_relative_path,
            name: display_name,
        })
    }

    /// Deletes a Note or folder, moving it to the OS Trash by default unless `permanent` is true.
    pub fn delete_entry(&self, relative_path: &str, permanent: bool) -> Result<(), CoreError> {
        self.delete_entry_with_trash(relative_path, permanent, &OsTrashProvider)
    }

    /// Deletes a Note or folder using the provided `TrashProvider` (or permanently if `permanent` is true).
    pub fn delete_entry_with_trash(
        &self,
        relative_path: &str,
        permanent: bool,
        trash: &dyn TrashProvider,
    ) -> Result<(), CoreError> {
        let (target, kind) = self.resolve_existing_entry(relative_path)?;
        if permanent {
            match kind {
                EntryKind::Note => fs::remove_file(&target)?,
                EntryKind::Folder => fs::remove_dir_all(&target)?,
            }
            Ok(())
        } else {
            trash.trash_path(&target)
        }
    }

    /// Saves Attachment bytes into the Vault's configured attachments folder and returns a Markdown snippet.
    pub fn save_attachment_bytes(
        &self,
        note_relative_path: &str,
        bytes: &[u8],
        suggested_name: Option<&str>,
        mime_type: Option<&str>,
    ) -> Result<SavedAttachment, CoreError> {
        let config = self.config()?;
        save_attachment_bytes(
            &self.root,
            &config.attachments_folder,
            note_relative_path,
            bytes,
            suggested_name,
            mime_type,
        )
    }

    /// Copies an external file into the Vault's configured attachments folder and returns a Markdown snippet.
    pub fn save_attachment_from_path(
        &self,
        note_relative_path: &str,
        source_path: &Path,
    ) -> Result<SavedAttachment, CoreError> {
        let config = self.config()?;
        save_attachment_from_path(
            &self.root,
            &config.attachments_folder,
            note_relative_path,
            source_path,
        )
    }

    fn ensure_folder_chain(
        &self,
        clean_folders: &[String],
        relative_path: &str,
    ) -> Result<PathBuf, CoreError> {
        let mut parent_dir = self.root.clone();
        for seg in clean_folders {
            parent_dir.push(seg);
            match fs::symlink_metadata(&parent_dir) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        let canonical = fs::canonicalize(&parent_dir)
                            .map_err(|_| CoreError::InvalidPath(relative_path.to_string()))?;
                        if !canonical.starts_with(&self.root) || !canonical.is_dir() {
                            return Err(CoreError::InvalidPath(relative_path.to_string()));
                        }
                    } else if !meta.is_dir() {
                        return Err(CoreError::InvalidPath(relative_path.to_string()));
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    fs::create_dir(&parent_dir)?;
                }
                Err(err) => return Err(CoreError::Io(err)),
            }
        }
        let canonical_parent = fs::canonicalize(&parent_dir)
            .map_err(|_| CoreError::InvalidPath(relative_path.to_string()))?;
        if !canonical_parent.starts_with(&self.root) || !canonical_parent.is_dir() {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }
        Ok(canonical_parent)
    }

    fn resolve_existing_folder(
        &self,
        relative_path: Option<&str>,
    ) -> Result<(PathBuf, Option<String>), CoreError> {
        let Some(raw) = relative_path.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok((self.root.clone(), None));
        };

        let target = self.resolve_non_hidden_relative_path(raw)?;
        match fs::symlink_metadata(&target) {
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(CoreError::FolderNotFound(raw.to_string()));
            }
            Err(err) => return Err(CoreError::Io(err)),
        }

        let canonical =
            fs::canonicalize(&target).map_err(|_| CoreError::InvalidPath(raw.to_string()))?;
        if !canonical.starts_with(&self.root) {
            return Err(CoreError::InvalidPath(raw.to_string()));
        }
        if !canonical.is_dir() {
            return Err(CoreError::FolderNotFound(raw.to_string()));
        }

        Ok((canonical, Some(raw.to_string())))
    }

    fn resolve_existing_entry(
        &self,
        relative_path: &str,
    ) -> Result<(PathBuf, EntryKind), CoreError> {
        let target = self.resolve_non_hidden_relative_path(relative_path)?;
        let meta = match fs::symlink_metadata(&target) {
            Ok(meta) => meta,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                if strip_markdown_extension(relative_path).is_some() {
                    return Err(CoreError::NoteNotFound(relative_path.to_string()));
                }
                return Err(CoreError::FolderNotFound(relative_path.to_string()));
            }
            Err(err) => return Err(CoreError::Io(err)),
        };

        if meta.file_type().is_symlink() {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }

        let canonical = fs::canonicalize(&target)
            .map_err(|_| CoreError::InvalidPath(relative_path.to_string()))?;
        if !canonical.starts_with(&self.root) || canonical == self.root {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }

        if canonical.is_dir() {
            Ok((canonical, EntryKind::Folder))
        } else if canonical.is_file() {
            let last_seg = relative_path.rsplit('/').next().unwrap_or("");
            if strip_markdown_extension(last_seg).is_none() {
                return Err(CoreError::InvalidPath(relative_path.to_string()));
            }
            Ok((canonical, EntryKind::Note))
        } else {
            Err(CoreError::InvalidPath(relative_path.to_string()))
        }
    }

    fn resolve_non_hidden_relative_path(&self, relative_path: &str) -> Result<PathBuf, CoreError> {
        if relative_path.is_empty()
            || relative_path.contains('\\')
            || relative_path.starts_with('/')
            || relative_path.ends_with('/')
        {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }

        let mut target = self.root.clone();
        for segment in relative_path.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." || segment.starts_with('.') {
                return Err(CoreError::InvalidPath(relative_path.to_string()));
            }
            target.push(segment);
        }

        let rel_path = Path::new(relative_path);
        if rel_path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }

        Ok(target)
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

fn validate_note_segment(raw_name: &str) -> Result<(String, String), CoreError> {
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

    Ok((file_name, stem))
}

fn validate_folder_segment(raw_name: &str) -> Result<String, CoreError> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.starts_with('.')
        || trimmed.chars().any(is_illegal_note_name_char)
    {
        return Err(CoreError::InvalidFolderName(raw_name.to_string()));
    }
    Ok(trimmed.to_string())
}

fn join_relative_path(parent: Option<&str>, name: &str) -> String {
    match parent {
        Some(p) if !p.is_empty() => format!("{p}/{name}"),
        _ => name.to_string(),
    }
}

fn parent_relative(relative_path: &str) -> Option<&str> {
    relative_path.rsplit_once('/').map(|(parent, _)| parent)
}

fn is_illegal_note_name_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

pub(crate) fn strip_markdown_extension(file_name: &str) -> Option<&str> {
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
