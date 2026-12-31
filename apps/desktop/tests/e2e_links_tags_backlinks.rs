mod common;

use std::fs;

use common::{find_by_key, has_key, has_text, load_tree, TestEnv};
use open_notes_core::vault::Vault;
use serde_json::json;

#[test]
fn inspector_panel_properties_backlinks_tags_and_persistence() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("knowledge-vault");
    let _vault = Vault::create(&vault_dir).expect("create vault");

    fs::write(
        vault_dir.join(".open-notes/config.json"),
        r#"{
  "schemaVersion": 1,
  "attachmentsFolder": "attachments",
  "protectedPaths": ["secret"]
}"#,
    )
    .expect("write config");

    fs::create_dir_all(vault_dir.join("docs")).expect("create docs");
    fs::write(
        vault_dir.join("docs/architecture.md"),
        concat!(
            "---\n",
            "status: approved\n",
            "aliases:\n",
            "  - ADR-Core\n",
            "tags: [study/rust]\n",
            "---\n\n",
            "# Architecture\n\n",
            "Tokio async design notes.\n",
        ),
    )
    .expect("write architecture");

    fs::write(
        vault_dir.join("hub.md"),
        concat!(
            "---\n",
            "tags: [study]\n",
            "---\n\n",
            "# Hub\n\n",
            "First ref [[ADR-Core|Arch Core]].\n",
            "Second ref [Guide](docs/architecture.md#overview).\n",
            "Unresolved [[fresh/New Concept]].\n",
            "Protected link [[secret/private]].\n",
        ),
    )
    .expect("write hub");

    fs::write(
        vault_dir.join("sibling.md"),
        "Unrelated #study-notes entry.\n",
    )
    .expect("write sibling");

    fs::create_dir_all(vault_dir.join("secret")).expect("create secret");
    fs::write(
        vault_dir.join("secret/private.md"),
        "---\ntags: [study/secret]\n---\nSecret ref [[ADR-Core]].\n",
    )
    .expect("write secret");

    let script1 = json!([
        // Open Vault via Welcome screen
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.22, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },

        // Inspector starts closed by default
        { "t": 0.42, "type": "mark", "name": "initial-closed" },

        // Open docs/architecture.md via Quick Switcher
        { "t": 0.50, "type": "key", "name": "k", "cmd": true },
        { "t": 0.65, "type": "type", "text": "architecture" },
        { "t": 1.00, "type": "key", "name": "Enter" },

        // Open Inspector via header button
        { "t": 1.20, "type": "tap", "key": "btn-toggle-inspector" },
        { "t": 1.40, "type": "mark", "name": "inspector-open-arch" },

        // Collapse `study` tag node in Inspector, then expand it again
        { "t": 1.50, "type": "tap", "key": "inspector-tag-toggle-study" },
        { "t": 1.65, "type": "mark", "name": "tag-collapsed" },
        { "t": 1.75, "type": "tap", "key": "inspector-tag-toggle-study" },

        // Click #study/rust tag in Inspector -> Quick Switcher pre-filled with `#study/rust `
        { "t": 1.90, "type": "tap", "key": "inspector-tag-study/rust" },
        { "t": 2.10, "type": "mark", "name": "qs-from-inspector-tag" },
        { "t": 2.20, "type": "key", "name": "Escape" },

        // Click tag chip in editor bottom tags-bar -> Quick Switcher pre-filled with `#study/rust `
        { "t": 2.35, "type": "tap", "key": "tag-chip-study/rust" },
        { "t": 2.55, "type": "type", "text": "tokio" },
        { "t": 2.90, "type": "mark", "name": "qs-from-chip-combined" },
        // Toggle `#study/rust` chip OFF directly inside Quick Switcher, then click `#study` chip ON
        { "t": 3.00, "type": "tap", "key": "qs-tag-chip-study/rust" },
        { "t": 3.20, "type": "key", "name": "Escape" },

        // Open Quick Switcher cleanly and click `#study/rust` tag chip inside Quick Switcher
        { "t": 3.35, "type": "key", "name": "k", "cmd": true },
        { "t": 3.55, "type": "tap", "key": "qs-tag-chip-study/rust" },
        { "t": 3.75, "type": "mark", "name": "qs-tag-chip-filtered" },
        { "t": 3.90, "type": "key", "name": "Escape" },

        // Navigate to hub.md by clicking the Backlink snippet in Inspector
        { "t": 4.10, "type": "tap", "key": "backlink-snippet-hub.md-0" },
        { "t": 4.30, "type": "mark", "name": "navigated-via-backlink" },

        // Close Inspector with Ctrl/Cmd+Shift+B, then reopen via Command Palette
        { "t": 4.45, "type": "key", "name": "b", "cmd": true, "shift": true },
        { "t": 4.65, "type": "mark", "name": "inspector-closed-shortcut" },
        { "t": 4.80, "type": "key", "name": "p", "cmd": true },
        { "t": 4.95, "type": "type", "text": "Toggle Backlinks" },
        { "t": 5.55, "type": "key", "name": "Enter" },
        { "t": 5.75, "type": "mark", "name": "inspector-reopened-palette" }
    ]);

    let (_out, tree_path) = env.run_headless(
        "inspector-flow-1",
        &script1,
        365,
        Some("mark:initial-closed,mark:inspector-open-arch,mark:tag-collapsed,mark:qs-from-inspector-tag,mark:qs-from-chip-combined,mark:qs-tag-chip-filtered,mark:navigated-via-backlink,mark:inspector-closed-shortcut,mark:inspector-reopened-palette"),
        None,
    );

    let initial_closed = load_tree(&env.tree_at_file(&tree_path, 0));
    assert!(!has_key(&initial_closed, "inspector-panel"));

    let inspector_arch = load_tree(&env.tree_at_file(&tree_path, 1));
    assert!(has_key(&inspector_arch, "inspector-panel"));
    assert!(has_key(&inspector_arch, "inspector-frontmatter"));
    assert!(has_key(&inspector_arch, "inspector-prop-status"));
    assert!(has_text(&inspector_arch, "approved"));
    assert!(has_key(&inspector_arch, "inspector-prop-aliases"));
    assert!(has_text(&inspector_arch, "ADR-Core"));

    assert!(has_key(&inspector_arch, "backlink-group-hub.md"));
    assert!(has_key(&inspector_arch, "backlink-snippet-hub.md-0"));
    assert!(has_key(&inspector_arch, "backlink-snippet-hub.md-1"));
    assert!(
        !has_key(&inspector_arch, "backlink-group-secret/private.md"),
        "Protected Note must never appear in Backlinks"
    );
    let count_el = find_by_key(&inspector_arch, "backlink-count-hub.md").expect("count badge");
    assert_eq!(count_el.get("text").and_then(|v| v.as_str()), Some("2"));

    assert!(has_key(&inspector_arch, "inspector-tag-study"));
    assert!(has_key(&inspector_arch, "inspector-tag-study/rust"));
    assert!(
        !has_key(&inspector_arch, "inspector-tag-study/secret"),
        "Protected Note tags must never appear in Vault tag tree"
    );
    let study_count =
        find_by_key(&inspector_arch, "inspector-tag-count-study").expect("study count");
    assert_eq!(study_count.get("text").and_then(|v| v.as_str()), Some("2"));

    let tag_collapsed = load_tree(&env.tree_at_file(&tree_path, 2));
    assert!(has_key(&tag_collapsed, "inspector-tag-study"));
    assert!(!has_key(&tag_collapsed, "inspector-tag-study/rust"));

    let qs_inspector = load_tree(&env.tree_at_file(&tree_path, 3));
    assert!(has_key(&qs_inspector, "modal-quick-switcher"));
    assert!(has_key(
        &qs_inspector,
        "quick-switcher-row-docs/architecture.md"
    ));
    assert!(!has_key(&qs_inspector, "quick-switcher-row-hub.md"));
    assert!(!has_key(&qs_inspector, "quick-switcher-row-sibling.md"));

    let qs_combined = load_tree(&env.tree_at_file(&tree_path, 4));
    assert!(has_key(
        &qs_combined,
        "quick-switcher-row-docs/architecture.md"
    ));

    let qs_tag_chip = load_tree(&env.tree_at_file(&tree_path, 5));
    assert!(has_key(&qs_tag_chip, "qs-tag-filters"));
    assert!(has_key(
        &qs_tag_chip,
        "quick-switcher-row-docs/architecture.md"
    ));
    assert!(!has_key(&qs_tag_chip, "quick-switcher-row-hub.md"));

    let navigated = load_tree(&env.tree_at_file(&tree_path, 6));
    assert!(has_text(&navigated, "hub.md"));

    let closed_shortcut = load_tree(&env.tree_at_file(&tree_path, 7));
    assert!(!has_key(&closed_shortcut, "inspector-panel"));

    let reopened_palette = load_tree(&env.tree_at_file(&tree_path, 8));
    assert!(has_key(&reopened_palette, "inspector-panel"));

    // Second headless launch verifies inspector_open persisted across restart.
    let script2 = json!([
        { "t": 0.25, "type": "mark", "name": "persisted-inspector" }
    ]);
    let (_out2, tree_path2) = env.run_headless(
        "inspector-flow-2-restart",
        &script2,
        30,
        Some("mark:persisted-inspector"),
        None,
    );
    let persisted = load_tree(&env.tree_at_file(&tree_path2, 0));
    assert!(
        has_key(&persisted, "inspector-panel"),
        "inspector_open preference must persist across restart"
    );
}

