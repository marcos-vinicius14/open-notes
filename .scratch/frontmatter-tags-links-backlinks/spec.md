# Frontmatter, Tags, Wikilinks & Backlinks Specification

Status: ready-for-agent

## Problem Statement

Users can currently organize **Notes** into folders, attach files as **Attachments**, edit plain Markdown across Source, Split, and Preview modes, and search text via the local **Index** and Quick Switcher. However, knowledge inside a **Vault** remains isolated into disconnected files: YAML **Frontmatter** metadata is neither indexed nor surfaced in context, **Tags** are only extracted locally for a non-interactive chip strip without cross-**Vault** filtering or hierarchy, **Wikilinks** and relative Markdown links cannot be followed or used to create new **Notes**, there is no **Backlinks** view to discover incoming references, and renaming or moving a **Note** or folder silently breaks internal links across the **Vault**.

## Solution

Open Notes adds connected-knowledge capabilities across its UI-agnostic core and native desktop application while keeping plain Markdown files on disk as the single source of truth:

- **YAML Frontmatter Indexing & Preservation**: The core parses YAML **Frontmatter** (`tags`/`tag`, `aliases`/`alias`, and custom properties) into an upgraded local SQLite **Index** (schema v2 with automatic rebuild) and exposes **Note Aliases** and property values to full-text search, while preserving the raw **Frontmatter** block verbatim on disk and tolerating malformed YAML gracefully.
- **Unified Hierarchical Tags**: Tag extraction moves into the core as a single source of truth, normalizing **Tags** case-insensitively with `/` hierarchy segments. Users can filter **Notes** hierarchically by **Tag** in the Quick Switcher (`#tag` or `tag:...`, alone or combined with free text) or by clicking any **Tag** in the collapsible right panel or editor tags bar.
- **Wikilink & Relative Link Navigation and Creation**: **Wikilinks** (with optional display text, folders, and `#heading` fragments) and relative Markdown links are indexed and resolved deterministically (including via **Note Aliases**). Clicking a link in Preview or Split—or invoking **Follow Link at Cursor** (`Ctrl/Cmd+Enter`) in Source—opens the target **Note** or creates it immediately when unresolved, while external URLs delegate to the OS default handler and **Protected Notes** remain excluded from the **Index**.
- **Collapsible Inspector Panel (Properties, Backlinks & Tags)**: A toggleable right-side panel (closed by default, state persisted in app preferences) displays read-only **Frontmatter** properties for the active **Note**, grouped explicit **Backlinks** with occurrence counts and clickable context snippets, and a collapsible hierarchical **Tag** tree across the **Vault** with deduplicated aggregated counts.
- **Automatic Link Rewriting on Rename & Move**: Renaming or moving a **Note** or folder inside Open Notes automatically rewrites matching incoming **Wikilinks** and relative Markdown links across eligible **Notes** in the **Vault**, updates outgoing relative **Note** and **Attachment** links in moved **Notes**, preserves valid **Note Alias** links, display text, `#heading` fragments, **Frontmatter**, and line endings, and reports discreet update counts.

## User Stories

### YAML Frontmatter Parsing, Indexing & Preservation

1. As a user, I want YAML **Frontmatter** delimited by `---` at the top of a **Note** (using either LF or CRLF line endings) to be parsed for **Tags**, **Note Aliases**, and custom properties, so that portable metadata enriches search and navigation.
2. As a user, I want **Frontmatter** to recognize both plural and singular keys for **Tags** (`tags` and `tag`) and **Note Aliases** (`aliases` and `alias`), whether written as YAML lists, inline arrays, or single scalar strings, so that existing Markdown conventions work without reformatting.
3. As a user, I want custom **Frontmatter** properties—scalars (strings, numbers, booleans, dates), lists of scalars, and nested objects—to be stored in a structured table in the **Index**, so that metadata is queryable now and ready for future **Plugins** and MCP tools.
4. As a user, I want **Note Aliases** and custom **Frontmatter** property values to be searchable via full-text search in the Quick Switcher, so that I can find a **Note** by an alias or metadata value even if that text does not appear in the body.
5. As a user, I want saving a **Note** to preserve its raw **Frontmatter** block verbatim (key ordering, comments, quoting, and whitespace), so that Open Notes never re-serializes or mangles my YAML.
6. As a user, I want a **Note** with malformed YAML inside a `---` block to be ignored gracefully for **Frontmatter** parsing while still indexing the **Note** normally and leaving the file untouched on disk, so that a syntax typo never breaks search or corrupts my file.
7. As a user, I want **Frontmatter** to remain hidden from the rendered Markdown body in Preview and Split modes while its parsed properties appear in a compact read-only **Properties** section in the right-side panel when present, so that the reading surface stays clean while metadata stays inspectable.
8. As a user, I want an existing schema v1 **Index** to automatically rebuild to schema v2 on **Vault** open without touching any **Note** on disk, so that upgrading requires no manual migration.

