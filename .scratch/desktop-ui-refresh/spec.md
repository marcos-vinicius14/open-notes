# Desktop UI Refresh & Multi-Theme Settings Specification

Status: ready-for-agent

## Problem Statement

The current Open Notes desktop interface is functional but visually sparse compared to the target design captured in the user's two UI mockups (`home.png` and `settings.png`). Users are limited to only two color palettes (Light and Dark), lack a quick theme switcher in the header, cannot customize accent colors, font family, font size, or interface scale, and have no side-by-side editing mode (`Split`), Markdown formatting toolbar, visible word count, read-only `#tags` bar, or unified Settings dialog. Additionally, Vault configuration (`Vault Settings`) lives in a tiny single-field modal instead of a structured settings experience, and several discoverable actions (opening a **Vault**, searching **Notes**, saving manually, pasting an image **Attachment**) are tucked away behind shortcuts or compact icon buttons.

## Solution

Open Notes refreshes its native GPU-rendered desktop UI (`open-notes-desktop` on Rune) to faithfully match the visual layout, warmth, typography, and polish of the target mockups while keeping every control honest, functional, and strictly aligned with the domain model (ADR-0005, ADR-0006, ADR-0007):

- **Redesigned Sidebar**: Displays a bordered **Vault** switcher at the top, a visible `Search notes...` bar that opens the **Quick Switcher**, a prominent outlined `+ New Note` button, a collapsible `VAULTS & FILES` tree with monochrome SVG icons and visible `.md` extensions (plus a discrete `New Folder` icon action), and a pinned footer with `Open Vault` and `Settings`.
- **Redesigned Editor Header, Formatting Toolbar & Split Mode**: Displays a breadcrumb including the active **Vault** name and `.md` extension (toggleable via Settings) with a relative save timestamp (`Saved · just now` / `Saved · 2m ago`), a 3-way segmented mode switch (`Source | Split | Preview`, where `Split` renders live 50/50 side-by-side editing and preview), explicit `Attach File`, `Paste Image`, `Default Theme` dropdown popover, and primary `Save` actions. When editing (`Source` or `Split`), a formatting toolbar provides real Markdown insertion/wrapping actions (`B`, `I`, `</>`, bullet list, numbered list, checklist, link).
- **Read-Only Tags Bar**: Extracts tags from the active **Note**'s **Frontmatter** and inline body (ignoring fenced/inline code) and displays them as pill chips in a bottom bar when at least one tag is present.
- **Full-Width Bottom Status Bar**: Shows a clickable `Sync: Coming soon` indicator on the left (opening a `"Sync — Under construction"` modal per the **Sync** definition in `GLOSSARY.md`), a single unified summary in the center (`Loaded <note.md> · <N> words · Markdown · Theme: <name>`), and a live `- <N>% +` interface zoom control on the right powered by Rune's native global zoom.
- **Multi-Theme & Accent System**: Introduces 6 curated themes (`Open Notes (Default)`, `Open Notes Dark (Noite)`, `Forest Sage`, `Nordic Slate`, `Midnight Ink`, `Sepia Paper`) and 6 accent color overrides (`Terracotta`, `Amber Gold`, `Forest Green`, `Slate Blue`, `Deep Rose`, `Monospace Black`), selectable from both the header theme dropdown popover and the Settings dialog, persisted across restarts with full backward compatibility for existing preferences files.
- **Unified Two-Column Settings Dialog**: Replaces the single-field Vault Settings modal with a wide 2-column Settings dialog containing 7 navigable tabs (`General`, `Appearance & Themes`, `Editor`, `Vaults & Sync`, `Markdown & Keybindings`, `Plugins & Core`, `About`), housing complete theme/accent/typography/scale/UI controls, migrating the real **Attachments** folder setting into `Vaults & Sync`, displaying real shortcuts and app version (`0.1.0`), keeping placeholder tabs honest and minimal, and providing `Reset to Defaults` (affecting only global appearance/UI preferences) and `Done`.

## User Stories

### Visual Shell & Window Chrome

1. As a user, I want the desktop app to keep native OS window chrome instead of fake traffic light buttons, so that window controls behave consistently with my operating system.
2. As a user, I want mockup artifacts (`← Back to Notes`, backdrop `× Close`, stray empty rectangles, duplicate word count, and typos like `Paste Imas`) excluded from the app, so that the shipped interface looks intentional and polished.
3. As a user, I want crisp monochrome vector icons across the sidebar, header, formatting toolbar, theme dropdown, status bar, and Settings dialog, so that controls are immediately recognizable without relying on text-only placeholders.
4. As a user, I want the Welcome screen to reflect the active theme and accent color consistently with the main shell, so that launching without an open **Vault** feels like the same cohesive application.
5. As a user, I want the entire desktop interface text to remain in English (preserving `(Noite)` in the dark theme name as shown in the mockup), so that labels stay consistent across UI and existing workflows.

