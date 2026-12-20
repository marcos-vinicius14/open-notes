mod common;

use std::fs;

use common::{has_key, load_tree, TestEnv};
use open_notes_core::vault::Vault;
use serde_json::json;

#[test]
fn notes_folders_vim_shortcuts_move_and_os_trash() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("notes-vault");
    Vault::create(&vault_dir).expect("create vault");

    // Seed recent vault via startup open through Welcome screen.
    let script = json!([
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.22, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },

        // Create root folder "projects"
        { "t": 0.40, "type": "tap", "key": "btn-new-folder" },
        { "t": 0.52, "type": "type", "text": "projects" },
        { "t": 0.90, "type": "key", "name": "Enter" },

        // Focus projects and press Vim 'A' to create nested folder "specs"
        { "t": 1.10, "type": "key", "name": "A", "shift": true },
        { "t": 1.22, "type": "type", "text": "specs" },
        { "t": 1.50, "type": "key", "name": "Enter" },

        // Focus specs and press Vim 'a' to create note "roadmap"
        { "t": 1.70, "type": "key", "name": "a" },
        { "t": 1.82, "type": "type", "text": "roadmap" },
        { "t": 2.20, "type": "key", "name": "Enter" },

        // Type in editor and wait > 0.5s for debounced autosave
        { "t": 2.40, "type": "type", "text": "# Roadmap" },
        { "t": 2.85, "type": "key", "name": "Enter" },
        { "t": 2.95, "type": "type", "text": "Initial line" },
        { "t": 4.10, "type": "mark", "name": "after-autosave" },

        // Type more and trigger manual save with Cmd/Ctrl+S
        { "t": 4.15, "type": "key", "name": "Enter" },
        { "t": 4.25, "type": "type", "text": "Saved now" },
        { "t": 4.70, "type": "key", "name": "s", "cmd": true },

        // Rename open note roadmap -> plan via Vim 'r'
        { "t": 4.90, "type": "tap", "key": "tree-row-projects/specs/roadmap.md" },
        { "t": 5.05, "type": "key", "name": "r" },
        { "t": 5.18, "type": "key", "name": "a", "cmd": true },
        { "t": 5.26, "type": "type", "text": "plan" },
        { "t": 5.55, "type": "key", "name": "Enter" },

        // Rename ancestor folder projects -> work via Vim 'r'
        { "t": 5.75, "type": "tap", "key": "tree-row-projects" },
        { "t": 5.90, "type": "key", "name": "r" },
        { "t": 6.02, "type": "key", "name": "a", "cmd": true },
        { "t": 6.10, "type": "type", "text": "work" },
        { "t": 6.40, "type": "key", "name": "Enter" },

        // Vim 'h' collapses work, 'l' expands it again
        { "t": 6.60, "type": "key", "name": "h" },
        { "t": 6.75, "type": "mark", "name": "collapsed" },
        { "t": 6.80, "type": "key", "name": "l" },
        { "t": 6.95, "type": "mark", "name": "expanded" },

        // Move modal on "work" must exclude descendant "work/specs"
        { "t": 7.00, "type": "key", "name": "m" },
        { "t": 7.15, "type": "mark", "name": "move-work-modal" },
        { "t": 7.20, "type": "key", "name": "Escape" },

        // Move "work/specs/plan.md" to Vault root
        { "t": 7.35, "type": "tap", "key": "tree-row-work/specs/plan.md" },
        { "t": 7.48, "type": "key", "name": "m" },
        { "t": 7.62, "type": "tap", "key": "move-dest-root" },
        { "t": 7.72, "type": "tap", "key": "btn-move-confirm" },

        // Delete root "plan.md" to isolated OS Trash
        { "t": 7.90, "type": "tap", "key": "tree-row-plan.md" },
        { "t": 8.02, "type": "key", "name": "d" },
        { "t": 8.15, "type": "tap", "key": "btn-delete-trash" },
        { "t": 8.35, "type": "mark", "name": "after-delete" }
    ]);

    let (_out, tree_path) = env.run_headless(
        "notes-and-folders",
        &script,
        525,
        Some("mark:collapsed,mark:expanded,mark:move-work-modal,mark:after-delete"),
        None,
    );

    let collapsed_tree = load_tree(&env.tree_at_file(&tree_path, 0));
    assert!(has_key(&collapsed_tree, "tree-row-work"));
    assert!(
        !has_key(&collapsed_tree, "tree-row-work/specs"),
        "Vim 'h' must collapse folder and hide children"
    );

    let expanded_tree = load_tree(&env.tree_at_file(&tree_path, 1));
    assert!(
        has_key(&expanded_tree, "tree-row-work/specs"),
        "Vim 'l' must expand folder and reveal children"
    );

    let move_modal_tree = load_tree(&env.tree_at_file(&tree_path, 2));
    assert!(has_key(&move_modal_tree, "modal-move-entry"));
    assert!(
        !has_key(&move_modal_tree, "move-dest-work/specs"),
        "Move modal must exclude descendant folder work/specs"
    );

    let final_tree = load_tree(&env.tree_at_file(&tree_path, 3));
    assert!(
        !has_key(&final_tree, "note-editor"),
        "deleting active Note must close editor"
    );
    assert!(
        !has_key(&final_tree, "tree-row-plan.md"),
        "deleted Note must disappear from tree"
    );

    // Verify filesystem state on disk.
    assert!(vault_dir.join("work/specs").is_dir());
    assert!(!vault_dir.join("projects").exists());
    assert!(!vault_dir.join("work/specs/roadmap.md").exists());
    assert!(!vault_dir.join("work/specs/plan.md").exists());
    assert!(!vault_dir.join("plan.md").exists());

    // Verify real FreeDesktop Trash contains plan.md with both autosaved & manually saved lines.
    let trash_files_dir = env.xdg_data_home.join("Trash/files");
    assert!(
        trash_files_dir.is_dir(),
        "isolated OS Trash directory must exist at {}",
        trash_files_dir.display()
    );
    let trashed: Vec<_> = fs::read_dir(&trash_files_dir)
        .expect("read trash files")
        .map(|e| e.expect("dir entry").path())
        .collect();
    assert_eq!(trashed.len(), 1, "expected 1 trashed file");
    let trashed_content = fs::read_to_string(&trashed[0]).expect("read trashed note");
    assert!(
        trashed_content.contains("Initial line"),
        "debounced autosave must have persisted 'Initial line': {trashed_content:?}"
    );
    assert!(
        trashed_content.contains("Saved now"),
        "manual Ctrl/Cmd+S must have persisted 'Saved now': {trashed_content:?}"
    );
}
