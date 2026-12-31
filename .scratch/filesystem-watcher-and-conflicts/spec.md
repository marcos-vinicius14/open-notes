# External Filesystem Watcher & Editor Conflict Handling Specification

Status: ready-for-agent

## Problem Statement

Open Notes treats plain Markdown files on disk inside a **Vault** as the single source of truth, but currently only discovers external edits when the user manually reopens the **Vault** or re-selects a **Note**. If a user switches Git branches, edits a **Note** in another editor, or adds/renames/deletes `.md` files outside Open Notes while the app is open, the sidebar file tree, local **Index**, **Backlinks**, and open editor buffer become stale—and saving from a stale buffer risks silently overwriting external changes.

## Solution

Open Notes adds a UI-agnostic filesystem watcher in `open-notes-core` and deterministic conflict handling in `open-notes-desktop` so the disk remains the live source of truth without ever silently overwriting user edits:

- **Debounced Recursive Vault Watcher (`open-notes-core`)**: Monitors the active **Vault** root via `notify`, filters out `.open-notes/`, `.git/`, and atomic-write/editor temp artifacts, debounces bursts (such as `git checkout`) into clean reconciled batches, and wakes the desktop event loop via a UI-agnostic callback.
- **Live Incremental Index & UI Reconciliation**: External `.md` creates, edits, renames, and deletes update the SQLite FTS5 **Index** incrementally (`upsert_note`/`remove_note`), falling back automatically to an incremental full `scan()` on directory renames or OS watcher queue overflows, while refreshing the file tree, **Backlinks**, **Tags**, and active **Attachment** images live.
- **Hash-Based Echo Suppression & Safe Auto-Reload**: The desktop editor tracks the `blake3` hash of the last disk-synced bytes for the active **Note**. Self-saves (autosave, manual save, link rewrites) never produce false conflict banners; external modifications to a clean open **Note** reload automatically without disturbing save state.
- **Non-Destructive Conflict Banner**: When an open **Note** has unsaved local edits and changes or disappears externally on disk, autosave pauses immediately, silent flushes are blocked, and a clear conflict banner appears at the top of the editor offering explicit user choices (`Reload from Disk` / `Keep Local` for external edits, or `Keep Local` / `Discard & Close` for external deletion).

## User Stories

### Live Vault & Index Synchronization

1. As a user, I want `.md` **Notes** created outside Open Notes (via another editor, script, or `git checkout`) while my **Vault** is open to appear in the file tree and become immediately searchable in the **Index** without restarting the app.
2. As a user, I want `.md` **Notes** edited outside Open Notes to reindex their updated title, body, **Frontmatter**, **Tags**, **Wikilinks**, and **Backlinks** live, so that search results and the Inspector panel stay accurate.
3. As a user, I want `.md` **Notes** or folders renamed or deleted outside Open Notes to update the file tree, **Index**, **Tags**, and **Backlinks** live without leaving ghost entries behind.
4. As a user, I want rapid bursts of external filesystem changes (such as switching Git branches across dozens of files) to be debounced into a smooth reconciliation batch without freezing the UI or triggering repeated full rebuilds.
5. As a user, I want changes inside `.open-notes/` (including local SQLite **Index** writes), `.git/`, and temporary atomic-write or swap files (`.tmp*`, `*.swp`, `*~`) to be ignored by the watcher, so that internal app activity never causes feedback loops or noise.
6. As a user, I want **Protected Notes** (`.md.enc` and configured `protectedPaths`) modified externally to remain strictly excluded from the plaintext **Index**, **Backlinks**, and **Tags** just like during initial scan.
7. As a user, I want an OS watcher queue overflow or directory rename event to automatically trigger a safe fallback incremental `scan()`, so that the **Index** never silently drifts out of sync with disk.
8. As a user, I want switching to another **Vault** or closing the current **Vault** to cleanly stop the previous watcher before starting a new one, so that stale watchers never leak threads or emit events for the wrong **Vault**.
9. As a user, I want external edits to an **Attachment** image referenced by the active **Note** to refresh the loaded image preview live.

### Clean Open Note Auto-Reload & External Rename/Delete

