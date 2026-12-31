use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use open_notes_core::error::CoreError;
use open_notes_core::index::{is_protected_path, VaultIndex, INDEX_FILE, INDEX_SCHEMA_VERSION};
use open_notes_core::vault::{validate_protected_paths, Vault, VaultConfig};
use rusqlite::Connection;
use tempfile::TempDir;

fn write_file(path: &Path, content: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(path, content).expect("write file");
}

#[test]
fn initial_scan_indexes_plain_notes_and_reports_stats() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    vault.create_note("alpha").expect("create alpha");
    vault
        .write_note("alpha.md", "# Alpha\n\nLocal first architecture.")
        .expect("write alpha");
    vault.create_folder(None, "docs").expect("create docs");
    vault
        .create_note_in(Some("docs"), "roadmap")
        .expect("create roadmap");
    vault
        .write_note("docs/roadmap.md", "# Roadmap\n\nNext milestone.")
        .expect("write roadmap");

    let mut index = VaultIndex::open(&vault).expect("open index");
    let stats = index.scan(&vault).expect("initial scan");

    assert_eq!(stats.indexed, 2);
    assert_eq!(stats.updated, 0);
    assert_eq!(stats.removed, 0);
    assert_eq!(stats.skipped, 0);
    assert_eq!(stats.total, 2);
    assert!(VaultIndex::index_path(&vault).is_file());
    assert!(VaultIndex::index_path(&vault)
        .to_string_lossy()
        .ends_with(&format!(".open-notes/local/{INDEX_FILE}")));
}

#[test]
fn incremental_scan_skips_unchanged_verifies_hash_on_mtime_change_updates_and_prunes() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    write_file(&tmp.path().join("keep.md"), b"Unchanged content");
    write_file(&tmp.path().join("edit.md"), b"Original body");
    write_file(&tmp.path().join("gone.md"), b"Temporary note");

    let mut index = VaultIndex::open(&vault).expect("open index");
    let first = index.scan(&vault).expect("first scan");
    assert_eq!(first.indexed, 3);
    assert_eq!(first.total, 3);

    // Second scan with no changes skips everything.
    let second = index.scan(&vault).expect("second scan");
    assert_eq!(second.indexed, 0);
    assert_eq!(second.updated, 0);
    assert_eq!(second.removed, 0);
    assert_eq!(second.skipped, 3);
    assert_eq!(second.total, 3);

    // Rewrite keep.md with identical bytes after a brief wait (changes mtime, same hash),
    // modify edit.md, remove gone.md, and add new.md.
    thread::sleep(Duration::from_millis(20));
    write_file(&tmp.path().join("keep.md"), b"Unchanged content");
    write_file(&tmp.path().join("edit.md"), b"Updated body with zeppelin");
    fs::remove_file(tmp.path().join("gone.md")).expect("remove gone.md");
    write_file(&tmp.path().join("new.md"), b"Brand new note");

    let third = index.scan(&vault).expect("third scan");
    assert_eq!(third.indexed, 1, "new.md should be indexed");
    assert_eq!(third.updated, 1, "edit.md should be updated");
    assert_eq!(third.removed, 1, "gone.md should be pruned");
    assert_eq!(
        third.skipped, 1,
        "keep.md with same blake3 hash should be skipped"
    );
    assert_eq!(third.total, 3);

    assert!(index.search("zeppelin", 10).unwrap().len() == 1);
    assert!(index.search("Original", 10).unwrap().is_empty());
    assert!(index.search("Temporary", 10).unwrap().is_empty());
    assert!(index.search("Brand", 10).unwrap().len() == 1);
}

#[test]
fn deleting_index_and_reopening_rebuilds_without_data_loss() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    let original_content = "# Decisions\r\n\r\nUse SQLite FTS5 for search.\r\n";
    write_file(
        &tmp.path().join("decisions.md"),
        original_content.as_bytes(),
    );

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("scan");
    drop(index);

    let db_path = VaultIndex::index_path(&vault);
    fs::remove_file(&db_path).expect("delete index file");
    let _ = fs::remove_file(db_path.with_extension("sqlite3-wal"));
    let _ = fs::remove_file(db_path.with_extension("sqlite3-shm"));

    let mut reopened = VaultIndex::open(&vault).expect("reopen index");
    let stats = reopened.scan(&vault).expect("rebuild scan");
    assert_eq!(stats.indexed, 1);
    assert_eq!(stats.total, 1);

    let results = reopened.search("FTS5", 10).expect("search");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].relative_path, "decisions.md");

    let on_disk = fs::read_to_string(tmp.path().join("decisions.md")).expect("read note");
    assert_eq!(on_disk, original_content);
}

