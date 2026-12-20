# Contributing to Open Notes

Thank you for your interest in contributing to **Open Notes**! We appreciate bug reports, documentation improvements, design feedback, and pull requests.

Please note that this project follows a [Code of Conduct](CODE_OF_CONDUCT.md). By participating, you agree to uphold its standards.

---

## Ways to Contribute

1. **Open a Pull Request** — follow the setup, guidelines, and verification steps below to submit a PR against `main`.
2. **Have your coding agent open an issue** — have your agent [open an issue](https://github.com/marcos-vinicius14/open-notes/issues) with a clear description of the bug, reproduction details, or feature idea, and the maintainer will review and triage it later.

---

## Before You Start

- **Roadmap & Issues**: Check the open [GitHub Issues](https://github.com/marcos-vinicius14/open-notes/issues) and [docs/roadmap.md](docs/roadmap.md).
- **Domain Language**: Read [GLOSSARY.md](GLOSSARY.md) so code, UI strings, and documentation use our canonical terms (**Vault**, **Note**, **Attachment**, **Frontmatter**, **Backlink**, **Protected Note**, **Index**, **Plugin**, **Capability**, **Change Proposal**, **Backup**, **Sync**).
- **Architecture Decisions**: Review [docs/adr/](docs/adr/) for key trade-offs governing the project.
- **Language**: All code, comments, commit messages, PR descriptions, and documentation are written in **English**.

---

## Local Development Setup

### Prerequisites

- **Rust** (stable toolchain with `rustfmt` and `clippy`)
- Native OS windowing/graphics libraries:
  - **Linux** (Debian/Ubuntu): `pkg-config libxkbcommon-dev libwayland-dev libfontconfig1-dev libfreetype-dev libdbus-1-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libx11-dev`
  - **Headless E2E on Linux**: `mesa-vulkan-drivers libgl1-mesa-dri libegl1`
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
  - **Windows**: Microsoft C++ Build Tools

### Running Locally

```sh
make setup    # enable .githooks/pre-commit and fetch Rust crates
make up       # start open-notes-desktop in the background (or `make dev` in the foreground)
make logs     # follow logs when running in the background
make down     # stop the background app cleanly
```

On Windows (or without `make`), run `cargo run -p open-notes-desktop`.

---

## Architecture & Coding Guidelines

- **Keep `open-notes-core` UI-agnostic**: `crates/open-notes-core` must never depend on Rune or GUI APIs so it remains reusable by both `open-notes-desktop` and `open-notes-mcp`.
- **Desktop shell (`apps/desktop`)**: Pure Rust crate (`open-notes-desktop`, `#![forbid(unsafe_code)]`) built on `anomalyco/rune` (pinned by Git revision in `apps/desktop/Cargo.toml`). Use the Cajueiro Light/Dark palettes and keep every interactive element accessible with explicit `key`, `role`, and `label` attributes.
- **Testing seams**:
  - Rust core & MCP tests run against **real temporary directories on disk** (never mock the filesystem or SQLite).
  - Desktop E2E tests run the real `open-notes-desktop` binary (`--features tooling`) via Rune's headless runner under `llvmpipe` with isolated `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, and real OS Trash.
  - Pure-state unit tests inside `apps/desktop/src/` cover edge/fault cases unreachable cleanly via black-box E2E (e.g. `TrashUnavailable` fallback, corrupted preferences recovery, CRLF round-trips, image path-traversal sanitization).

---

## Branching & Commit Conventions

The `main` branch is protected — direct pushes are disabled. Always work on a dedicated branch:

```sh
git checkout -b feat/short-description
```

We use **Conventional Commits** (`type(scope): imperative English summary`):

- **Types**: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`
- **Examples**:
  - `feat(core): add note rename and move operations`
  - `fix(desktop): preserve cursor position when toggling editor mode`
  - `docs: update migration status in README`
  - `chore(tooling): tighten clippy checks in pre-commit hook`
- Group logically distinct changes into separate atomic commits.

---

## Verification Before Opening a Pull Request

Run the same checks locally that CI runs automatically:

```sh
make verify     # cargo fmt --all -- --check, cargo clippy -D warnings (default & tooling), cargo test --workspace
make test-e2e   # all 4 native Rune headless E2E suites under llvmpipe
make build      # production release binary (without tooling)
```

To auto-format your changes:

```sh
make format
```

---

## Pull Request Process

1. Push your branch to your fork (or a feature branch) and open a Pull Request against `main`.
2. Fill in the Pull Request template, referencing any related issue (e.g. `Closes #17`).
3. Ensure both CI jobs (**Rust** and **Desktop E2E**) pass with zero warnings.
4. Keep PRs focused on a single vertical slice or bug fix to make reviews fast and thorough.
