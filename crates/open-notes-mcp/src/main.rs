//! Open Notes local MCP bridge. Currently only reports its version.

fn main() {
    // `--version` and no-args both print the version for now.
    println!(
        "open-notes-mcp {} (core {})",
        env!("CARGO_PKG_VERSION"),
        open_notes_core::VERSION
    );
}