#[test]
fn corrupted_index_and_version_mismatch_auto_rebuild_without_touching_notes() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    write_file(&tmp.path().join("memo.md"), b"Important memo text");

    let db_path = VaultIndex::index_path(&vault);
    fs::write(&db_path, b"this is definitely not a valid sqlite database").expect("corrupt db");

    let mut index = VaultIndex::open(&vault).expect("recover from corruption");
    let stats = index.scan(&vault).expect("scan after corruption");
    assert_eq!(stats.indexed, 1);
    assert_eq!(index.search("Important", 10).unwrap().len(), 1);
    drop(index);

    // Force schema version mismatch.
    {
        let conn = Connection::open(&db_path).expect("open raw sqlite");
        conn.pragma_update(None, "user_version", INDEX_SCHEMA_VERSION + 99)
            .expect("set wrong version");
    }

    let mut migrated = VaultIndex::open(&vault).expect("recover from version mismatch");
    let stats = migrated.scan(&vault).expect("scan after version reset");
    assert_eq!(stats.indexed, 1);
    assert_eq!(migrated.search("Important", 10).unwrap().len(), 1);
    assert_eq!(
        fs::read_to_string(tmp.path().join("memo.md")).unwrap(),
        "Important memo text"
    );
}

#[test]
fn search_ranks_title_and_path_above_body_with_prefix_diacritics_and_snippets() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    write_file(
        &tmp.path().join("body_only.md"),
        b"A long document mentioning roadmap somewhere in the middle of the paragraph.",
    );
    write_file(
        &tmp.path().join("roadmap/overview.md"),
        b"Summary of milestones for this quarter.",
    );
    write_file(
        &tmp.path().join("roadmap.md"),
        b"Top-level planning document.",
    );
    write_file(
        &tmp.path().join("estudo/anotacao.md"),
        "Anota\u{00e7}\u{00e3}o detalhada sobre caf\u{00e9} e produtividade.\nLine two.".as_bytes(),
    );

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("scan");

    // Prefix matching + ranking: title > relative_path > body.
    let road_results = index.search("road", 10).expect("search road");
    let paths: Vec<&str> = road_results
        .iter()
        .map(|r| r.relative_path.as_str())
        .collect();
    assert_eq!(
        paths,
        vec!["roadmap.md", "roadmap/overview.md", "body_only.md"],
        "expected title match > path match > body match, got {road_results:?}"
    );

    let body_match = road_results
        .iter()
        .find(|r| r.relative_path == "body_only.md")
        .unwrap();
    assert!(
        body_match.snippet.contains("roadmap"),
        "expected plain-text snippet containing match: {:?}",
        body_match.snippet
    );
    assert!(
        !body_match.snippet.contains('<') && !body_match.snippet.contains('>'),
        "snippet must be plain text without markup tags: {:?}",
        body_match.snippet
    );

    // Diacritic-insensitive matching.
    let accented = index.search("cafe", 10).expect("search cafe");
    assert_eq!(accented.len(), 1);
    assert_eq!(accented[0].relative_path, "estudo/anotacao.md");
    assert!(accented[0].snippet.contains("caf\u{00e9}"));
    assert!(!accented[0].snippet.contains('\n'));
}

