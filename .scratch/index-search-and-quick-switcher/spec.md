# Local Index, Full-Text Search & Quick Switcher Specification

Status: ready-for-agent

## Problem Statement

Users can currently open or create a **Vault**, browse folders and **Notes** in the file tree, manage hierarchy and **Attachments**, and edit plain Markdown files. However, as a **Vault** grows beyond a handful of **Notes**, finding a specific concept, phrase, or decision requires manually expanding folders and scanning filenames—there is no fast full-text search, no keyboard-driven way to jump between **Notes**, and no command surface to trigger actions without leaving the keyboard. In addition, the project has committed to keeping **Protected Notes** out of plaintext on-disk search stores (ADR-0001), so that exclusion boundary must be established alongside the very first **Index** rather than retrofitted later.

## Solution

Open Notes introduces a disposable, rebuildable local SQLite FTS5 **Index** backed by the filesystem as the single source of truth, paired with two keyboard-first desktop overlays:

- Opening a **Vault** runs an incremental scan that indexes plain **Notes** into a local, gitignored SQLite FTS5 **Index**, skipping unchanged files via modification time, size, and content hash verification, and removing entries for deleted files. Deleting or corrupting the **Index** rebuilds it cleanly from disk on the next open without any loss of **Note** content or portable metadata.
- **Protected Notes** (encrypted `.md.enc` artifacts and paths configured in portable **Vault** configuration under `protectedPaths`) are never ingested into the plaintext on-disk **Index**, while regular Markdown **Notes** in `protectedPaths` remain visible and editable in the main UI until post-MVP encryption ships.
- A unified **Quick Switcher** (`Ctrl/Cmd+K`) queries both filenames/paths and full-text content via FTS5 with safe query escaping, diacritic-insensitive prefix matching, BM25 ranking weighted toward titles and paths, and plain-text result snippets.
- A **Command Palette** (`Ctrl/Cmd+P`) exposes existing **Vault**, editor, theme, help, and **Index** rebuild actions filtered by the current context (whether a **Vault** and/or **Note** is open), with direct keyboard toggling and switching between both overlays.
- If the local **Index** cannot be opened or initialized, Open Notes degrades gracefully so users can still open, browse, and edit their **Notes** normally.

## User Stories

### Local Index Lifecycle & Integrity

1. As a user, I want Open Notes to store the **Index** inside my **Vault**'s gitignored local state directory, so that ephemeral search data is never committed to Git or backed up unnecessarily.
2. As a user, I want opening a **Vault** to perform an incremental scan rather than re-reading every unchanged **Note**, so that reopening a large **Vault** stays fast.
3. As a user, I want the incremental scan to detect unchanged **Notes** using modification time and file size, and verify ambiguous timestamp changes against a content hash before reindexing, so that unnecessary writes are avoided while real edits are never missed.
4. As a user, I want deleted **Notes** to be pruned from the **Index** during scan and on in-app deletion, so that search results never point to missing files.
5. As a user, I want to be able to delete the local **Index** file at any time and reopen my **Vault** to rebuild it automatically from the Markdown files on disk, so that my **Notes** are never trapped in a derived store.
6. As a user, I want a corrupted or schema-mismatched **Index** to be discarded and rebuilt automatically on open without touching any **Note** on disk or failing to open my **Vault**, so that I recover seamlessly from local corruption.
7. As a user, I want in-app **Note** creation, saves (after debounced autosave or manual save completes, never per keystroke), renames, moves, deletions, and changes to the configured attachments folder to update the **Index** automatically, so that search results stay current while working inside Open Notes.
8. As a user, I want a manual **Rebuild Search Index** action available from the **Command Palette**, so that I can refresh the **Index** on demand after editing files outside Open Notes.
9. As a user, I want my **Vault** to remain fully usable for browsing and editing even if the local **Index** cannot be opened or written (for example, due to permissions or disk errors), with a clear error message indicating that search is unavailable, so that an indexing issue never locks me out of my **Notes**.

### Exclusion & Protected Note Boundary

