use std::fs;
use std::path::Path;

use open_notes_core::error::{CoreError, ErrorPayload};
use open_notes_core::recent::RecentVaultsStore;
use open_notes_core::vault::{TreeEntry, Vault};
use tempfile::TempDir;

#[test]
fn create_vault_initializes_open_notes_layout_and_returns_info() {
    let dir = TempDir::new().unwrap();
    let vault_path = dir.path().join("My Notes");

    let vault = Vault::create(&vault_path).unwrap();

    assert!(vault_path.is_dir());
    assert!(vault_path.join(".open-notes").is_dir());
    assert!(vault_path.join(".open-notes/local").is_dir());
    assert_eq!(
        fs::read_to_string(vault_path.join(".open-notes/.gitignore")).unwrap(),
        "local/\n"
    );

    let config_raw = fs::read_to_string(vault_path.join(".open-notes/config.json")).unwrap();
    let config_json: serde_json::Value = serde_json::from_str(&config_raw).unwrap();
    assert_eq!(config_json["schemaVersion"], 1);

    let info = vault.info();
    assert_eq!(info.name, "My Notes");
    assert_eq!(
        Path::new(&info.path),
        fs::canonicalize(&vault_path).unwrap().as_path()
    );
    assert_eq!(
        vault.root(),
        fs::canonicalize(&vault_path).unwrap().as_path()
    );
}

#[test]
fn open_existing_folder_leaves_notes_byte_identical_and_preserves_unknown_config_keys() {
    let dir = TempDir::new().unwrap();
    let note_bytes = b"# Existing\r\n\r\nKeep exact bytes!\r\n";
    let note_path = dir.path().join("existing.md");
    fs::write(&note_path, note_bytes).unwrap();

    fs::create_dir_all(dir.path().join(".open-notes")).unwrap();
    let original_config =
        "{\n  \"schemaVersion\": 1,\n  \"futureFlag\": true,\n  \"plugins\": [\"daily\"]\n}\n";
    fs::write(dir.path().join(".open-notes/config.json"), original_config).unwrap();
    fs::write(
        dir.path().join(".open-notes/.gitignore"),
        "local/\n# custom entry\n",
    )
    .unwrap();

    let _vault = Vault::open(dir.path()).unwrap();

    assert_eq!(fs::read(&note_path).unwrap(), note_bytes);
    assert_eq!(
        fs::read_to_string(dir.path().join(".open-notes/.gitignore")).unwrap(),
        "local/\n# custom entry\n"
    );
    let config_json: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dir.path().join(".open-notes/config.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(config_json["schemaVersion"], 1);
    assert_eq!(config_json["futureFlag"], true);
    assert_eq!(config_json["plugins"], serde_json::json!(["daily"]));
}

#[test]
fn open_and_create_report_typed_errors_and_error_payload_codes() {
    let dir = TempDir::new().unwrap();

    let missing = dir.path().join("does-not-exist");
    let err = Vault::open(&missing).unwrap_err();
    assert!(matches!(err, CoreError::VaultNotFound(_)));
    assert_eq!(ErrorPayload::from(&err).code, "VAULT_NOT_FOUND");

    let file_path = dir.path().join("plain.txt");
    fs::write(&file_path, "not a dir").unwrap();

    let err_open = Vault::open(&file_path).unwrap_err();
    assert!(matches!(err_open, CoreError::NotADirectory(_)));
    assert_eq!(ErrorPayload::from(&err_open).code, "NOT_A_DIRECTORY");

    let err_create = Vault::create(&file_path).unwrap_err();
    assert!(matches!(err_create, CoreError::NotADirectory(_)));
    assert_eq!(ErrorPayload::from(&err_create).code, "NOT_A_DIRECTORY");

    let corrupt_dir = dir.path().join("corrupt");
    fs::create_dir_all(corrupt_dir.join(".open-notes")).unwrap();
    fs::write(corrupt_dir.join(".open-notes/config.json"), "{ not json").unwrap();

    let err_corrupt = Vault::open(&corrupt_dir).unwrap_err();
    assert!(matches!(err_corrupt, CoreError::ConfigCorrupted { .. }));
    assert_eq!(ErrorPayload::from(&err_corrupt).code, "CONFIG_CORRUPTED");
}

#[test]
fn list_tree_skips_dotfiles_filters_markdown_and_sorts_folders_before_notes() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(root.join(".DS_Store"), "junk").unwrap();
    fs::write(root.join(".hidden.md"), "# Hidden").unwrap();
    fs::write(root.join("image.png"), [0u8, 1, 2]).unwrap();

    fs::create_dir_all(root.join("zeta")).unwrap();
    fs::create_dir_all(root.join("Alpha")).unwrap();
    fs::write(root.join("Alpha/sub.MD"), "# Sub").unwrap();
    fs::write(root.join("Alpha/readme.txt"), "ignore me").unwrap();

    fs::write(root.join("beta.md"), "# Beta").unwrap();
    fs::write(root.join("Apple.md"), "# Apple").unwrap();
    fs::write(root.join("apple.md"), "# apple").unwrap();

    let vault = Vault::open(root).unwrap();
    let tree = vault.list_tree().unwrap();

    assert_eq!(
        tree,
        vec![
            TreeEntry::Folder {
                name: "Alpha".to_string(),
                relative_path: "Alpha".to_string(),
                children: vec![TreeEntry::Note {
                    name: "sub".to_string(),
                    relative_path: "Alpha/sub.MD".to_string(),
                }],
            },
            TreeEntry::Folder {
                name: "zeta".to_string(),
                relative_path: "zeta".to_string(),
                children: vec![],
            },
            TreeEntry::Note {
                name: "Apple".to_string(),
                relative_path: "Apple.md".to_string(),
            },
            TreeEntry::Note {
                name: "apple".to_string(),
                relative_path: "apple.md".to_string(),
            },
            TreeEntry::Note {
                name: "beta".to_string(),
                relative_path: "beta.md".to_string(),
            },
        ]
    );

    let json = serde_json::to_value(&tree[0]).unwrap();
    assert_eq!(json["kind"], "folder");
    assert_eq!(json["relativePath"], "Alpha");
    assert_eq!(json["children"][0]["kind"], "note");
    assert_eq!(json["children"][0]["relativePath"], "Alpha/sub.MD");
}

