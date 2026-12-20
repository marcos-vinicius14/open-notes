# Open Notes

A local-first, modular desktop app for personal notes and study. Your **Notes** are plain Markdown files living in **Vaults** (ordinary folders on your disk). Functionality is extended by optional **Plugins** that run under explicit, user-granted **Capabilities**, and a local MCP bridge (`open-notes-mcp`) lets AI tools work with your **Vault** without leaving your machine.

> **Status: pre-alpha.** Nothing is stable yet; expect breaking changes.

## Tech stack

- **100% Rust / Cargo** workspace (`edition = "2021"`, `resolver = "2"`):
  - `open-notes-core`: UI-agnostic core library (**Vault**, **Note**, **Attachment**, recent **Vaults**, OS Trash)
  - `open-notes-desktop`: native GPU-rendered desktop app built with [`anomalyco/rune`](https://github.com/anomalyco/rune) (`#![forbid(unsafe_code)]`)
  - `open-notes-mcp`: local MCP `stdio` bridge binary
- **Native headless E2E testing** using Rune's feature-gated `tooling` runner (`--script`, `--tree`, `--snap`) under Mesa `llvmpipe`

## Repository layout

```
Cargo.toml                Rust workspace root
Makefile                  Unified dev, verify, E2E, and build targets
.githooks/pre-commit      Shell pre-commit hook (rustfmt + clippy)
crates/open-notes-core/   UI-agnostic core library
crates/open-notes-mcp/    MCP stdio bridge binary
apps/desktop/             Rune desktop application (crate open-notes-desktop)
apps/desktop/tests/       Native headless E2E suites (--features tooling)
docs/adr/                 Architecture Decision Records
```

## Prerequisites

- [Rust](https://rustup.rs) (stable, with `rustfmt` and `clippy`)
- Native OS graphics/windowing build dependencies:
  - **Linux** (Debian/Ubuntu):
    `pkg-config libxkbcommon-dev libwayland-dev libfontconfig1-dev libfreetype-dev libdbus-1-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libx11-dev`
    (For headless E2E under software rendering: `mesa-vulkan-drivers libgl1-mesa-dri libegl1`)
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
  - **Windows**: Microsoft C++ Build Tools

## Development

### Quick start with `Makefile` (Linux / macOS)

```sh
make setup      # register .githooks/pre-commit and fetch Rust dependencies
make dev        # run the desktop app in the foreground (Ctrl+C to stop)
make up         # start the desktop app in the background
make logs       # follow logs from the background app
make status     # check whether the background app is running
make down       # stop the background app cleanly
make verify     # rustfmt --check, clippy -D warnings (with & without tooling), cargo test
make test-e2e   # run all 4 native Rune headless E2E suites under llvmpipe
make build      # build optimized release binary (without tooling)
```

### Direct Cargo commands (Linux, macOS, and Windows)

```sh
git config core.hooksPath .githooks
cargo run -p open-notes-desktop
cargo build --release -p open-notes-desktop
cargo run -p open-notes-mcp -- --version
cargo test --workspace
```

## Contributing

Contributions are welcome in two ways:

1. **Open a Pull Request:** Read [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow, commit conventions, and pull request guidelines, and review [GLOSSARY.md](GLOSSARY.md) and [docs/roadmap.md](docs/roadmap.md) to align with our domain terminology and roadmap.
2. **Have your agent open an issue:** Have your coding agent [open an issue](https://github.com/marcos-vinicius14/open-notes/issues) describing the bug, reproduction steps, or feature idea — the maintainer will review it later.

Run verification before opening a pull request:

```sh
make verify     # cargo fmt --check, cargo clippy -D warnings, cargo test --workspace
make test-e2e   # native Rune headless E2E suites under llvmpipe
make format     # auto-format all Rust crates with rustfmt
```

Running `make setup` activates `.githooks/pre-commit`, which checks `rustfmt` on staged `.rs` files and runs `cargo clippy --workspace --all-targets -- -D warnings` before each commit.

## License

[MIT](LICENSE)