10. As a user, I want encrypted **Protected Note** artifacts (`.md.enc`) to never be ingested into the plaintext on-disk **Index**, so that ciphertext or sensitive metadata is never leaked into local search storage (ADR-0001).
11. As a user, I want **Notes** and folders listed in my **Vault**'s portable `protectedPaths` configuration to be excluded from the plaintext on-disk **Index**, so that sensitive areas I mark for protection stay out of the **Index** before encryption UI ships.
12. As a user, I want folder entries in `protectedPaths` to match by exact path or full folder-segment prefix (so `private` protects `private/note.md` and `private/sub/note.md`, but not `private-notes/note.md`), so that unrelated sibling folders are never accidentally excluded.
13. As a user, I want plain **Notes** inside `protectedPaths` to stay visible and editable in the desktop UI in v0.1, so that marking a path early never hides my own unencrypted files.
14. As a user, I want invalid entries in `protectedPaths` (such as absolute paths or traversal segments) to be rejected cleanly during validation, so that configuration rules cannot escape the **Vault** boundary.
15. As a user, I want the **Index** scan to skip hidden dotfiles/folders, symlinks escaping the **Vault** root, the configured attachments folder, and `.md` files containing invalid UTF-8 without aborting the scan of remaining valid **Notes**, so that one unusual file never breaks search for the rest of the **Vault**.

### Full-Text Search & Ranking

16. As a user, I want to search my active **Vault** by both **Note** title/path and full-text body content from one query, so that I can find a **Note** even if I only remember a phrase inside it.
17. As a user, I want matching results to rank title and path matches higher than body-only matches using relevance scoring (BM25), so that the most likely **Note** appears first.
18. As a user, I want prefix matching on the term I am currently typing (for example, typing `road` matches `roadmap`), so that results update usefully before I finish typing a word.
19. As a user, I want searches to ignore diacritics/accents (for example, `anotacao` matches `anotação`, `cafe` matches `café`), so that bilingual and accented **Notes** are easy to find.
20. As a user, I want typing punctuation or FTS5 operator characters (such as `"`, `-`, `:`, `(`, `)`, `*`) in a search query to never cause a syntax error or crash, so that I can search freely for technical text and symbols.
21. As a user, I want each matching search result to display a short plain-text snippet around the matched content with ellipsis markers, so that I can confirm I found the right **Note** before opening it.

### Quick Switcher (`Ctrl/Cmd+K`)

22. As a keyboard-driven user, I want to open and close the **Quick Switcher** from anywhere inside an open **Vault** using `Ctrl/Cmd+K`, so that I can jump between **Notes** without touching the mouse.
23. As a user, I want the **Quick Switcher** to list up to 50 indexed **Notes** in alphabetical order by relative path when the search input is empty, so that I can browse and pick a **Note** immediately.
24. As a user, I want each **Quick Switcher** row to display the **Note** title (filename stem without `.md`), its **Vault**-relative path, and a snippet when matching a query, so that similarly named **Notes** in different folders are easy to distinguish.
25. As a user, I want to navigate results with `Up` and `Down` arrow keys, open the highlighted **Note** with `Enter` (closing the overlay), and cancel with `Escape` (restoring focus), so that navigation feels instantaneous and predictable.
26. As a user, I want a clear empty state (`No matching notes found`) when a query matches no **Notes**, so that I receive unambiguous feedback.

### Command Palette (`Ctrl/Cmd+P`)

