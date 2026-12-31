---
status: accepted
---

# Single-Buffer Live Preview Editor with Rune Native Text Primitives

Open Notes replaces the 3-mode `Source | Split | Preview` header switcher with an Obsidian-style **Live Preview** editor as the single default editing surface, keeping a plain **Source Mode** escape hatch accessible via `Ctrl/Cmd+E` and the Command Palette (with a discreet status-bar indicator only while in Source Mode). Live Preview is implemented over a single `rune::text_input` bound directly to `TextEdit` using Rune's native display-overlay primitives (`El::spans`, `El::conceal`, `El::replace_ranges`, `El::line_fills`, `El::strikes`, `El::on_input_press`, and `El::line_widget_auto` for inline images, GFM tables, horizontal rules, and collapsible **Frontmatter**) — keeping `TextEdit::text` as the single source of truth with zero mutations to authored Markdown bytes.

## Considered Options

- **Block-based editor (`Vec` of `rune_kit::Markdown` blocks swapping the active block to `text_input`)**: Renders inactive blocks with `rune_kit::Markdown` out of the box, but breaks multi-paragraph text selection (`Ctrl/Cmd+A`, drag-select across blocks), fragments Undo/Redo history across block splits/merges, and requires custom keyboard/caret plumbing for arrow navigation, Enter splitting, and Backspace merging between blocks.
- **Retaining the 3-mode `Source | Split | Preview` header buttons**: Familiar to developer tools, but manual testing showed the three header buttons added visual clutter and cognitive overhead compared to Obsidian's single unified editing surface.

## Consequences

- Multi-paragraph selection, Copy/Cut/Paste, Undo/Redo, IME composition, formatting toolbar actions, and vertical caret navigation remain 100% native to Rune's `TextEdit` and `text_input`.
- Live Preview decorations are derived purely from `(&TextEdit::text, selection/caret, editor_focused, frontmatter_expanded)` without mutating the underlying buffer, so external reloads and conflict handling operate directly on `TextEdit` with zero coupling.
- Syntax delimiters (`# `, `**`, `*`, `` ` ``, `~~`, `[[`, `]]`, `[...](...)`) are concealed on inactive lines and revealed cleanly on the active line (and active multi-line block for fenced code blocks, GFM tables, and **Frontmatter**) without hover-triggered layout shift.
- Embedded rich widgets (local **Attachment** images, GFM tables, and the collapsible **Frontmatter** summary card) mount via `El::line_widget_auto` inside the single `text_input`, requiring careful byte-offset mapping between authored text and display transforms on click/selection events.
