mod common;

use std::fs;
use std::path::PathBuf;

use common::{
    assert_valid_png, find_by_key, has_key, has_text, load_tree, write_tiny_png, TestEnv,
};
use open_notes_core::vault::Vault;
use serde_json::json;

fn snap_target(env: &TestEnv, name: &str) -> PathBuf {
    if let Ok(dir) = std::env::var("OPEN_NOTES_SNAP_DIR") {
        let p = PathBuf::from(dir);
        let _ = fs::create_dir_all(&p);
        p.join(name)
    } else {
        env.path().join(name)
    }
}

#[test]
fn ui_refresh_split_toolbar_tags_sync_notice_zoom_and_settings() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("open-notes-spike-vault");
    let vault = Vault::create(&vault_dir).expect("create vault");
    fs::write(
        vault_dir.join(".open-notes/config.json"),
        r#"{
  "schemaVersion": 1,
  "attachmentsFolder": "custom-assets"
}"#,
    )
    .expect("write config");

    let welcome_md = concat!(
        "---\n",
        "tags: [open-notes, spike]\n",
        "---\n\n",
        "# Cajueiro Spike\n\n",
        "Texto em **negrito**, *itálico* e `código inline`.\n\n",
        "```rust\n",
        "fn main() {\n",
        "    println!(\"Olá, Open Notes!\");\n",
        "}\n",
        "```\n\n",
        "- [x] Vault real via open-notes-core\n",
        "- [ ] Migrar UI\n\n",
        "Extra tag #spike and #rust\n",
    );
    fs::write(vault_dir.join("welcome.md"), welcome_md).expect("write welcome.md");
    fs::write(vault_dir.join("plain.md"), "# Plain\n\nNo tags here.\n").expect("write plain.md");
    vault.create_folder(None, "Notes").expect("create Notes");
    vault
        .create_folder(None, "Templates")
        .expect("create Templates");

    let clipboard_png = env.path().join("clip.png");
    write_tiny_png(&clipboard_png);

    let snap_popover = snap_target(&env, "home-light-popover.png");
    let snap_split_dark = snap_target(&env, "home-dark-split.png");
    let snap_settings = snap_target(&env, "settings-appearance.png");

    // Run 1: Verify sidebar controls, .md labels, untagged vs tagged tags bar,
    // formatting toolbar, Paste Image button, Sync modal, zoom controls, theme popover.
    let script_1 = json!([
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.22, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },

        // Switch to Open Notes (Default) warm light theme first for consistent light snapshot
        { "t": 0.30, "type": "tap", "key": "btn-theme-dropdown" },
        { "t": 0.45, "type": "tap", "key": "theme-option-open-notes-default" },

        // Search bar opens Quick Switcher
        { "t": 0.58, "type": "tap", "key": "btn-search-notes" },
        { "t": 0.70, "type": "mark", "name": "qs-from-sidebar" },
        { "t": 0.78, "type": "key", "name": "Escape" },

        // Open plain.md (untagged -> no tags bar)
        { "t": 0.90, "type": "tap", "key": "tree-row-plain.md" },
        { "t": 1.04, "type": "mark", "name": "plain-open" },

        // Test formatting toolbar bold + checklist + Save button on plain.md
        { "t": 1.14, "type": "tap", "key": "note-editor" },
        { "t": 1.28, "type": "tap", "key": "btn-fmt-bold" },
        { "t": 1.42, "type": "tap", "key": "btn-fmt-checklist" },
        { "t": 1.56, "type": "tap", "key": "btn-save-note" },

        // Test Paste Image button on plain.md
        { "t": 1.66, "clipboard": { "png": clipboard_png.to_string_lossy() } },
        { "t": 1.76, "type": "tap", "key": "btn-paste-image" },
        { "t": 1.92, "type": "mark", "name": "after-paste-btn" },

        // Open welcome.md (tagged -> tags bar visible), switch to Split mode
        { "t": 2.04, "type": "tap", "key": "tree-row-welcome.md" },
        { "t": 2.18, "type": "tap", "key": "btn-mode-split" },
        { "t": 2.34, "type": "mark", "name": "split-view" },

        // Test Sync status bar popup
        { "t": 2.44, "type": "tap", "key": "btn-sync-status" },
        { "t": 2.58, "type": "mark", "name": "sync-modal" },
        { "t": 2.66, "type": "key", "name": "Escape" },

        // Test zoom controls (+ and -)
        { "t": 2.76, "type": "tap", "key": "btn-zoom-in" },
        { "t": 2.88, "type": "mark", "name": "zoomed-110" },
        { "t": 2.98, "type": "tap", "key": "btn-zoom-out" },

        // Open theme dropdown popover and capture snapshot in Preview mode
        { "t": 3.10, "type": "tap", "key": "btn-mode-preview" },
        { "t": 3.24, "type": "tap", "key": "btn-theme-dropdown" },
        { "t": 3.40, "type": "mark", "name": "popover-open" }
    ]);

    let (_out1, tree_path_1) = env.run_headless(
        "ui-refresh-1",
        &script_1,
        225,
        Some("mark:qs-from-sidebar,mark:plain-open,mark:after-paste-btn,mark:split-view,mark:sync-modal,mark:zoomed-110,mark:popover-open"),
        Some(&snap_popover),
    );

    assert!(has_key(
        &load_tree(&env.tree_at_file(&tree_path_1, 0)),
        "modal-quick-switcher"
    ));

    let plain_open = load_tree(&env.tree_at_file(&tree_path_1, 1));
    assert!(has_key(&plain_open, "btn-open-vault"));
    assert!(has_key(&plain_open, "btn-search-notes"));
    assert!(has_key(&plain_open, "formatting-toolbar"));
    assert!(
        !has_key(&plain_open, "tags-bar"),
        "untagged Note must hide tags-bar"
    );
    assert_eq!(
        find_by_key(&plain_open, "editor-breadcrumb")
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str()),
        Some("open-notes-spike-vault / plain.md"),
        "breadcrumb must include Vault name and .md extension"
    );

    let split_tree = load_tree(&env.tree_at_file(&tree_path_1, 3));
    assert!(
        has_key(&split_tree, "note-editor") && has_key(&split_tree, "note-preview"),
        "Split mode must render both note-editor and note-preview simultaneously"
    );
    assert!(has_key(&split_tree, "tags-bar"));
    assert!(has_key(&split_tree, "tag-chip-open-notes"));
    assert!(has_key(&split_tree, "tag-chip-spike"));
    assert!(has_key(&split_tree, "tag-chip-rust"));

    let sync_tree = load_tree(&env.tree_at_file(&tree_path_1, 4));
    assert!(has_key(&sync_tree, "modal-sync-coming-soon"));
    assert!(has_text(&sync_tree, "Sync — Under construction"));

    let zoomed_tree = load_tree(&env.tree_at_file(&tree_path_1, 5));
    assert_eq!(
        find_by_key(&zoomed_tree, "zoom-label")
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str()),
        Some("110%")
    );

    let popover_tree = load_tree(&env.tree_at_file(&tree_path_1, 6));
    assert!(has_key(&popover_tree, "theme-popover"));
    assert!(
        !has_key(&popover_tree, "formatting-toolbar"),
        "formatting toolbar must be hidden in Preview mode"
    );
    assert!(has_key(&popover_tree, "status-summary"));
    assert_valid_png(&snap_popover);

    // Check plain.md saved formatting + pasted image attachment
    let saved_plain = fs::read_to_string(vault_dir.join("plain.md")).expect("read plain.md");
    assert!(
        saved_plain.contains("**bold**"),
        "expected bold placeholder: {saved_plain:?}"
    );
    assert!(
        saved_plain.contains("- [ ]"),
        "expected checklist marker: {saved_plain:?}"
    );
    assert!(
        saved_plain.contains("pasted-image-"),
        "expected Paste Image attachment link: {saved_plain:?}"
    );
    assert!(vault_dir.join("custom-assets").is_dir());

    // Run 2: Switch to Dark theme in Split mode & capture snapshot
    let script_2 = json!([
        { "t": 0.25, "type": "tap", "key": "tree-row-welcome.md" },
        { "t": 0.40, "type": "tap", "key": "btn-mode-split" },
        { "t": 0.55, "type": "tap", "key": "btn-theme-dropdown" },
        { "t": 0.68, "type": "tap", "key": "theme-option-open-notes-dark" },
        { "t": 0.85, "type": "mark", "name": "dark-split" }
    ]);
    let (_out2, tree_path_2) = env.run_headless(
        "ui-refresh-2",
        &script_2,
        70,
        Some("mark:dark-split"),
        Some(&snap_split_dark),
    );
    let dark_split_tree = load_tree(&tree_path_2);
    assert!(has_key(&dark_split_tree, "note-editor") && has_key(&dark_split_tree, "note-preview"));
    assert_valid_png(&snap_split_dark);

    // Run 3: Open 2-column Settings modal, navigate tabs, check About v0.1.0,
    // pick Forest Sage + Slate Blue, toggle breadcrumbs off, capture Settings snapshot.
    let script_3 = json!([
        { "t": 0.25, "type": "tap", "key": "tree-row-welcome.md" },
        { "t": 0.42, "type": "tap", "key": "btn-settings" },
        { "t": 0.58, "type": "tap", "key": "settings-tab-about" },
        { "t": 0.72, "type": "mark", "name": "tab-about" },
        { "t": 0.80, "type": "tap", "key": "settings-tab-general" },
        { "t": 0.92, "type": "tap", "key": "settings-tab-editor" },
        { "t": 1.04, "type": "tap", "key": "settings-tab-markdown-keybindings" },
        { "t": 1.16, "type": "tap", "key": "settings-tab-plugins-core" },
        { "t": 1.28, "type": "tap", "key": "settings-tab-vaults-sync" },
        { "t": 1.44, "type": "tap", "key": "btn-settings-sync-status" },
        { "t": 1.60, "type": "mark", "name": "sync-from-settings" },
        { "t": 1.68, "type": "key", "name": "Escape" },

        { "t": 1.82, "type": "tap", "key": "btn-settings" },
        { "t": 1.98, "type": "tap", "key": "settings-tab-appearance" },
        { "t": 2.14, "type": "tap", "key": "theme-card-forest-sage" },
        { "t": 2.28, "type": "tap", "key": "accent-chip-slate-blue" },
        { "t": 2.42, "type": "tap", "key": "toggle-breadcrumbs" },
        { "t": 2.60, "type": "mark", "name": "settings-appearance" }
    ]);
    let (_out3, tree_path_3) = env.run_headless(
        "ui-refresh-3",
        &script_3,
        180,
        Some("mark:tab-about,mark:sync-from-settings,mark:settings-appearance"),
        Some(&snap_settings),
    );

    let about_tree = load_tree(&env.tree_at_file(&tree_path_3, 0));
    assert!(has_text(&about_tree, "open-notes v0.1.0"));

    let sync_from_settings = load_tree(&env.tree_at_file(&tree_path_3, 1));
    assert!(has_key(&sync_from_settings, "modal-sync-coming-soon"));

    let settings_tree = load_tree(&env.tree_at_file(&tree_path_3, 2));
    assert!(has_key(&settings_tree, "modal-settings"));
    assert!(
        !has_key(&settings_tree, "editor-breadcrumb"),
        "toggling breadcrumbs off must hide editor-breadcrumb"
    );
    assert_valid_png(&snap_settings);

    // Verify Forest Sage + Slate Blue + breadcrumbs off persisted in preferences.json
    let prefs_raw = fs::read_to_string(env.xdg_config_home.join("open-notes/preferences.json"))
        .expect("read preferences.json");
    assert!(
        prefs_raw.contains("\"themeId\": \"forest-sage\""),
        "{prefs_raw}"
    );
    assert!(
        prefs_raw.contains("\"accentColor\": \"slate-blue\""),
        "{prefs_raw}"
    );
    assert!(
        prefs_raw.contains("\"syncThemeWithOs\": false"),
        "{prefs_raw}"
    );
    assert!(
        prefs_raw.contains("\"showBreadcrumbs\": false"),
        "{prefs_raw}"
    );

    // Verify Vault config attachmentsFolder untouched
    let cfg_raw =
        fs::read_to_string(vault_dir.join(".open-notes/config.json")).expect("read config.json");
    assert!(cfg_raw.contains("\"attachmentsFolder\": \"custom-assets\""));

    // Run 4: Exercise Typography & Sizing dropdowns, OS sync toggle,
    // and Reset to Defaults restoring appearance without touching custom-assets.
    let script_4 = json!([
        { "t": 0.20, "type": "tap", "key": "btn-settings" },
        { "t": 0.34, "type": "tap", "key": "dropdown-font-family" },
        { "t": 0.46, "type": "mark", "name": "dd-open" },
        { "t": 0.54, "type": "tap", "key": "settings-header-title" },
        { "t": 0.66, "type": "mark", "name": "dd-dismissed" },
        { "t": 0.76, "type": "tap", "key": "toggle-sync-os" },
        { "t": 0.90, "type": "tap", "key": "dropdown-font-family" },
        { "t": 1.04, "type": "tap", "key": "opt-font-mono" },
        { "t": 1.18, "type": "tap", "key": "dropdown-font-size" },
        { "t": 1.32, "type": "tap", "key": "opt-font-size-16" },
        { "t": 1.46, "type": "tap", "key": "dropdown-interface-scale" },
        { "t": 1.60, "type": "tap", "key": "opt-scale-115" },
        { "t": 1.74, "type": "mark", "name": "before-reset" },
        { "t": 1.88, "type": "tap", "key": "btn-settings-reset" },
        { "t": 2.02, "type": "tap", "key": "btn-settings-done" },
        { "t": 2.18, "type": "mark", "name": "after-reset" }
    ]);
    let (_out4, tree_path_4) = env.run_headless(
        "ui-refresh-4",
        &script_4,
        155,
        Some("mark:dd-open,mark:dd-dismissed,mark:before-reset,mark:after-reset"),
        None,
    );
    let dd_open = load_tree(&env.tree_at_file(&tree_path_4, 0));
    assert!(has_key(&dd_open, "dropdown-font-family-menu"));
    let dd_dismissed = load_tree(&env.tree_at_file(&tree_path_4, 1));
    assert!(
        !has_key(&dd_dismissed, "dropdown-font-family-menu"),
        "clicking outside Settings dropdown must close it"
    );
    let before_reset = load_tree(&env.tree_at_file(&tree_path_4, 2));
    assert!(has_text(&before_reset, "System Monospace"));
    assert!(has_text(&before_reset, "16px"));
    assert!(has_text(&before_reset, "Spacious (115%)"));
    let after_reset = load_tree(&env.tree_at_file(&tree_path_4, 3));
    assert!(has_key(&after_reset, "editor-breadcrumb"));
    let prefs_after = fs::read_to_string(env.xdg_config_home.join("open-notes/preferences.json"))
        .expect("read reset preferences.json");
    assert!(prefs_after.contains("\"fontFamily\": \"inter\""));
    assert!(prefs_after.contains("\"fontSize\": 14"));
    assert!(prefs_after.contains("\"interfaceScale\": 100"));
    assert!(prefs_after.contains("\"syncThemeWithOs\": true"));
    let cfg_after =
        fs::read_to_string(vault_dir.join(".open-notes/config.json")).expect("read config.json");
    assert!(cfg_after.contains("\"attachmentsFolder\": \"custom-assets\""));
}