#[test]
fn search_handles_fts5_special_characters_and_empty_query_alphabetical_limit() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    write_file(&tmp.path().join("c_note.md"), b"local-first design");
    write_file(&tmp.path().join("a_note.md"), b"NOT OR AND NEAR");
    write_file(&tmp.path().join("b_note.md"), b"foo:bar (baz) \"quoted\"");

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("scan");

    // Special FTS5 syntax chars must never fail.
    for query in [
        "\"",
        "-",
        ":",
        "(",
        ")",
        "*",
        "^",
        "local-first",
        "foo:bar (baz)",
        "\"unterminated",
        "NOT OR AND",
        "a*b:c-d",
    ] {
        let _ = index
            .search(query, 10)
            .unwrap_or_else(|e| panic!("query {query:?} must not fail: {e}"));
    }

    // Empty/whitespace query lists notes alphabetically honoring limit.
    let top_two = index.search("   ", 2).expect("empty query");
    let paths: Vec<&str> = top_two.iter().map(|r| r.relative_path.as_str()).collect();
    assert_eq!(paths, vec!["a_note.md", "b_note.md"]);
    assert!(top_two.iter().all(|r| r.snippet.is_empty()));

    assert!(index.search("a", 0).unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn excludes_encrypted_protected_paths_attachments_dotfiles_escaping_symlinks_and_invalid_utf8() {
    use std::os::unix::fs::symlink;

    let tmp = TempDir::new().expect("tempdir");
    let outside = TempDir::new().expect("outside tempdir");
    let outside_note = outside.path().join("escaped.md");
    fs::write(&outside_note, b"Outside secret token").expect("write outside");

    let vault_dir = tmp.path().join("vault");
    let vault = Vault::create(&vault_dir).expect("create vault");
    let cfg_path = vault_dir.join(".open-notes/config.json");
    fs::write(
        &cfg_path,
        r#"{
  "schemaVersion": 1,
  "attachmentsFolder": "assets/media",
  "protectedPaths": ["private", "exact/secret.md", "../invalid"]
}"#,
    )
    .expect("write config");

    write_file(&vault_dir.join("visible.md"), b"Public visible content");
    write_file(&vault_dir.join("secret.md.enc"), b"Ciphertext marker");
    write_file(&vault_dir.join("private/diary.md"), b"Private diary secret");
    write_file(
        &vault_dir.join("private/nested/deep.md"),
        b"Deep private secret",
    );
    write_file(
        &vault_dir.join("private-notes/public.md"),
        b"Sibling folder should be indexed",
    );
    write_file(
        &vault_dir.join("exact/secret.md"),
        b"Exact protected file secret",
    );
    write_file(
        &vault_dir.join("exact/open.md"),
        b"Sibling file in exact folder",
    );
    write_file(
        &vault_dir.join("assets/media/note.md"),
        b"Inside attachments folder",
    );
    write_file(&vault_dir.join(".hidden/note.md"), b"Inside dotdir");
    write_file(&vault_dir.join(".dotfile.md"), b"Hidden dotfile");
    write_file(&vault_dir.join("bad_utf8.md"), &[0xff, 0xfe, 0x00, 0x80]);
    symlink(&outside_note, vault_dir.join("escaped.md")).expect("create escaping symlink");

    let mut index = VaultIndex::open(&vault).expect("open index");
    let stats = index.scan(&vault).expect("scan");

    let all: Vec<String> = index
        .search("", 50)
        .expect("list all")
        .into_iter()
        .map(|r| r.relative_path)
        .collect();
    assert_eq!(
        all,
        vec!["exact/open.md", "private-notes/public.md", "visible.md",]
    );
    assert_eq!(stats.total, 3);

    // Ensure none of the excluded contents leaked into the FTS5 index.
    for needle in [
        "Ciphertext",
        "Private diary",
        "Deep private",
        "Exact protected",
        "Inside attachments",
        "Inside dotdir",
        "Hidden dotfile",
        "Outside secret",
    ] {
        assert!(
            index.search(needle, 10).unwrap().is_empty(),
            "excluded content {needle:?} leaked into index"
        );
    }

    // Raw SQLite check confirms no protected filenames exist on disk in the index DB.
    let conn = Connection::open(VaultIndex::index_path(&vault)).expect("open db");
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM notes WHERE relative_path LIKE '%secret%' OR relative_path LIKE 'private/%'",
            [],
            |r| r.get(0),
        )
        .expect("count query");
    assert_eq!(count, 0);
}

