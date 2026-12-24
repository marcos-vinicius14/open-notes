mod common;

use std::fs;

use common::{find_by_key, has_key, has_text, load_tree, TestEnv};
use open_notes_core::vault::Vault;
use serde_json::json;

#[test]
fn vault_lifecycle_create_open_switch_and_auto_reopen() {
    let env = TestEnv::new();

    // Prepare an empty folder to initialize as a new Vault.
    let new_vault_dir = env.path().join("created-vault");
    fs::create_dir_all(&new_vault_dir).expect("create new vault dir");

    // Prepare an existing Vault with a Note and subfolder.
    let existing_vault_dir = env.path().join("existing-vault");
    let existing = Vault::create(&existing_vault_dir).expect("seed existing vault");
    let index_content = "# Existing Index\n\nKeep these **exact** bytes.\n";
    let index_note = existing.create_note("index").expect("create index note");
    existing
        .write_note(&index_note.relative_path, index_content)
        .expect("write index");
    existing
        .create_folder(None, "guides")
        .expect("create guides folder");

    let script = json!([
        { "t": 0.05, "type": "mark", "name": "welcome" },
        { "t": 0.14, "type": "tap", "key": "btn-welcome-create-vault" },
        { "t": 0.30, "type": "file-dialog", "paths": [new_vault_dir.to_string_lossy()] },
        { "t": 0.48, "type": "mark", "name": "created" },
        { "t": 0.56, "type": "tap", "key": "btn-vault-switcher" },
        { "t": 0.72, "type": "tap", "key": "switcher-open-vault" },
        { "t": 0.88, "type": "file-dialog", "paths": [existing_vault_dir.to_string_lossy()] },
        { "t": 1.06, "type": "mark", "name": "opened-existing" },
        { "t": 1.14, "type": "tap", "key": "btn-vault-switcher" },
        { "t": 1.30, "type": "tap", "key": "switcher-recent-1" },
        { "t": 1.48, "type": "mark", "name": "switched-back" },
        { "t": 1.56, "type": "tap", "key": "btn-vault-switcher" },
        { "t": 1.72, "type": "tap", "key": "switcher-recent-1" },
        { "t": 1.90, "type": "mark", "name": "switched-existing" }
    ]);

    let (_out, tree_path) = env.run_headless(
        "lifecycle-1",
        &script,
        130,
        Some("mark:welcome,mark:created,mark:opened-existing,mark:switched-back,mark:switched-existing"),
        None,
    );

    let welcome_tree = load_tree(&env.tree_at_file(&tree_path, 0));
    assert!(has_key(&welcome_tree, "welcome-screen"));
    assert!(has_text(&welcome_tree, "Open Notes"));

    let created_tree = load_tree(&env.tree_at_file(&tree_path, 1));
    assert!(has_text(&created_tree, "created-vault"));
    assert!(
        new_vault_dir.join(".open-notes/config.json").is_file(),
        "creating a Vault must initialize .open-notes/config.json"
    );

    let opened_tree = load_tree(&env.tree_at_file(&tree_path, 2));
    assert!(has_text(&opened_tree, "existing-vault"));
    assert!(has_key(&opened_tree, "tree-row-guides"));
    assert!(has_key(&opened_tree, "tree-row-index.md"));
    assert_eq!(
        fs::read_to_string(existing_vault_dir.join("index.md")).expect("read index"),
        index_content,
        "opening an existing Vault must preserve Note bytes"
    );

    let back_tree = load_tree(&env.tree_at_file(&tree_path, 3));
    let active_back = find_by_key(&back_tree, "active-vault-name")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str());
    assert_eq!(active_back, Some("created-vault"));

    let final_tree = load_tree(&env.tree_at_file(&tree_path, 4));
    let active_final = find_by_key(&final_tree, "active-vault-name")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str());
    assert_eq!(active_final, Some("existing-vault"));

    // Run 2: Simulate app restart using the same isolated XDG_CONFIG_HOME.
    let restart_script = json!([
        { "t": 0.15, "type": "mark", "name": "restarted" }
    ]);
    let (_out2, restart_tree_path) =
        env.run_headless("lifecycle-restart", &restart_script, 25, None, None);
    let restart_tree = load_tree(&restart_tree_path);
    assert!(has_key(&restart_tree, "app-shell"));
    assert_eq!(
        find_by_key(&restart_tree, "active-vault-name")
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str()),
        Some("existing-vault"),
        "app restart must auto-reopen the last active Vault"
    );
    assert!(has_key(&restart_tree, "tree-row-index.md"));
}