### Tags & Hierarchical Filtering

9. As a user, I want **Tags** declared in **Frontmatter** and inline `#tag` tokens in the **Note** body to be extracted by a single core parser shared by the **Index** and editor tags bar, so that displayed and searchable **Tags** never diverge.
10. As a user, I want inline **Tag** extraction to ignore fenced code blocks, indented/inline code spans, URL fragments (such as `https://example.com#section`), Markdown headings, purely numeric tokens (`#123`), and malformed slash sequences (`#/a`, `#a/`, `#a//b`), so that noise never pollutes my **Tags**.
11. As a user, I want **Tags** to be normalized case-insensitively (lowercased in the **Index**) while preserving `/` hierarchy segments (such as `study/rust/async`), so that `#Rust` and `#rust` unify cleanly.
12. As a user, I want filtering by a parent **Tag** (such as `study`) to match **Notes** tagged with `study`, `study/rust`, and `study/rust/async` without matching unrelated prefixes like `study-notes`, so that hierarchical categorization works accurately.
13. As a user, I want to filter by one or more **Tags** in the Quick Switcher (`Ctrl/Cmd+K`) using `#tag` or `tag:study/rust`, both alone and combined with free-text search terms, so that I can narrow results without leaving the keyboard.
14. As a user, I want to browse all **Tags** across the active **Vault** in a collapsible hierarchical tree inside the right-side panel showing deduplicated aggregated **Note** counts per node (so a **Note** carrying both `#study` and `#study/rust` is counted once under `study`), so that I can understand the shape of my **Vault**.
15. As a user, I want clicking any **Tag** in the right-side panel or in the editor's bottom tags bar to open the Quick Switcher pre-filled with `#tag `, so that I can immediately inspect and jump to matching **Notes** with keyboard navigation.

### Wikilinks, Relative Markdown Links & Resolution

16. As a user, I want to link between **Notes** using **Wikilinks** (`[[target]]`, `[[target|display]]`, `[[folder/target]]`, `[[target#heading]]`, `[[target#heading|display]]`) and standard relative Markdown links (`[label](note.md)`, `[label](../folder/note.md#heading)` including percent-encoded paths like `%20`), so that I can write links in whichever style fits my workflow.
17. As a user, I want internal link extraction to ignore embeds and images (`![[...]]`, `![](...)`), external URLs (`http://`, `https://`, `mailto:`), and syntax inside fenced or inline code, so that non-note references are never misclassified as **Note** links.
18. As a user, I want bare **Wikilinks** without a folder prefix to resolve deterministically in a clear precedence order—exact **Vault**-relative path (exact case before case-insensitive), same-folder **Note** stem, lexicographically smallest **Vault** path with matching stem, and finally **Note Alias** match using the same proximity and alphabetical tie-breaking—so that resolution is predictable across machines and rebuilds.
19. As a user, I want `#heading` fragments on **Wikilinks** and relative Markdown links to resolve cleanly to the target **Note** and be preserved during link rewriting, so that section references stay intact even before heading-anchor scrolling ships.
20. As a user, I want clicking a resolved **Wikilink** or relative Markdown link in Preview or Split mode to flush any unsaved edits in the current **Note** and open the target **Note**, so that navigating my knowledge graph feels seamless and safe.
21. As a user, I want unresolved internal links in Preview and Split mode to be visually distinguished (muted styling and a tooltip indicating `"Create Note: <path>"`), so that I can tell at a glance whether a target **Note** exists before clicking.
22. As a user, I want clicking an unresolved **Wikilink** or relative Markdown link to immediately create an empty **Note** (without an extra confirmation modal) and open it—placing a bare **Wikilink** in the current **Note**'s folder and creating missing intermediate folders inside the **Vault** when a folder path is specified—so that I can grow connected **Notes** fluidly.
23. As a user, I want unresolved links attempting path traversal outside the **Vault**, targeting hidden dot-prefixed segments, or using illegal filename characters to be rejected safely with clear feedback, so that link clicks can never escape the **Vault** boundary.
24. As a user, I want to press `Ctrl/Cmd+Enter` (or invoke **Follow Link at Cursor** from the Command Palette) while editing in Source or Split mode to navigate to or create the **Wikilink** or relative Markdown link under the cursor, so that I do not have to switch to Preview to follow links.
25. As a user, I want clicking an external URL (`http://`, `https://`, `mailto:`) in Preview or Split mode to open it via the operating system's default handler without attempting to create a **Note**, so that web references work naturally.

