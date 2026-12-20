# Open Notes MVP (v0.1) Specification

Status: ready-for-agent

## Problem Statement

People who study, build software, and maintain long-term personal knowledge want a desktop note-taking tool that keeps every **Note** as a plain, portable Markdown file on their own computer without vendor lock-in or cloud dependency. Existing tools either lock notes into proprietary databases, bloat the core experience with features users never asked for, or expose unrestricted plugin environments that conflict with privacy and selective encryption goals. Furthermore, developers increasingly rely on local coding agents (such as Claude Code and Codex) and need a safe, structured way for those agents to consult prior decisions and help record new ones without risking silent, destructive edits to personal notes.

## Solution

Open Notes is a local-first, modular desktop application built in 100% Rust with a native GPU-rendered Rune desktop shell (`anomalyco/rune`, ADR-0005) and a UI-agnostic Rust core that starts with a lean core for creating, editing, searching, and organizing plain Markdown **Notes** inside user-chosen **Vaults**. A disposable local **Index** powers instant full-text search, tag lookup, and **Backlink** resolution while keeping the filesystem as the single source of truth. Modularity is enforced from day one through a capability-based **Plugin** architecture mediated by the Rust core (ADR-0006), validated in the MVP by a first-party local MCP **Plugin** that lets coding agents search and read authorized **Notes**, create or append notes in controlled areas, and submit **Change Proposals** with visual diff previews for any edit or deletion of existing **Notes**.

## User Stories

### Project Foundation & Workspace Setup

1. As a developer, I want a single Rust Cargo workspace containing the core library, the Rune desktop shell, and the MCP bridge binary, so that shared contracts, builds, and tests are coordinated in one repository.
2. As a developer, I want reproducible build, lint, format, and test commands across the Cargo workspace, so that I can verify changes reliably on Linux, macOS, and Windows.
3. As a developer, I want the Rune desktop shell wired directly to the UI-agnostic Rust core without IPC serialization overhead, so that desktop features and future **Plugins** interact with the core through a single well-defined contract.

### Vault Management & Filesystem Integrity

4. As a user, I want to create a new **Vault** by choosing any folder on my computer, so that my **Notes** live in a location I control.
5. As a user, I want to open an existing folder containing `.md` files as a **Vault**, so that I can adopt Open Notes without migrating or converting my existing Markdown notes.
6. As a user, I want to switch between multiple **Vaults**, so that I can separate personal notes, study material, and work projects.
7. As a user, I want Open Notes to remember my recently opened **Vaults**, so that I can reopen or switch between them quickly.
8. As a user, I want portable **Vault** configuration (such as enabled **Plugins** and granted **Capabilities**, without secrets) separated from ephemeral local state (such as the **Index**, caches, and local MCP authentication tokens) with an automatic gitignore rule for local state, so that I can version my **Vault** with Git safely.
9. As a user, I want the **Index** to stay automatically synchronized when I create, edit, rename, or delete `.md` files outside Open Notes (for example via Git or an external editor) while the app is open, so that the filesystem remains the single source of truth.
10. As a user, I want the **Index** to perform an incremental scan when I open a **Vault**, so that changes made while Open Notes was closed are picked up quickly.
11. As a user, I want to be able to delete and rebuild the local **Index** from scratch at any time without losing any **Note** content or portable metadata, so that my data is never trapped in a database.
12. As a user, I want an open **Note** to reload automatically when modified externally if I have no unsaved local changes, so that I always see the latest content on disk.
13. As a user, I want to be alerted with a conflict choice (keep local changes vs. reload from disk) when an open **Note** is modified externally while I have unsaved edits, so that I never silently overwrite my work.

### Note Authoring, Markdown & Attachments

14. As a user, I want to create, rename, move, and delete **Notes** and folders inside my **Vault** from a file tree, so that I can organize my knowledge hierarchically.
15. As a user, I want to edit **Notes** in a Markdown-first editor with Live Preview and source editing that preserves my exact Markdown formatting, so that my `.md` files stay clean and faithful on disk.
16. As a user, I want to store portable metadata (such as tags, aliases, and custom properties) in YAML **Frontmatter** at the top of a **Note**, so that metadata travels with the file across tools.
17. As a user, I want to paste images or attach files (such as PDFs) into a **Note** and have them saved into a configurable attachments folder inside the **Vault** and linked via standard Markdown or embed syntax, so that study materials stay self-contained inside the **Vault**.
18. As a user, I want internal links pointing to a **Note** to update automatically when I rename or move that **Note** inside Open Notes, so that reorganizing my **Vault** does not break my links.

### Links, Tags, Search & Navigation