### Sidebar & File Tree

6. As a user, I want a bordered **Vault** switcher button showing a folder icon and `Vault: <name>` at the top of the sidebar, so that I can see and switch my active **Vault** quickly.
7. As a user, I want a `Search notes...` bar directly below the **Vault** switcher showing the platform shortcut hint, so that clicking it opens the **Quick Switcher** without memorizing shortcuts.
8. As a user, I want a prominent outlined `+ New Note` button below the search bar, so that creating a **Note** at the **Vault** root is always one click away.
9. As a user, I want a collapsible `VAULTS & FILES` section header in the sidebar, so that I can toggle visibility of the file tree while keeping a discrete icon button to create a new folder.
10. As a user, I want file tree entries to display monochrome folder/file icons and show the `.md` extension on **Notes**, so that the hierarchy matches the mockup and clearly distinguishes **Notes** from folders.
11. As a user, I want the active **Note** row to have a subtle accent highlight in the file tree, so that I can immediately spot which **Note** is open.
12. As a user, I want all existing file tree workflows (Vim `j/k/h/l/o/a/A/r/m/d` navigation, inline create/rename, context menu, move modal, delete to OS Trash modal) to continue working unchanged after the visual refresh, so that keyboard productivity does not regress.
13. As a user, I want dedicated `Open Vault` (outlined) and `Settings` (with gear icon) buttons pinned to the bottom of the sidebar above the status bar, so that switching **Vaults** and opening configuration are always discoverable.

### Editor Header, Modes & Formatting Toolbar

14. As a user, I want the editor breadcrumb to display `<vault-name> / <relative-path.md>` (or `<vault-name>` when no **Note** is open) and be toggleable via `Display file breadcrumbs at top`, so that I always know my location or can reclaim vertical space.
15. As a user, I want a compact save indicator beneath the breadcrumb showing `Saved · just now` / `Saved · Nm ago`, `Unsaved`, `Saving…`, or `Save failed`, so that I have clear feedback on disk persistence without guessing when the **Note** was last saved.
16. As a user, I want a 3-way segmented control (`Source | Split | Preview`) in the editor header, so that I can edit raw Markdown, view rendered Markdown, or edit side-by-side in real time.
17. As a user, I want `Split` mode to render the editable `Source` pane on the left and the live `Preview` pane on the right (50/50 split) updating immediately as I type, so that I can verify formatting, links, code blocks, and images while writing.
18. As a user, I want `Ctrl/Cmd+E` to cycle/toggle editor view modes cleanly without intercepting typing, so that keyboard switching remains fast.
19. As a user, I want dedicated `Attach File`, `Paste Image`, and `Save` buttons in the editor header alongside the `Default Theme` dropdown, so that core editing and **Attachment** actions are discoverable with one click.
20. As a user, I want clicking `Paste Image` to read an image from the clipboard and attach it to the active **Note** (just like `Ctrl/Cmd+V`), so that users who prefer the mouse can paste screenshots easily.
21. As a user, I want clicking the `Save` button to flush pending changes immediately and update the relative save timestamp, so that I can save on demand before closing or switching tools.
22. As a user, I want a Markdown formatting toolbar (`B`, `I`, `</>`, bullet list, numbered list, checklist, link) directly beneath the editor header whenever `Source` or `Split` mode is active (and hidden in `Preview` mode), so that I can format Markdown quickly without breaking reading view.
23. As a user, I want each formatting toolbar button to wrap the current selection (or insert a sensible placeholder / prefix the current line for lists and checklists) and mark the **Note** unsaved for autosave, so that formatting edits behave predictably and persist to disk.
24. As a user, I want `Ctrl/Cmd+V` clipboard image pasting to work in both `Source` and `Split` modes, so that **Attachment** workflows stay consistent in side-by-side editing.

### Read-Only Tags Bar

25. As a user, I want Open Notes to extract `#tags` from the active **Note**'s YAML **Frontmatter** (`tags:` inline array or bullet list) and inline body tags outside fenced or inline code blocks, so that I can see the **Note**'s tags at a glance.
26. As a user, I want extracted tags rendered as deduplicated, order-preserving pill chips in a read-only bar below the editor body only when the active **Note** has at least one tag, so that untagged **Notes** stay uncluttered.

