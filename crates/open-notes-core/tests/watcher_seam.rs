use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use open_notes_core::index::VaultIndex;
use open_notes_core::vault::Vault;
use open_notes_core::watcher::{apply_change_batch, VaultChangeBatch, VaultWatcher};
use tempfile::TempDir;

const TEST_DEBOUNCE: Duration = Duration::from_millis(50);
const WAIT_TIMEOUT: Duration = Duration::from_secs(4);

fn write_file(path: &Path, content: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(path, content).expect("write file");
}

fn wait_for_batch<F>(watcher: &VaultWatcher, mut predicate: F) -> VaultChangeBatch
where
    F: FnMut(&VaultChangeBatch) -> bool,
{
    let deadline = Instant::now() + WAIT_TIMEOUT;
    let mut merged = VaultChangeBatch::default();
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let step = remaining.min(Duration::from_millis(200));
        if let Some(batch) = watcher.recv_timeout(step) {
            merged.merge(batch);
            if predicate(&merged) {
                return merged;
            }
        }
    }
    panic!("timed out waiting for expected watcher batch; received so far: {merged:?}");
}

#[test]
fn external_create_edit_rename_and_delete_update_index_and_wake_callback() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("initial scan");

    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_cb = Arc::clone(&wakes);
    let watcher = VaultWatcher::start(&vault, TEST_DEBOUNCE, move || {
        wakes_cb.fetch_add(1, Ordering::SeqCst);
    })
    .expect("start watcher");

    // 1. External create of two linked notes.
    write_file(
        &vault.root().join("target.md"),
        b"---\ntags: [study/rust]\n---\n# Target\n\nAlpha concept.\n",
    );
    write_file(
        &vault.root().join("source.md"),
        b"# Source\n\nLinks to [[target]].\n",
    );

    let batch = wait_for_batch(&watcher, |b| {
        b.upserted_notes.iter().any(|p| p == "target.md")
            && b.upserted_notes.iter().any(|p| p == "source.md")
    });
    assert!(batch.tree_changed);
    assert!(wakes.load(Ordering::SeqCst) >= 1);

    let stats = apply_change_batch(&vault, &mut index, &batch).expect("apply create batch");
    assert!(!stats.full_rescan);
    assert_eq!(index.search("Alpha", 10).unwrap().len(), 1);
    assert_eq!(index.get_backlinks("target.md").unwrap().len(), 1);
    assert_eq!(index.list_tag_tree().unwrap().len(), 1);

    // 2. External edit updates FTS, tags, and backlinks.
    write_file(
        &vault.root().join("target.md"),
        b"---\ntags: [study/systems]\n---\n# Target\n\nQuantum mechanics.\n",
    );
    let edit_batch = wait_for_batch(&watcher, |b| {
        b.upserted_notes.iter().any(|p| p == "target.md")
    });
    apply_change_batch(&vault, &mut index, &edit_batch).expect("apply edit batch");
    assert!(index.search("Alpha", 10).unwrap().is_empty());
    assert_eq!(index.search("Quantum", 10).unwrap().len(), 1);
    assert_eq!(index.search("#study/systems", 10).unwrap().len(), 1);

    // 3. External rename updates path, reports rename pair, and removes stale entry.
    fs::rename(
        vault.root().join("target.md"),
        vault.root().join("renamed.md"),
    )
    .expect("rename target");
    let rename_batch = wait_for_batch(&watcher, |b| {
        b.upserted_notes.iter().any(|p| p == "renamed.md")
            && b.removed_notes.iter().any(|p| p == "target.md")
    });
    assert!(rename_batch.tree_changed);
    assert!(
        rename_batch
            .renamed_notes
            .contains(&("target.md".to_string(), "renamed.md".to_string())),
        "expected rename pair in {:?}",
        rename_batch.renamed_notes
    );
    apply_change_batch(&vault, &mut index, &rename_batch).expect("apply rename batch");
    let results = index.search("Quantum", 10).unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].relative_path, "renamed.md");
    assert!(index.get_backlinks("target.md").unwrap().is_empty());

    // 4. External delete removes note from index.
    fs::remove_file(vault.root().join("renamed.md")).expect("delete renamed");
    let del_batch = wait_for_batch(&watcher, |b| {
        b.removed_notes.iter().any(|p| p == "renamed.md")
    });
    assert!(del_batch.tree_changed);
    apply_change_batch(&vault, &mut index, &del_batch).expect("apply delete batch");
    assert!(index.search("Quantum", 10).unwrap().is_empty());
}