19. As a user, I want to link between **Notes** using wikilinks (with optional display aliases) as well as standard relative Markdown links, so that I can connect related ideas naturally.
20. As a user, I want to click a link to navigate to the target **Note** (or create it if it does not yet exist), so that I can build my knowledge base fluidly while writing.
21. As a user, I want to view a **Backlinks** panel for the currently open **Note** showing every **Note** that links to it, so that I can discover context and related discussions.
22. As a user, I want to categorize **Notes** using inline tags (including hierarchical tags) and **Frontmatter** tags, and filter or search by tag, so that I can group topics across folders.
23. As a user, I want fast full-text search across all plain **Notes** in the active **Vault** powered by the local **Index**, so that I can find any concept or decision in milliseconds.
24. As a user, I want a keyboard-driven Quick Switcher and Command Palette, so that I can jump to any **Note** or trigger actions without leaving the keyboard.

### Plugin Foundation, Capabilities & Protected Note Boundaries

25. As a user, I want optional **Plugins** to be disabled by default and enabled per **Vault**, so that the core app stays lean and each **Vault** only activates the integrations it needs.
26. As a user, I want every **Plugin** to declare explicit **Capabilities** and be gated by the Rust core before accessing **Notes**, the **Index**, storage, or network/server resources, so that no **Plugin** can silently bypass my privacy boundaries.
27. As a user, I want **Protected Notes** (even before full encryption UI ships post-MVP) to be excluded from the plaintext on-disk **Index** and hidden from all **Plugins** by default unless a **Plugin** declares the protected-read **Capability** and I explicitly approve it, so that the security contract is enforced from v0.1.

### Local MCP Plugin & Change Proposals

28. As a developer using a coding agent (such as Claude Code or Codex), I want to enable the local MCP **Plugin** for a specific **Vault**, so that my agents can access my notes only in the **Vaults** I authorize.
29. As a user, I want to configure folder allowlists and denylists for the MCP **Plugin**, so that coding agents only see the parts of my **Vault** relevant to their work.
30. As a coding agent, I want to connect to Open Notes through a standard `stdio` MCP entrypoint, so that I work out of the box with Claude Code, Codex, and other MCP clients.
31. As a coding agent, I want to search **Notes** (by query, tag, or folder), list **Notes**, read a **Note**, and query **Backlinks** automatically within the authorized scope, so that I can consult prior architectural and study decisions without interrupting the user.
32. As a coding agent, I want to continue reading and searching authorized plain **Notes** in read-only mode through the `stdio` bridge even when the Open Notes desktop app is closed, so that I can still consult past decisions from the terminal.
33. As a coding agent, I want to create new **Notes** or append content to existing **Notes** within user-authorized folders (with optional confirmation depending on user settings), so that I can help record new decisions or inbox entries smoothly.
34. As a coding agent, I want to submit an edit or deletion request for an existing **Note** as a **Change Proposal** with a stated reason, so that the user can review my suggested modification safely.
35. As a user, I want incoming **Change Proposals** from the MCP **Plugin** to appear in the Open Notes UI with a clear diff preview and the agent's stated reason, so that I can inspect every proposed edit or deletion before it touches disk.
36. As a user, I want to approve or reject a **Change Proposal** (with configurable request timeout), so that approved edits are applied atomically and rejected edits leave the **Note** untouched.
37. As a user, I want the localhost MCP server to require a locally generated per-**Vault** authentication token stored in the gitignored local state directory, so that unauthorized local processes cannot access or mutate my **Vault**.

## Implementation Decisions

### Cargo Workspace & Initial Project Setup

- **Workspace structure**: A single 100% Rust Cargo workspace (`edition = "2021"`, `resolver = "2"`):
  - **Core library crate (`open-notes-core`)**: Pure Rust domain and application logic (**Vault** management, Markdown/**Frontmatter**/link/tag parsing, SQLite FTS5 **Index**, filesystem watcher, **Plugin** registry, **Capability** gate, **Change Proposal** manager, and **Protected Note** boundary handling), completely independent of GUI APIs so it can be embedded by both the desktop app and the `stdio` MCP bridge.
  - **Desktop shell crate (`open-notes-desktop`)**: Native GPU-rendered Rune application (`#![forbid(unsafe_code)]`, ADR-0005) calling `open-notes-core` directly and managing window lifecycle, Cajueiro Light/Dark/System themes, XDG configuration (`$XDG_CONFIG_HOME/open-notes/`), and (in Ticket 08) the app-hosted localhost MCP server.
  - **MCP stdio bridge binary crate (`open-notes-mcp`)**: Lightweight CLI executable implementing MCP over `stdio` that authenticates and forwards requests to the running desktop app's localhost MCP server, or falls back to direct read-only access via the core library crate when the desktop app is closed.
- **Target platforms**: Desktop (Linux, macOS, and Windows). Native OS installer bundles are deferred past initial v0.1 migration.
- **Language**: All code, identifiers, schemas, glossary terms, ADRs, and documentation are written in English.

