mod common;

use std::fs;

use common::{
    assert_valid_png, has_key, load_tree, write_tiny_pdf, write_tiny_png, TestEnv, TINY_PDF,
    TINY_PNG,
};
use open_notes_core::vault::Vault;
use serde_json::json;

#[test]
fn vault_settings_and_attachments_picker_drop_clipboard_and_preview_snap() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("media-vault");
    let vault = Vault::create(&vault_dir).expect("create vault");
    vault
        .create_folder(None, "study")
        .expect("create study folder");
    let lesson = vault
        .create_note_in(Some("study"), "lesson")
        .expect("create lesson note");
    vault
        .write_note(&lesson.relative_path, "# Lesson\n\n")
        .expect("seed lesson");

    let diagram_png = env.path().join("diagram.png");
    let reference_pdf = env.path().join("reference.pdf");
    let dropped_png = env.path().join("dropped.png");
    let clipboard_png = env.path().join("pasted.png");
    write_tiny_png(&diagram_png);
    write_tiny_pdf(&reference_pdf);
    write_tiny_png(&dropped_png);
    write_tiny_png(&clipboard_png);

    let snap_path = env.path().join("attachments-preview.png");

    let script = json!([
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.22, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },

        // Open Settings -> Vaults & Sync tab and test invalid path rejection
        { "t": 0.40, "type": "tap", "key": "btn-settings" },
        { "t": 0.50, "type": "tap", "key": "settings-tab-vaults-sync" },
        { "t": 0.60, "type": "tap", "key": "input-attachments-folder" },
        { "t": 0.70, "type": "key", "name": "a", "cmd": true },
        { "t": 0.78, "type": "type", "text": "../outside" },
        { "t": 1.25, "type": "tap", "key": "btn-settings-save" },
        { "t": 1.40, "type": "mark", "name": "invalid-settings" },

        // Enter valid custom folder "assets/media" and save
        { "t": 1.46, "type": "tap", "key": "input-attachments-folder" },
        { "t": 1.54, "type": "key", "name": "a", "cmd": true },
        { "t": 1.62, "type": "type", "text": "assets/media" },
        { "t": 2.15, "type": "tap", "key": "btn-settings-save" },

        // Open study/lesson.md
        { "t": 2.28, "type": "tap", "key": "tree-row-study" },
        { "t": 2.40, "type": "tap", "key": "tree-row-study/lesson.md" },

        // Attach PNG + PDF via file picker
        { "t": 2.58, "type": "tap", "key": "btn-attach" },
        {
            "t": 2.70,
            "type": "file-dialog",
            "paths": [
                diagram_png.to_string_lossy(),
                reference_pdf.to_string_lossy()
            ]
        },

        // Attach PNG via drag-and-drop
        {
            "t": 2.90,
            "drop_files": {
                "key": "root",
                "paths": [dropped_png.to_string_lossy()]
            }
        },

        // Attach PNG via clipboard paste
        {
            "t": 3.08,
            "clipboard": {
                "png": clipboard_png.to_string_lossy()
            }
        },
        { "t": 3.18, "type": "tap", "key": "note-editor" },
        { "t": 3.28, "type": "key", "name": "v", "cmd": true },

        // Switch to Preview and capture software llvmpipe snapshot
        { "t": 3.48, "type": "key", "name": "e", "cmd": true },
        // Expand 'assets' folder to verify configured subfolder 'assets/media' is hidden
        { "t": 3.65, "type": "tap", "key": "tree-row-assets" },
        { "t": 3.78, "type": "mark", "name": "preview-ready" }
    ]);

    let (_out, tree_path) = env.run_headless(
        "attachments-settings",
        &script,
        245,
        Some("mark:invalid-settings,mark:preview-ready"),
        Some(&snap_path),
    );

    let invalid_tree = load_tree(&env.tree_at_file(&tree_path, 0));
    assert!(
        has_key(&invalid_tree, "settings-error"),
        "invalid attachmentsFolder '../outside' must show validation error"
    );

    let preview_tree = load_tree(&env.tree_at_file(&tree_path, 1));
    assert!(
        has_key(&preview_tree, "note-preview"),
        "Preview must render after toggling mode"
    );
    assert!(
        has_key(&preview_tree, "tree-row-assets"),
        "parent folder 'assets' remains visible per open-notes-core list_tree contract"
    );
    assert!(
        !has_key(&preview_tree, "tree-row-assets/media"),
        "configured attachments folder 'assets/media' must be hidden from FileTree"
    );

    // Verify config.json persisted attachmentsFolder
    let cfg_raw =
        fs::read_to_string(vault_dir.join(".open-notes/config.json")).expect("read config.json");
    assert!(cfg_raw.contains("\"attachmentsFolder\": \"assets/media\""));

    // Verify all 4 attachments exist byte-for-byte in assets/media/
    let media_dir = vault_dir.join("assets/media");
    assert!(media_dir.is_dir(), "assets/media directory must exist");
    let files: Vec<_> = fs::read_dir(&media_dir)
        .expect("read media dir")
        .map(|e| e.expect("entry").path())
        .collect();
    assert_eq!(
        files.len(),
        4,
        "expected 4 attachments (picker PNG + PDF + drop PNG + clipboard PNG), got {files:?}"
    );
    assert_eq!(fs::read(media_dir.join("diagram.png")).unwrap(), TINY_PNG);
    assert_eq!(fs::read(media_dir.join("reference.pdf")).unwrap(), TINY_PDF);
    assert_eq!(fs::read(media_dir.join("dropped.png")).unwrap(), TINY_PNG);

    let pasted_file = files
        .iter()
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("pasted-image-") && n.ends_with(".png"))
        })
        .expect("expected pasted-image-*.png in assets/media/");
    assert_eq!(fs::read(pasted_file).unwrap(), TINY_PNG);

    // Verify saved Markdown contains relative links/embeds.
    let saved_md = fs::read_to_string(vault_dir.join("study/lesson.md")).expect("read lesson.md");
    assert!(
        saved_md.contains("![diagram](../assets/media/diagram.png)"),
        "missing diagram embed: {saved_md:?}"
    );
    assert!(
        saved_md.contains("[reference.pdf](../assets/media/reference.pdf)"),
        "missing reference PDF link: {saved_md:?}"
    );
    assert!(
        saved_md.contains("dropped.png"),
        "missing dropped PNG link: {saved_md:?}"
    );
    assert!(
        saved_md.contains("pasted-image-"),
        "missing clipboard pasted PNG link: {saved_md:?}"
    );

    assert_valid_png(&snap_path);
}