27. As a keyboard-driven user, I want to open and close the **Command Palette** using `Ctrl/Cmd+P`, so that I can run application actions without memorizing every shortcut.
28. As a user, I want the **Command Palette** to expose core existing actions plus **Index** rebuild—**Open Quick Switcher**, **New Note**, **New Folder**, **Toggle Editor Mode (Source / Preview)**, **Save Note**, **Toggle Sidebar**, **Vault Settings**, **Switch / Open Vault**, **Theme: Light**, **Theme: Dark**, **Theme: System**, **Keyboard Shortcuts Help**, and **Rebuild Search Index**—showing each command's shortcut hint when one exists.
29. As a user, I want the **Command Palette** to hide or exclude commands that do not apply to the current context (for example, hiding **Save Note** and **Toggle Editor Mode** when no **Note** is open, or **Vault**-only actions when no **Vault** is open), so that I only see runnable actions.
30. As a user, I want to filter commands case-insensitively by typing, navigate with `Up` and `Down`, execute with `Enter`, and dismiss with `Escape`, so that invoking any action is fast and keyboard-only.
31. As a user, I want pressing `Ctrl/Cmd+P` while the **Quick Switcher** is open to switch straight to the **Command Palette** (and pressing `Ctrl/Cmd+K` while the **Command Palette** is open to switch straight to the **Quick Switcher**), so that switching between them takes one chord.
32. As a user, I want unmodified Vim/help shortcuts to never intercept typing inside the **Quick Switcher** or **Command Palette**, and to resume normal non-intercepted typing inside the editor immediately after pressing `Escape`, so that text entry is always reliable.

## Implementation Decisions

### Dependencies & Core Boundaries (`open-notes-core`)

- Add `rusqlite` with the `bundled` feature (static SQLite build guaranteeing FTS5 support across Linux, macOS, and Windows with no system `libsqlite3-dev` requirement) and `blake3` (fast content hashing for incremental scan tie-breaking) as workspace dependencies consumed by `open-notes-core`.
- Keep `open-notes-core` strictly UI-agnostic with no GUI or Rune dependencies.
- Keep `Vault` filesystem-pure and `Clone`; introduce a separate `VaultIndex` handle opened from a `Vault` rather than embedding a SQLite connection inside `Vault`. This cleanly supports both the desktop shell and the future closed-app read-only MCP bridge.
- Add a dedicated typed error variant for **Index** failures with a stable machine-readable error code (`INDEX_ERROR`).

### Portable Configuration & Protected Note Contract

- Extend portable **Vault** configuration (`VaultConfig` in `.open-notes/config.json`) with `protectedPaths: Vec<String>` defaulting to an empty list when omitted, preserving all unknown fields in existing configuration files.
- Normalize and validate `protectedPaths` entries as clean **Vault**-relative forward-slash paths containing only normal segments (rejecting empty strings, leading/trailing slashes, backslashes, `.`, `..`, and absolute paths).
- Provide a reusable `is_protected_path(relative_path, protected_paths)` helper returning `true` when:
  - the path ends with `.md.enc`, or
  - the normalized relative path equals a normalized entry in `protectedPaths` or starts with `<entry>/`.
- Keep `Vault::list_tree()` and regular **Note** read/write operations unaffected by `protectedPaths` in v0.1; only the plaintext **Index** (and future **Plugin**/MCP boundaries) enforces exclusion.

### SQLite FTS5 Schema & Operations

- Store the **Index** at `.open-notes/local/index.sqlite3` inside the existing gitignored local state directory.
- Track schema version via `PRAGMA user_version = 1`. Keep the schema intentionally lean for v0.1 (ready to evolve when **Frontmatter**, tags, wikilinks, and **Backlinks** land):
  - `notes`: `relative_path` (primary key), `title` (filename stem without `.md`), `mtime_ns`, `size_bytes`, `content_hash` (hex `blake3`).
  - `notes_fts`: FTS5 virtual table over `title`, `relative_path`, and `body` configured with `tokenize = 'unicode61 remove_diacritics 2'`.
