//! Open Notes core library. Must stay free of any Tauri/UI dependency.

pub mod attachment;
pub mod error;
pub mod index;
pub mod markdown;
pub mod recent;
pub mod rewrite;
pub mod trash;
pub mod vault;
pub mod watcher;

/// Version of the core library.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
