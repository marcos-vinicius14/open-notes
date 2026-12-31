# Obsidian-Style Live Preview Editor Specification

Status: ready-for-agent

## Problem Statement

Users editing **Notes** in Open Notes currently navigate a 3-mode header toggle (`Source | Split | Preview`). Manual daily-driver testing showed that switching between three explicit modes adds visual clutter and cognitive friction: users want to read and write Markdown in a single clean surface where headings, emphasis, lists, checklists, **Wikilinks**, **Tags**, code blocks, images, and tables render formatted by default, while raw Markdown syntax reveals inline only where the user is actively editing.

## Solution

Open Notes replaces the `Source | Split | Preview` header switcher with an Obsidian-style **Live Preview** editor as the default editing experience, powered by a single-buffer Rune `text_input` with native display decorations (ADR-0008):

- **Unified Default Surface**: Opening any **Note** renders formatted Markdown immediately in **Live Preview**, removing the `Source | Split | Preview` buttons from the editor header and eliminating separate `Split` and read-only `Preview` modes.
- **Source Mode Escape Hatch**: Users can still toggle into raw **Source Mode** (plain Markdown for the entire **Note**) via `Ctrl/Cmd+E` or the Command Palette. When **Source Mode** is active, a discreet clickable `Source` badge appears in the status bar so the user always knows how to return to **Live Preview**; in **Live Preview** no mode badge is shown.
- **Caret-Driven Syntax Reveal (No Hover Shift)**: Markdown delimiters stay concealed on inactive lines and reveal automatically when the user's cursor or selection touches that line (or any line of a multi-line fenced code block, GFM table, or **Frontmatter** block). Hovering with the mouse never expands raw syntax or causes layout shift.
- **Direct Link & Checkbox Interaction**: Clicking a task checkbox (`☐`/`☑`) toggles `- [ ]` / `- [x]` directly without switching into raw syntax. Clicking a **Wikilink** or Markdown link on an inactive line follows (or creates) the target **Note** or opens the external URL; clicking elsewhere on that line or moving the caret onto it reveals the raw link syntax for editing, and `Ctrl/Cmd+Enter` continues to follow the link under the cursor.
- **Collapsible Frontmatter & Rich Inline Widgets**: When a **Note** contains YAML **Frontmatter**, a compact collapsible **Frontmatter** card appears at the top of the **Note** while the raw YAML lines stay concealed; clicking it expands the raw YAML inline for editing. Local **Attachment** images and GFM tables render inline via Rune line widgets when inactive and reveal their raw Markdown when the cursor enters them.
- **Preserved Authoring Ergonomics**: The formatting toolbar remains visible whenever a **Note** is open (acting on the active cursor/selection in both **Live Preview** and **Source Mode**), unmodified Vim/help shortcuts remain strictly guarded whenever a text field has focus, and `TextEdit` remains the sole source of truth for faithful on-disk Markdown bytes and line endings.

## User Stories

### Editor Modes & Header Simplification

1. As a user, I want the `Source | Split | Preview` segmented toggle removed from the editor header, so that the top bar stays clean and uncluttered.
2. As a user, I want every **Note** I open to render in **Live Preview** by default, so that I see formatted headings, lists, links, and code immediately without clicking a mode button.
3. As a user, I want to press `Ctrl/Cmd+E` or choose **Toggle Source Mode** in the Command Palette to switch between **Live Preview** and raw **Source Mode**, so that I still have full raw Markdown access whenever I need it.
4. As a user, I want a discreet clickable `Source` indicator in the status bar only while **Source Mode** is active (hidden in **Live Preview**), so that I never get confused about why Markdown stopped rendering and can click to return to **Live Preview**.
5. As a user, I want the formatting toolbar (`Bold`, `Italic`, `Inline code`, `Bullet list`, `Numbered list`, `Checklist`, `Insert link`) to remain visible whenever a **Note** is open and act cleanly on the active cursor or selection in both **Live Preview** and **Source Mode**, so that formatting actions never cause vertical layout jumps or disappear unexpectedly.

### Caret-Driven Syntax Reveal & Focus Semantics