### Protected Note Boundaries

26. As a user, I want **Protected Notes** (`.md.enc` artifacts and paths configured in `protectedPaths`) to remain completely excluded from the plaintext **Index**, **Backlinks**, **Tag** counts, and **Note Alias** resolution, so that the ADR-0001 security boundary is preserved.
27. As a user, I want clicking an explicit link pointing to an existing plain `.md` file inside `protectedPaths` to open that existing file rather than trying to create a duplicate or colliding, while links targeting `.md.enc` never open or create plaintext files, so that manual navigation remains safe without leaking data into the **Index**.

### Collapsible Right Panel (Properties, Backlinks & Tags)

28. As a user, I want a collapsible right-side panel that starts closed by default on a fresh install and remembers its open/closed state in application preferences across restarts, so that my workspace stays uncluttered unless I want context visible.
29. As a user, I want to toggle the right-side panel from an editor header icon button, the Command Palette (**Toggle Backlinks Panel**), or the keyboard shortcut `Ctrl/Cmd+Shift+B` (without unmodified Vim shortcuts firing while typing in text inputs), so that context is one action away.
30. As a user, I want the **Backlinks** section to list every eligible **Note** that explicitly links to the currently open **Note**, grouped by source **Note** with an occurrence count badge and clickable context snippets around each link, so that I can inspect all incoming context without duplicate file rows.
31. As a user, I want clicking a **Backlink** entry or snippet to flush any pending edits and open the linking **Note**, so that I can traverse references in both directions.
32. As a user, I want the **Properties**, **Backlinks**, and **Tags** panel to refresh immediately whenever I switch **Notes**, save edits, create a **Note** from a link, or rename/move/delete entries, so that displayed context is never stale.

### Link Rewriting on Rename & Move

33. As a user, I want renaming or moving a **Note** inside Open Notes to automatically rewrite matching incoming **Wikilinks** and relative Markdown links across all eligible **Notes** in the **Vault**, so that reorganizing my **Vault** never breaks links.
34. As a user, I want renaming or moving an entire folder inside Open Notes to automatically rewrite incoming links targeting every **Note** inside that folder, so that restructuring hierarchies stays effortless.
35. As a user, I want link rewriting to preserve custom **Wikilink** display text (`|display`), Markdown link labels (`[label](...)`), `#heading` fragments, **Frontmatter**, and each file's original `CRLF` or `LF` line endings, and to never modify text inside fenced code blocks or inline code spans, so that unrelated content stays untouched.
36. As a user, I want rewritten **Wikilinks** to keep their shortest unambiguous form (`[[NewName]]` when the original link was bare and the new stem is unique in the **Vault**), expanding to a **Vault**-relative path (`[[folder/NewName]]`) only when ambiguous or when the original link was already path-qualified, so that my links stay clean and readable.
37. As a user, I want **Wikilinks** that resolved via a **Note Alias** to remain untouched when the target **Note** is renamed or moved (as long as the **Note Alias** remains valid), so that semantic alias references are respected.
38. As a user, I want moving a **Note** or folder to a different folder depth to also update outgoing relative Markdown links inside the moved **Note**(s)—both to other **Notes** and to **Attachments** (including Markdown image syntax `![](...)`)—so that relative references inside the moved **Note** do not break.
39. As a user, I want link rewriting to skip **Protected Notes** (`.md.enc` and `protectedPaths`), so that protected areas are never rewritten silently in bulk.
40. As a user, I want any unsaved edits in the currently open **Note** to be flushed before link rewriting runs, and if the open **Note** itself was updated on disk by the rewrite, for its editor buffer to reload cleanly from disk, so that I never lose edits or end up with stale editor state.
41. As a user, I want link rewriting to run automatically without an extra confirmation modal and surface a discreet status feedback message reporting how many links and **Notes** were updated when at least one link changed, so that refactoring feels fast yet transparent.

