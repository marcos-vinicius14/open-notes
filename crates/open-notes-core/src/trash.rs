use std::path::Path;

use crate::error::CoreError;

/// Abstraction over operating-system Trash / Recycle Bin deletion so core tests
/// remain deterministic and never pollute the developer's real Trash.
pub trait TrashProvider: Send + Sync {
    fn trash_path(&self, path: &Path) -> Result<(), CoreError>;
}

/// Default `TrashProvider` backed by the operating system's Trash / Recycle Bin.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsTrashProvider;

impl TrashProvider for OsTrashProvider {
    fn trash_path(&self, path: &Path) -> Result<(), CoreError> {
        trash::delete(path).map_err(|err| CoreError::TrashUnavailable(err.to_string()))
    }
}