#[test]
fn preview_and_source_link_navigation_creation_protected_click_and_rename_move_rewrites() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("links-vault");
    let _vault = Vault::create(&vault_dir).expect("create vault");

    fs::write(
        vault_dir.join(".open-notes/config.json"),
        r#"{
  "schemaVersion": 1,
  "attachmentsFolder": "attachments",
  "protectedPaths": ["secret"]
}"#,
    )
    .expect("write config");

    fs::create_dir_all(vault_dir.join("docs")).expect("create docs");
    fs::create_dir_all(vault_dir.join("secret")).expect("create secret");
    fs::create_dir_all(vault_dir.join("archive")).expect("create archive");
    fs::create_dir_all(vault_dir.join("attachments")).expect("create attachments");
    fs::write(vault_dir.join("attachments/pic.png"), common::TINY_PNG).expect("write png");

    fs::write(
        vault_dir.join("docs/architecture.md"),
        "---\naliases: [ADR-Core]\n---\n# Architecture\n\n![pic](../attachments/pic.png)\n",
    )
    .expect("write arch");
    fs::write(
        vault_dir.join("secret/private.md"),
        "# Private Plain Note\n",
    )
    .expect("write secret");
    fs::write(
        vault_dir.join("hub.md"),
        concat!(
            "# Hub\n\n",
            "Alias [[ADR-Core|Arch Core]] and rel [Guide](docs/architecture.md).\n",
            "Create [[fresh/New Concept]] and open [[secret/private]].\n",
        ),
    )
    .expect("write hub");
    fs::write(
        vault_dir.join("source-nav.md"),
        "[[cursor-created]]\n[[palette-created]]\n",
    )
    .expect("write source-nav");

    let script = json!([
        // Open Vault
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.22, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },

        // Open hub.md and switch to Preview mode
        { "t": 0.40, "type": "tap", "key": "tree-row-hub.md" },
        { "t": 0.55, "type": "tap", "key": "btn-mode-preview" },
        { "t": 0.72, "type": "mark", "name": "hub-preview" },

        // Click unresolved wikilink [[fresh/New Concept]] -> creates fresh/New Concept.md & opens it
        { "t": 0.85, "type": "tap", "key": "opennotes-wikilink:fresh/New Concept" },
        { "t": 1.05, "type": "mark", "name": "after-create-from-link" },

        // Go back to hub.md in Preview and click resolved alias wikilink [[ADR-Core|Arch Core]]
        { "t": 1.15, "type": "tap", "key": "tree-row-hub.md" },
        { "t": 1.30, "type": "tap", "key": "btn-mode-preview" },
        { "t": 1.45, "type": "tap", "key": "opennotes-wikilink:ADR-Core" },
        { "t": 1.62, "type": "mark", "name": "after-nav-resolved-wikilink" },

        // Go back to hub.md in Preview and click resolved relative Markdown link [Guide](docs/architecture.md)
        { "t": 1.66, "type": "tap", "key": "tree-row-hub.md" },
        { "t": 1.78, "type": "tap", "key": "btn-mode-preview" },
        { "t": 1.92, "type": "tap", "key": "docs/architecture.md" },
        { "t": 2.08, "type": "mark", "name": "after-nav-relative-link" },

        // Go back to hub.md in Preview and click link to existing plain .md in protectedPaths
        { "t": 2.18, "type": "tap", "key": "tree-row-hub.md" },
        { "t": 2.30, "type": "tap", "key": "btn-mode-preview" },
        { "t": 2.44, "type": "tap", "key": "opennotes-wikilink:secret/private" },
        { "t": 2.60, "type": "mark", "name": "after-nav-protected-plain" },

        // Open source-nav.md, place cursor inside `[[cursor-created]]`, and press Ctrl/Cmd+Enter
        { "t": 2.72, "type": "tap", "key": "tree-row-source-nav.md" },
        { "t": 2.86, "type": "tap", "key": "note-editor" },
        { "t": 2.94, "type": "key", "name": "Up" },
        { "t": 3.00, "type": "key", "name": "Up" },
        { "t": 3.06, "type": "key", "name": "Right" },
        { "t": 3.15, "type": "key", "name": "Enter", "cmd": true },
        { "t": 3.34, "type": "type", "text": "jkl" },
        { "t": 3.60, "type": "key", "name": "s", "cmd": true },
        { "t": 3.74, "type": "mark", "name": "after-source-follow-and-type" },

        // Test Command Palette "Follow Link at Cursor" on line 2 (`[[palette-created]]`) of source-nav.md
        { "t": 3.84, "type": "tap", "key": "tree-row-source-nav.md" },
        { "t": 3.98, "type": "tap", "key": "note-editor" },
        { "t": 4.06, "type": "key", "name": "Up" },
        { "t": 4.14, "type": "key", "name": "Right" },
        { "t": 4.24, "type": "key", "name": "p", "cmd": true },
        { "t": 4.38, "type": "type", "text": "Follow Link" },
        { "t": 4.92, "type": "key", "name": "Enter" },
        { "t": 5.12, "type": "mark", "name": "after-palette-follow" },

        // Open hub.md (`docs` is already expanded from earlier navigation to docs/architecture.md),
        // type an unsaved edit in hub.md, then rename docs/architecture.md -> architecture-v2 via context menu
        { "t": 5.25, "type": "tap", "key": "tree-row-hub.md" },
        { "t": 5.42, "type": "tap", "key": "note-editor" },
        { "t": 5.56, "type": "type", "text": "Unsaved " },
        { "t": 5.95, "type": "tap", "key": "tree-menu-btn-docs/architecture.md" },
        { "t": 6.10, "type": "tap", "key": "ctx-rename" },
        { "t": 6.25, "type": "key", "name": "a", "cmd": true },
        { "t": 6.35, "type": "type", "text": "architecture-v2" },
        { "t": 7.20, "type": "key", "name": "Enter" },
        { "t": 7.45, "type": "mark", "name": "after-rename-rewrite" },

        // Move folder `docs` into `archive` via context menu -> Move modal
        { "t": 7.65, "type": "tap", "key": "tree-menu-btn-docs" },
        { "t": 7.90, "type": "tap", "key": "ctx-move" },
        { "t": 8.15, "type": "tap", "key": "move-dest-archive" },
        { "t": 8.40, "type": "tap", "key": "btn-move-confirm" },
        { "t": 8.70, "type": "mark", "name": "after-folder-move-rewrite" },

        // Open moved Note (`archive/docs` stays expanded via remap) and Inspector to confirm Backlinks refreshed immediately
        { "t": 8.95, "type": "tap", "key": "tree-row-archive/docs/architecture-v2.md" },
        { "t": 9.20, "type": "tap", "key": "btn-toggle-inspector" },
        { "t": 9.45, "type": "mark", "name": "after-move-backlinks-refreshed" }
    ]);

    let (_out, tree_path) = env.run_headless(
        "links-nav-rewrite",
        &script,
        610,
        Some("mark:hub-preview,mark:after-create-from-link,mark:after-nav-resolved-wikilink,mark:after-nav-relative-link,mark:after-nav-protected-plain,mark:after-source-follow-and-type,mark:after-palette-follow,mark:after-rename-rewrite,mark:after-folder-move-rewrite,mark:after-move-backlinks-refreshed"),
        None,
    );

    // 1. Preview tooltips distinguish resolved vs unresolved links
    let hub_preview = load_tree(&env.tree_at_file(&tree_path, 0));
    let resolved_el =
        find_by_key(&hub_preview, "opennotes-wikilink:ADR-Core").expect("resolved wikilink");
    assert_eq!(
        resolved_el.get("help").and_then(|v| v.as_str()),
        Some("docs/architecture.md")
    );
    let unresolved_el = find_by_key(&hub_preview, "opennotes-wikilink:fresh/New Concept")
        .expect("unresolved wikilink");
    assert_eq!(
        unresolved_el.get("help").and_then(|v| v.as_str()),
        Some("Create Note: fresh/New Concept.md")
    );

    // 2. Clicking unresolved link created fresh/New Concept.md on disk and opened it
    let after_create = load_tree(&env.tree_at_file(&tree_path, 1));
    assert!(has_text(&after_create, "New Concept.md"));
    assert!(vault_dir.join("fresh/New Concept.md").is_file());

    // 3. Clicking resolved alias wikilink navigated to docs/architecture.md
    let after_nav = load_tree(&env.tree_at_file(&tree_path, 2));
    assert!(has_text(&after_nav, "architecture.md"));

    // 4. Clicking resolved relative Markdown link navigated to docs/architecture.md
    let after_rel = load_tree(&env.tree_at_file(&tree_path, 3));
    assert!(has_text(&after_rel, "architecture.md"));

    // 5. Clicking link to existing plain .md in protectedPaths opened it cleanly
    let after_prot = load_tree(&env.tree_at_file(&tree_path, 4));
    assert!(has_text(&after_prot, "private.md"));

    // 6. Source Ctrl/Cmd+Enter created and opened cursor-created.md and allowed typing "jkl"
    let after_cursor = load_tree(&env.tree_at_file(&tree_path, 5));
    assert!(has_text(&after_cursor, "cursor-created.md"));
    assert_eq!(
        fs::read_to_string(vault_dir.join("cursor-created.md")).expect("read cursor-created"),
        "jkl"
    );

    // 7. Command Palette "Follow Link at Cursor" created and opened palette-created.md
    let after_palette = load_tree(&env.tree_at_file(&tree_path, 6));
    assert!(has_text(&after_palette, "palette-created.md"));
    assert!(vault_dir.join("palette-created.md").is_file());

    // 8. Renaming docs/architecture.md -> architecture-v2 flushed hub.md's unsaved edit,
    //    rewrote relative link while preserving alias wikilink, reloaded editor, and showed notice
    let after_rename = load_tree(&env.tree_at_file(&tree_path, 7));
    assert!(has_key(&after_rename, "status-notice"));
    assert!(has_text(&after_rename, "Updated 1 link in 1 Note"));

    // 9. Moving folder `docs` -> `archive/docs` rewrote hub.md's link AND outgoing attachment path
    let after_move = load_tree(&env.tree_at_file(&tree_path, 8));
    assert!(has_key(&after_move, "status-notice"));

    // 10. Inspector Backlinks refreshed immediately on archive/docs/architecture-v2.md (2 links from hub.md)
    let refreshed_bl = load_tree(&env.tree_at_file(&tree_path, 9));
    assert!(has_key(&refreshed_bl, "backlink-group-hub.md"));
    let count_el = find_by_key(&refreshed_bl, "backlink-count-hub.md").expect("refreshed count");
    assert_eq!(count_el.get("text").and_then(|v| v.as_str()), Some("2"));

    let hub_disk = fs::read_to_string(vault_dir.join("hub.md")).expect("read hub.md");
    assert!(
        hub_disk.contains("Unsaved "),
        "unsaved edit in hub.md must be flushed before rewrite: {hub_disk:?}"
    );
    assert!(
        hub_disk.contains("[[ADR-Core|Arch Core]]"),
        "Note Alias wikilink must remain untouched: {hub_disk:?}"
    );
    assert!(
        hub_disk.contains("[Guide](archive/docs/architecture-v2.md)"),
        "relative link must reflect rename + folder move: {hub_disk:?}"
    );

    let moved_arch_disk = fs::read_to_string(vault_dir.join("archive/docs/architecture-v2.md"))
        .expect("read moved arch");
    assert!(
        moved_arch_disk.contains("![pic](../../attachments/pic.png)"),
        "outgoing Attachment link must adjust depth after folder move: {moved_arch_disk:?}"
    );
}
