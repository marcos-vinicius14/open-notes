mod common;

use std::fs;

use common::{find_by_key, has_key, has_text, load_tree, TestEnv};
use open_notes_core::vault::Vault;
use serde_json::json;

#[test]
fn editor_modes_task_toggle_shortcuts_and_theme_persistence() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("editor-vault");
    let vault = Vault::create(&vault_dir).expect("create vault");
    let sample = vault.create_note("sample").expect("create sample");
    vault
        .write_note(&sample.relative_path, "# Sample\n\n- [ ] Task one\n\n")
        .expect("seed sample");

    let script = json!([
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.22, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },
        { "t": 0.25, "type": "tap", "key": "tree-row-sample.md" },
        { "t": 0.38, "type": "mark", "name": "live-initial" },

        // Click task checkbox directly in Live Preview and verify it persists to disk
        { "t": 0.48, "type": "tap", "key": "live-checkbox-0" },
        { "t": 0.62, "type": "mark", "name": "task-toggled" },

        // Toggle Live Preview -> Source Mode via Cmd/Ctrl+E
        { "t": 0.70, "type": "key", "name": "e", "cmd": true },
        { "t": 0.85, "type": "mark", "name": "source-mode" },

        // Toggle back to Live Preview via Cmd/Ctrl+E
        { "t": 0.92, "type": "key", "name": "e", "cmd": true },
        { "t": 1.06, "type": "mark", "name": "back-to-live" },

        // Typing unmodified Vim/help characters inside the editor must not trigger shortcuts
        { "t": 1.12, "type": "tap", "key": "note-editor" },
        { "t": 1.22, "type": "type", "text": "jkd?" },
        { "t": 1.50, "type": "key", "name": "s", "cmd": true },
        { "t": 1.65, "type": "mark", "name": "after-typing" },

        // Collapse and expand sidebar with Cmd/Ctrl+\
        { "t": 1.72, "type": "key", "name": "\\", "cmd": true },
        { "t": 1.90, "type": "mark", "name": "sidebar-hidden" },
        { "t": 1.96, "type": "key", "name": "\\", "cmd": true },
        { "t": 2.14, "type": "mark", "name": "sidebar-shown" },

        // Select Open Notes (Default) from Theme dropdown popover and persist to preferences.json
        { "t": 2.20, "type": "tap", "key": "btn-theme-dropdown" },
        { "t": 2.30, "type": "tap", "key": "theme-option-open-notes-default" },
        { "t": 2.42, "type": "mark", "name": "theme-light" },

        // Focus tree item and press '?' to open Keyboard Shortcuts modal, then Escape
        { "t": 2.50, "type": "tap", "key": "tree-row-sample.md" },
        { "t": 2.62, "type": "key", "name": "?" },
        { "t": 2.78, "type": "mark", "name": "shortcuts-open" },
        { "t": 2.84, "type": "key", "name": "Escape" },
        { "t": 3.04, "type": "mark", "name": "shortcuts-closed" }
    ]);

    let (_out, tree_path) = env.run_headless(
        "editor-shortcuts",
        &script,
        200,
        Some("mark:live-initial,mark:source-mode,mark:back-to-live,mark:after-typing,mark:sidebar-hidden,mark:sidebar-shown,mark:theme-light,mark:shortcuts-open,mark:shortcuts-closed"),
        None,
    );

    let live_initial = load_tree(&env.tree_at_file(&tree_path, 0));
    assert!(has_key(&live_initial, "note-editor"));
    assert!(!has_key(&live_initial, "btn-source-mode-badge"));
    assert!(!has_key(&live_initial, "btn-mode-preview"));

    let source_mode = load_tree(&env.tree_at_file(&tree_path, 1));
    assert!(has_key(&source_mode, "note-editor"));
    assert!(has_key(&source_mode, "btn-source-mode-badge"));

    let back_to_live = load_tree(&env.tree_at_file(&tree_path, 2));
    assert!(has_key(&back_to_live, "note-editor"));
    assert!(!has_key(&back_to_live, "btn-source-mode-badge"));

    let after_typing = load_tree(&env.tree_at_file(&tree_path, 3));
    assert!(
        !has_key(&after_typing, "modal-shortcuts-help"),
        "typing '?' inside editor must not open shortcuts modal"
    );
    assert!(
        !has_key(&after_typing, "modal-delete-confirm"),
        "typing 'd' inside editor must not open delete modal"
    );

    assert!(!has_key(
        &load_tree(&env.tree_at_file(&tree_path, 4)),
        "vault-sidebar"
    ));
    assert!(has_key(
        &load_tree(&env.tree_at_file(&tree_path, 5)),
        "vault-sidebar"
    ));

    let theme_tree = load_tree(&env.tree_at_file(&tree_path, 6));
    assert!(has_text(&theme_tree, "Default Theme"));

    let shortcuts_open = load_tree(&env.tree_at_file(&tree_path, 7));
    assert!(has_key(&shortcuts_open, "modal-shortcuts-help"));
    assert!(has_text(&shortcuts_open, "Keyboard Shortcuts"));
    assert!(has_text(
        &shortcuts_open,
        "Toggle Live Preview / Source Mode"
    ));

    let shortcuts_closed = load_tree(&env.tree_at_file(&tree_path, 8));
    assert!(!has_key(&shortcuts_closed, "modal-shortcuts-help"));

    // Verify saved Markdown contains toggled task checkbox and literal "jkd?"
    let saved = fs::read_to_string(vault_dir.join("sample.md")).expect("read sample.md");
    assert!(
        saved.contains("- [x] Task one"),
        "clicking Live Preview checkbox must persist '- [x] Task one' to disk: {saved:?}"
    );
    assert!(
        saved.contains("jkd?"),
        "expected literal 'jkd?' in note: {saved:?}"
    );

    // Verify theme persisted in $XDG_CONFIG_HOME/open-notes/preferences.json across restart.
    let prefs_path = env.xdg_config_home.join("open-notes/preferences.json");
    let prefs_raw = fs::read_to_string(&prefs_path).expect("read preferences.json");
    assert!(prefs_raw.contains("\"theme\": \"light\""));
    assert!(prefs_raw.contains("\"themeId\": \"open-notes-default\""));
    assert!(prefs_raw.contains("\"syncThemeWithOs\": false"));

    let restart_script = json!([{ "t": 0.10, "type": "mark", "name": "restarted" }]);
    let (_out2, restart_tree_path) =
        env.run_headless("theme-restart", &restart_script, 20, None, None);
    let restart_tree = load_tree(&restart_tree_path);
    assert_eq!(
        find_by_key(&restart_tree, "btn-theme-dropdown")
            .and_then(|v| v.get("label"))
            .and_then(|v| v.as_str()),
        Some("Theme: Default Theme"),
        "theme preference must persist across restart"
    );
}
