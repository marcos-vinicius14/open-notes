# Native GPU Desktop Migration from Tauri v2 to Rune

Status: ready-for-agent

## Problem Statement

Open Notes currently relies on a Tauri v2 desktop shell backed by an OS WebView (WebKitGTK on Linux), React 18, TypeScript, StyleX, and CodeMirror 6. While functional, this architecture incurs substantial idle memory overhead (~117 MiB private RAM and ~420 MiB total RSS across three processes in release builds), forces contributors to maintain a dual Node/pnpm/Rust toolchain with JSON-RPC IPC serialization, and limits automated desktop E2E testing to Linux and Windows via `tauri-driver` and `WebKitWebDriver`—which cannot verify OS drag-and-drop or clipboard image paste without manual testing.

An isolated Phase 1 spike (`anomalyco/rune` @ `0197d11ed457a23d5e61760fb2156a2019433f50`) validated that a pure Rust GPU-rendered Rune shell connected directly to `open-notes-core` cuts idle private RAM by 7.1× (16.5 MiB vs. 117.0 MiB) and total RSS by 4.2× (99.0 MiB vs. 419.6 MiB) in a single process, while providing cross-platform native headless E2E testing (`--tree`, `--script`, `--snap` under `llvmpipe`, including `file-dialog`, `drop_files`, and PNG `clipboard`) in 1.29s.

## Solution

Replace the Tauri v2 + React/TypeScript/CodeMirror 6 desktop shell with a pure Rust Rune desktop crate (`open-notes-desktop`) wired directly to the unchanged `open-notes-core` library, convert the repository to a 100% Cargo/Rust workspace, and port all four desktop E2E suites to Rune's native headless test harness:

- Full user-facing parity with Tickets 02–03: **Vault** onboarding and switching, Recent **Vaults**, hierarchical file tree with CRUD, Move modal, OS Trash deletion (with permanent-delete fallback), and Vim/arrow keyboard navigation, Markdown editor with **Source** and **Preview** modes, **Attachments** via file picker, drag-and-drop, and clipboard PNG paste, inline local image rendering in Preview, clickable task checkboxes, **Vault** Settings (`attachmentsFolder`), and Cajueiro Light/Dark/System themes persisted in XDG configuration.
- Zero changes to `crates/open-notes-core`, `crates/open-notes-mcp`, or `GLOSSARY.md`.
- Feature-gated `tooling` builds powering all four native headless E2E suites under `llvmpipe` with isolated XDG config/data directories and real OS Trash moves, while production release builds omit `tooling`.
- Release binary size optimization evaluated across `lto = "thin"`, `strip = "symbols"`, `codegen-units = 1`, `opt-level`, and pruning `rune-kit/syntax`.
- Full removal of Tauri, Node, pnpm, ESLint, Prettier, Husky-JS, and the Phase 1 spike, replaced by a pure Cargo/Rust `Makefile`, a shell `.githooks/pre-commit` running both `rustfmt --check` and `cargo clippy`, and a pure Rust CI workflow.
- Promotion of ADR-0005 to `accepted`, replacement of ADR-0002 and ADR-0004 (with ADR-0006 and ADR-0007 per `ADR-FORMAT.md`), and aligned updates across repository documentation.

## User Stories

### Vault Lifecycle & XDG Persistence

1. As a user with no recent **Vaults**, I want to land on a Welcome screen offering **Open Vault** and **Create Vault** actions, so that I can initialize or open a folder of Markdown **Notes** immediately.
2. As a user creating a new **Vault**, I want Open Notes to initialize `.open-notes/config.json` via the native folder picker and remember the **Vault** in my recent list, so that I can reopen it without browsing again.
3. As a user opening an existing folder of `.md` files as a **Vault**, I want existing **Notes** and subfolders to load intact without modifying their bytes on disk, so that my plain Markdown files stay safe.
4. As a user with multiple **Vaults**, I want a **Vault** switcher in the sidebar showing recent **Vaults**, active selection, missing-folder badges, and actions to open or create another **Vault**, so that I can switch contexts quickly.
5. As a user returning to Open Notes, I want the app to automatically reopen my most recently opened existing **Vault** (skipping missing folders and falling back gracefully to the Welcome screen if a **Vault** fails to open or its config is corrupted), so that startup is effortless and resilient.
6. As a user, I want my recent **Vaults** and UI theme preference persisted cleanly under XDG configuration (`$XDG_CONFIG_HOME/open-notes/`), so that preferences survive restarts without relying on a WebView's `localStorage`.

### File Tree, CRUD, Move, OS Trash & Vim Shortcuts