### Vault, Note Identity & Index

- **Source of truth**: Plain `.md` files on disk inside the **Vault** directory. Relative path within the **Vault** is the primary **Note** identity in the MVP; renaming or moving a **Note** inside Open Notes rewrites matching wikilinks and relative Markdown links across the **Vault**.
- **Vault metadata split**: Portable configuration (enabled **Plugins**, granted **Capabilities**, MCP folder rules, attachments folder preference) lives in a JSON config under the hidden `.open-notes` directory. Ephemeral/local-only data (SQLite **Index**, caches, local MCP auth token) lives under a `.open-notes` local subdirectory with an automatically generated gitignore entry so it is never committed or backed up.
- **Attachments**: Pasted images and attached files are stored in a configurable folder inside the **Vault** (defaulting to an `attachments` folder at the **Vault** root).
- **Index**: Rebuildable SQLite database with FTS5 full-text search, indexing plain **Note** paths, titles, body text, YAML **Frontmatter** properties, inline and frontmatter tags, outgoing links (wikilinks and relative Markdown links), and resolved **Backlinks**.
- **External change reconciliation**: A Rust filesystem watcher (`notify`) updates the **Index** incrementally while the **Vault** is open, complemented by an incremental scan (using modification time/size/hash) on **Vault** open. Editor conflict detection compares the on-disk state against the editor buffer and reloads automatically only when there are no unsaved local edits.

### Protected Note Boundary Preparation (ADR-0001)

- Although encryption/decryption UI and key management ship post-MVP, the core defines the **Protected Note** classification boundary in v0.1 (e.g., recognizing encrypted note artifacts and protected-folder markers):
  - Protected artifacts are never ingested into the plaintext on-disk SQLite FTS5 **Index**.
  - Core query and read APIs filter out **Protected Notes** for all **Plugins** unless the caller holds the `notes:read-protected` **Capability** explicitly approved by the user.

### Capability-Based Plugin Architecture (ADR-0006)

- **Plugin Registry & Capability Gate**: Built into the Rust core in v0.1. Every **Plugin** declares a manifest of required **Capabilities** (`notes:read`, `notes:write`, `notes:read-protected`, `index:query`, `ui:view`, `ui:command`, `storage:plugin`, `network:http`, `mcp:serve`). Enablement and granted **Capabilities** are persisted per **Vault**; installed plugin artifacts reside in the OS application data directory rather than being duplicated per **Vault**.
- **Native + future declarative/WASM runtime**: Optional native Rust first-party modules (used for the local MCP **Plugin** in v0.1 and **Backup** post-MVP) share the same registry, enablement, and **Capability** contract as future declarative/WASM sandboxed UI **Plugins** (replacing the dropped Tauri JS/TS WebView plugin tier).

### Local MCP Plugin & Change Proposals (ADR-0003)

- **App-hosted server + stdio bridge**: When the desktop app is open and the MCP **Plugin** is enabled for the active **Vault**, the app exposes an authenticated localhost MCP endpoint (`127.0.0.1`, bearer token stored in local gitignored state). The `open-notes-mcp` binary speaks standard MCP JSON-RPC over `stdio`, discovers/connects to the running app, and falls back to read-only core access against the target **Vault** when the app is closed (returning a clear error for write/proposal calls while closed).
- **MCP Tool Contract (v0.1)**:
  - *Read (automatic within allowed folders, excluding Protected Notes)*: `search_notes(query, tag?, folder?)`, `read_note(path)`, `list_notes(folder?)`, `get_backlinks(path)`.
  - *Controlled write (allowed in configured folders or gated by confirmation per user setting)*: `create_note(path, content)`, `append_note(path, content)`.
  - *Destructive/mutating existing notes (always requires explicit UI approval)*: `propose_edit(path, new_content, reason)`, `propose_delete(path, reason)`.
- **Change Proposal lifecycle**: Submitting `propose_edit` or `propose_delete` creates an in-memory **Change Proposal** in the Rust core, notifies the React UI to display a diff preview and reason, and awaits user approval, rejection, or configurable timeout before returning the outcome to the MCP client. Approving applies the change atomically to disk and updates the **Index**; rejecting or timing out leaves disk untouched.

### Desktop UI & Editor (Rune)

- **Editor**: Rune Markdown editor starting with **Source** (default) and **Preview** modes (`Ctrl/Cmd+E`), preserving exact `.md` bytes and CRLF line endings on disk, with debounced autosave (500 ms), manual save (`Ctrl/Cmd+S`), clickable task checkboxes in Preview, and inline local **Attachment** images. Inline Live Preview (hiding raw syntax outside the active line) is deferred to post-v0.1.
- **Core UI surfaces**: **Vault** switcher, collapsible file tree (Vim/arrow shortcuts, CRUD, Move modal, OS Trash confirmation), Source/Preview Markdown editor, Cajueiro Light/Dark/System themes, **Vault** Settings, Keyboard Shortcuts help, and (in Tickets 04–09) **Backlinks** & tags panel, Quick Switcher / Command Palette (`Ctrl/Cmd+K` and `Ctrl/Cmd+P`), external-edit conflict banner, **Plugin**/MCP settings view, and **Change Proposal** diff review drawer/modal.

