mod common;

use std::fs;

use common::{has_key, has_text, load_tree, TestEnv};
use open_notes_core::index::VaultIndex;
use open_notes_core::vault::Vault;
use serde_json::json;

#[test]
fn quick_switcher_command_palette_protected_exclusion_and_index_rebuild() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("search-vault");
    let vault = Vault::create(&vault_dir).expect("create vault");

    // Configure protectedPaths directly in portable config.json.
    fs::write(
        vault_dir.join(".open-notes/config.json"),
        r#"{
  "schemaVersion": 1,
  "attachmentsFolder": "attachments",
  "protectedPaths": ["private"]
}"#,
    )
    .expect("write config");

    fs::write(
        vault_dir.join("alpha.md"),
        "# Alpha\n\nInitial architecture notes.\n",
    )
    .expect("write alpha");
    fs::create_dir_all(vault_dir.join("docs")).expect("create docs");
    fs::write(
        vault_dir.join("docs/roadmap.md"),
        "# Roadmap\n\nNext milestone planning.\n",
    )
    .expect("write roadmap");
    fs::create_dir_all(vault_dir.join("estudo")).expect("create estudo");
    fs::write(
        vault_dir.join("estudo/anotacao.md"),
        "Anota\u{00e7}\u{00e3}o sobre caf\u{00e9} e foco profundo.\n",
    )
    .expect("write anotacao");
    fs::write(vault_dir.join("secret.md.enc"), b"encrypted-ciphertext")
        .expect("write encrypted artifact");
    fs::create_dir_all(vault_dir.join("private")).expect("create private");
    fs::write(
        vault_dir.join("private/diary.md"),
        "Private diary entry that must never appear in search.\n",
    )
    .expect("write private diary");
    fs::create_dir_all(vault_dir.join("private-notes")).expect("create private-notes");
    fs::write(
        vault_dir.join("private-notes/public.md"),
        "Public sibling folder entry.\n",
    )
    .expect("write sibling note");

    let script = json!([
        // Open Vault through Welcome screen
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.22, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },

        // Open Quick Switcher (Ctrl/Cmd+K) with empty query
        { "t": 0.42, "type": "key", "name": "k", "cmd": true },
        { "t": 0.58, "type": "mark", "name": "qs-empty" },

        // Empty-state search feedback
        { "t": 0.62, "type": "type", "text": "zzzzmissing" },
        { "t": 1.05, "type": "mark", "name": "qs-no-match" },

        // Prefix match "road" -> docs/roadmap.md
        { "t": 1.12, "type": "key", "name": "a", "cmd": true },
        { "t": 1.18, "type": "type", "text": "road" },
        { "t": 1.48, "type": "mark", "name": "qs-prefix" },

        // Diacritic-insensitive match "cafe" -> estudo/anotacao.md
        { "t": 1.54, "type": "key", "name": "a", "cmd": true },
        { "t": 1.60, "type": "type", "text": "cafe" },
        { "t": 1.88, "type": "mark", "name": "qs-diacritics" },

        // Body-only match "architecture" -> alpha.md
        { "t": 1.94, "type": "key", "name": "a", "cmd": true },
        { "t": 2.00, "type": "type", "text": "architecture" },
        { "t": 2.40, "type": "mark", "name": "qs-body" },

        // Clear back to empty list, move Down to docs/roadmap.md (index 1), open with Enter
        { "t": 2.46, "type": "key", "name": "a", "cmd": true },
        { "t": 2.52, "type": "key", "name": "Backspace" },
        { "t": 2.64, "type": "key", "name": "Down" },
        { "t": 2.74, "type": "key", "name": "Enter" },
        { "t": 2.90, "type": "mark", "name": "after-open-roadmap" },

        // Direct switch Ctrl/Cmd+K -> Ctrl/Cmd+P and empty palette state
        { "t": 2.98, "type": "key", "name": "k", "cmd": true },
        { "t": 3.08, "type": "key", "name": "p", "cmd": true },
        { "t": 3.22, "type": "mark", "name": "palette-open" },
        { "t": 3.28, "type": "type", "text": "zzzcmd" },
        { "t": 3.62, "type": "mark", "name": "palette-no-match" },

        // Execute "Theme: Dark" from Command Palette
        { "t": 3.68, "type": "key", "name": "a", "cmd": true },
        { "t": 3.76, "type": "type", "text": "Theme: Dark" },
        { "t": 4.30, "type": "key", "name": "Enter" },

        // Execute "Toggle Source Mode" from Command Palette
        { "t": 4.45, "type": "key", "name": "p", "cmd": true },
        { "t": 4.60, "type": "type", "text": "Toggle Source" },
        { "t": 5.15, "type": "key", "name": "Enter" },
        { "t": 5.35, "type": "mark", "name": "source-via-palette" },

        // Toggle back to Live Preview mode
        { "t": 5.45, "type": "key", "name": "e", "cmd": true },

        // Execute "Rebuild Search Index" from Command Palette
        { "t": 5.60, "type": "key", "name": "p", "cmd": true },
        { "t": 5.75, "type": "type", "text": "Rebuild" },
        { "t": 6.20, "type": "key", "name": "Enter" },

        // Open Quick Switcher, dismiss with Escape, verify normal typing "jkl" reaches editor
        { "t": 6.40, "type": "key", "name": "k", "cmd": true },
        { "t": 6.55, "type": "key", "name": "Escape" },
        { "t": 6.72, "type": "type", "text": "jkl" },
        { "t": 7.00, "type": "key", "name": "s", "cmd": true },
        { "t": 7.20, "type": "mark", "name": "after-escape-type" }
    ]);

    let (_out, tree_path) = env.run_headless(
        "search-and-palette-1",
        &script,
        455,
        Some("mark:qs-empty,mark:qs-no-match,mark:qs-prefix,mark:qs-diacritics,mark:qs-body,mark:after-open-roadmap,mark:palette-open,mark:palette-no-match,mark:source-via-palette,mark:after-escape-type"),
        None,
    );

    let qs_empty = load_tree(&env.tree_at_file(&tree_path, 0));
    assert!(has_key(&qs_empty, "modal-quick-switcher"));
    assert!(has_key(&qs_empty, "quick-switcher-row-alpha.md"));
    assert!(has_key(&qs_empty, "quick-switcher-row-docs/roadmap.md"));
    assert!(has_key(&qs_empty, "quick-switcher-row-estudo/anotacao.md"));
    assert!(has_key(
        &qs_empty,
        "quick-switcher-row-private-notes/public.md"
    ));
    assert!(
        !has_key(&qs_empty, "quick-switcher-row-secret.md.enc"),
        "encrypted .md.enc artifact must never appear in Quick Switcher"
    );
    assert!(
        !has_key(&qs_empty, "quick-switcher-row-private/diary.md"),
        "protectedPaths entry must never appear in Quick Switcher"
    );

    let qs_no_match = load_tree(&env.tree_at_file(&tree_path, 1));
    assert!(has_key(&qs_no_match, "quick-switcher-empty"));
    assert!(has_text(&qs_no_match, "No matching notes found"));

    let qs_prefix = load_tree(&env.tree_at_file(&tree_path, 2));
    assert!(has_key(&qs_prefix, "quick-switcher-row-docs/roadmap.md"));
    assert!(!has_key(&qs_prefix, "quick-switcher-row-alpha.md"));

    let qs_diacritics = load_tree(&env.tree_at_file(&tree_path, 3));
    assert!(has_key(
        &qs_diacritics,
        "quick-switcher-row-estudo/anotacao.md"
    ));
    assert!(has_text(&qs_diacritics, "caf\u{00e9}"));

    let qs_body = load_tree(&env.tree_at_file(&tree_path, 4));
    assert!(has_key(&qs_body, "quick-switcher-row-alpha.md"));
    assert!(has_text(&qs_body, "architecture"));

    let after_open = load_tree(&env.tree_at_file(&tree_path, 5));
    assert!(!has_key(&after_open, "modal-quick-switcher"));
    assert!(has_key(&after_open, "note-editor"));
    assert!(has_text(&after_open, "roadmap"));

    let palette = load_tree(&env.tree_at_file(&tree_path, 6));
    assert!(has_key(&palette, "modal-command-palette"));
    assert!(!has_key(&palette, "modal-quick-switcher"));

    let palette_no_match = load_tree(&env.tree_at_file(&tree_path, 7));
    assert!(has_key(&palette_no_match, "palette-empty"));
    assert!(has_text(&palette_no_match, "No matching commands"));

    let source_mode = load_tree(&env.tree_at_file(&tree_path, 8));
    assert!(
        has_key(&source_mode, "btn-source-mode-badge"),
        "Toggle Source Mode from Command Palette must activate Source Mode badge"
    );

    let after_escape = load_tree(&env.tree_at_file(&tree_path, 9));
    assert!(!has_key(&after_escape, "modal-quick-switcher"));
    assert!(
        !has_key(&after_escape, "error-banner"),
        "Rebuild Search Index must succeed without error banner"
    );

    // Verify Dark theme persisted via Command Palette.
    let prefs_raw = fs::read_to_string(env.xdg_config_home.join("open-notes/preferences.json"))
        .expect("read preferences.json");
    assert!(
        prefs_raw.contains("\"dark\""),
        "expected dark theme persisted, got: {prefs_raw}"
    );

    // Verify Down+Enter opened docs/roadmap.md and typing 'jkl' after Escape persisted to it.
    let saved_roadmap =
        fs::read_to_string(vault_dir.join("docs/roadmap.md")).expect("read roadmap.md");
    assert!(
        saved_roadmap.contains("jkl"),
        "expected 'jkl' typed after Escape to be saved in docs/roadmap.md, got: {saved_roadmap:?}"
    );

    // Delete the SQLite index on disk and reopen the Vault to verify automatic rebuild.
    let db_path = VaultIndex::index_path(&vault);
    assert!(db_path.is_file(), "index.sqlite3 must exist on disk");
    fs::remove_file(&db_path).expect("delete index.sqlite3");
    let _ = fs::remove_file(db_path.with_extension("sqlite3-wal"));
    let _ = fs::remove_file(db_path.with_extension("sqlite3-shm"));

    let reopen_script = json!([
        { "t": 0.25, "type": "key", "name": "k", "cmd": true },
        { "t": 0.45, "type": "mark", "name": "rebuilt-qs" }
    ]);
    let (_out2, tree_path2) = env.run_headless(
        "search-and-palette-rebuild",
        &reopen_script,
        45,
        Some("mark:rebuilt-qs"),
        None,
    );

    let rebuilt = load_tree(&env.tree_at_file(&tree_path2, 0));
    assert!(has_key(&rebuilt, "modal-quick-switcher"));
    assert!(has_key(&rebuilt, "quick-switcher-row-alpha.md"));
    assert!(has_key(&rebuilt, "quick-switcher-row-docs/roadmap.md"));
    assert!(has_key(&rebuilt, "quick-switcher-row-estudo/anotacao.md"));
    assert!(has_key(
        &rebuilt,
        "quick-switcher-row-private-notes/public.md"
    ));
    assert!(!has_key(&rebuilt, "quick-switcher-row-secret.md.enc"));
    assert!(!has_key(&rebuilt, "quick-switcher-row-private/diary.md"));
    assert!(db_path.is_file(), "index.sqlite3 must be rebuilt on reopen");
}