7. As a user, I want a collapsible sidebar showing folders sorted before **Notes** (hiding dotfiles and the configured **Attachments** folder), so that my **Vault** hierarchy stays clean and navigable.
8. As a user, I want to create **Notes** (with automatic `.md` suffix, opened immediately) and folders at the **Vault** root or inside a focused folder via buttons, context menu, `Ctrl/Cmd+N`, or Vim shortcuts (`a`/`A`), so that I can organize knowledge without leaving the keyboard.
9. As a user, I want to rename **Notes** and folders inline (`r` or context menu) with automatic flushing of pending edits and in-place path remapping when the active **Note** or an ancestor folder is renamed, so that renaming never loses work or closes my **Note**.
10. As a user, I want to move **Notes** and folders via a **"Move to…"** modal (`m` or context menu) that excludes invalid destinations (current parent, self, and descendants), so that I cannot corrupt the folder hierarchy.
11. As a user, I want to delete **Notes** and folders (`d` or context menu) through a confirmation dialog showing recursive descendant counts that moves entries to the OS Trash by default, and offers a **"Delete permanently"** fallback when OS Trash is unavailable, so that deletion is safe and recoverable.
12. As a user, I want Vim and arrow keyboard navigation in the file tree (`j`/`k`/`Down`/`Up`, `h`/`l`/`Left`/`Right`, `o`/`Enter`/`Space`), alongside a context menu accessible via right-click or row action button, so that browsing and managing **Notes** feels crisp and native.
13. As a user typing inside the Markdown editor or any inline/modal input, I want unmodified tree and help shortcuts (`j`, `k`, `h`, `l`, `o`, `a`, `A`, `r`, `m`, `d`, `?`) to never intercept my typing, so that editing is never disrupted.

### Markdown Editor (Source + Preview) & Attachments

14. As a user, I want a binary **Source ↔ Preview** toggle (`Ctrl/Cmd+E` and header segmented control) that opens **Notes** in **Source** mode by default, so that I can edit plain Markdown immediately and inspect rendered output on demand.
15. As a user editing a **Note** in **Source** mode, I want Enter to insert newlines, CRLF (`\r\n`) line endings to be preserved faithfully on disk, debounced autosave (500 ms) plus manual save (`Ctrl/Cmd+S`), a live save status indicator, and automatic save flushing before switching **Notes**, switching **Vaults**, renaming/moving the active **Note**, or closing the window, so that I never lose edits.
16. As a user encountering a save error, I want an inline alert banner with **Retry** and **Dismiss** controls while preventing destructive navigation that would discard unsaved edits, so that disk failures are transparent and recoverable.
17. As a user viewing a **Note** in **Preview** mode, I want headings, emphasis, lists, blockquotes, tables, fenced code blocks, clickable task checkboxes that persist back to the `.md` file on disk, and inline local image **Attachments** rendered safely inside the **Vault**, so that study **Notes** are pleasant to read and interact with.
18. As a user, I want to attach images and non-image files (such as PDFs) via the **Attach file** picker, drag-and-drop onto the app, or clipboard PNG paste (`Ctrl/Cmd+V`), saving files into the configured **Attachments** folder and inserting relative Markdown embeds/links at the cursor position, so that **Notes** stay self-contained.

### Vault Settings & Cajueiro Themes

19. As a user, I want a **Vault Settings** modal allowing me to inspect and update `attachmentsFolder` with inline validation errors for invalid or traversing paths, immediately persisting to `.open-notes/config.json` and refreshing tree hiding rules, so that **Attachment** storage stays under my control.
20. As a user, I want Cajueiro **Light** (*Papel de Cordel & Sol*), **Dark** (*Noite no Sertão & Castanha*), and **System** appearance modes (reacting live to OS appearance changes and syncing native window chrome), persisted across restarts without first-frame theme flicker, so that the app matches my environment comfortably.
21. As a user, I want a **Keyboard Shortcuts** help dialog opened with `?` (outside text inputs) or the sidebar button and dismissed with `Escape`, so that every shortcut is discoverable.

### Native Headless E2E, Binary Size, Tooling & Documentation

22. As a developer, I want all four E2E user-journey suites ported to Rune's native headless test harness (`--tree`, `--script`, `--snap` under `llvmpipe`) with isolated XDG config/data directories, real OS Trash verification, and automated coverage of `file-dialog`, `drop_files`, and PNG `clipboard` paste, so that regressions are caught rapidly without `tauri-driver`, `WebKitWebDriver`, or `xvfb-run`.
23. As a maintainer, I want `tooling` excluded from production release builds and release binary size levers (`lto = "thin"`, `strip = "symbols"`, `codegen-units`, `opt-level`, and `rune-kit/syntax` pruning) benchmarked and recorded in ADR-0005, so that binary footprint decisions are evidence-based.
24. As a maintainer, I want all Tauri, Node, pnpm, ESLint, Prettier, Husky-JS, and Phase 1 spike files removed, leaving a 100% Cargo/Rust repository with a unified `Makefile`, an executable `.githooks/pre-commit` shell hook running `rustfmt --check` and `cargo clippy`, and a pure Rust CI workflow (`rust` and `e2e` jobs).
25. As a maintainer, I want ADR-0005 promoted to `accepted`, ADR-0002 and ADR-0004 replaced by ADR-0006 and ADR-0007 per `ADR-FORMAT.md`, and all agent/contributor/roadmap/spec docs updated while keeping `GLOSSARY.md`, `open-notes-core`, and `open-notes-mcp` untouched.