## Testing Decisions

### What Makes a Good Test

- Tests verify **external, observable behavior** at high-level boundaries rather than internal helper functions, parser AST shapes, or private SQL queries.
- Core and MCP tests run against **real temporary directories on disk and real SQLite FTS5 databases**—never mocking the filesystem or SQLite—so indexing, file watching, link rewriting, and atomic writes are verified under realistic conditions.
- Every test is deterministic and isolated (using fresh temporary **Vaults** and ephemeral localhost ports).

### Testing Seams

1. **Rust Core Command/Service Seam (primary seam)**: Exercises the high-level core command interface shared by Tauri IPC and the MCP server against real temporary **Vaults** and SQLite FTS5. Covers **Vault** lifecycle, **Note** CRUD, **Frontmatter**/tag/wikilink/**Backlink** indexing, FTS5 search, link updates on rename/move, external filesystem change reconciliation, **Protected Note** exclusion rules, per-**Vault** **Capability** gating, and **Change Proposal** state transitions.
2. **Local MCP Protocol & Stdio Bridge Seam**: Exercises the real MCP JSON-RPC protocol over both the app-hosted localhost server and the spawned `open-notes-mcp` `stdio` binary against a real temporary **Vault**. Covers token authentication, folder allowlist/denylist enforcement, **Protected Note** invisibility, all v0.1 MCP tools, **Change Proposal** blocking until approved/rejected/timed out via the Core seam, and closed-app read-only fallback behavior.
3. **Native Headless Desktop E2E Seam (ADR-0007)**: Exercises the compiled `open-notes-desktop` binary (`--features tooling`) via Rune's headless runner (`--script`, `--tree` / `--tree-at`, `--snap`) under `llvmpipe` with isolated `XDG_CONFIG_HOME` / `XDG_DATA_HOME` and real OS Trash — covering **Vault** lifecycle, file tree CRUD/Move/Trash/Vim shortcuts, editor modes/task checkboxes/theme persistence, and **Attachments** (`file-dialog`, `drop_files`, PNG `clipboard`). Minimal pure-state unit tests inside `open-notes-desktop` cover fault/edge cases unreachable cleanly in black-box E2E.

### Prior Art

- This is a greenfield repository; these three seams establish the baseline testing architecture and conventions for all future features and **Plugins**.

## Out of Scope

- **Selective encryption implementation**: Encrypting/decrypting **Protected Notes** (`.md.enc`, XChaCha20-Poly1305, Argon2id master password UX, auto-lock, OS keychain integration, and in-memory protected search) is deferred to post-MVP; only the architectural exclusion boundaries are enforced in v0.1.
- **Inline Live Preview & WYSIWYG editing**: v0.1 ships **Source** + **Preview** in Rune; inline Live Preview is deferred to post-v0.1.
- **Native OS installers**: `.deb`, `.AppImage`, `.dmg`, and `.msi` packaging are deferred until v0.1 release wrap-up.
- **Dynamic declarative/WASM UI plugin runtime & SDK**: Deferred post-MVP alongside the first UI **Plugin** (such as Calendar or Kanban).
- **Optional UI Plugins**: Calendar, Kanban, and third-party plugin marketplace/distribution.
- **Backup and Sync**: Remote **Backup** plugins (Google Drive, GitHub) and multi-device **Sync** with conflict resolution.
- **Mobile platforms**: iOS and Android builds.
- **Advanced visualization/editing modes**: Graph view, infinite canvas, and WYSIWYG rich-text editing.

## Further Notes

- Canonical domain terminology is maintained in [GLOSSARY.md](../../GLOSSARY.md).
- Key architectural trade-offs governing this specification are recorded in:
  - [0001-selective-encryption-over-plain-markdown.md](../../docs/adr/0001-selective-encryption-over-plain-markdown.md)
  - [0003-mcp-app-server-with-stdio-bridge.md](../../docs/adr/0003-mcp-app-server-with-stdio-bridge.md)
  - [0005-native-gpu-ui-with-rune.md](../../docs/adr/0005-native-gpu-ui-with-rune.md)
  - [0006-native-and-wasm-capability-plugin-architecture.md](../../docs/adr/0006-native-and-wasm-capability-plugin-architecture.md)
  - [0007-native-headless-e2e-testing-with-rune.md](../../docs/adr/0007-native-headless-e2e-testing-with-rune.md)
