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

### Branching & Pull Requests

Follow a branch-per-change flow directly against `main` (there is no `develop` branch):

- Start every change on a dedicated branch created from an up-to-date `main` (e.g. `feat/<slug>`, `fix/<slug>`, `docs/<slug>`, `chore/<slug>` matching the Conventional Commit type).
- Keep `main` exclusively updated through Pull Requests — GitHub branch protection forbids direct commits/pushes (including for admins), force pushes, and branch deletion.
- Keep each PR branch up to date with the latest `main` commit (`strict` status checks are enforced).
- Merge only after both required CI checks pass: `Rust (fmt, clippy, test)` and `Desktop E2E (Rune headless llvmpipe)`. Run `make verify` (and `make test-e2e` for desktop workflow changes) locally before pushing.
- Delete every merged branch on both remote and local after merging: GitHub auto-deletes remote branches on merge; locally, return to `main`, run `git pull --ff-only && git fetch --prune`, and remove merged branches with `git branch -d <branch>`. See `CONTRIBUTING.md` for full PR details.

### Commits

Use Conventional Commits (`type(scope): imperative English summary` — e.g. `feat(core): ...`, `fix(desktop): ...`, `docs: ...`, `chore(tooling): ...`) with types `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`. Group logically distinct changes into separate atomic commits.