#[test]
fn protected_paths_validation_rejects_traversal_and_matches_segment_prefix_only() {
    let valid = validate_protected_paths(&[
        "private".into(),
        "  exact/note.md  ".into(),
        "private".into(),
    ])
    .expect("valid protected paths");
    assert_eq!(valid, vec!["private", "exact/note.md"]);

    for bad in [
        "",
        "/abs",
        "trailing/",
        "../escape",
        "dir/../escape",
        "dir\\sub",
        ".open-notes",
        ".hidden/note.md",
        "a//b",
    ] {
        let err = validate_protected_paths(&[bad.to_string()]).expect_err(&format!("reject {bad}"));
        assert!(matches!(err, CoreError::InvalidConfigValue { .. }));
    }

    assert!(is_protected_path("anything.md.enc", &[]));
    assert!(is_protected_path("folder/item.MD.ENC", &[]));
    assert!(is_protected_path("private/a.md", &valid));
    assert!(is_protected_path("./private//sub\\b.md", &valid));
    assert!(is_protected_path("private/sub/b.md", &valid));
    assert!(is_protected_path("exact/note.md", &valid));
    assert!(!is_protected_path("private-notes/a.md", &valid));
    assert!(!is_protected_path("exact/other.md", &valid));
    assert!(!is_protected_path("public.md", &valid));
}

#[test]
fn scan_and_upsert_fail_closed_when_config_is_corrupted() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    write_file(&tmp.path().join("private/secret.md"), b"Sensitive note");

    let mut index = VaultIndex::open(&vault).expect("open index");
    fs::write(
        tmp.path().join(".open-notes/config.json"),
        b"{not valid json",
    )
    .expect("corrupt config");

    let scan_err = index
        .scan(&vault)
        .expect_err("scan must fail closed on corrupted config");
    assert!(matches!(scan_err, CoreError::ConfigCorrupted { .. }));

    let upsert_err = index
        .upsert_note(&vault, "private/secret.md")
        .expect_err("upsert must fail closed on corrupted config");
    assert!(matches!(upsert_err, CoreError::ConfigCorrupted { .. }));

    assert!(index.search("Sensitive", 10).unwrap().is_empty());
}

#[test]
fn write_through_upsert_remove_and_rebuild_keep_index_in_sync() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    let mut index = VaultIndex::open(&vault).expect("open index");

    vault.create_note("alpha").expect("create alpha");
    vault
        .write_note("alpha.md", "Initial nebula content")
        .expect("write alpha");
    assert!(index.upsert_note(&vault, "alpha.md").expect("upsert alpha"));
    assert_eq!(index.search("nebula", 10).unwrap().len(), 1);

    vault
        .write_note("alpha.md", "Updated galaxy content")
        .expect("update alpha");
    assert!(index
        .upsert_note(&vault, "alpha.md")
        .expect("re-upsert alpha"));
    assert!(index.search("nebula", 10).unwrap().is_empty());
    assert_eq!(index.search("galaxy", 10).unwrap().len(), 1);

    // Upserting an encrypted artifact must return false and never index it.
    write_file(&tmp.path().join("locked.md.enc"), b"cipher");
    assert!(!index
        .upsert_note(&vault, "locked.md.enc")
        .expect("skip enc"));

    index.remove_note("alpha.md").expect("remove alpha");
    assert!(index.search("galaxy", 10).unwrap().is_empty());

    // Rebuild picks up files created externally.
    let stats = index.rebuild(&vault).expect("rebuild");
    assert_eq!(stats.indexed, 1);
    assert_eq!(stats.total, 1);
    assert_eq!(index.search("galaxy", 10).unwrap().len(), 1);
}

#[test]
fn vault_config_defaults_protected_paths_and_preserves_unknown_keys() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    let cfg_path = tmp.path().join(".open-notes/config.json");
    fs::write(
        &cfg_path,
        r#"{ "schemaVersion": 1, "customPlugin": { "enabled": true } }"#,
    )
    .expect("write legacy config");

    let cfg: VaultConfig = vault.config().expect("load config");
    assert!(cfg.protected_paths.is_empty());
    assert!(cfg.extra.contains_key("customPlugin"));

    let updated = vault
        .update_attachments_folder("assets")
        .expect("update attachments");
    assert_eq!(updated.attachments_folder, "assets");
    assert!(updated.protected_paths.is_empty());
    assert!(updated.extra.contains_key("customPlugin"));
}