### Bottom Status Bar & Interface Zoom

27. As a user, I want a full-width status bar along the bottom of the app window displaying `Sync: Coming soon` (with a cloud icon) on the left, so that the future **Sync** entry point is visible without misrepresenting local storage as synced across devices.
28. As a user, I want clicking `Sync: Coming soon` (or the **Sync** action in `Vaults & Sync`) to open a clear informational modal stating that cross-device **Sync** is under construction, so that I understand its current availability honestly.
29. As a user, I want the center of the status bar to display `Loaded <note.md> · <N> words · Markdown · Theme: <name>` with the word count shown exactly once (and hiding the loaded **Note** / word count when no **Note** is active), so that key context is visible without clutter or duplication.
30. As a user, I want `- <N>% +` zoom controls on the right side of the status bar that uniformly scale the entire interface via Rune's native zoom and stay synchronized with `Interface Scale` in Settings, so that I can adjust readability instantly.

### Themes & Accent Customization

31. As a user, I want 6 distinct visual themes matching the mockups: `Open Notes (Default)`, `Open Notes Dark (Noite)`, `Forest Sage`, `Nordic Slate`, `Midnight Ink`, and `Sepia Paper`, so that I can tailor the workspace mood and contrast.
32. As a user, I want a floating `THEMES` dropdown popover anchored to the header `Default Theme` button showing each theme's icon, name, checkmark on the active choice, and 3 color swatch dots, so that I can switch themes in two clicks without opening Settings.
33. As a user, I want clicking outside the theme dropdown or pressing `Escape` to dismiss it cleanly, so that popovers never trap focus or linger over the editor.
34. As a user, I want 6 selectable `Accent Color` overrides (`Terracotta`, `Amber Gold`, `Forest Green`, `Slate Blue`, `Deep Rose`, `Monospace Black`) that update primary buttons, active highlights, focus rings, toggles, and inline code accents across the whole app, so that I can personalize any theme.
35. As a user, I want `Sync theme with system OS appearance` to automatically toggle between `Open Notes (Default)` (light) and `Open Notes Dark (Noite)` (dark) following the OS theme when enabled, and to turn off automatically whenever I manually pick a theme, so that explicit choices are never unexpectedly overridden.
36. As a user, I want the active theme, accent, font family, font size, interface scale, breadcrumb visibility, and OS-sync toggle persisted to `preferences.json` and recovered cleanly on startup (including from older preference files missing new fields or corrupted JSON), so that my visual setup survives restarts safely.

### Unified Two-Column Settings Dialog

37. As a user, I want clicking `Settings` in the sidebar (or opening settings from the **Command Palette**) to launch a wide two-column modal with a left navigation rail containing 7 tabs (`General`, `Appearance & Themes`, `Editor`, `Vaults & Sync`, `Markdown & Keybindings`, `Plugins & Core`, `About`), so that all configuration lives in one consistent place.
38. As a user, I want `Appearance & Themes` to be the default active tab when opening `Settings`, featuring:
    - A 3×2 grid of theme cards with miniature window previews, theme name, description, active checkmark, and 3 hex swatch dots.
    - A row of 6 `Accent Color` pill chips.
    - Dropdowns for `Font Family` (`Inter (System Sans)` and `System Monospace`), `Font Size` (`12px`, `14px (Default)`, `16px`, `18px`), and `Interface Scale` (`Compact (90%)`, `Normal (100%)`, `Spacious (115%)`).
    - Toggle switches for `Display file breadcrumbs at top` and `Sync theme with system OS appearance` (omitting unsupported toggles for code-block line numbers and typewriter scrolling).