- On open, verify database readability and `PRAGMA user_version`; if missing, corrupted, or version-mismatched, discard and recreate the SQLite file cleanly without touching any `.md` files.
- Expose a cohesive `VaultIndex` API:
  - `open(vault)`: opens or initializes the SQLite **Index** (recreating on corruption/version mismatch).
  - `scan(vault)`: performs an incremental scan inside a single transaction, returning scan statistics (`indexed`, `updated`, `removed`, `skipped`, `total`). Skips hidden dotfiles/folders, symlinks escaping the **Vault** root, the configured attachments folder, `.md.enc` files, `protectedPaths` matches, and invalid UTF-8 `.md` files. Reuses an existing row when `mtime_ns` and `size_bytes` match; if metadata differs, computes the `blake3` hash and skips rewriting FTS5 if the content hash is unchanged. Removes rows whose files are no longer eligible or present on disk.
  - `rebuild(vault)`: drops and recreates the schema, then performs a full scan returning scan statistics.
  - `upsert_note(vault, relative_path)`: single-**Note** write-through update honoring all exclusion rules (if the path is excluded or missing, ensures it is removed from the **Index**).
  - `remove_note(relative_path)`: removes a single **Note** from `notes` and `notes_fts`.
  - `search(query, limit)`:
    - When `query` is empty or whitespace-only, returns up to `limit` **Notes** ordered alphabetically by `relative_path` with empty snippets.
    - When `query` is non-empty, tokenizes and escapes all FTS5 special syntax, quotes tokens safely, applies prefix matching (`*`) to the last token, ranks with `bm25(notes_fts, 10.0, 5.0, 1.0)` (weighting `title` > `relative_path` > `body`), and returns plain-text snippets generated via `snippet(notes_fts, 2, '', '', '…', 12)`.

### Desktop Shell & Overlays (`open-notes-desktop`)

- **State & graceful degradation**:
  - Store `index: Option<VaultIndex>` and `index_error: Option<String>` on application state.
  - Opening or creating a **Vault** attempts `VaultIndex::open` followed by `scan`. If either fails, keep the **Vault** open and editable, clear `index` to `None`, and record the error message so search surfaces explain the failure clearly.
  - Closing or switching **Vaults** releases the previous `VaultIndex` before opening the next one.
- **Write-through timing**:
  - Call `upsert_note` only after a save completes (debounced 500 ms autosave or manual `Ctrl/Cmd+S`), never on every keystroke, and after creating a new **Note**.
  - Call `remove_note` when deleting a single **Note**.
  - Run incremental `scan` after renaming/moving any entry, deleting a folder, or updating `attachmentsFolder` in **Vault** Settings.
  - **Rebuild Search Index** runs `rebuild` synchronously, clears any prior recoverable error on success, and reports an error if rebuilding fails.
- **Keyboard handling**:
  - Handle `Ctrl/Cmd+K` (toggle **Quick Switcher**, or switch directly from **Command Palette**; requires an open **Vault**).
  - Handle `Ctrl/Cmd+P` (toggle **Command Palette**, or switch directly from **Quick Switcher**).
  - Inside either overlay, handle `Up` and `Down` to move the active selection, `Enter` to activate the selected item, and `Escape` to dismiss the overlay and restore focus cleanly.
  - Keep existing `!matches!(active_modal, ActiveModal::None)` and `!tx.text_focused()` guards so unmodified Vim/help shortcuts never fire while typing in either overlay or after returning to the editor.
- **UI rendering & accessibility**:
  - Render both overlays using the existing modal container, theme palette, and typography tokens so Light, Dark, and System themes work consistently.
  - Assign deterministic `key`, `role`, and `label` attributes for AccessKit and headless E2E assertions:
    - **Quick Switcher**: `modal-quick-switcher`, `input-quick-switcher`, `quick-switcher-row-<relative_path>`, `quick-switcher-empty` (and an inline alert when `index_error` is set).
    - **Command Palette**: `modal-command-palette`, `input-command-palette`, `palette-cmd-<id>`, `palette-empty`.
  - Use a default result limit of 50 in the **Quick Switcher**.

## Testing Decisions

### What Makes a Good Test

- Tests verify **external, observable behavior** at high-level boundaries (on-disk SQLite state, search results and ordering, excluded **Protected Notes**, rendered UI tree state, editor contents, and persisted configuration) rather than internal helper functions, raw SQL query strings, or private UI state fields.
- Core tests run against **real temporary directories on disk and real SQLite FTS5**—never mocking the filesystem or SQLite.
- Desktop E2E tests drive the real compiled Rune desktop binary (`--features tooling`) headlessly under `llvmpipe` with isolated `XDG_CONFIG_HOME` / `XDG_DATA_HOME` directories.

### Testing Seams

