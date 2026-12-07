//! Open Notes core library. Must stay free of any Tauri/UI dependency.

pub mod error;
pub mod recent;
pub mod vault;

/// Version of the core library.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
