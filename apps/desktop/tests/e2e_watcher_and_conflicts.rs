mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use common::{bin_path, find_by_key, has_key, has_text, load_tree, TestEnv};
use open_notes_core::vault::Vault;
use serde_json::{json, Value};

const SYNC_TIMEOUT: Duration = Duration::from_secs(25);

fn spawn_headless_realtime(
    env: &TestEnv,
    label: &str,
    script: &Value,
    duration_secs: f64,
    tree_at: &str,
) -> (Child, PathBuf) {
    let script_path = env.path().join(format!("{label}-script.json"));
    let tree_path = env.path().join(format!("{label}-tree.json"));
    fs::write(
        &script_path,
        serde_json::to_string_pretty(script).expect("serialize script"),
    )
    .expect("write script");

    let mut cmd = Command::new(bin_path());
    cmd.env("XDG_CONFIG_HOME", &env.xdg_config_home)
        .env("XDG_DATA_HOME", &env.xdg_data_home)
        .env("LIBGL_ALWAYS_SOFTWARE", "1")
        .env("GALLIUM_DRIVER", "llvmpipe")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args([
            "--realtime",
            "--fps",
            "15",
            "--script",
            script_path.to_str().expect("utf8 script path"),
            "--at",
            &format!("{duration_secs:.2}"),
            "--tree",
            tree_path.to_str().expect("utf8 tree path"),
            "--tree-at",
            tree_at,
        ]);

    let child = cmd.spawn().expect("spawn open-notes-desktop realtime");
    (child, tree_path)
}