#[test]
fn frontmatter_properties_aliases_tags_and_malformed_yaml_are_indexed_safely() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");

    let arch_raw = concat!(
        "---\n",
        "title: System Architecture\n",
        "aliases:\n",
        "  - ADR-Core\n",
        "  - Arch Overview\n",
        "tags: [Study/Rust, Architecture]\n",
        "status: approved\n",
        "priority: 1\n",
        "reviewed: true\n",
        "authors:\n",
        "  - Alice\n",
        "  - Bob\n",
        "meta:\n",
        "  quarter: Q4\n",
        "---\n\n",
        "# Architecture\n\n",
        "Inline #study/rust/async and `#ignored-inline` and ``#double-backtick`` and [Jump](#anchor-ignored) and https://example.com#frag and #123.\n",
        "Bad slashes #/lead #trail/ #dup//slash.\n",
        "    #indented-code-tag\n",
        "\t#tab-code-tag\n\n",
        "```rust\n",
        "let x = \"#ignored-fence\";\n",
        "```\n",
    );
    write_file(&tmp.path().join("arch.md"), arch_raw.as_bytes());

    let singular_raw =
        "---\r\ntag: Study\r\nalias: QuickRef\r\nowner: Marcos\r\n---\r\n\r\nBody text.\r\n";
    write_file(&tmp.path().join("singular.md"), singular_raw.as_bytes());

    let malformed_raw =
        "---\ntags: [unterminated\nstatus: : broken:\n---\n\nStill searchable zephyr.\n";
    write_file(&tmp.path().join("malformed.md"), malformed_raw.as_bytes());

    // Protected note must stay completely excluded from tags, aliases, properties, and search.
    let cfg_path = tmp.path().join(".open-notes/config.json");
    fs::write(
        &cfg_path,
        r#"{ "schemaVersion": 1, "attachmentsFolder": "attachments", "protectedPaths": ["secret"] }"#,
    )
    .expect("write config");
    write_file(
        &tmp.path().join("secret/hidden.md"),
        b"---\ntags: [study/secret]\naliases: [SecretAlias]\nstatus: classified\n---\n\n#study/secret",
    );

    let mut index = VaultIndex::open(&vault).expect("open index");
    assert_eq!(INDEX_SCHEMA_VERSION, 2);
    let stats = index.scan(&vault).expect("scan");
    assert_eq!(stats.total, 3);

    // Raw frontmatter on disk is completely untouched (verbatim).
    assert_eq!(
        fs::read_to_string(tmp.path().join("arch.md")).unwrap(),
        arch_raw
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("malformed.md")).unwrap(),
        malformed_raw
    );

    // Malformed YAML still indexes note body and returns empty properties.
    let malformed_hits = index.search("zephyr", 10).expect("search malformed");
    assert_eq!(malformed_hits.len(), 1);
    assert_eq!(malformed_hits[0].relative_path, "malformed.md");
    assert!(index
        .get_note_properties("malformed.md")
        .expect("malformed props")
        .is_empty());

    // Search finds Note Aliases and custom property values via FTS5.
    let alias_hits = index.search("ADR-Core", 10).expect("search alias");
    assert_eq!(alias_hits.len(), 1);
    assert_eq!(alias_hits[0].relative_path, "arch.md");

    let singular_alias = index.search("QuickRef", 10).expect("search singular alias");
    assert_eq!(singular_alias.len(), 1);
    assert_eq!(singular_alias[0].relative_path, "singular.md");

    let prop_hits = index.search("approved", 10).expect("search property value");
    assert_eq!(prop_hits.len(), 1);
    assert_eq!(prop_hits[0].relative_path, "arch.md");

    // Protected note alias/property/tag are completely invisible.
    assert!(index.search("SecretAlias", 10).unwrap().is_empty());
    assert!(index.search("#study/secret", 10).unwrap().is_empty());

    // Structured properties preserve key order and exclude tags/tag.
    let props = index.get_note_properties("arch.md").expect("arch props");
    let keys: Vec<&str> = props.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(
        keys,
        vec!["title", "aliases", "status", "priority", "reviewed", "authors", "meta"]
    );
    assert_eq!(props[2].values, vec!["approved"]);
    assert_eq!(props[3].values, vec!["1"]);
    assert_eq!(props[4].values, vec!["true"]);
    assert_eq!(props[5].values, vec!["Alice", "Bob"]);
    assert!(props[6].values[0].contains("Q4"));

    // Hierarchical tag tree has deduplicated aggregated counts and excludes bad/code/protected tags.
    let tree = index.list_tag_tree().expect("tag tree");
    let root_names: Vec<(&str, usize)> = tree
        .iter()
        .map(|n| (n.full_tag.as_str(), n.note_count))
        .collect();
    assert_eq!(root_names, vec![("architecture", 1), ("study", 2)]);
    let study = &tree[1];
    assert_eq!(study.children.len(), 1);
    assert_eq!(study.children[0].full_tag, "study/rust");
    assert_eq!(study.children[0].note_count, 1);
    assert_eq!(study.children[0].children.len(), 1);
    assert_eq!(study.children[0].children[0].full_tag, "study/rust/async");
    assert_eq!(study.children[0].children[0].note_count, 1);
}