10. As a user, I want my own saves (debounced autosave, `Ctrl/Cmd+S`, task checkbox toggles, and link rewrites) to never trigger false external-change reloads or conflict banners, regardless of OS filesystem event timing.
11. As a user, I want an open **Note** with no unsaved local edits to reload automatically from disk when modified externally, preserving `LF`/`CRLF` line-ending tracking and keeping its status as saved.
12. As a user, I want an open **Note** with no unsaved local edits that is externally renamed (when detected as a rename pair) to follow its new path seamlessly and keep its content synced.
13. As a user, I want an open **Note** with no unsaved local edits that is externally deleted on disk to close cleanly (returning to the empty editor state) with a discreet non-blocking notice informing me it was removed on disk.

### Unsaved Open Note Conflict Protection

14. As a user, I want an open **Note** with unsaved local edits that is modified externally on disk to pause autosave immediately and display a prominent conflict banner at the top of the editor—never silently overwriting either my local edits or the disk changes.
15. As a user, I want `Ctrl/Cmd+S` and automatic flushes (such as switching **Notes** or autosave timers) to refuse to silently overwrite disk while a conflict banner is unresolved, so that nothing is overwritten without my explicit choice.
16. As a user, I want clicking **Reload from Disk** in the conflict banner to discard my unsaved local buffer, load the latest bytes from disk, update the synced hash, clear the banner, and resume normal editing and autosave.
17. As a user, I want clicking **Keep Local** in the conflict banner to write my local editor buffer atomically to disk, update the synced hash and **Index**, clear the banner, and resume normal autosave.
18. As a user, I want an open **Note** with unsaved local edits that is externally edited to identical bytes matching my local buffer to resolve cleanly as saved without showing a spurious conflict banner.
19. As a user, I want an open **Note** with unsaved local edits that is externally deleted on disk to keep my unsaved text intact, pause autosave, and display the conflict banner offering **Keep Local** (recreates the **Note** on disk with my local content) or **Discard & Close** (discards my unsaved edits and closes the **Note**).

## Implementation Decisions

### UI-Agnostic Filesystem Watcher (`open-notes-core`)

- Add `notify` to the Cargo workspace dependencies and `open-notes-core` (keeping `open-notes-core` completely free of Rune or GUI dependencies).
- Introduce a core `watcher` module providing:
  - `VaultWatcher`: owns the `notify` watcher handle, a background debouncer thread, and a stop signal (`Drop` shuts down the watcher and joins/stops cleanly).
  - `VaultChangeBatch`: normalized, deduplicated batch of relative forward-slash paths inside the **Vault**:
    - `upserted_notes: Vec<String>` (created or modified `.md` paths)
    - `removed_notes: Vec<String>` (deleted `.md` paths)
    - `renamed_notes: Vec<(String, String)>` (best-effort detected `(from, to)` `.md` rename pairs)
    - `tree_changed: bool` (any visible file/folder creation, deletion, or rename)
    - `attachments_changed: bool` (any non-`.md` file change inside the **Vault** outside ignored paths)
    - `needs_full_rescan: bool` (set on directory rename/move, `notify` rescan/overflow flag, or unmappable structural burst)
  - Event filtering rules: ignore `.open-notes/`, `.git/`, hidden dot-prefixed segments, and temp/swap patterns (`.tmp*`, `*.swp`, `*.swo`, `*~`, `.#*`). Normalize absolute OS paths to **Vault**-relative forward-slash paths (handling symlinks/canonicalized roots cleanly on Linux/macOS/Windows).
  - Debounce window (~150–200ms configurable for fast deterministic core tests) that merges rapid bursts into a single `VaultChangeBatch` sent over `std::sync::mpsc::Receiver<VaultChangeBatch>`, invoking an optional `on_ready: impl Fn() + Send + Sync + 'static` wake callback whenever a batch is enqueued.
  - A high-level helper method on `VaultIndex` (or `watcher::apply_change_batch(&Vault, &mut VaultIndex, &VaultChangeBatch)`) that applies incremental `upsert_note` / `remove_note` updates (respecting **Protected Note** exclusions and re-resolving affected links) or falls back to `VaultIndex::scan(vault)` when `needs_full_rescan` is true.

