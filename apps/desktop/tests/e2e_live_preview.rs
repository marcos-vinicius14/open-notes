mod common;

use std::fs;

use common::{
    assert_valid_png, find_by_key, has_key, has_text, load_tree, snap_target, TestEnv, TINY_PNG,
};
use open_notes_core::vault::Vault;
use serde_json::json;

#[test]
fn live_preview_default_conceal_reveal_widgets_links_checkboxes_frontmatter_and_source_mode() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("live-preview-vault");
    let _vault = Vault::create(&vault_dir).expect("create vault");

    fs::create_dir_all(vault_dir.join("attachments")).expect("create attachments");
    fs::write(vault_dir.join("attachments/diagram.png"), TINY_PNG).expect("write png");

    let rich_note = concat!(
        "---\n",
        "status: active\n",
        "tags: [cajueiro, live]\n",
        "---\n\n",
        "# Live Heading\n\n",
        "Paragraph with **bold** and *italic* and `code` and #inline.\n\n",
        "- [ ] First task\n",
        "- [x] Done task\n\n",
        "Link [[target|Custom Display]] and [[fresh/AutoNote]].\n\n",
        "| Name | Role |\n",
        "| --- | --- |\n",
        "| Ana | Core |\n\n",
        "![diagram](attachments/diagram.png)\n",
    );
    fs::write(vault_dir.join("rich.md"), rich_note).expect("write rich.md");
    fs::write(
        vault_dir.join("target.md"),
        "# Target Heading\n\nResolved **target** note.\n",
    )
    .expect("write target.md");
    fs::write(vault_dir.join("jump.md"), "[[target]]\n").expect("write jump.md");
    fs::write(
        vault_dir.join("plain-crlf.md"),
        "# Plain\r\n\r\nNo frontmatter here.\r\n",
    )
    .expect("write plain-crlf.md");

    let snap_light = snap_target(&env, "live-preview-light.png");
    let snap_dark = snap_target(&env, "live-preview-dark.png");

    let script_1 = json!([
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.22, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },

        // Switch to Light theme for deterministic light snapshot
        { "t": 0.34, "type": "tap", "key": "btn-theme-dropdown" },
        { "t": 0.46, "type": "tap", "key": "theme-option-open-notes-default" },

        // Open rich.md from sidebar tree -> defaults to Live Preview, unfocused
        { "t": 0.60, "type": "tap", "key": "tree-row-rich.md" },
        { "t": 0.80, "type": "mark", "name": "rich-live-default" },

        // Verify sidebar Vim shortcut '?' still works before focusing editor, then close
        { "t": 0.90, "type": "key", "name": "?" },
        { "t": 1.05, "type": "mark", "name": "vim-shortcuts-still-work" },
        { "t": 1.14, "type": "key", "name": "Escape" },

        // Click task checkbox in Live Preview -> toggles directly to `- [x] First task` on disk
        { "t": 1.28, "type": "tap", "key": "live-checkbox-0" },
        { "t": 1.46, "type": "mark", "name": "after-checkbox-toggle" },

        // Click collapsed Frontmatter card -> expands raw YAML inline and shows collapse button
        { "t": 1.60, "type": "tap", "key": "frontmatter-card" },
        { "t": 1.78, "type": "mark", "name": "frontmatter-expanded" },

        // Click Collapse Frontmatter button -> collapses back to card
        { "t": 1.92, "type": "tap", "key": "btn-collapse-frontmatter" },
        { "t": 2.10, "type": "mark", "name": "frontmatter-collapsed-again" },

        // Click rendered GFM table widget -> reveals raw pipe table for editing
        { "t": 2.24, "type": "tap", "key": "live-table-0" },
        { "t": 2.42, "type": "mark", "name": "table-revealed" },

        // Click back to tree row to unfocus editor, then click inline image widget -> reveals raw image syntax
        { "t": 2.54, "type": "tap", "key": "tree-row-rich.md" },
        { "t": 2.70, "type": "tap", "key": "live-image-0" },
        { "t": 2.86, "type": "mark", "name": "image-revealed" },

        // Click back to tree row to unfocus editor, then click resolved wikilink [[target|Custom Display]]
        { "t": 2.98, "type": "tap", "key": "tree-row-rich.md" },
        { "t": 3.16, "type": "tap", "key": "opennotes-wikilink:target" },
        { "t": 3.34, "type": "mark", "name": "navigated-target" },

        // Focus note-editor on target.md and move caret onto line 0 (# Target Heading) -> reveals `# `
        { "t": 3.46, "type": "tap", "key": "note-editor" },
        { "t": 3.56, "type": "key", "name": "Up" },
        { "t": 3.62, "type": "key", "name": "Up" },
        { "t": 3.68, "type": "key", "name": "Up" },
        { "t": 3.80, "type": "mark", "name": "heading-revealed" },

        // Test focus sync after Ctrl/Cmd+Enter link follow while note-editor is focused:
        // Open jump.md, focus note-editor, place caret inside `[[target]]`, press Cmd/Ctrl+Enter,
        // then click note-editor on target.md and verify line 0 reveals `# Target Heading`.
        { "t": 3.92, "type": "tap", "key": "tree-row-jump.md" },
        { "t": 4.06, "type": "tap", "key": "note-editor" },
        { "t": 4.14, "type": "key", "name": "Left" },
        { "t": 4.20, "type": "key", "name": "Left" },
        { "t": 4.28, "type": "key", "name": "Enter", "cmd": true },
        { "t": 4.44, "type": "mark", "name": "after-cmd-enter-follow" },
        { "t": 4.56, "type": "tap", "key": "note-editor" },
        { "t": 4.66, "type": "key", "name": "Up" },
        { "t": 4.72, "type": "key", "name": "Up" },
        { "t": 4.78, "type": "key", "name": "Up" },
        { "t": 4.90, "type": "mark", "name": "reveal-after-link-follow" },

        // Return to rich.md and click unresolved wikilink [[fresh/AutoNote]] -> creates Note
        { "t": 5.02, "type": "tap", "key": "tree-row-rich.md" },
        { "t": 5.20, "type": "tap", "key": "opennotes-wikilink:fresh/AutoNote" },
        { "t": 5.40, "type": "mark", "name": "created-auto-note" },

        // Open plain-crlf.md (no frontmatter -> no frontmatter-card), focus editor, type jkd?
        { "t": 5.54, "type": "tap", "key": "tree-row-plain-crlf.md" },
        { "t": 5.70, "type": "mark", "name": "plain-no-frontmatter" },
        { "t": 5.82, "type": "tap", "key": "note-editor" },
        { "t": 5.94, "type": "type", "text": "jkd?" },
        { "t": 6.20, "type": "key", "name": "s", "cmd": true },
        { "t": 6.34, "type": "mark", "name": "plain-after-edit" },

        // Return to rich.md, toggle Source Mode via Cmd/Ctrl+E, then click status-bar badge back
        { "t": 6.48, "type": "tap", "key": "tree-row-rich.md" },
        { "t": 6.64, "type": "key", "name": "e", "cmd": true },
        { "t": 6.82, "type": "mark", "name": "source-mode-on" },
        { "t": 6.96, "type": "tap", "key": "btn-source-mode-badge" },
        { "t": 7.14, "type": "mark", "name": "live-mode-restored" }
    ]);

    let (_out1, tree_path_1) = env.run_headless(
        "live-preview-1",
        &script_1,
        450,
        Some("mark:rich-live-default,mark:vim-shortcuts-still-work,mark:after-checkbox-toggle,mark:frontmatter-expanded,mark:frontmatter-collapsed-again,mark:table-revealed,mark:image-revealed,mark:navigated-target,mark:heading-revealed,mark:after-cmd-enter-follow,mark:reveal-after-link-follow,mark:created-auto-note,mark:plain-no-frontmatter,mark:plain-after-edit,mark:source-mode-on,mark:live-mode-restored"),
        Some(&snap_light),
    );

    // 0. Default Live Preview assertions
    let live_default = load_tree(&env.tree_at_file(&tree_path_1, 0));
    assert!(has_key(&live_default, "note-editor"));
    assert!(has_key(&live_default, "formatting-toolbar"));
    assert!(
        !has_key(&live_default, "btn-mode-source")
            && !has_key(&live_default, "btn-mode-split")
            && !has_key(&live_default, "btn-mode-preview"),
        "3-mode header toggle must be removed"
    );
    assert!(
        !has_key(&live_default, "btn-source-mode-badge"),
        "Source Mode status badge must be hidden in Live Preview"
    );
    assert!(
        has_key(&live_default, "frontmatter-card"),
        "collapsed Frontmatter card must appear at top of Note with Frontmatter"
    );
    assert!(
        has_key(&live_default, "live-table-0"),
        "inactive GFM table must render inline via line_widget_auto"
    );
    assert!(
        has_key(&live_default, "live-image-0"),
        "inactive local Attachment image must render inline via line_widget_auto"
    );
    let editor_text = find_by_key(&live_default, "note-editor")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        !editor_text.contains("# Live Heading") && editor_text.contains("Live Heading"),
        "heading marker '# ' must be concealed in inactive Live Preview: {editor_text:?}"
    );
    assert!(
        !editor_text.contains("**bold**") && editor_text.contains("bold"),
        "bold delimiters must be concealed in inactive Live Preview: {editor_text:?}"
    );
    assert!(
        !editor_text.contains("[[") && !editor_text.contains("]]") && editor_text.contains("Custom Display"),
        "Wikilink brackets must be concealed while clean display text remains visible: {editor_text:?}"
    );

    // 1. Sidebar Vim shortcuts still work before focusing editor
    let vim_tree = load_tree(&env.tree_at_file(&tree_path_1, 1));
    assert!(has_key(&vim_tree, "modal-shortcuts-help"));
    assert!(has_text(&vim_tree, "Toggle Live Preview / Source Mode"));

    // 2. Checkbox click toggled without entering raw syntax
    let after_cb = load_tree(&env.tree_at_file(&tree_path_1, 2));
    assert!(has_key(&after_cb, "frontmatter-card"));
    let rich_disk = fs::read_to_string(vault_dir.join("rich.md")).expect("read rich.md");
    assert!(
        rich_disk.contains("- [x] First task"),
        "clicking checkbox in Live Preview must persist '- [x] First task' to disk: {rich_disk:?}"
    );

    // 3. Expanded frontmatter reveals raw YAML and collapse button
    let fm_expanded = load_tree(&env.tree_at_file(&tree_path_1, 3));
    assert!(!has_key(&fm_expanded, "frontmatter-card"));
    assert!(has_key(&fm_expanded, "btn-collapse-frontmatter"));
    let fm_text = find_by_key(&fm_expanded, "note-editor")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        fm_text.contains("status: active"),
        "expanding Frontmatter must reveal raw YAML: {fm_text:?}"
    );

    // 4. Collapsing frontmatter restores frontmatter-card
    let fm_collapsed = load_tree(&env.tree_at_file(&tree_path_1, 4));
    assert!(has_key(&fm_collapsed, "frontmatter-card"));
    assert!(!has_key(&fm_collapsed, "btn-collapse-frontmatter"));

    // 5. Clicking GFM table widget reveals raw pipe Markdown and hides table widget
    let table_revealed = load_tree(&env.tree_at_file(&tree_path_1, 5));
    assert!(!has_key(&table_revealed, "live-table-0"));
    let table_text = find_by_key(&table_revealed, "note-editor")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        table_text.contains("| Name | Role |"),
        "clicking GFM table must reveal raw Markdown table: {table_text:?}"
    );

    // 6. Clicking inline image widget reveals raw `![diagram](attachments/diagram.png)` syntax
    let image_revealed = load_tree(&env.tree_at_file(&tree_path_1, 6));
    assert!(!has_key(&image_revealed, "live-image-0"));
    let image_text = find_by_key(&image_revealed, "note-editor")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        image_text.contains("![diagram](attachments/diagram.png)"),
        "clicking inline image widget must reveal raw Markdown image syntax: {image_text:?}"
    );

    // 7. Clicking resolved wikilink navigated to target.md
    let nav_target = load_tree(&env.tree_at_file(&tree_path_1, 7));
    assert!(has_text(&nav_target, "target.md"));
    let target_inactive_text = find_by_key(&nav_target, "note-editor")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        !target_inactive_text.contains("# Target Heading")
            && !target_inactive_text.contains("**target**"),
        "target.md must open with raw syntax concealed: {target_inactive_text:?}"
    );

    // 8. Focusing editor and moving caret onto heading line reveals raw `# Target Heading` while keeping bold line concealed
    let heading_revealed = load_tree(&env.tree_at_file(&tree_path_1, 8));
    let heading_text = find_by_key(&heading_revealed, "note-editor")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        heading_text.contains("# Target Heading") && !heading_text.contains("**target**"),
        "active heading line must reveal '# ' while inactive lines remain concealed: {heading_text:?}"
    );

    // 9. Following link via Ctrl/Cmd+Enter while focused opens target.md cleanly in Live Preview
    let after_cmd_enter = load_tree(&env.tree_at_file(&tree_path_1, 9));
    assert!(has_text(&after_cmd_enter, "target.md"));

    // 10. Focusing note-editor after Ctrl/Cmd+Enter link follow still reveals raw `# Target Heading` (no editor_focused desync)
    let reveal_after_follow = load_tree(&env.tree_at_file(&tree_path_1, 10));
    let reveal_after_text = find_by_key(&reveal_after_follow, "note-editor")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        reveal_after_text.contains("# Target Heading"),
        "active-line reveal must work cleanly after Ctrl/Cmd+Enter link follow: {reveal_after_text:?}"
    );

    // 11. Clicking unresolved wikilink created fresh/AutoNote.md on disk
    let created_auto = load_tree(&env.tree_at_file(&tree_path_1, 11));
    assert!(has_text(&created_auto, "AutoNote.md"));
    assert!(vault_dir.join("fresh/AutoNote.md").is_file());

    // 12. Note without Frontmatter shows no Frontmatter card
    let plain_tree = load_tree(&env.tree_at_file(&tree_path_1, 12));
    assert!(!has_key(&plain_tree, "frontmatter-card"));

    // 13. Typing Vim/help chars in Live Preview never opens modals and preserves CRLF on disk
    let plain_after = load_tree(&env.tree_at_file(&tree_path_1, 13));
    assert!(!has_key(&plain_after, "modal-shortcuts-help"));
    assert!(!has_key(&plain_after, "modal-delete-confirm"));
    let plain_disk = fs::read_to_string(vault_dir.join("plain-crlf.md")).expect("read plain-crlf");
    assert!(plain_disk.contains("jkd?"), "got: {plain_disk:?}");
    assert!(
        plain_disk.contains("\r\n"),
        "CRLF line endings must be preserved on save: {plain_disk:?}"
    );

    // 14. Source Mode toggle shows status-bar badge and reveals raw Markdown across the Note
    let source_tree = load_tree(&env.tree_at_file(&tree_path_1, 14));
    assert!(has_key(&source_tree, "btn-source-mode-badge"));
    assert!(!has_key(&source_tree, "frontmatter-card"));
    let source_text = find_by_key(&source_tree, "note-editor")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        source_text.contains("# Live Heading") && source_text.contains("**bold**"),
        "Source Mode must show raw Markdown syntax: {source_text:?}"
    );

    // 15. Clicking Source badge returns to Live Preview and hides badge
    let live_restored = load_tree(&env.tree_at_file(&tree_path_1, 15));
    assert!(!has_key(&live_restored, "btn-source-mode-badge"));
    assert!(has_key(&live_restored, "frontmatter-card"));
    assert_valid_png(&snap_light);

    // Run 2: Capture Dark theme Live Preview PNG snapshot
    let script_2 = json!([
        { "t": 0.20, "type": "tap", "key": "tree-row-rich.md" },
        { "t": 0.36, "type": "tap", "key": "btn-theme-dropdown" },
        { "t": 0.50, "type": "tap", "key": "theme-option-open-notes-dark" },
        { "t": 0.70, "type": "mark", "name": "dark-live" }
    ]);
    let (_out2, tree_path_2) = env.run_headless(
        "live-preview-dark",
        &script_2,
        60,
        Some("mark:dark-live"),
        Some(&snap_dark),
    );
    let dark_tree = load_tree(&env.tree_at_file(&tree_path_2, 0));
    assert!(has_key(&dark_tree, "note-editor"));
    assert!(has_key(&dark_tree, "frontmatter-card"));
    assert_valid_png(&snap_dark);
}