## Implementation Decisions

### Core Markdown & Metadata Parsing (`open-notes-core`)

- Add a lightweight YAML parser dependency to the Rust workspace for `open-notes-core` to parse **Frontmatter** strictly within `open-notes-core` while keeping the crate completely UI-agnostic.
- Introduce a core document parser module that extracts from raw Markdown (single-pass or clean lexical scan respecting fenced code blocks ` ``` ` / `~~~` and inline code spans):
  - **Frontmatter**: Detects leading `---` fence (`LF` or `CRLF`). On valid YAML mapping, extracts `tags`/`tag`, `aliases`/`alias`, and all custom properties (storing scalars, lists of scalars, and JSON-serialized nested values). On malformed YAML or non-mapping top-level YAML, returns empty metadata without error. Also exposes a helper to strip the **Frontmatter** block for Preview rendering and word counting so desktop and core share identical boundaries.
  - **Tags**: Combines **Frontmatter** tags and inline body `#tag` tokens (outside fenced/inline code, headings, URL fragments, pure digits, and invalid slash patterns), returning both display-preserved order for the active **Note** and normalized lowercase unique tags for the **Index**. Replace the desktop crate's duplicate tag parser with this core API.
  - **Internal Links**: Extracts outgoing **Wikilinks** (recording byte span, raw target, optional `#heading`, optional `|display`, and whether the target was bare or path-qualified) and relative Markdown links (recording byte span, label, raw href, percent-decoded path, optional `#heading`, and skipping embeds `![[...]]`, images `![](...)`, and external schemes), plus a separate helper to locate outgoing relative Markdown links and images (`![](...)` / `[...](...)`) for moved-**Note** path recalculation and cursor-offset lookup for **Follow Link at Cursor**.
  - **Context Snippets**: For each extracted outgoing link, captures a short trimmed single-line plain-text context snippet from its surrounding line/sentence for **Backlinks** display.

### Local SQLite Index Schema v2 & Query API (`VaultIndex`)

- Bump `PRAGMA user_version` from `1` to `2`. Existing automatic schema-mismatch recovery discards and rebuilds schema v1 indexes seamlessly on **Vault** open.
- Extend the SQLite schema alongside `notes`:
  - `notes_fts`: FTS5 virtual table indexing `title`, `relative_path`, `aliases`, `properties`, and `body` (`unicode61 remove_diacritics 2`), with BM25 weighting prioritizing `title` > `aliases` > `relative_path` > `properties` > `body`.
  - `note_tags`: `(relative_path, tag)` storing normalized lowercase tags with indexes on `tag` and `relative_path`.
  - `note_aliases`: `(relative_path, alias, alias_lower)` with indexes on `alias_lower` and `relative_path`.
  - `note_properties`: `(relative_path, prop_key, prop_value, value_kind)` storing scalar entries, expanded list entries, and JSON-serialized nested objects.
  - `note_links`: `(source_path, raw_target, target_path, link_kind, display_text, heading, resolved_via_alias, snippet, byte_offset)` storing all extracted outgoing links and their resolved `target_path` (nullable when unresolved), indexed on `source_path` and `target_path`.
- **Link Resolution & Re-resolution**:
  - Maintain a deterministic resolver operating on the set of indexed **Notes** and **Note Aliases** following exact precedence: (1) exact **Vault**-relative path (with/without `.md`, exact case before case-insensitive), (2) same-folder stem match, (3) lexicographically smallest **Vault** path with matching stem, (4) **Note Alias** match (same-folder before lexicographically smallest path).
  - Resolve relative Markdown links against the source **Note**'s parent directory (rejecting traversal outside the **Vault** and percent-decoding `%20` etc., appending `.md` only if the link explicitly targets a `.md` file or matches an indexed **Note**).
  - On full `scan` / `rebuild` and after structural mutations (`upsert_note` adding a new path/alias or `remove_note`), re-resolve affected outgoing links whose target or resolution could have changed so previously unresolved links automatically link up as soon as a target **Note** is created and **Backlinks** stay accurate.
- **Query API on `VaultIndex`**:
  - Extend search to support structured queries parsed from user input: extracting `#tag` and `tag:<name>` tokens (combinable with free-text terms), applying hierarchical segment-prefix matching (`tag = ? OR tag LIKE ? || '/%'`), and keeping plain free-text behavior backward compatible.
  - `list_tags()`: returns flat normalized tag entries and/or pre-aggregated hierarchical **Tag** tree nodes with deduplicated **Note** counts per node (using `COUNT(DISTINCT relative_path)` across each prefix).
  - `get_backlinks(relative_path)`: returns incoming resolved links grouped by `source_path` (ordered deterministically), each carrying source title, relative path, occurrence count, and ordered context snippets.
  - `get_note_properties(relative_path)`: returns parsed **Frontmatter** properties (key + formatted values) for display in the Inspector panel.
  - `resolve_link(source_path, raw_link)`: resolves an arbitrary **Wikilink** or relative Markdown link to either an existing indexed **Note**, an existing non-indexed plain `.md` file in `protectedPaths`, a validated creation path for an unresolved target (same folder for bare **Wikilink**; creating intermediate folders inside **Vault** for path-qualified links; rejecting traversal/dotfiles/illegal names/`.md.enc`), or an external URL.

### Link Rewriting Service (`open-notes-core`)

- Expose a cohesive rename/move-with-rewrite workflow (keeping existing low-level `Vault` operations intact or composing cleanly over them) that takes a `Vault`, optional `&mut VaultIndex`, and rename/move parameters, and returns the updated location plus a rewrite summary (`updated_links`, `updated_notes`, `rewritten_paths`).
- Before mutating disk for a folder rename/move, enumerate all affected non-protected Markdown **Notes** under the source folder and build the exact `old_relative_path -> new_relative_path` mapping.
- Execute the filesystem rename/move, then rewrite links across all eligible non-protected `.md` files in the **Vault** (using atomic writes and preserving original `CRLF`/`LF` line endings):
  - For each incoming link in other **Notes** that resolved to any `old_relative_path` (using pre-move state so resolution is exact):
    - Skip **Wikilinks** that resolved via a **Note Alias** if that **Note Alias** is still declared on the moved/renamed **Note**.
    - Rewrite **Wikilinks** using shortest-path rule: keep `[[NewStem]]` when the original target had no `/` and `NewStem` is unique across eligible **Notes** in the post-move **Vault**; otherwise write `[[new/path/without/ext]]`. Preserve `#heading` and `|display`.
    - Rewrite relative Markdown links by computing the new relative path from the linking **Note**'s directory to `new_relative_path` (percent-encoding spaces as `%20` if needed) and preserving `[label]` and `#heading`.
  - For each moved **Note** whose parent directory changed, recalculate its outgoing relative Markdown links (`[...](...)`) and image/attachment links (`![](...)`) that point to existing files inside the **Vault** (adjusting `../` prefixes for the new directory depth, accounting for sibling targets that moved together in a folder move).
  - Never modify content inside fenced code blocks, inline code spans, or **Frontmatter** blocks, and never write to `.md.enc` or paths matching `protectedPaths`.
  - Rescan/update the **Index** once rewriting completes so all **Backlinks**, **Tags**, and paths are immediately consistent.

### Desktop UI & State (`open-notes-desktop`)

- **Application Preferences**: Persist `inspector_open: bool` (default `false`) in `preferences.json` alongside existing appearance/editor preferences.
- **Right-Side Inspector Panel**:
  - Render as a collapsible right column alongside the editor pane when a **Vault** is open and `inspector_open` is `true`, styled with the active Cajueiro theme palette and deterministic keys (`inspector-panel`, `btn-toggle-inspector`, `inspector-properties`, `inspector-backlinks`, `backlink-group-*`, `backlink-snippet-*`, `inspector-tags`, `inspector-tag-*`, `inspector-tag-toggle-*`).
  - **Properties section**: Shown at the top of the panel only when the active **Note** has parsed **Frontmatter** properties (excluding `tags` already surfaced in the tags UI, or displaying custom properties + `aliases` compactly as key/value rows).
  - **Backlinks section**: Displays grouped incoming **Backlinks** for the active **Note** with a count badge per source **Note** and clickable context snippet rows, plus a clean empty state when no **Note** links here (or when no **Note** is open).
  - **Tags section**: Displays the **Vault**-wide collapsible hierarchical **Tag** tree with deduplicated aggregated counts; clicking a chevron expands/collapses children, and clicking a **Tag** label opens the Quick Switcher pre-filled with `#<full-tag> `.
- **Interactive Tags Bar**: Turn the existing bottom `tags-bar` chips into focusable clickable buttons (`role="button"`) that open the Quick Switcher pre-filled with `#<tag> `.
- **Preview & Split Link Rendering (`rune-kit` Markdown)**:
  - Transform **Wikilinks** in the Preview source (outside code spans/fences) into clickable custom-scheme Markdown links (e.g., internal link scheme encoding target and resolved state) while preserving standard relative Markdown links and external `http://`/`https://`/`mailto:` links.
  - Use `rune-kit` Markdown's `on_link_tx`, `link_help`, and link styling hooks (`link_style` / `link_targets`) so resolved links render with normal accent styling and target path tooltips, unresolved links render with muted styling and `"Create Note: <path>"` tooltips, and clicking either navigates/creates or opens external URLs via the OS launcher.
- **Source Mode Navigation & Shortcuts**:
  - Wire `Ctrl/Cmd+Enter` (when editor is active in Source or Split mode and no modal is open) and Command Palette **Follow Link at Cursor** to inspect the cursor byte offset in the editor buffer, parse any enclosing **Wikilink** or relative Markdown link, and run the exact same navigate/create flow.
  - Wire `Ctrl/Cmd+Shift+B` and Command Palette **Toggle Backlinks Panel** (visible when a **Vault** is open) to toggle `inspector_open` and persist it.
  - Update the Keyboard Shortcuts help modal with the new shortcuts (`Ctrl/Cmd+Shift+B`, `Ctrl/Cmd+Enter`).
- **Rename/Move Integration**:
  - Before executing rename/move from the file tree or move modal, flush unsaved edits on `active_note` unconditionally (not only when `active_note` itself is the moved target) so incoming link rewrites operate on current disk state.
  - Invoke the core rename/move-with-rewrite workflow; if `active_note`'s path is in `rewritten_paths`, reload its content from disk cleanly; refresh the file tree, **Index**, **Backlinks**, **Tags**, and **Properties**; and display a discreet status/toast notification when `updated_links > 0`.

## Testing Decisions

### What Makes a Good Test

- Tests assert **external, observable behavior** at high-level boundaries—real Markdown files on disk, real SQLite FTS5 **Index** state and query outputs, rendered Rune accessibility/element tree state, and persisted app preferences—rather than private parser internals, AST types, or raw SQL strings.
- Every test runs deterministically in an isolated temporary **Vault** with no mocked filesystem or mocked SQLite.

### Testing Seams

1. **Core Seam (`open-notes-core` against real temporary Vaults and real SQLite FTS5)**:
   - Covers YAML **Frontmatter** parsing (scalars, lists, nested objects, `tag`/`tags`, `alias`/`aliases`, malformed YAML tolerance, verbatim preservation on save, schema v1 → v2 automatic rebuild); **Tag** extraction, lowercase normalization, code/URL/numeric/bad-slash exclusion, hierarchical segment-prefix filtering (`#study` vs `#study-notes`), combined `#tag` + text search, and deduplicated aggregated **Tag** tree counts; **Wikilink** and relative Markdown link parsing, deterministic resolution precedence (exact path, same folder, smallest path, **Note Alias**), unresolved creation path validation (including traversal rejection), and **Protected Note** exclusion across **Index**, **Backlinks**, **Tags**, and **Note Aliases**; grouped **Backlinks** with counts and context snippets updated across create/edit/delete/scan/rebuild; and link rewriting on rename/move of both **Notes** and folders (incoming **Wikilinks** and relative links, shortest vs qualified **Wikilinks**, **Note Alias** preservation, display text/`#heading`/**Frontmatter**/`CRLF` preservation, code-block and **Protected Note** skipping, and outgoing relative **Note**/**Attachment** recalculation).
2. **Native Headless Desktop E2E Seam (`open-notes-desktop` via Rune headless `llvmpipe`, `required-features = ["tooling"]`, ADR-0007)**:
   - Covers right-side Inspector panel default-closed state, toggling via header button / `Ctrl/Cmd+Shift+B` / Command Palette, and persistence across restart; read-only **Properties** display, grouped **Backlinks** navigation via clickable snippets, and collapsible hierarchical **Tags** tree with aggregated counts; clicking **Tags** in the Inspector and `tags-bar` opening the Quick Switcher pre-filled with `#tag ` and filtering hierarchically alongside free text; clicking resolved and unresolved **Wikilinks** and relative links in Preview/Split (verifying distinct unresolved visual/tooltip, immediate file and intermediate folder creation on disk, and opening an existing plain `.md` in `protectedPaths` without indexing it); `Ctrl/Cmd+Enter` and Command Palette **Follow Link at Cursor** in Source mode without Vim shortcut interception; and UI rename/move of **Notes** and folders rewriting incoming/outgoing links on disk, flushing and reloading an open affected **Note**, displaying discreet rewrite feedback, and immediately refreshing **Backlinks**.

### Prior Art

- Core seam follows the exact pattern established by existing `vault_seam` and `index_seam` integration suites in `open-notes-core`.
- Desktop E2E seam follows the native Rune headless harness and patterns established across the existing `e2e_*` integration tests in `open-notes-desktop` (ADR-0007).

## Out of Scope

- **Interactive Frontmatter editing UI**: Visual property editors, type pickers, or YAML rewriting from UI forms (editing **Frontmatter** remains in Markdown Source mode).
- **Custom property search operators**: Explicit `key:value` query syntax beyond FTS5 full-text matching and `#tag` / `tag:` filtering.
- **Unlinked mentions**: Scanning plaintext body occurrences of a **Note**'s title or **Note Alias** as unlinked **Backlinks**.
- **Wikilink autocomplete popup & inline Live Preview decorations**: Inline `[[` autocomplete dropdowns and live-rendered widgets inside the Source editor (deferred to post-MVP editor enhancements).
- **Heading anchor scrolling & block embeds**: Jumping/scrolling to a `#heading` offset inside Preview/Source and transcluding `![[Note]]` embeds.
- **Graph view**: Visual node-edge graph visualization of **Notes** and **Backlinks**.
- **External filesystem watcher**: Live background reindexing of edits made outside Open Notes (covered by roadmap Ticket 06).

## Further Notes

- Canonical domain terminology is maintained in [GLOSSARY.md](../../GLOSSARY.md) (updated with **Tag**, **Note Alias**, and **Wikilink**).
- Governed by existing architectural decisions:
  - [ADR-0001: Selective Encryption Over Plain Markdown](../../docs/adr/0001-selective-encryption-over-plain-markdown.md)
  - [ADR-0005: Native GPU UI With Rune](../../docs/adr/0005-native-gpu-ui-with-rune.md)
  - [ADR-0007: Native Headless E2E Testing With Rune](../../docs/adr/0007-native-headless-e2e-testing-with-rune.md)
- Roadmap parent ticket: [05: Frontmatter, Tags, Wikilinks & Backlinks](../mvp/issues/05-frontmatter-tags-links-backlinks.md).