#[cfg(unix)]
#[test]
fn list_tree_skips_symlinks_escaping_vault_root() {
    use std::os::unix::fs::symlink;

    let outside = TempDir::new().unwrap();
    let secret = outside.path().join("secret.md");
    fs::write(&secret, "# Secret").unwrap();
    let outside_dir = outside.path().join("outside_folder");
    fs::create_dir_all(&outside_dir).unwrap();
    fs::write(outside_dir.join("leak.md"), "# Leak").unwrap();

    let vault_dir = TempDir::new().unwrap();
    fs::write(vault_dir.path().join("safe.md"), "# Safe").unwrap();
    symlink(&secret, vault_dir.path().join("escape.md")).unwrap();
    symlink(&outside_dir, vault_dir.path().join("escape_dir")).unwrap();

    let vault = Vault::open(vault_dir.path()).unwrap();
    let tree = vault.list_tree().unwrap();

    assert_eq!(
        tree,
        vec![TreeEntry::Note {
            name: "safe".to_string(),
            relative_path: "safe.md".to_string(),
        }]
    );
}

#[test]
fn read_and_write_note_preserve_exact_lf_and_crlf_bytes() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("journal")).unwrap();

    let lf_content = "# LF Note\n\n- [ ] task one\n- [x] task two\n";
    let crlf_content = "# CRLF Note\r\n\r\nLine two\r\nLine three\r\n";

    fs::write(dir.path().join("lf.md"), lf_content.as_bytes()).unwrap();
    fs::write(dir.path().join("journal/crlf.md"), crlf_content.as_bytes()).unwrap();

    let vault = Vault::open(dir.path()).unwrap();

    let lf_doc = vault.read_note("lf.md").unwrap();
    assert_eq!(lf_doc.relative_path, "lf.md");
    assert_eq!(lf_doc.name, "lf");
    assert_eq!(lf_doc.content, lf_content);

    let crlf_doc = vault.read_note("journal/crlf.md").unwrap();
    assert_eq!(crlf_doc.relative_path, "journal/crlf.md");
    assert_eq!(crlf_doc.name, "crlf");
    assert_eq!(crlf_doc.content, crlf_content);

    vault.write_note("lf.md", &lf_doc.content).unwrap();
    vault
        .write_note("journal/crlf.md", &crlf_doc.content)
        .unwrap();

    assert_eq!(
        fs::read(dir.path().join("lf.md")).unwrap(),
        lf_content.as_bytes()
    );
    assert_eq!(
        fs::read(dir.path().join("journal/crlf.md")).unwrap(),
        crlf_content.as_bytes()
    );
}