fn wait_for_tree_file(path: &Path) {
    let deadline = Instant::now() + SYNC_TIMEOUT;
    while Instant::now() < deadline {
        if let Ok(meta) = fs::metadata(path) {
            if meta.len() > 2 {
                // Ensure the JSON file is completely written and valid.
                if fs::read_to_string(path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                    .is_some()
                {
                    return;
                }
            }
        }
        thread::sleep(Duration::from_millis(15));
    }
    panic!(
        "timed out after {SYNC_TIMEOUT:?} waiting for tree snapshot {}",
        path.display()
    );
}

fn finish_headless(label: &str, child: Child) {
    let output = child
        .wait_with_output()
        .expect("wait for open-notes-desktop");
    assert!(
        output.status.success(),
        "headless realtime run '{label}' failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn live_tree_search_self_save_clean_auto_reload_and_clean_delete() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("live-vault");
    let _vault = Vault::create(&vault_dir).expect("create vault");
    fs::write(vault_dir.join("self-save.md"), "Seed\n").expect("seed self-save");
    fs::write(vault_dir.join("clean.md"), "Original clean text\n").expect("seed clean");
    fs::write(vault_dir.join("doomed.md"), "Will disappear\n").expect("seed doomed");

    let script = json!([
        // Open Vault via Welcome screen
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.25, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },

        // Open self-save.md, edit, and Cmd/Ctrl+S -> self-write echo must NOT show conflict
        { "t": 0.45, "type": "tap", "key": "tree-row-self-save.md", "wait_s": 3.0 },
        { "t": 0.60, "type": "tap", "key": "note-editor" },
        { "t": 0.72, "type": "type", "text": "SELFOK" },
        { "t": 1.05, "type": "key", "name": "s", "cmd": true },
        { "t": 1.55, "type": "mark", "name": "after-self-save" },

        // Open clean.md cleanly, then let external thread create/edit/delete on disk
        { "t": 1.65, "type": "tap", "key": "tree-row-clean.md" },
        { "t": 1.80, "type": "mark", "name": "clean-ready" },
        { "t": 2.75, "type": "mark", "name": "after-external-sync" },

        // Open Quick Switcher and search for externally created note's body token
        { "t": 2.85, "type": "key", "name": "k", "cmd": true },
        { "t": 3.00, "type": "type", "text": "Zebra" },
        { "t": 3.45, "type": "mark", "name": "qs-live-search" },
        { "t": 3.55, "type": "key", "name": "Escape" },

        // Delete clean.md externally while clean and open -> closes cleanly with discreet notice
        { "t": 3.70, "type": "mark", "name": "clean-delete-ready" },
        { "t": 4.65, "type": "mark", "name": "after-clean-delete" }
    ]);

    let tree_at = "mark:after-self-save,mark:clean-ready,mark:after-external-sync,mark:qs-live-search,mark:clean-delete-ready,mark:after-clean-delete";
    let (child, tree_path) = spawn_headless_realtime(&env, "watcher-live", &script, 4.90, tree_at);

    let mark_clean_ready = env.tree_at_file(&tree_path, 1);
    let mark_clean_delete_ready = env.tree_at_file(&tree_path, 4);
    let vault_dir_bg = vault_dir.clone();

    let mutator = thread::spawn(move || {
        // Phase 1: Wait until clean.md is active, then perform external create/edit/delete.
        wait_for_tree_file(&mark_clean_ready);
        fs::write(
            vault_dir_bg.join("external-added.md"),
            "# External Note\n\nZebra live search discovery.\n",
        )
        .expect("external create");
        fs::write(
            vault_dir_bg.join("clean.md"),
            "Externally reloaded clean body\n",
        )
        .expect("external edit clean");
        fs::remove_file(vault_dir_bg.join("doomed.md")).expect("external delete doomed");

        // Phase 2: Wait until Quick Switcher check finishes, then delete clean.md externally.
        wait_for_tree_file(&mark_clean_delete_ready);
        fs::remove_file(vault_dir_bg.join("clean.md")).expect("external delete clean");
    });

    finish_headless("watcher-live", child);
    mutator.join().expect("mutator thread finished cleanly");

    // 1. Self-save produced zero conflict banner and persisted to disk.
    let after_self_save = load_tree(&env.tree_at_file(&tree_path, 0));
    assert!(
        !has_key(&after_self_save, "external-conflict-banner"),
        "self-save must never trigger external-conflict-banner"
    );
    let self_disk = fs::read_to_string(vault_dir.join("self-save.md")).expect("read self-save");
    assert!(self_disk.contains("SELFOK"), "got: {self_disk:?}");

    // 2. External create/delete updated sidebar tree live; clean.md auto-reloaded without conflict.
    let after_sync = load_tree(&env.tree_at_file(&tree_path, 2));
    assert!(
        has_key(&after_sync, "tree-row-external-added.md"),
        "externally created note must appear in sidebar tree live"
    );
    assert!(
        !has_key(&after_sync, "tree-row-doomed.md"),
        "externally deleted note must disappear from sidebar tree live"
    );
    assert!(
        !has_key(&after_sync, "external-conflict-banner"),
        "clean open note auto-reload must not show conflict banner"
    );
    assert!(
        has_text(&after_sync, "Externally reloaded clean body"),
        "clean open note must auto-reload updated text from disk"
    );

    // 3. Quick Switcher immediately finds externally created note in live SQLite Index.
    let qs_tree = load_tree(&env.tree_at_file(&tree_path, 3));
    assert!(has_key(&qs_tree, "modal-quick-switcher"));
    assert!(
        has_key(&qs_tree, "quick-switcher-row-external-added.md"),
        "externally created note must be searchable in Quick Switcher live"
    );

    // 4. External delete of clean open note closes it cleanly with discreet notice.
    let after_clean_del = load_tree(&env.tree_at_file(&tree_path, 5));
    assert!(
        has_key(&after_clean_del, "empty-editor"),
        "clean externally deleted note must return to empty editor state"
    );
    assert!(!has_key(&after_clean_del, "external-conflict-banner"));
    let notice = find_by_key(&after_clean_del, "status-notice")
        .and_then(|el| el.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("");
    assert!(
        notice.contains("removed on disk"),
        "expected discreet status notice about external removal, got: {notice:?}"
    );
}

#[test]
fn dirty_external_modify_and_delete_pause_autosave_and_resolve_via_conflict_banner() {
    let env = TestEnv::new();
    let vault_dir = env.path().join("conflict-vault");
    let _vault = Vault::create(&vault_dir).expect("create vault");
    fs::write(vault_dir.join("conflict.md"), "Base\n").expect("seed conflict");
    fs::write(vault_dir.join("remove-me.md"), "Initial\n").expect("seed remove-me");

    let script = json!([
        // Open Vault
        { "t": 0.10, "type": "tap", "key": "btn-welcome-open-vault" },
        { "t": 0.25, "type": "file-dialog", "paths": [vault_dir.to_string_lossy()] },

        // --- Scenario A: Dirty external edit -> autosave pauses -> Reload from Disk ---
        { "t": 0.45, "type": "tap", "key": "tree-row-conflict.md", "wait_s": 3.0 },
        { "t": 0.60, "type": "tap", "key": "note-editor" },
        { "t": 0.70, "type": "type", "text": "D1" },
        { "t": 0.80, "type": "mark", "name": "dirty-mod-1" },
        // Wait well past 500ms autosave interval, also attempt Cmd/Ctrl+S while conflict is
        // active (must refuse to overwrite disk), then verify banner & disk preservation.
        { "t": 1.65, "type": "key", "name": "s", "cmd": true },
        { "t": 1.85, "type": "mark", "name": "conflict-1-shown" },
        { "t": 1.95, "type": "tap", "key": "btn-conflict-reload", "wait_s": 3.0 },
        { "t": 2.25, "type": "mark", "name": "after-reload" },

        // --- Scenario B: Dirty external edit -> autosave pauses -> Keep Local ---
        { "t": 2.40, "type": "tap", "key": "note-editor" },
        { "t": 2.50, "type": "type", "text": "K2" },
        { "t": 2.60, "type": "mark", "name": "dirty-mod-2" },
        { "t": 3.65, "type": "mark", "name": "conflict-2-shown" },
        { "t": 3.75, "type": "tap", "key": "btn-conflict-keep-local", "wait_s": 3.0 },
        { "t": 4.10, "type": "mark", "name": "after-keep-local" },

        // --- Scenario C: Dirty external delete -> Keep Local (recreates file) ---
        { "t": 4.25, "type": "tap", "key": "tree-row-remove-me.md" },
        { "t": 4.40, "type": "tap", "key": "note-editor" },
        { "t": 4.50, "type": "type", "text": "L3" },
        { "t": 4.60, "type": "mark", "name": "dirty-del-1" },
        { "t": 5.65, "type": "mark", "name": "conflict-del-1-shown" },
        { "t": 5.75, "type": "tap", "key": "btn-conflict-keep-local", "wait_s": 3.0 },
        { "t": 6.10, "type": "mark", "name": "after-del-keep-local" },

        // --- Scenario D: Dirty external delete -> Discard & Close ---
        { "t": 6.25, "type": "tap", "key": "note-editor" },
        { "t": 6.35, "type": "type", "text": "X4" },
        { "t": 6.45, "type": "mark", "name": "dirty-del-2" },
        { "t": 7.45, "type": "mark", "name": "conflict-del-2-shown" },
        { "t": 7.55, "type": "tap", "key": "btn-conflict-discard-close", "wait_s": 3.0 },
        { "t": 7.85, "type": "mark", "name": "after-discard-close" }
    ]);

    let tree_at = concat!(
        "mark:dirty-mod-1,mark:conflict-1-shown,mark:after-reload,",
        "mark:dirty-mod-2,mark:conflict-2-shown,mark:after-keep-local,",
        "mark:dirty-del-1,mark:conflict-del-1-shown,mark:after-del-keep-local,",
        "mark:dirty-del-2,mark:conflict-del-2-shown,mark:after-discard-close"
    );

    let (child, tree_path) =
        spawn_headless_realtime(&env, "watcher-conflicts", &script, 8.15, tree_at);

    let disk_snapshots = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
    let snapshots_bg = Arc::clone(&disk_snapshots);
    let vault_dir_bg = vault_dir.clone();

    let m_dirty_mod_1 = env.tree_at_file(&tree_path, 0);
    let m_conflict_1 = env.tree_at_file(&tree_path, 1);
    let m_dirty_mod_2 = env.tree_at_file(&tree_path, 3);
    let m_conflict_2 = env.tree_at_file(&tree_path, 4);
    let m_after_keep_local = env.tree_at_file(&tree_path, 5);
    let m_dirty_del_1 = env.tree_at_file(&tree_path, 6);
    let m_conflict_del_1 = env.tree_at_file(&tree_path, 7);
    let m_after_del_keep = env.tree_at_file(&tree_path, 8);
    let m_dirty_del_2 = env.tree_at_file(&tree_path, 9);

    let mutator = thread::spawn(move || {
        // Scenario A: externally modify conflict.md while dirty, then verify disk survived autosave pause.
        wait_for_tree_file(&m_dirty_mod_1);
        fs::write(vault_dir_bg.join("conflict.md"), "EXTERNAL_DISK_V1\n").expect("ext write 1");

        wait_for_tree_file(&m_conflict_1);
        let snap1 = fs::read_to_string(vault_dir_bg.join("conflict.md")).ok();
        snapshots_bg
            .lock()
            .unwrap()
            .push(("conflict-1-disk".to_string(), snap1));

        // Scenario B: externally modify conflict.md again while dirty.
        wait_for_tree_file(&m_dirty_mod_2);
        fs::write(vault_dir_bg.join("conflict.md"), "EXTERNAL_DISK_V2\n").expect("ext write 2");

        wait_for_tree_file(&m_conflict_2);
        let snap2 = fs::read_to_string(vault_dir_bg.join("conflict.md")).ok();
        snapshots_bg
            .lock()
            .unwrap()
            .push(("conflict-2-disk".to_string(), snap2));

        wait_for_tree_file(&m_after_keep_local);
        let snap_kept = fs::read_to_string(vault_dir_bg.join("conflict.md")).ok();
        snapshots_bg
            .lock()
            .unwrap()
            .push(("after-keep-local-disk".to_string(), snap_kept));

        // Scenario C: externally delete remove-me.md while dirty.
        wait_for_tree_file(&m_dirty_del_1);
        fs::remove_file(vault_dir_bg.join("remove-me.md")).expect("ext delete 1");

        wait_for_tree_file(&m_conflict_del_1);
        let snap_del_1 = fs::read_to_string(vault_dir_bg.join("remove-me.md")).ok();
        snapshots_bg
            .lock()
            .unwrap()
            .push(("conflict-del-1-disk".to_string(), snap_del_1));

        wait_for_tree_file(&m_after_del_keep);
        let snap_recreated = fs::read_to_string(vault_dir_bg.join("remove-me.md")).ok();
        snapshots_bg
            .lock()
            .unwrap()
            .push(("after-del-keep-disk".to_string(), snap_recreated));

        // Scenario D: externally delete remove-me.md again while dirty.
        wait_for_tree_file(&m_dirty_del_2);
        fs::remove_file(vault_dir_bg.join("remove-me.md")).expect("ext delete 2");
    });

    finish_headless("watcher-conflicts", child);
    mutator.join().expect("mutator thread finished cleanly");

    let snaps = disk_snapshots.lock().unwrap();
    let snap = |name: &str| -> Option<String> {
        snaps
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| v.clone())
    };

    // Scenario A assertions: banner rendered, autosave did NOT overwrite EXTERNAL_DISK_V1, Reload worked.
    let c1 = load_tree(&env.tree_at_file(&tree_path, 1));
    let banner1 = find_by_key(&c1, "external-conflict-banner").expect("conflict banner 1");
    assert_eq!(banner1.get("role").and_then(Value::as_str), Some("alert"));
    assert!(has_key(&c1, "btn-conflict-reload"));
    assert!(has_key(&c1, "btn-conflict-keep-local"));
    assert!(!has_key(&c1, "btn-conflict-discard-close"));
    assert_eq!(
        snap("conflict-1-disk").as_deref(),
        Some("EXTERNAL_DISK_V1\n"),
        "autosave must be paused during external conflict"
    );

    let after_reload = load_tree(&env.tree_at_file(&tree_path, 2));
    assert!(!has_key(&after_reload, "external-conflict-banner"));
    assert!(has_text(&after_reload, "EXTERNAL_DISK_V1"));

    // Scenario B assertions: banner rendered, autosave paused, Keep Local wrote local buffer to disk.
    let c2 = load_tree(&env.tree_at_file(&tree_path, 4));
    assert!(has_key(&c2, "external-conflict-banner"));
    assert_eq!(
        snap("conflict-2-disk").as_deref(),
        Some("EXTERNAL_DISK_V2\n"),
        "autosave must remain paused during second conflict"
    );

    let after_keep = load_tree(&env.tree_at_file(&tree_path, 5));
    assert!(!has_key(&after_keep, "external-conflict-banner"));
    let kept_disk = snap("after-keep-local-disk").expect("conflict.md exists after Keep Local");
    assert!(
        kept_disk.contains("K2") && kept_disk.contains("EXTERNAL_DISK_V1"),
        "Keep Local must persist local buffer to disk, got: {kept_disk:?}"
    );

    // Scenario C assertions: external delete shows Keep Local + Discard & Close, Keep Local recreates file.
    let c_del_1 = load_tree(&env.tree_at_file(&tree_path, 7));
    assert!(has_key(&c_del_1, "external-conflict-banner"));
    assert!(has_key(&c_del_1, "btn-conflict-keep-local"));
    assert!(has_key(&c_del_1, "btn-conflict-discard-close"));
    assert!(!has_key(&c_del_1, "btn-conflict-reload"));
    assert!(
        snap("conflict-del-1-disk").is_none(),
        "autosave must not silently recreate externally deleted file"
    );

    let after_del_keep = load_tree(&env.tree_at_file(&tree_path, 8));
    assert!(!has_key(&after_del_keep, "external-conflict-banner"));
    let recreated_disk =
        snap("after-del-keep-disk").expect("Keep Local must recreate deleted note on disk");
    assert!(
        recreated_disk.contains("L3"),
        "recreated file must contain local edits, got: {recreated_disk:?}"
    );

    // Scenario D assertions: external delete + Discard & Close closes note cleanly without recreating file.
    let c_del_2 = load_tree(&env.tree_at_file(&tree_path, 10));
    assert!(has_key(&c_del_2, "external-conflict-banner"));
    assert!(has_key(&c_del_2, "btn-conflict-discard-close"));

    let after_discard = load_tree(&env.tree_at_file(&tree_path, 11));
    assert!(!has_key(&after_discard, "external-conflict-banner"));
    assert!(has_key(&after_discard, "empty-editor"));
    assert!(
        !vault_dir.join("remove-me.md").exists(),
        "Discard & Close must not recreate deleted file"
    );
}