## Implementation Decisions

- **Pure Rust workspace crate**: `apps/desktop` replaces the Tauri + Node tree directly with crate `open-notes-desktop` (`edition = "2021"`, `#![forbid(unsafe_code)]`, Cargo `resolver = "2"`), pinning `anomalyco/rune` and `rune-kit` to revision `0197d11ed457a23d5e61760fb2156a2019433f50`.
- **Unchanged core & domain boundaries**: `crates/open-notes-core`, `crates/open-notes-mcp`, and `GLOSSARY.md` remain completely untouched. All **Vault**, **Note**, **Attachment**, recent-**Vault**, and OS Trash operations flow through `open-notes-core`'s existing public API.
- **XDG persistence contract**: Desktop configuration moves from Tauri's `app.opennotes.desktop` directory and WebView `localStorage` to `$XDG_CONFIG_HOME/open-notes/` (with OS fallbacks when unset):
  - `recent_vaults.json` managed by `open_notes_core::recent::RecentVaultsStore`.
  - `preferences.json` storing `schemaVersion`, `theme` (`"system" | "light" | "dark"`), and `lastSystemDark` (optional bool seeding Linux's first frame before D-Bus responds), written atomically with graceful fallback to defaults on missing or corrupted JSON.
- **Modular desktop architecture**:
  - Configuration and preferences storage (`config`).
  - Cajueiro Light and Dark palette tokens integrated with `Kit::from_palette_focus`, resolving `System` via `Cx::system_dark()` and syncing native chrome via `Tx::set_color_scheme` (`theme`).
  - Safe relative image path resolution (blocking external schemes, leading `/`, and `..` traversal past **Vault** root; percent-decoding segments), task checkbox toggle by byte offset, and CRLF preservation helpers (`markdown_utils`).
  - Centralized state machine managing **Vault** sessions, tree flattening/navigation, `MoveEntry` destination filtering, inline creation/rename, context menu, modals, injectable `TrashProvider` (defaulting to `OsTrashProvider`), `TextEdit` buffer, `ImageCache`, and `ErrorBanner` (`state`).
  - Deterministic 500 ms debounced autosave using Rune's keyed timer wakes (`Tx::wake_after_key` / `Tx::cancel_wake`) evaluated in `AppSpec::poll`, incurring zero idle CPU/GPU work and remaining deterministic under virtual headless script clocks.
  - Global preview shortcut routing (`Ctrl/Cmd+S`, `Ctrl/Cmd+E`, `Ctrl/Cmd+\`, `Ctrl/Cmd+N`, `Ctrl/Cmd+V` image interception, `Escape`) and text-focus-guarded `?` / Vim / arrow tree navigation (`shortcuts`).
  - UI surfaces (`ui`: shared widgets, Welcome screen, collapsible sidebar + **Vault** switcher, file tree, Source/Preview editor + header, and modals for Move, Delete, **Vault** Settings, and Keyboard Shortcuts) with deterministic AccessKit keys, roles, and labels.
- **Feature-gated `tooling` and E2E targets**: `tooling = ["rune/tooling"]` is optional and off by default so production release builds omit automation CLI flags. The four E2E integration test binaries declare `required-features = ["tooling"]` and run under `LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe`.
- **Release binary optimization policy**: Measure unstripped and stripped release sizes (and idle RSS when X11 is available) across baseline, `lto = "thin"` + `strip = "symbols"`, `codegen-units = 1`, `opt-level = "z"` vs. `"3"`, and pruning `rune-kit/syntax`. Keep `tooling` off in release, enable `lto = "thin"` + `strip = "symbols"`, and prune `rune-kit/syntax` by default if it saves ≥ 10 MiB on the stripped release binary. Record exact results in ADR-0005.
- **Pre-commit & CI workflow**: Replace Husky/`lint-staged` with an executable shell `.githooks/pre-commit` (registered via `git config core.hooksPath .githooks` in `make setup`) running `rustfmt --check` on staged `.rs` files **and** `cargo clippy --workspace --all-targets -- -D warnings`. CI runs two `ubuntu-latest` jobs (`rust` and `e2e`) with Rune's native Linux build dependencies and Mesa software Vulkan/GL drivers (`mesa-vulkan-drivers`, `libgl1-mesa-dri`, `libegl1`).
- **ADR lifecycle**: Per `ADR-FORMAT.md`, promote ADR-0005 to `accepted` (correcting the earlier `wgpu` note to Rune's direct Vulkan/Metal/DX12 backends), replace deleted ADR-0002 with ADR-0006 (native Rust + future declarative/WASM **Plugin** model under the same **Capability** gate), and replace deleted ADR-0004 with ADR-0007 (native headless Rune E2E replacing `tauri-driver` + WebdriverIO + `xvfb-run` + `VITE_E2E_MODE=1`).

## Testing Decisions

A good test verifies external, observable behavior at the highest practical seam rather than internal implementation details.

1. **Existing seam (preserved unchanged) — `open-notes-core` integration tests**: Continue testing **Vault**, **Note**, **Attachment**, recent **Vault**, and OS Trash operations against real temporary directories on disk.
2. **Primary desktop seam — Compiled `open-notes-desktop` binary in headless Rune mode (`--features tooling`)**: Four E2E suites running against real disk and isolated `XDG_CONFIG_HOME` / `XDG_DATA_HOME` under `llvmpipe`, asserting `--tree`/`--tree-at` AccessKit JSON, disk contents, real OS Trash moves, and valid `--snap` PNG output:
   - **Vault lifecycle**: Welcome screen → Create **Vault** → Open existing **Vault** (byte-identical `.md`) → Recent **Vaults** switching → second-process restart verifying auto-reopen.
   - **Notes, folders, and Vim shortcuts**: Root and nested folder creation (`A`), **Note** creation (`a`), debounced autosave + `Ctrl/Cmd+S`, inline rename (`r`) of active **Note** and ancestor folder, `h`/`l` collapse/expand, Move (`m`) descendant exclusion + move to root, Delete (`d`) to real isolated OS Trash and editor close.
   - **Editor modes, shortcuts, and theme persistence**: `Ctrl/Cmd+E` Source ↔ Preview toggle, clicking Preview task checkbox persists to disk, typing `jkd?` inside the editor triggers zero shortcuts/modals, `Ctrl/Cmd+\` sidebar toggle, theme cycle persisted in `preferences.json` across restart, `?` / `Escape` shortcuts help modal.
   - **Attachments and Vault Settings**: Rejecting `"../outside"` and persisting `"assets/media"`, attaching PNG + PDF via `file-dialog`, `drop_files`, and PNG `clipboard` paste, verifying byte-for-byte **Attachment** files, relative Markdown links, hidden `assets` folder, and valid rendered Preview `--snap` PNG.
3. **Minimal secondary seam — Pure-state unit tests in `open-notes-desktop` (no GPU)**: Strictly limited to edge/fault paths impractical to trigger cleanly via black-box E2E: `TrashUnavailable` → `"Delete permanently"` fallback via injected `TrashProvider`, corrupted `preferences.json` recovery, CRLF round-trip preservation, image URL path-traversal sanitization, `SaveStatus::Error` retry, and Move destination filtering.

Prior art: `spikes/rune/tests/headless_e2e.rs` demonstrated the headless Rune `--script`/`--tree`/`--snap` pattern under `llvmpipe` (removed with `spikes/` once ported).

## Out of Scope

- CodeMirror 6-style inline Live Preview (Source + Preview covers v0.1 parity).
- Native OS installer bundles (`.deb`, `.AppImage`, `.dmg`, `.msi`).
- MVP Tickets 04–09 (FTS5 **Index**, search, **Backlinks**, watcher, **Plugin** registry UI, MCP server/UI, **Change Proposals**).
- Any changes to `crates/open-notes-core`, `crates/open-notes-mcp`, or `GLOSSARY.md`.
- Migrating pre-alpha Tauri `app.opennotes.desktop` / `localStorage` data to `$XDG_CONFIG_HOME/open-notes/`.

## Further Notes

- Canonical domain terms remain defined in [GLOSSARY.md](../../GLOSSARY.md).
- Phase 1 spike measurements (before Phase 2 optimizations) established the Go rationale on Linux X11 release builds: 16.5 MiB idle `RssAnon` vs. 117.0 MiB (Tauri v2), 99.0 MiB total `VmRSS` (1 process) vs. 419.6 MiB (3 processes), and 46 MB stripped binary (no LTO, with `rune-kit/syntax`) vs. 7.9 MB Tauri. Final Phase 2 numbers are captured in ADR-0005.
- Governing ADRs after Phase 2: `0001` (selective encryption), `0003` (MCP app server + stdio bridge), `0005` (native GPU UI with Rune, `accepted`), `0006` (native and WASM capability-based **Plugin** architecture, replacing `0002`), and `0007` (native headless E2E testing with Rune, replacing `0004`).