### Desktop Integration & Hash-Based Conflict State (`open-notes-desktop`)

- Add `last_synced_hash: Option<[u8; 32]>` (computed via `blake3::hash` on the exact disk bytes, including `CRLF`/`LF`) and `external_conflict: Option<ExternalConflict>` (`ModifiedOnDisk` | `DeletedOnDisk`) and `watcher: Option<VaultWatcher>` to `AppState`.
- Whenever a **Note** is opened, reloaded, or successfully written (`flush_save`, `toggle_task_at`, rewrite reload), update `last_synced_hash` to the exact `blake3` hash of the disk bytes just read/written and clear any stale `external_conflict`.
- Start `VaultWatcher` on `open_vault` / `create_vault` passing a wake closure that calls `waker.wake()` (from Rune's `AppSpec::setup`), and drop the watcher when switching or closing a **Vault**.
- In `AppState::poll(now_s, tx)`:
  - Drain all queued `VaultChangeBatch` items from the active watcher.
  - Apply index reconciliation via the core batch helper (`apply_change_batch`), refresh the sidebar tree when `tree_changed || needs_full_rescan`, refresh Inspector **Backlinks**/**Tags**/**Properties**, and reload active images if `attachments_changed`.
  - Reconcile the currently open **Note** (`active_note`):
    - If `renamed_notes` contains `(active_rel, new_rel)` and there are no unsaved local edits (`save_status == SaveStatus::Saved`), update `active_note` to `new_rel`, re-read if disk hash changed, and refresh `last_synced_hash`.
    - Otherwise check the active **Note** on disk whenever it appears in `upserted_notes`, `removed_notes`, or `needs_full_rescan`:
      - **File missing on disk**:
        - If local state is clean (`save_status == SaveStatus::Saved` and local serialized bytes match `last_synced_hash`): close `active_note` cleanly and show a discreet non-blocking status notice (`"<name>" was removed on disk`).
        - If local state has unsaved edits: cancel pending `AUTOSAVE_WAKE`, clear `autosave_due_at`, and set `external_conflict = Some(ExternalConflict::DeletedOnDisk)`.
      - **File present on disk**:
        - Read raw bytes and compute `disk_hash = blake3::hash(bytes)`.
        - If `Some(disk_hash) == last_synced_hash`: self-write echo or no-op — ignore cleanly.
        - If local serialized bytes equal disk bytes (`local_hash == disk_hash`): update `last_synced_hash = Some(disk_hash)`, mark `SaveStatus::Saved`, clear any conflict.
        - If local state is clean (`save_status == SaveStatus::Saved` and `local_hash == last_synced_hash`): auto-reload `active_note` and `AppState::editor` from disk (updating `uses_crlf`, clamping caret/selection safely, setting `last_synced_hash = Some(disk_hash)`, refreshing images and Inspector).
        - If local state has unsaved edits (`local_hash != last_synced_hash`): cancel pending `AUTOSAVE_WAKE`, clear `autosave_due_at`, and set `external_conflict = Some(ExternalConflict::ModifiedOnDisk)`.
- Guard `schedule_autosave` and `flush_save`: while `external_conflict.is_some()`, never schedule autosave or silently flush to disk.
- Expose explicit conflict resolution methods on `AppState`:
  - `resolve_conflict_reload(tx)`: reads current disk content into `AppState::editor`, updates `uses_crlf` and `last_synced_hash`, clears `external_conflict`, sets `SaveStatus::Saved`, refreshes images/Inspector.
  - `resolve_conflict_keep_local(tx)`: writes current serialized local buffer via `Vault::write_note` (recreating missing parent folders if needed when `DeletedOnDisk`), updates `last_synced_hash`, upserts into **Index**, refreshes tree/Inspector, clears `external_conflict`, sets `SaveStatus::Saved`.
  - `resolve_conflict_discard_close(tx)`: clears `active_note`, `editor`, and `external_conflict`, refreshes tree/Inspector.

### Conflict Banner UI (`open-notes-desktop`)

- Render a dedicated conflict banner right below the editor header (above the formatting toolbar and editor body, independent of Live Preview vs. Source Mode) whenever `external_conflict.is_some()`, styled with the Cajueiro warning/accent tokens and deterministic keys:
  - Container: `key("external-conflict-banner")`, `role("alert")`
  - For `ModifiedOnDisk`: clear message (`"This Note changed on disk while you have unsaved edits. Autosave is paused."`) with buttons `key("btn-conflict-reload")` (`Reload from Disk`) and `key("btn-conflict-keep-local")` (`Keep Local`).
  - For `DeletedOnDisk`: clear message (`"This Note was removed on disk while you have unsaved edits. Autosave is paused."`) with buttons `key("btn-conflict-keep-local")` (`Keep Local`) and `key("btn-conflict-discard-close")` (`Discard & Close`).

## Testing Decisions

### What Makes a Good Test

- Tests verify **external, observable behavior** using real temporary **Vault** directories, real `notify` filesystem events on disk, real SQLite FTS5 **Index** queries, and real Rune rendered UI state—never mocking the filesystem or SQLite.
- Watcher tests use short debounce settings and bounded wait loops with clear timeouts so they stay fast and deterministic across CI runners.

### Testing Seams

1. **Core Watcher & Index Seam (`open-notes-core` integration tests against real temporary Vaults and SQLite FTS5)**:
   - Verifies external create, edit, rename, and delete of `.md` files (and directory creation/rename/deletion) deliver debounced `VaultChangeBatch` updates and reconcile `VaultIndex` live (search, tags, wikilinks, backlinks).
   - Verifies `.open-notes/`, `.git/`, temp/swap files, and **Protected Notes** (`.md.enc` and `protectedPaths`) are ignored/excluded.
   - Verifies fallback `needs_full_rescan` reconciles cleanly and dropping `VaultWatcher` stops watching cleanly.
2. **Desktop Watcher & Conflict Seam (`apps/desktop/tests/e2e_watcher_and_conflicts.rs`, `required-features = ["tooling"]`)**:
   - Exercises real `AppState` + `ui::view` + real `VaultWatcher` (`notify`) + real disk mutations (both via Rune headless UI runtime and compiled binary headless runner under `llvmpipe`, ADR-0007):
     - External file create/delete updates sidebar tree and Quick Switcher search live.
     - External edit on a clean open **Note** auto-reloads rendered editor text without showing `external-conflict-banner`.
     - Self-save (`Ctrl/Cmd+S` / autosave) never triggers `external-conflict-banner`.
     - External edit on a dirty open **Note** pauses autosave (verified by waiting past the 500ms autosave interval and asserting disk still holds the external edit), displays `external-conflict-banner`, and verifies both **Reload from Disk** (replaces editor with disk content) and **Keep Local** (writes local edits to disk and clears banner).
     - External delete on a dirty open **Note** keeps local text, displays `external-conflict-banner`, and verifies both **Keep Local** (recreates file on disk) and **Discard & Close** (closes **Note** cleanly).
     - External delete on a clean open **Note** closes the **Note** cleanly.

### Prior Art

- Core seam follows `crates/open-notes-core/tests/vault_seam.rs` and `index_seam.rs`.
- Desktop E2E seam follows `apps/desktop/tests/e2e_*.rs` (ADR-0007).

## Out of Scope

- **3-way textual merge or side-by-side diff viewer for external conflicts**: Explicit two-choice banner (`Reload from Disk` vs `Keep Local`) satisfies MVP conflict safety cleanly; rich diff UI is reserved for MCP **Change Proposals** (Ticket 09).
- **Saving conflict copies (`nota (conflict ...).md`)**: Not generated automatically to keep the **Vault** clean.
- **Multi-device cloud sync conflict resolution**: Deferred post-MVP (**Sync**).

## Further Notes

- Roadmap parent ticket: [06: External Filesystem Watcher & Editor Conflict Handling](../mvp/issues/06-filesystem-watcher-and-conflicts.md) (GitHub Issue `#7`).
- Designed to execute in parallel with `live-preview` by operating strictly on `AppState::editor` (`TextEdit`) and rendering `external-conflict-banner` above the editor surface.
- Canonical domain terminology follows [GLOSSARY.md](../../GLOSSARY.md).