39. As a user, I want `Vaults & Sync` to host the real **Attachments** folder editor (migrated from the old Vault Settings modal, preserving validation and persistence to the **Vault** config) alongside a **Sync** card whose action opens the `"Sync — Under construction"` modal, so that existing **Vault** configuration remains intact and future **Sync** is clearly signposted.
40. As a user, I want `Markdown & Keybindings` to display the full list of real keyboard shortcuts (file tree Vim/arrow navigation, global and editor shortcuts), so that shortcuts are discoverable inside Settings as well as via `?`.
41. As a user, I want `About` to show the real workspace version (`open-notes v0.1.0`), local-first summary, and runtime stack info, so that version details are accurate.
42. As a user, I want `General`, `Editor`, and `Plugins & Core` tabs to be navigable and display concise, honest status summaries of current capabilities (no fake toggles or placeholder buttons pretending to work), so that every tab behaves truthfully.
43. As a user, I want the Settings modal footer to display `open-notes v0.1.0 · Local Vault`, a `Reset to Defaults` button that resets only global appearance/UI preferences (leaving the **Vault**'s **Attachments** folder and recent **Vaults** untouched), and a `Done` button that closes the dialog, so that configuration changes feel safe and reversible.
44. As a user, I want pressing `Escape` or clicking the header `×` button to close the `Settings` or `Sync — Under construction` modal and keep the application responsive, so that modal dismissal is effortless.

### Accessibility & Testability

45. As a user relying on keyboard navigation or assistive technology, I want deterministic `key`, `role`, and `label` attributes on all new interactive controls (search bar, mode segments, formatting buttons, theme popover items, status bar zoom & sync buttons, Settings tabs, theme cards, accent chips, dropdowns, toggles, and modal actions), so that screen readers and automated E2E tests can operate every workflow reliably.

## Implementation Decisions

- **Strictly scoped to the desktop crate**: All changes live in `open-notes-desktop`. Neither `open-notes-core` nor `open-notes-mcp` changes. `GLOSSARY.md` and existing ADRs remain intact (no new ADR is needed for this visual and preferences refresh).
- **Preferences schema evolution (backward compatible)**: Extend `AppPreferences` with serde defaults so existing files containing only `schemaVersion`, `theme`, and `lastSystemDark` load cleanly (`"light"` → `OpenNotesDefault` with `syncThemeWithOs: false`; `"dark"` → `OpenNotesDark` with `syncThemeWithOs: false`; `"system"` → `syncThemeWithOs: true`).

  ```rust
  // Target shape for AppPreferences (defaults ensure backward compatibility)
  AppPreferences {
      schema_version: u32,        // 1
      theme: ThemePreference,     // kept for legacy compatibility / OS sync fallback
      last_system_dark: Option<bool>,
      theme_id: ThemeId,          // OpenNotesDefault | OpenNotesDark | ForestSage | NordicSlate | MidnightInk | SepiaPaper
      sync_theme_with_os: bool,   // default: true
      accent_color: AccentColor,  // Terracotta | AmberGold | ForestGreen | SlateBlue | DeepRose | MonospaceBlack
      font_family: AppFontFamily, // Inter | SystemMono
      font_size: u16,             // 12 | 14 | 16 | 18 (default: 14)
      interface_scale: u16,       // zoom percentage, presets 90 | 100 | 115 (default: 100; clamped 70..=150 for -/+)
      show_breadcrumbs: bool,     // default: true
  }
  ```

- **Theme and Accent resolution**:
  - Replace the two-palette `CajueiroPalette` constructors with a theme registry covering all 6 themes using the exact palette hexes from the mockups, including display name, short description, and 3 preview swatch hexes.
  - Apply the selected `AccentColor` as a semantic override for `accent`, `accent_hover`, `accent_subtle`, and (where legible against the theme background) `text_code` / active border accents.
  - When `sync_theme_with_os` is true, resolve to `OpenNotesDefault` (light) or `OpenNotesDark` (dark) based on `cx.system_dark()`. Selecting any theme manually sets `sync_theme_with_os = false`.
  - Build both Rune `Kit` (with text scaling derived from `font_size / 14.0`) and `MarkdownStyle` (applying active palette colors, active `AppFontFamily`, and `font_size`) from the resolved theme so both `Source` and `Preview` reflect typography and color choices immediately.
- **Global interface zoom**:
  - Apply `cx.zoom(interface_scale as f32 / 100.0)` on every render pass so the status bar `- / +` controls and Settings `Interface Scale` dropdown scale layout, icons, borders, and typography uniformly through Rune's native zoom mechanism.
- **Honest typography & editor preference surface**:
  - Only expose font families guaranteed natively by Rune (`Inter (System Sans)` and `System Monospace` via OS `ui-monospace`).
  - Omit `Show line numbers in code blocks` (because `rune-kit::Markdown` has no code-block gutter API and preserving native syntax highlighting is preferred) and `Enable typewriter scrolling` (until cursor-scroll offset control is supported).
- **Formatting, word count, and tags helpers**:
  - Implement pure, unit-tested Markdown utilities in the desktop crate:
    - `count_words(markdown: &str) -> usize`
    - `extract_tags(markdown: &str) -> Vec<String>` (parses YAML **Frontmatter** `tags:` in inline array `[a, b]` or list `- a` syntax plus inline `#tag` tokens outside fenced code blocks and inline backticks, returning deduplicated tags in first-seen order without leading `#`)
    - `apply_markdown_format(text: &str, sel_start: usize, sel_end: usize, action: FormatAction) -> (String, usize, usize)` returning updated text and new cursor/selection bounds (clamping offsets safely on UTF-8 char boundaries) for `Bold`, `Italic`, `InlineCode`, `BulletList`, `OrderedList`, `Checklist`, and `Link`.
- **Save timestamp tracking**:
  - Because `open-notes-core`'s `NoteDocument` does not expose file `mtime`, track `last_saved_at: Option<Instant>` in desktop app state (set when a **Note** is opened or finishes saving) and format relative elapsed time (`just now`, `1m ago`, `Nm ago`, `Nh ago`).
- **Inline monochrome SVG icons**:
  - Create a dedicated icon module using `rune::icon` and inline SVG definitions (`Icon::svg`) sized cleanly for toolbars, tree rows, buttons, theme swatches, and Settings navigation — avoiding any external icon-font or Lucide dependency.
- **Overlay and popover architecture**:
  - Render the `Default Theme` dropdown popover and Settings dropdown menus in Rune's overlay layer (`rune_kit::root(base, layer)`) so they float above scrollable panes without clipping and dismiss on outside click or `Escape`.
  - Consolidate the former `VaultSettings` modal into `ActiveModal::Settings { tab, attachments_input, error }`, defaulting to `SettingsTab::Appearance`. Opening `Vault Settings` from the **Command Palette** routes directly to `SettingsTab::VaultsAndSync`.
  - Add `ActiveModal::SyncComingSoon` triggered from both the status bar `Sync: Coming soon` button and the **Sync** section inside `Vaults & Sync`.
- **Mode cycling and `Split` layout**:
  - Expand `EditorMode` to `Source`, `Split`, `Preview`.
  - Render `Split` as a horizontal 50/50 split with `min_h(0.0)` and independent scroll containers so both panes resize and scroll cleanly.
  - Keep `Ctrl/Cmd+V` clipboard image attachment active in both `Source` and `Split`.
  - Keep `?` opening the existing shortcuts help modal (or routing cleanly without breaking typing guards `!tx.text_focused()`).
- **Backward-compatible `key` strategy**:
  - Preserve existing deterministic keys wherever semantics match (`btn-vault-switcher`, `active-vault-name`, `btn-new-note`, `btn-new-folder`, `file-tree`, `tree-row-*`, `editor-breadcrumb`, `save-status`, `btn-attach`, `btn-mode-source`, `btn-mode-preview`, `note-editor`, `note-preview`, `input-attachments-folder`, `btn-settings-save`, `settings-error`, `btn-vault-settings`) and add clear keys for new elements (`btn-search-notes`, `btn-open-vault`, `btn-paste-image`, `btn-save-note`, `btn-mode-split`, `btn-theme-dropdown`, `theme-popover`, `theme-option-*`, `formatting-toolbar`, `btn-fmt-*`, `tags-bar`, `status-bar`, `btn-sync-status`, `btn-zoom-out`, `btn-zoom-in`, `zoom-label`, `modal-settings`, `settings-tab-*`, `theme-card-*`, `accent-chip-*`, `toggle-breadcrumbs`, `toggle-sync-os`, `btn-settings-reset`, `btn-settings-done`, `modal-sync-coming-soon`).
- **Sync terminology alignment**:
  - Do not claim local storage is "synced". Status bar reads `Sync: Coming soon` (clickable → under construction modal); Settings footer reads `open-notes v0.1.0 · Local Vault`; `Vaults & Sync` tab hosts the real **Attachments** folder field plus an honest **Sync** status block opening the same modal.
- **No pinned Notes in this scope**:
  - Pinning **Notes** requires persistence semantics and sorting rules not yet designed in `open-notes-core` and is deferred to a separate ticket.

## Testing Decisions

### What Makes a Good Test

- Assert only observable external behavior: rendered AccessKit/semantic tree presence, labels, active states, persisted JSON/Markdown files on disk, zoom/scale updates, and modal/overlay transitions.
- Never assert internal widget struct layouts or private rendering helpers.
- Exercise pure helper logic (preferences serialization, theme/accent resolution, word count, tag extraction, Markdown formatting edits) with fast unit tests, and exercise every new user-facing workflow end-to-end through the native Rune headless runner under software `llvmpipe` (ADR-0007).

### Testing Seams

We will use **two existing seams** (zero new test harnesses):

1. **Native Rune Headless E2E Seam (`apps/desktop/tests/`, feature-gated `tooling`)**: Primary seam for all user-facing flows — launches the real `open-notes-desktop` binary with isolated config/temp **Vault** directories, drives real pointer/keyboard/file-dialog/clipboard scripts, captures semantic tree snapshots and software-rendered PNGs, and verifies disk persistence.
   - Update existing E2E specs affected by the layout refresh (visible `.md` extension in tree/breadcrumb, `Settings` modal routing for `Attachments` folder in `Vaults & Sync`, `btn-mode-split`, theme dropdown/controls).
   - Add E2E coverage for: sidebar `Search notes...` opening Quick Switcher and `Open Vault` button; `Source | Split | Preview` real-time sync; Markdown formatting toolbar edits persisted to disk; `Paste Image` button; read-only `#tags` bar rendered for tagged **Notes** and hidden for untagged **Notes**; `Default Theme` dropdown popover & `Escape`/outside dismiss; `Sync: Coming soon` status bar & `Vaults & Sync` opening the under-construction modal; bottom status bar single word count & `- / +` zoom; 7-tab `Settings` modal navigation, theme card & accent chip selection persisted across restart, `Font Family`/`Font Size`/`Interface Scale`, `Display file breadcrumbs at top` toggle, `Sync theme with system OS appearance` auto-disable on manual selection, `Reset to Defaults` leaving **Vault** **Attachments** folder untouched, and `About` showing `v0.1.0`.
2. **Rust Unit Test Seam (inline `#[cfg(test)]` modules in `apps/desktop/src/`)**: Secondary seam for pure, deterministic rules in `config`, `theme`, and `markdown_utils`:
   - `AppPreferences` round-trip, legacy schema migration (`"theme": "dark"` / `"system"` / `"light"`), corrupted JSON recovery, and `reset_appearance_defaults()`.
   - All 6 themes + 6 accent overrides produce valid colors and respect `sync_theme_with_os` resolution.
   - `count_words` edge cases (empty, punctuation, Markdown syntax).
   - `extract_tags` edge cases (YAML inline array, YAML list, inline `#tags`, ignoring fenced code blocks and inline code, deduplication and ordering).
   - `apply_markdown_format` edge cases (wrapped selection, empty selection placeholder, line prefixes, UTF-8 multibyte text safety).

### Prior Art

- `apps/desktop/tests/e2e_attachments_and_settings.rs`
- `apps/desktop/tests/e2e_editor_and_shortcuts.rs`
- `apps/desktop/tests/e2e_notes_and_folders.rs`
- `apps/desktop/tests/e2e_search_and_palette.rs`
- `apps/desktop/tests/e2e_vault_lifecycle.rs`
- `apps/desktop/src/config.rs`, `apps/desktop/src/theme.rs`, `apps/desktop/src/markdown_utils.rs` inline unit tests

## Out of Scope

- Cross-device **Sync** implementation, conflict resolution, cloud backends, or **Backup** flows (only the honest `"Under construction"` entry point is in scope).
- **Plugin** installation, management, or **Capability** UI beyond a concise honest status summary in the `Plugins & Core` tab.
- Pinned **Notes** persistence and pinning UI.
- Inline WYSIWYG / Live Preview editing (ADR-0005 defers this; `Source | Split | Preview` ships instead).
- Line numbers gutter in `Preview` fenced code blocks (not supported by `rune-kit::Markdown`).
- Typewriter scrolling in the editor text input.
- Bundling additional custom `.ttf` font files beyond Rune's native embedded **Inter** and OS `ui-monospace`.
- Custom window titlebar chrome / macOS traffic lights replacement.
- Changes to `crates/open-notes-core`, `crates/open-notes-mcp`, or `GLOSSARY.md`.
- Native OS installers (`.deb`/`.AppImage`/`.dmg`/`.msi`).

## Further Notes

- Reference mockups provided by the user: `/home/marcos/Downloads/home.png` and `/home/marcos/Downloads/settings.png`.
- All verification gates apply before PR/merge: `make verify` (fmt, clippy with and without `tooling`, workspace unit/integration tests) and `make test-e2e` (all Rune headless E2E suites under `llvmpipe`).
- Visual spot-checking of headless PNG snapshots captured under `llvmpipe` is recommended during review to confirm fidelity to both mockups across light and dark themes.