1. **Rust Core Seam (`Vault` + `VaultIndex` on real temporary directories and real SQLite FTS5)**:
   - *Prior art*: existing **Vault** seam tests in `open-notes-core`.
   - Covers: initial incremental scan stats; skipping unchanged files; mtime change with identical `blake3` hash avoiding reindex; updating modified files; pruning deleted files; deleting `index.sqlite3` and reopening to rebuild with zero data loss; automatic rebuild on corrupted SQLite file or mismatched `PRAGMA user_version`; ranked FTS5 search (`title` and `relative_path` above `body`); prefix matching; diacritic-insensitive matching; plain-text snippet generation; safe escaping of FTS5 operator characters; empty query alphabetical listing honoring `limit`; exclusion of `.md.enc`, `protectedPaths` (exact file and folder segment prefix without matching sibling prefixes), invalid `protectedPaths` validation, `attachmentsFolder`, hidden dotfiles, escaping symlinks, and invalid UTF-8 `.md` files; write-through `upsert_note`, `remove_note`, and `rebuild`; and `VaultConfig` backward compatibility preserving unknown keys.
2. **Native Headless Desktop E2E Seam (`open-notes-desktop` under Rune headless tooling, ADR-0007)**:
   - *Prior art*: existing headless E2E suites in `apps/desktop/tests/` (covering **Vault** lifecycle, **Note**/folder management, editor/shortcuts, and **Attachments**/settings).
   - Covers: opening a real temporary **Vault** containing plain **Notes** (including accented content), a `.md.enc` artifact, and a folder in `protectedPaths`; opening the **Quick Switcher** via `Ctrl/Cmd+K` and confirming empty-query alphabetical listing excludes **Protected Notes**; searching by prefix, diacritic-folded term, and body-only term, verifying snippet and opening the selected **Note** with `Down`/`Enter`; direct `Ctrl/Cmd+K` ↔ `Ctrl/Cmd+P` switching; filtering and executing commands in the **Command Palette** (`Theme: Dark`, `Toggle Editor Mode`, `Rebuild Search Index`); verifying `Escape` closes overlays and restores normal typing in the editor without Vim shortcut interception; and deleting `.open-notes/local/index.sqlite3` and reopening the **Vault** to confirm full automatic rebuild.

## Out of Scope

- **YAML Frontmatter, tags, wikilinks, and Backlinks indexing**: Deferred to MVP Ticket 05 (which will evolve the SQLite schema version cleanly).
- **External filesystem watcher & editor conflict banner**: Live reconciliation of edits made outside Open Notes while the app is open is deferred to MVP Ticket 06.
- **Plugin Registry, Capability gate, and MCP search tools**: Consuming `VaultIndex` and `is_protected_path` from **Plugins** and `open-notes-mcp` is deferred to MVP Tickets 07–08.
- **Selective encryption UI & in-memory protected search**: Encrypting/decrypting `.md.enc` files, master password/keychain UX, and in-memory search while unlocked remain post-MVP (ADR-0001).
- **`protectedPaths` management UI in Vault Settings**: Configured directly in `.open-notes/config.json` in v0.1 until encryption UX ships.
- **Dedicated sidebar search panel or "create Note from Quick Switcher query"**: Kept out of v0.1 to stay focused on the unified **Quick Switcher** and **Command Palette**.
- **Renaming the local workspace directory or existing theme palette identifier**: Unrelated to this feature and intentionally untouched.

## Further Notes

- Canonical domain terminology is maintained in `GLOSSARY.md` (no glossary changes were required for this feature).
- Key governing architectural decisions live in:
  - `docs/adr/0001-selective-encryption-over-plain-markdown.md`
  - `docs/adr/0005-native-gpu-ui-with-rune.md`
  - `docs/adr/0006-native-and-wasm-capability-plugin-architecture.md`
  - `docs/adr/0007-native-headless-e2e-testing-with-rune.md`
- This specification expands MVP Ticket 04 (`.scratch/mvp/issues/04-index-search-and-quick-switcher.md` / GitHub issue #5).
- Follow repository branching and verification conventions (`feat/index-search-quick-switcher` branch off up-to-date `main`, `make verify`, and `make test-e2e`).
