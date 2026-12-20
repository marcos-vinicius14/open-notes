## Agent skills

### Issue tracker

Issues and specs are tracked as local markdown files under `.scratch/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Uses the default five canonical triage labels (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout (`GLOSSARY.md` and `docs/adr/` at the repo root). See `docs/agents/domain.md`.

### Desktop UI (`apps/desktop`)

- Pure Rust crate (`open-notes-desktop`, `edition = "2021"`, `#![forbid(unsafe_code)]`) built on `anomalyco/rune` (pinned by Git revision) and `open-notes-core`.
- Keep `crates/open-notes-core` and `crates/open-notes-mcp` strictly UI-agnostic — never add Rune or GUI dependencies to them.
- Preserve the Cajueiro Light/Dark/System palettes and assign deterministic `key`, `role`, and `label` attributes to interactive elements for AccessKit and headless E2E assertions.
- Guard all unmodified Vim/help shortcuts with `!tx.text_focused()` and closed-overlay checks so typing inside the editor or inputs is never intercepted.

### E2E Testing

Every new user-facing workflow (screen, modal, core keyboard/editor interaction, **Attachment** flow) must ship with a native Rune headless E2E test in `apps/desktop/tests/` (declared with `required-features = ["tooling"]`) validating behavior from rendered UI state through real `open-notes-core` disk writes and isolated OS Trash. Keep `tooling` out of default/release features. Run `make test-e2e` whenever changing desktop user workflows.

### Commits

Use Conventional Commits (`type(scope): imperative English summary` — e.g. `feat(core): ...`, `fix(desktop): ...`, `docs: ...`, `chore(tooling): ...`) with types `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`. Group logically distinct changes into separate atomic commits.