#[test]
fn read_and_write_note_reject_traversal_invalid_paths_missing_and_invalid_utf8() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("bad-utf8.md"), [0xff, 0xfe, 0x00]).unwrap();
    let vault = Vault::open(dir.path()).unwrap();

    for bad_path in [
        "",
        "../secret.md",
        "sub/../../secret.md",
        "/abs/path.md",
        "folder\\note.md",
        "plain.txt",
        ".md",
    ] {
        let read_err = vault.read_note(bad_path).unwrap_err();
        assert!(
            matches!(read_err, CoreError::InvalidPath(_)),
            "expected InvalidPath on read for {bad_path:?}, got {read_err:?}"
        );
        let write_err = vault.write_note(bad_path, "content").unwrap_err();
        assert!(
            matches!(write_err, CoreError::InvalidPath(_)),
            "expected InvalidPath on write for {bad_path:?}, got {write_err:?}"
        );
    }

    let missing_err = vault.read_note("missing.md").unwrap_err();
    assert!(matches!(missing_err, CoreError::NoteNotFound(_)));
    assert_eq!(ErrorPayload::from(&missing_err).code, "NOTE_NOT_FOUND");

    let utf8_err = vault.read_note("bad-utf8.md").unwrap_err();
    assert!(matches!(utf8_err, CoreError::InvalidUtf8(_)));
    assert_eq!(ErrorPayload::from(&utf8_err).code, "INVALID_UTF8");
}

#[cfg(unix)]
#[test]
fn read_and_write_note_reject_symlinks_escaping_vault_root() {
    use std::os::unix::fs::symlink;

    let outside = TempDir::new().unwrap();
    let secret = outside.path().join("secret.md");
    fs::write(&secret, "# Secret").unwrap();

    let vault_dir = TempDir::new().unwrap();
    symlink(&secret, vault_dir.path().join("escape.md")).unwrap();

    let vault = Vault::open(vault_dir.path()).unwrap();

    let read_err = vault.read_note("escape.md").unwrap_err();
    assert!(matches!(read_err, CoreError::InvalidPath(_)));

    let write_err = vault.write_note("escape.md", "overwrite").unwrap_err();
    assert!(matches!(write_err, CoreError::InvalidPath(_)));
    assert_eq!(fs::read_to_string(&secret).unwrap(), "# Secret");
}

#[test]
fn create_note_validates_names_appends_extension_and_rejects_duplicates() {
    let dir = TempDir::new().unwrap();
    let vault = Vault::create(dir.path()).unwrap();

    let created = vault.create_note("  Daily Log  ").unwrap();
    assert_eq!(created.name, "Daily Log");
    assert_eq!(created.relative_path, "Daily Log.md");
    assert_eq!(created.content, "");
    assert_eq!(fs::read(dir.path().join("Daily Log.md")).unwrap(), b"");

    let with_ext = vault.create_note("Ideas.MD").unwrap();
    assert_eq!(with_ext.name, "Ideas");
    assert_eq!(with_ext.relative_path, "Ideas.MD");
    assert!(dir.path().join("Ideas.MD").is_file());

    let dup_err = vault.create_note("Daily Log").unwrap_err();
    assert!(matches!(dup_err, CoreError::NoteAlreadyExists(_)));
    assert_eq!(ErrorPayload::from(&dup_err).code, "NOTE_ALREADY_EXISTS");

    for bad_name in [
        "",
        "   ",
        ".hidden",
        ".md",
        "sub/note",
        "sub\\note",
        "bad:name",
        "bad*name",
        "bad?name",
        "bad\"name",
        "bad<name",
        "bad>name",
        "bad|name",
        "line\nbreak",
    ] {
        let err = vault.create_note(bad_name).unwrap_err();
        assert!(
            matches!(err, CoreError::InvalidNoteName(_)),
            "expected InvalidNoteName for {bad_name:?}, got {err:?}"
        );
        assert_eq!(ErrorPayload::from(&err).code, "INVALID_NOTE_NAME");
    }
}