#[test]
fn folder_rename_and_delete_trigger_full_rescan_fallback_and_reconcile_index() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    write_file(
        &vault.root().join("docs/guide.md"),
        b"# Guide\n\nSubmarine blueprint.\n",
    );
    write_file(
        &vault.root().join("hub.md"),
        b"# Hub\n\nSee [[guide]] for details.\n",
    );

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("initial scan");
    assert_eq!(index.get_backlinks("docs/guide.md").unwrap().len(), 1);

    let watcher = VaultWatcher::start(&vault, TEST_DEBOUNCE, || {}).expect("start watcher");

    // Rename folder docs -> manuals externally.
    fs::rename(vault.root().join("docs"), vault.root().join("manuals")).expect("rename folder");

    let batch = wait_for_batch(&watcher, |b| b.needs_full_rescan && b.tree_changed);
    let stats = apply_change_batch(&vault, &mut index, &batch).expect("apply rescan batch");
    assert!(stats.full_rescan);

    let found = index.search("Submarine", 10).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].relative_path, "manuals/guide.md");
    assert!(index.get_backlinks("docs/guide.md").unwrap().is_empty());
    assert_eq!(index.get_backlinks("manuals/guide.md").unwrap().len(), 1);

    // Delete folder manuals externally.
    fs::remove_dir_all(vault.root().join("manuals")).expect("remove manuals");
    let del_batch = wait_for_batch(&watcher, |b| {
        b.tree_changed
            && (b.needs_full_rescan || b.removed_notes.iter().any(|p| p == "manuals/guide.md"))
    });
    apply_change_batch(&vault, &mut index, &del_batch).expect("apply folder delete");
    assert!(index.search("Submarine", 10).unwrap().is_empty());
}

#[test]
fn external_directory_creation_with_new_note_updates_index_live() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("initial scan");

    let watcher = VaultWatcher::start(&vault, TEST_DEBOUNCE, || {}).expect("start watcher");

    // Rapidly create a brand new nested directory and write a Note inside it.
    write_file(
        &vault.root().join("fresh-topic/nested/discovery.md"),
        b"---\ntags: [research/new]\n---\n# Discovery\n\nTelescope telemetry.\n",
    );

    let batch = wait_for_batch(&watcher, |b| {
        b.tree_changed
            && (b.needs_full_rescan
                || b.upserted_notes
                    .iter()
                    .any(|p| p == "fresh-topic/nested/discovery.md"))
    });
    apply_change_batch(&vault, &mut index, &batch).expect("apply new dir batch");

    let results = index.search("telemetry", 10).expect("search");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].relative_path, "fresh-topic/nested/discovery.md");
    assert_eq!(index.search("#research/new", 10).unwrap().len(), 1);
}

#[test]
fn rapid_burst_debounces_into_few_batches_and_indexes_all_notes() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("initial scan");

    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_cb = Arc::clone(&wakes);
    let watcher = VaultWatcher::start(&vault, Duration::from_millis(100), move || {
        wakes_cb.fetch_add(1, Ordering::SeqCst);
    })
    .expect("start watcher");

    let total = 25usize;
    for i in 0..total {
        write_file(
            &vault.root().join(format!("burst-{i:02}.md")),
            format!("# Burst {i}\n\nUnique token bursttoken{i}.\n").as_bytes(),
        );
    }

    let batch = wait_for_batch(&watcher, |b| b.upserted_notes.len() >= total);
    apply_change_batch(&vault, &mut index, &batch).expect("apply burst batch");

    let wake_count = wakes.load(Ordering::SeqCst);
    assert!(
        wake_count <= 5,
        "expected rapid burst of {total} files to debounce into <= 5 wakes, got {wake_count}"
    );
    assert_eq!(index.search("bursttoken0", 10).unwrap().len(), 1);
    assert_eq!(index.search("bursttoken24", 10).unwrap().len(), 1);
}