6. As a user, I want opening an existing **Note** from the file tree to display it fully formatted in **Live Preview** with no raw syntax revealed until I focus/click into the editor, so that Vim sidebar navigation (`j`/`k`/`o`/`?`) keeps working smoothly and the opened **Note** looks clean immediately.
7. As a user, I want creating a new **Note** to automatically focus the editor so I can start typing immediately.
8. As a user, I want moving the cursor or selection onto a line to reveal that line's raw Markdown syntax (`# `, `**`, `*`, `` ` ``, `~~`, `- `, `[[...]]`, `[...](...)`) in place without losing focus, caret position, or undo history, so that editing feels seamless.
9. As a user, I want moving the cursor onto any line of a multi-line structure (fenced code block, GFM table, or **Frontmatter**) to reveal that entire multi-line block's raw syntax, so that I can edit multi-line constructs reliably without half-rendered syntax.
10. As a user, I want hovering the mouse over lines in **Live Preview** to never expand raw Markdown delimiters or shift layout, so that reading and clicking links or checkboxes stays stable.
11. As a user, I want multi-paragraph text selection (`Ctrl/Cmd+A`, drag-selection), vertical arrow navigation, Copy/Cut/Paste, and Undo/Redo to work continuously across the entire **Note** in **Live Preview**, so that editing behaves like a unified text buffer rather than isolated cards.
12. As a user, I want saving a **Note** edited in **Live Preview** to persist exact Markdown bytes and original `LF`/`CRLF` line endings to disk without altering concealed syntax or unedited blocks, so that my files stay portable and Git-friendly.

### Markdown Coverage in Live Preview

