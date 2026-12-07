# Contributing to Open Notes

Thank you for your interest in contributing to **Open Notes**! We appreciate bug reports, documentation improvements, design feedback, and pull requests.

Please note that this project follows a [Code of Conduct](CODE_OF_CONDUCT.md). By participating, you agree to uphold its standards.

---

## Before You Start

- **Roadmap & Issues**: Check the open [GitHub Issues](https://github.com/marcos-vinicius14/open-notes/issues) and [docs/roadmap.md](docs/roadmap.md). Look for `good first issue` or `help wanted` labels if you are getting started.
- **Domain Language**: Read [GLOSSARY.md](GLOSSARY.md) so code, UI strings, and documentation use our canonical terms (**Vault**, **Note**, **Frontmatter**, **Backlink**, **Protected Note**, **Index**, **Plugin**, **Capability**, **Change Proposal**, **Backup**, **Sync**).
- **Architecture Decisions**: Review [docs/adr/](docs/adr/) for key trade-offs governing the project.
- **Language**: All code, comments, commit messages, PR descriptions, and documentation are written in **English**.

---

## Local Development Setup

### Prerequisites

- **Rust** (stable toolchain with `rustfmt` and `clippy`)
- **Node.js ≥ 20** and **pnpm** (version pinned in `package.json`, enabled via `corepack enable`)
- **Tauri v2** OS dependencies — see [Tauri Prerequisites](https://v2.tauri.app/start/prerequisites/)

### Running Locally

```sh
make setup    # install Node dependencies and fetch Rust crates
make up       # start Tauri + Vite in the background (or `make dev` in the foreground)
make logs     # follow logs when running in the background
make down     # stop the local environment cleanly
```

On Windows (or without `make`), run `pnpm install` followed by `pnpm tauri dev`.

---

## Architecture & Coding Guidelines

- **Keep `open-notes-core` UI-agnostic**: `crates/open-notes-core` must never depend on Tauri or GUI APIs so it remains reusable by both `open-notes-desktop` and `open-notes-mcp`.
- **Frontend (`apps/desktop`)**: React 18 + TypeScript + **StyleX** (`@stylexjs/stylex` via `@stylexjs/unplugin`, design tokens in `src/styles/tokens.stylex.ts` and `src/styles/themes.stylex.ts`) + **CodeMirror 6**. Keep UI components accessible by keyboard and screen readers.
- **Testing seams**:
  - Rust core & MCP tests run against **real temporary directories on disk** (never mock the filesystem or SQLite).
  - Frontend tests exercise React + CodeMirror 6 through the typed `VaultClient` seam (`src/ipc.ts`) using an in-memory fake.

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
  - `docs: add local Makefile commands to README`
  - `chore(tooling): update ESLint rules`
- Group logically distinct changes into separate atomic commits.

---

## Verification Before Opening a Pull Request

Run the full verification suite locally — the same checks run automatically in CI:

```sh
pnpm verify   # Prettier, ESLint (--max-warnings=0), tsc, Vitest, rustfmt, clippy (-D warnings), cargo test
pnpm build    # production Vite + StyleX bundle build
```

To auto-format your changes:

```sh
pnpm format
```

---

## Pull Request Process

1. Push your branch to your fork (or a feature branch) and open a Pull Request against `main`.
2. Fill in the Pull Request template, referencing any related issue (e.g. `Closes #4`).
3. Ensure both CI jobs (**Web** and **Rust**) pass with zero warnings.
4. Keep PRs focused on a single vertical slice or bug fix to make reviews fast and thorough.