#[test]
fn ignored_paths_and_temp_files_never_emit_batches_and_protected_notes_stay_excluded() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    fs::write(
        vault.root().join(".open-notes/config.json"),
        r#"{
  "schemaVersion": 1,
  "attachmentsFolder": "attachments",
  "protectedPaths": ["secret"]
}"#,
    )
    .expect("write config");
    fs::create_dir_all(vault.root().join(".git/objects")).expect("mkdir .git");
    fs::create_dir_all(vault.root().join("secret")).expect("mkdir secret");
    fs::create_dir_all(vault.root().join("attachments")).expect("mkdir attachments");

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("initial scan");

    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_cb = Arc::clone(&wakes);
    let watcher = VaultWatcher::start(&vault, TEST_DEBOUNCE, move || {
        wakes_cb.fetch_add(1, Ordering::SeqCst);
    })
    .expect("start watcher");

    // Mutate ignored paths: .open-notes (including index writes), .git, swap/temp files, .md.enc.
    write_file(
        &vault.root().join(".open-notes/local/scratch.tmp"),
        b"internal",
    );
    write_file(&vault.root().join(".git/HEAD"), b"ref: refs/heads/main\n");
    write_file(&vault.root().join(".DS_Store"), b"mac");
    write_file(&vault.root().join(".tmp99999"), b"atomic");
    write_file(&vault.root().join("draft.md.swp"), b"vim swap");
    write_file(&vault.root().join("draft.md.swo"), b"vim swo");
    write_file(&vault.root().join("draft.md~"), b"backup");
    write_file(&vault.root().join(".#draft.md"), b"emacs lock");
    write_file(&vault.root().join("#draft.md#"), b"emacs autosave");
    write_file(&vault.root().join("vault-secret.md.enc"), b"ciphertext");

    // Wait longer than debounce window and verify zero batches or wakes occurred.
    assert!(
        watcher.recv_timeout(Duration::from_millis(220)).is_none(),
        "ignored/temp/encrypted files must not emit watcher batches"
    );
    assert_eq!(wakes.load(Ordering::SeqCst), 0);

    // Mutate a plaintext .md inside `protectedPaths` — even if reported for the tree,
    // applying the batch MUST keep it strictly excluded from the plaintext Index.
    write_file(
        &vault.root().join("secret/private.md"),
        b"---\ntags: [confidential]\n---\nUltra classified passphrase.\n",
    );
    let prot_batch = wait_for_batch(&watcher, |b| {
        b.upserted_notes.iter().any(|p| p == "secret/private.md")
    });
    apply_change_batch(&vault, &mut index, &prot_batch).expect("apply protected batch");
    assert!(index.search("passphrase", 10).unwrap().is_empty());
    assert!(index.list_tag_tree().unwrap().is_empty());

    // Mutating an attachment image sets `attachments_changed`.
    write_file(&vault.root().join("attachments/diagram.png"), b"png-bytes");
    let att_batch = wait_for_batch(&watcher, |b| b.attachments_changed);
    assert!(att_batch.attachments_changed);
    assert!(att_batch.upserted_notes.is_empty());
}

#[test]
fn dropping_watcher_shuts_down_cleanly_and_stops_callbacks() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");

    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_cb = Arc::clone(&wakes);
    let watcher = VaultWatcher::start(&vault, TEST_DEBOUNCE, move || {
        wakes_cb.fetch_add(1, Ordering::SeqCst);
    })
    .expect("start watcher");

    let start = Instant::now();
    drop(watcher);
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "dropping VaultWatcher must join promptly"
    );

    let wakes_after_drop = wakes.load(Ordering::SeqCst);
    write_file(&vault.root().join("after-drop.md"), b"# After drop\n");
    thread::sleep(Duration::from_millis(160));
    assert_eq!(wakes.load(Ordering::SeqCst), wakes_after_drop);
}

#[test]
fn batch_merge_reconciles_overlapping_upserts_removals_and_chained_renames() {
    let mut a = VaultChangeBatch {
        upserted_notes: vec!["x.md".into(), "y.md".into()],
        removed_notes: vec!["z.md".into()],
        renamed_notes: vec![("a.md".into(), "b.md".into())],
        tree_changed: false,
        attachments_changed: false,
        needs_full_rescan: false,
    };
    let b = VaultChangeBatch {
        upserted_notes: vec!["z.md".into()],
        removed_notes: vec!["x.md".into()],
        renamed_notes: vec![("b.md".into(), "c.md".into())],
        tree_changed: true,
        attachments_changed: true,
        needs_full_rescan: false,
    };

    a.merge(b);
    assert_eq!(
        a.upserted_notes,
        vec!["y.md".to_string(), "z.md".to_string()]
    );
    assert_eq!(a.removed_notes, vec!["x.md".to_string()]);
    assert_eq!(
        a.renamed_notes,
        vec![("a.md".to_string(), "c.md".to_string())]
    );
    assert!(a.tree_changed);
    assert!(a.attachments_changed);
    assert!(!a.needs_full_rescan);
}