13. As a user, I want Markdown headings (`#` through `######`) to render with typographic scale and bold weight while concealing their leading `# ` markers on inactive lines.
14. As a user, I want inline formatting (`**bold**`, `*italic*`, `~~strikethrough~~`, `` `inline code` ``) to render with matching styles and concealed delimiters on inactive lines.
15. As a user, I want unordered lists (`- `, `* `, `+ `), ordered lists (`1. `), blockquotes (`> `), and horizontal rules (`---`) to render cleanly with visual markers (`•`, quote accent, rule divider) on inactive lines and reveal their raw prefix on the active line.
16. As a user, I want fenced code blocks (```` ``` ```` / `~~~`) to render in monospace with a distinct tinted background and concealed fence lines when inactive, revealing the opening/closing fences when the cursor enters the block.
17. As a user, I want inline `#tags` outside code and URLs to be visually styled in **Live Preview** and remain surfaced in the bottom interactive tags bar.
18. As a user, I want local **Attachment** images (`![alt](path)`) to render inline inside **Live Preview** when the cursor is not on the image line, and reveal the raw `![alt](path)` syntax when the cursor enters that line.
19. As a user, I want GFM tables to render as formatted tables inline inside **Live Preview** when inactive, and reveal the raw pipe-delimited Markdown lines when the cursor enters or clicks into the table.

### Interactive Checkboxes, Links & Frontmatter

20. As a user, I want task list items (`- [ ]` / `- [x]`) to render clickable checkboxes (`☐` / `☑`, with subtle completed styling on checked items) that toggle directly on click and persist `- [x]` / `- [ ]` to disk without needing to edit raw syntax.
21. As a user, I want **Wikilinks** (`[[Target]]`, `[[Target|Display]]`, `[[Target#Heading]]`) and relative Markdown links (`[Label](note.md)`) on inactive lines to render only their clean display label with link styling (and muted styling for unresolved **Note** targets), and clicking them navigates to or creates the target **Note** (or opens external URLs via the OS handler).
22. As a user, I want clicking elsewhere on a line containing a link—or moving into it with arrow keys—to reveal the raw `[[...]]` or `[...](...)` syntax for editing, while `Ctrl/Cmd+Enter` still follows the link under the cursor.
23. As a user, I want a **Note** with YAML **Frontmatter** to display a compact collapsible **Frontmatter** card at the top of the **Note** while concealing the raw `--- ... ---` block by default, and clicking the card expands the raw YAML inline for editing (and collapses again when requested or unfocused).
24. As a user, I want a **Note** without **Frontmatter** to show no **Frontmatter** card at the top, keeping the writing canvas clean.

### Keyboard Shortcuts & Parallel Compatibility

25. As a user, I want typing unmodified characters (`j`, `k`, `d`, `?`, etc.) inside the **Live Preview** editor to never trigger file-tree Vim shortcuts or modals.
26. As a user, I want the Keyboard Shortcuts help modal to reflect the updated `Ctrl/Cmd+E` (**Toggle Live Preview / Source Mode**) shortcut accurately.

## Implementation Decisions

### Editor Mode & Pure Decoration Model (`open-notes-desktop`)

- Replace the 3-variant `EditorMode` (`Source | Split | Preview`) with a 2-variant `EditorMode` (`LivePreview` default, `Source`). Opening a **Note** defaults to `EditorMode::LivePreview` and preloads referenced local **Attachment** images immediately so images render on open.
- Keep `TextEdit` (`AppState::editor`) as the sole text model and `key("note-editor")` on the `text_input` element in both modes. Keep `AppState::editor_focused: bool` and `AppState::frontmatter_expanded: bool` as lightweight UI state so external file reloads or conflict banners (developed in parallel in `watcher-conflicts`) operate strictly on `AppState::editor` without coupling to internal Live Preview structures.
- Introduce a dedicated, self-contained Live Preview decoration module in `open-notes-desktop` (keeping `open-notes-core` strictly UI-agnostic) that parses the active Markdown buffer and computes a pure `LivePreviewDecorations` projection given `(&str, selection_range, editor_focused, frontmatter_expanded, &CajueiroPalette, &Kit, &MarkdownStyle, &loaded_images, &preview_link_map)`:
  - `spans: Vec<Span>` (headings, bold, italic, mono inline code, code blocks, tags, resolved/unresolved links, blockquotes, dimmed raw markers when active)
  - `conceal: Vec<Range<usize>>` (inactive syntax delimiters, collapsed Frontmatter lines, inactive image/table raw lines)
  - `replacements: Vec<(Range<usize>, String)>` (`- ` → `• `, `- [ ] ` → `☐ `, `- [x] ` → `☑ `, `> ` → `│ `)
  - `strikes: Vec<(usize, usize, Option<Color>)>` (`~~strike~~` and completed task items)
  - `line_fills: Vec<LineFill>` (fenced code blocks, blockquotes, subtle active-block or divider styling)
  - `line_widgets: Vec<(usize, El)>` (collapsible Frontmatter card, inline local **Attachment** image previews, rendered GFM table widgets via `rune_kit::Markdown`, horizontal rule dividers)
  - `interactive_targets`: authored byte ranges for checkboxes (`marker_offset`, `checked`) and inactive links (`range`, `url`) for hit-testing inside `El::on_input_press`.
- Cache the parsed Markdown structure / decoration inputs across frames by `(text_revision, active_line_range, editor_focused, frontmatter_expanded, link_revision, theme_id)` so typing and scrolling remain smooth without reparsing unnecessarily on unrelated UI ticks.

### Interaction Routing & Pointer Handling

- Track editor focus cleanly (via `on_focus` / `on_blur` or selection/press tracking and `tx.text_focused()`) and caret movement via `El::on_selection_change` so moving the cursor with keyboard arrows or clicks immediately updates which line/block reveals raw syntax.
- Handle checkbox toggles and inactive-line link clicks inside `El::on_input_press`:
  - Check `press.glyph_offset()` (in authored bytes) against `interactive_targets`:
    - If a checkbox range is clicked, toggle the task marker directly via existing `toggle_task_at` and return `true` (consuming the press without entering raw syntax).
    - If a link range on an inactive line is clicked, call `follow_preview_link` and return `true`.
    - Otherwise return `false` so Rune positions the caret and focuses `note-editor` normally, revealing raw Markdown on that line.
- Clicking the collapsed **Frontmatter** `line_widget_auto` card sets `frontmatter_expanded = true` and focuses `note-editor` at the start of the Frontmatter block; clicking its collapse toggle (or moving the caret outside the Frontmatter block when editing finishes) restores the collapsed card.
- Clicking a rendered GFM table `line_widget_auto` widget focuses `note-editor` and moves the caret into the first byte of that table block so the raw pipe-delimited Markdown reveals immediately for editing.
- Remove `mode_toggle` (`btn-mode-source`, `btn-mode-split`, `btn-mode-preview`) from the editor header, and render a subtle clickable `btn-source-mode-badge` (`Source`) in the status bar only when `editor_mode == EditorMode::Source`.
- Update the Command Palette entry (`Toggle Source Mode` / `Toggle Live Preview / Source Mode`) and Keyboard Shortcuts help table to match the 2-mode model.

### Existing E2E Suite Alignment

- Update existing E2E tests that explicitly asserted the old 3-mode header buttons (`btn-mode-split`, `btn-mode-preview`) or read-only `note-preview` widget (`e2e_editor_and_shortcuts`, `e2e_ui_refresh_and_themes`, `e2e_links_tags_backlinks`, `e2e_search_and_palette`, `e2e_attachments_and_settings`) to verify the new **Live Preview** default experience and **Source Mode** (`Ctrl/Cmd+E`) toggle, while keeping all functional assertions (disk writes, task checkbox persistence, wikilink navigation/creation, image loading, tags, themes, Vim shortcut guards) intact or stronger.

## Testing Decisions

### What Makes a Good Test

- Tests verify **external, observable behavior**—rendered Rune element trees, visible concealed vs. revealed text, clickable checkboxes and links, real Markdown bytes written to disk, and offscreen `llvmpipe` snapshots—without asserting private parser structs or internal helper implementations.
- Every E2E test runs against real temporary **Vaults** on disk and real `open-notes-core` persistence.

### Testing Seams

1. **Pure Decoration Unit Seam (`open-notes-desktop` Live Preview decorator module)**: Verifies the pure mapping from Markdown text + caret/focus/frontmatter state to concealed ranges, replacement glyphs, interactive link/checkbox byte targets, and multi-line block boundaries (UTF-8 safety, CRLF handling, nested formatting, code fence/table/Frontmatter boundaries, active-line reveal vs. inactive concealment).
2. **Native Headless Desktop E2E Seam (`open-notes-desktop` via Rune headless `llvmpipe`, `required-features = ["tooling"]`, ADR-0007)**:
   - Add a dedicated `e2e_live_preview` suite (and align existing suites) verifying:
     - Opening a **Note** shows **Live Preview** by default with no `btn-mode-source` / `btn-mode-split` / `btn-mode-preview` header buttons and no `btn-source-mode-badge`.
     - Inactive lines conceal raw Markdown markers (`# `, `**`, `[[`, `]]`) while visible text stays rendered; focusing/clicking a line reveals raw syntax and allows editing that persists verbatim to disk.
     - Clicking a task checkbox in **Live Preview** persists `- [x]` to disk directly; clicking a **Wikilink** / unresolved **Wikilink** navigates or creates the target **Note** directly in **Live Preview**.
     - Collapsible **Frontmatter** card hides raw YAML by default, expands inline on click for editing, and stays absent on Notes without Frontmatter.
     - Local **Attachment** image and GFM table render inline via line widgets in **Live Preview** and reveal raw syntax when activated.
     - `Ctrl/Cmd+E` toggles to **Source Mode** (showing `btn-source-mode-badge` and revealing all raw syntax) and back to **Live Preview** (hiding the badge), while typing unmodified Vim/help characters inside the editor never triggers sidebar shortcuts or modals.
     - Offscreen PNG snapshots validate Light and Dark Cajueiro theme rendering in **Live Preview**.

### Prior Art

- Follows the exact native Rune headless E2E seam established in `e2e_editor_and_shortcuts`, `e2e_ui_refresh_and_themes`, and `e2e_links_tags_backlinks` (ADR-0007).

## Out of Scope

- **Strict sub-line / per-span syntax reveal**: Revealing only `**bold**` while keeping a sibling `*italic*` concealed on the exact same line (active-line granularity is chosen for predictability in v1).
- **WYSIWYG visual table editor or Frontmatter form inputs**: Tables and Frontmatter edit as raw Markdown/YAML when active.
- **Inline `[[` wikilink autocomplete popup & `![[Note]]` transclusion embeds**: Deferred to subsequent editor iterations.
- **External filesystem watcher & conflict banner**: Covered in parallel by Task 06 (`watcher-conflicts`).

## Further Notes

- Governed by [ADR-0005: Native GPU UI With Rune](../../docs/adr/0005-native-gpu-ui-with-rune.md), [ADR-0007: Native Headless E2E Testing With Rune](../../docs/adr/0007-native-headless-e2e-testing-with-rune.md), and [ADR-0008: Single-Buffer Live Preview Editor with Rune Native Text Primitives](../../docs/adr/0008-single-buffer-live-preview-editor.md).
- Canonical domain terminology follows [GLOSSARY.md](../../GLOSSARY.md).
