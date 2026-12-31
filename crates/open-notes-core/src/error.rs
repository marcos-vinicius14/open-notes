use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Domain and I/O errors produced by `open-notes-core`.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("vault not found: {0}")]
    VaultNotFound(PathBuf),

    #[error("path is not a directory: {0}")]
    NotADirectory(PathBuf),

    #[error("invalid path: {0}")]
    InvalidPath(String),

    #[error("invalid note name: {0}")]
    InvalidNoteName(String),

    #[error("invalid folder name: {0}")]
    InvalidFolderName(String),

    #[error("note not found: {0}")]
    NoteNotFound(String),

    #[error("folder not found: {0}")]
    FolderNotFound(String),

    #[error("note already exists: {0}")]
    NoteAlreadyExists(String),

    #[error("entry already exists: {0}")]
    EntryAlreadyExists(String),

    #[error("invalid move destination: {0}")]
    InvalidMoveDestination(String),

    #[error("operating system trash is unavailable: {0}")]
    TrashUnavailable(String),

    #[error("invalid configuration value for {field}: {reason}")]
    InvalidConfigValue { field: String, reason: String },

    #[error("attachment source file not found: {0}")]
    AttachmentSourceNotFound(PathBuf),

    #[error("file is not valid UTF-8: {0}")]
    InvalidUtf8(String),

    #[error("corrupted configuration at {path}: {reason}")]
    ConfigCorrupted { path: PathBuf, reason: String },

    #[error("index error: {0}")]
    Index(String),

    #[error("watcher error: {0}")]
    Watcher(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl CoreError {
    /// Stable machine-readable error code for IPC and UI error handling.
    pub fn code(&self) -> &'static str {
        match self {
            Self::VaultNotFound(_) => "VAULT_NOT_FOUND",
            Self::NotADirectory(_) => "NOT_A_DIRECTORY",
            Self::InvalidPath(_) => "INVALID_PATH",
            Self::InvalidNoteName(_) => "INVALID_NOTE_NAME",
            Self::InvalidFolderName(_) => "INVALID_FOLDER_NAME",
            Self::NoteNotFound(_) => "NOTE_NOT_FOUND",
            Self::FolderNotFound(_) => "FOLDER_NOT_FOUND",
            Self::NoteAlreadyExists(_) => "NOTE_ALREADY_EXISTS",
            Self::EntryAlreadyExists(_) => "ENTRY_ALREADY_EXISTS",
            Self::InvalidMoveDestination(_) => "INVALID_MOVE_DESTINATION",
            Self::TrashUnavailable(_) => "TRASH_UNAVAILABLE",
            Self::InvalidConfigValue { .. } => "INVALID_CONFIG_VALUE",
            Self::AttachmentSourceNotFound(_) => "ATTACHMENT_SOURCE_NOT_FOUND",
            Self::InvalidUtf8(_) => "INVALID_UTF8",
            Self::ConfigCorrupted { .. } => "CONFIG_CORRUPTED",
            Self::Index(_) => "INDEX_ERROR",
            Self::Watcher(_) => "WATCHER_ERROR",
            Self::Io(_) => "IO_ERROR",
        }
    }
}

/// Serializable error payload for IPC boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

impl ErrorPayload {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl From<&CoreError> for ErrorPayload {
    fn from(err: &CoreError) -> Self {
        Self {
            code: err.code().to_string(),
            message: err.to_string(),
        }
    }
}

impl From<CoreError> for ErrorPayload {
    fn from(err: CoreError) -> Self {
        Self::from(&err)
    }
}