#[test]
fn hierarchical_tag_search_supports_hash_and_tag_prefix_alone_and_with_text() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");

    write_file(
        &tmp.path().join("rust-async.md"),
        b"---\ntags: [study/rust/async]\n---\nTokio runtime guide.",
    );
    write_file(
        &tmp.path().join("rust-basics.md"),
        b"Ownership rules #Study/Rust and #backend.",
    );
    write_file(
        &tmp.path().join("study-root.md"),
        b"General #study overview.",
    );
    write_file(
        &tmp.path().join("sibling-prefix.md"),
        b"Unrelated #study-notes topic.",
    );

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("scan");

    // Parent tag matches self + descendants, never sibling prefix #study-notes.
    let study_hits: Vec<String> = index
        .search("#study", 10)
        .expect("search #study")
        .into_iter()
        .map(|r| r.relative_path)
        .collect();
    assert_eq!(
        study_hits,
        vec!["rust-async.md", "rust-basics.md", "study-root.md"]
    );

    // tag: syntax works identically and case-insensitively.
    let rust_hits: Vec<String> = index
        .search("tag:STUDY/RUST", 10)
        .expect("search tag:STUDY/RUST")
        .into_iter()
        .map(|r| r.relative_path)
        .collect();
    assert_eq!(rust_hits, vec!["rust-async.md", "rust-basics.md"]);

    // Combined tag + free text narrows cleanly.
    let combined = index
        .search("#study/rust tokio", 10)
        .expect("search combined");
    assert_eq!(combined.len(), 1);
    assert_eq!(combined[0].relative_path, "rust-async.md");

    // Multiple tags require all tags (AND semantics).
    let multi = index
        .search("#study #backend", 10)
        .expect("search multi-tag");
    assert_eq!(multi.len(), 1);
    assert_eq!(multi[0].relative_path, "rust-basics.md");
}

#[test]
fn schema_v1_index_automatically_rebuilds_to_v2_without_data_loss() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    write_file(
        &tmp.path().join("note.md"),
        b"---\ntags: [migration]\n---\nHello v2.",
    );

    // Seed a legacy v1 SQLite database.
    let idx_path = VaultIndex::index_path(&vault);
    fs::create_dir_all(idx_path.parent().unwrap()).expect("create local dir");
    {
        let conn = Connection::open(&idx_path).expect("open legacy sqlite");
        conn.execute_batch(
            "CREATE TABLE notes (relative_path TEXT PRIMARY KEY, title TEXT NOT NULL, mtime_ns INTEGER NOT NULL, size_bytes INTEGER NOT NULL, content_hash TEXT NOT NULL);
             CREATE VIRTUAL TABLE notes_fts USING fts5(title, relative_path, body);
             PRAGMA user_version = 1;",
        )
        .expect("seed v1 schema");
    }

    let mut index = VaultIndex::open(&vault).expect("reopen triggers v2 rebuild");
    let stats = index.scan(&vault).expect("scan after v2 rebuild");
    assert_eq!(stats.indexed, 1);
    assert_eq!(index.search("#migration", 10).unwrap().len(), 1);
}