#[test]
fn handles_multibyte_utf8_filenames_without_panicking() {
    let dir = TempDir::new().unwrap();
    // Non-Markdown files whose byte length minus 3 lands inside a multi-byte UTF-8 character.
    fs::write(dir.path().join("éé"), "binary-ish").unwrap();
    fs::write(dir.path().join("a😀"), "emoji").unwrap();
    fs::write(dir.path().join("a日本語"), "cjk").unwrap();
    fs::write(dir.path().join("Café.md"), "# Café\n").unwrap();

    let vault = Vault::open(dir.path()).unwrap();
    let created = vault.create_note("éé").unwrap();
    assert_eq!(created.name, "éé");
    assert_eq!(created.relative_path, "éé.md");

    let tree = vault.list_tree().unwrap();
    let names: Vec<&str> = tree
        .iter()
        .map(|entry| match entry {
            TreeEntry::Folder { name, .. } | TreeEntry::Note { name, .. } => name.as_str(),
        })
        .collect();
    assert_eq!(names, vec!["Café", "éé"]);
}

#[test]
fn recent_vaults_store_persists_deduplicates_detects_missing_and_removes() {
    let base = TempDir::new().unwrap();
    let store_path = base.path().join("config/recent_vaults.json");
    let store = RecentVaultsStore::new(store_path.clone());

    assert_eq!(store.list().unwrap(), vec![]);
    assert_eq!(store.last_existing().unwrap(), None);

    let v1 = base.path().join("VaultOne");
    let v2 = base.path().join("VaultTwo");
    fs::create_dir_all(&v1).unwrap();
    fs::create_dir_all(&v2).unwrap();

    let after_v1 = store.record_open(&v1).unwrap();
    assert_eq!(after_v1.len(), 1);
    assert_eq!(after_v1[0].name, "VaultOne");
    assert!(after_v1[0].exists);

    let after_v2 = store.record_open(&v2).unwrap();
    assert_eq!(after_v2.len(), 2);
    assert_eq!(after_v2[0].name, "VaultTwo");
    assert_eq!(after_v2[1].name, "VaultOne");

    // Re-opening v1 moves it to the front without creating a duplicate.
    let after_reopen = store.record_open(&v1).unwrap();
    assert_eq!(after_reopen.len(), 2);
    assert_eq!(after_reopen[0].name, "VaultOne");
    assert_eq!(after_reopen[1].name, "VaultTwo");

    // Persisted JSON uses schemaVersion: 1 and does not persist `exists`.
    let raw_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&store_path).unwrap()).unwrap();
    assert_eq!(raw_json["schemaVersion"], 1);
    assert!(raw_json["vaults"][0].get("exists").is_none());

    // Deleting v1 marks it exists: false and makes last_existing fall back to v2.
    fs::remove_dir_all(&v1).unwrap();
    let listed = store.list().unwrap();
    assert_eq!(listed[0].name, "VaultOne");
    assert!(!listed[0].exists);
    assert_eq!(listed[1].name, "VaultTwo");
    assert!(listed[1].exists);
    assert_eq!(
        store.last_existing().unwrap(),
        Some(fs::canonicalize(&v2).unwrap())
    );

    // Removing v1 persists removal.
    let after_remove = store.remove(&v1).unwrap();
    assert_eq!(after_remove.len(), 1);
    assert_eq!(after_remove[0].name, "VaultTwo");
}

#[test]
fn recent_vaults_store_caps_entries_at_twenty() {
    let base = TempDir::new().unwrap();
    let store = RecentVaultsStore::new(base.path().join("recent.json"));

    for i in 0..25 {
        let dir = base.path().join(format!("vault-{i:02}"));
        fs::create_dir_all(&dir).unwrap();
        store.record_open(&dir).unwrap();
    }

    let list = store.list().unwrap();
    assert_eq!(list.len(), 20);
    assert_eq!(list[0].name, "vault-24");
    assert_eq!(list[19].name, "vault-05");
}
