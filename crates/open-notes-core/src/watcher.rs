use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use notify::event::{CreateKind, ModifyKind, RemoveKind, RenameMode};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::error::CoreError;
use crate::index::VaultIndex;
use crate::vault::{strip_markdown_extension, Vault};

/// Default debounce window used to coalesce filesystem bursts into a single batch.
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_millis(160);

const MAX_DEBOUNCE_CAP: Duration = Duration::from_secs(1);
const ENCRYPTED_NOTE_SUFFIX: &str = ".md.enc";

/// Normalized, deduplicated summary of external filesystem changes inside a Vault.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VaultChangeBatch {
    pub upserted_notes: Vec<String>,
    pub removed_notes: Vec<String>,
    pub renamed_notes: Vec<(String, String)>,
    pub tree_changed: bool,
    pub attachments_changed: bool,
    pub needs_full_rescan: bool,
}

impl VaultChangeBatch {
    pub fn is_empty(&self) -> bool {
        self.upserted_notes.is_empty()
            && self.removed_notes.is_empty()
            && self.renamed_notes.is_empty()
            && !self.tree_changed
            && !self.attachments_changed
            && !self.needs_full_rescan
    }

    /// Merges `other` into `self`, reconciling overlapping upserts, removals, and renames.
    pub fn merge(&mut self, other: VaultChangeBatch) {
        let mut upserts: BTreeSet<String> = self.upserted_notes.iter().cloned().collect();
        let mut removals: BTreeSet<String> = self.removed_notes.iter().cloned().collect();

        for path in other.upserted_notes {
            removals.remove(&path);
            upserts.insert(path);
        }
        for path in other.removed_notes {
            upserts.remove(&path);
            removals.insert(path);
        }

        for (from, to) in other.renamed_notes {
            push_chained_rename(&mut self.renamed_notes, from, to);
        }
        self.renamed_notes.retain(|(from, to)| from != to);

        self.upserted_notes = upserts.into_iter().collect();
        self.removed_notes = removals.into_iter().collect();
        self.tree_changed |= other.tree_changed;
        self.attachments_changed |= other.attachments_changed;
        self.needs_full_rescan |= other.needs_full_rescan;
    }
}

/// Summary of how a [`VaultChangeBatch`] was applied to [`VaultIndex`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReconcileStats {
    pub upserted: usize,
    pub removed: usize,
    pub full_rescan: bool,
}

enum RawMsg {
    Event(notify::Result<Event>),
    Stop,
}

/// UI-agnostic debounced recursive filesystem watcher for an open Vault.
///
/// Dropping `VaultWatcher` stops the OS watcher and joins the background debouncer thread.
pub struct VaultWatcher {
    watcher: Option<RecommendedWatcher>,
    raw_tx: Option<Sender<RawMsg>>,
    batch_rx: Receiver<VaultChangeBatch>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for VaultWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VaultWatcher").finish_non_exhaustive()
    }
}

impl VaultWatcher {
    /// Starts watching `vault.root()` recursively, coalescing events over `debounce` and
    /// invoking `on_ready` whenever a non-empty [`VaultChangeBatch`] is enqueued.
    pub fn start<F>(vault: &Vault, debounce: Duration, on_ready: F) -> Result<Self, CoreError>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let root = vault.root().to_path_buf();
        let (raw_tx, raw_rx) = mpsc::channel::<RawMsg>();
        let (batch_tx, batch_rx) = mpsc::channel::<VaultChangeBatch>();

        let cb_tx = raw_tx.clone();
        let mut watcher = RecommendedWatcher::new(
            move |res| {
                let _ = cb_tx.send(RawMsg::Event(res));
            },
            Config::default(),
        )
        .map_err(|e| CoreError::Watcher(format!("failed to initialize watcher: {e}")))?;

        watcher
            .watch(&root, RecursiveMode::Recursive)
            .map_err(|e| CoreError::Watcher(format!("failed to watch {}: {e}", root.display())))?;

        let effective_debounce = if debounce.is_zero() {
            Duration::from_millis(10)
        } else {
            debounce
        };

        let thread = thread::Builder::new()
            .name("open-notes-vault-watcher".to_string())
            .spawn(move || {
                debounce_loop(root, effective_debounce, raw_rx, batch_tx, on_ready);
            })
            .map_err(|e| CoreError::Watcher(format!("failed to spawn watcher thread: {e}")))?;

        Ok(Self {
            watcher: Some(watcher),
            raw_tx: Some(raw_tx),
            batch_rx,
            thread: Some(thread),
        })
    }

    /// Waits up to `timeout` for the next ready batch.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<VaultChangeBatch> {
        self.batch_rx.recv_timeout(timeout).ok()
    }

    /// Drains all currently queued batches without blocking.
    pub fn drain(&self) -> Vec<VaultChangeBatch> {
        let mut out = Vec::new();
        while let Ok(batch) = self.batch_rx.try_recv() {
            out.push(batch);
        }
        out
    }

    /// Drains all currently queued batches and merges them into a single batch, if any.
    pub fn drain_merged(&self) -> Option<VaultChangeBatch> {
        let mut iter = self.drain().into_iter();
        let mut acc = iter.next()?;
        for next in iter {
            acc.merge(next);
        }
        (!acc.is_empty()).then_some(acc)
    }
}

impl Drop for VaultWatcher {
    fn drop(&mut self) {
        // Stop OS notifications first so no further events enter the channel.
        self.watcher.take();
        if let Some(tx) = self.raw_tx.take() {
            let _ = tx.send(RawMsg::Stop);
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

/// Applies a [`VaultChangeBatch`] to `index` using incremental updates, or falls back to
/// `index.scan(vault)` when `batch.needs_full_rescan` is set.
pub fn apply_change_batch(
    vault: &Vault,
    index: &mut VaultIndex,
    batch: &VaultChangeBatch,
) -> Result<ReconcileStats, CoreError> {
    if batch.needs_full_rescan {
        let stats = index.scan(vault)?;
        return Ok(ReconcileStats {
            upserted: stats.indexed + stats.updated,
            removed: stats.removed,
            full_rescan: true,
        });
    }

    let (upserted, removed) =
        index.apply_incremental_changes(vault, &batch.upserted_notes, &batch.removed_notes)?;
    Ok(ReconcileStats {
        upserted,
        removed,
        full_rescan: false,
    })
}

fn debounce_loop<F>(
    vault_root: PathBuf,
    debounce: Duration,
    raw_rx: Receiver<RawMsg>,
    batch_tx: Sender<VaultChangeBatch>,
    on_ready: F,
) where
    F: Fn() + Send + Sync + 'static,
{
    let max_wait = MAX_DEBOUNCE_CAP.max(debounce.saturating_mul(4));
    let mut pending = PendingBatch::default();
    let mut first_event_at: Option<Instant> = None;
    let mut deadline: Option<Instant> = None;

    loop {
        let msg = match deadline {
            None => match raw_rx.recv() {
                Ok(m) => Some(m),
                Err(_) => break,
            },
            Some(dl) => {
                let now = Instant::now();
                if now >= dl {
                    None
                } else {
                    match raw_rx.recv_timeout(dl.saturating_duration_since(now)) {
                        Ok(m) => Some(m),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            }
        };

        match msg {
            Some(RawMsg::Stop) => break,
            Some(RawMsg::Event(ev_res)) => {
                let before_active = pending.has_activity();
                match ev_res {
                    Ok(event) => pending.record_event(&vault_root, event),
                    Err(_) => {
                        pending.needs_full_rescan = true;
                        pending.tree_changed = true;
                    }
                }
                if pending.has_activity() {
                    let now = Instant::now();
                    let start = *first_event_at.get_or_insert(now);
                    let next_dl = (now + debounce).min(start + max_wait);
                    if !before_active || deadline.is_none_or(|d| next_dl >= d) {
                        deadline = Some(next_dl);
                    }
                }
            }
            None => {
                // Debounce window elapsed; flush accumulated events.
                let batch = pending.finalize(&vault_root);
                first_event_at = None;
                deadline = None;
                if !batch.is_empty() {
                    if batch_tx.send(batch).is_err() {
                        break;
                    }
                    on_ready();
                }
            }
        }
    }
}

#[derive(Default)]
struct PendingBatch {
    touched_notes: BTreeSet<String>,
    pending_from_tracked: BTreeMap<usize, PathClassification>,
    pending_from_untracked: Vec<PathClassification>,
    raw_renames: Vec<(String, String)>,
    tree_changed: bool,
    attachments_changed: bool,
    needs_full_rescan: bool,
}

#[derive(Clone, Debug)]
enum PathClassification {
    Note(String),
    AttachmentOrOther,
    Ignored,
}

impl PendingBatch {
    fn has_activity(&self) -> bool {
        !self.touched_notes.is_empty()
            || !self.pending_from_tracked.is_empty()
            || !self.pending_from_untracked.is_empty()
            || !self.raw_renames.is_empty()
            || self.tree_changed
            || self.attachments_changed
            || self.needs_full_rescan
    }

    fn record_event(&mut self, vault_root: &Path, event: Event) {
        if event.need_rescan() {
            self.needs_full_rescan = true;
            self.tree_changed = true;
            return;
        }

        match event.kind {
            EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(_)) => {}

            EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => {
                let mut iter = event.paths.iter();
                if let (Some(from_abs), Some(to_abs)) = (iter.next(), iter.next()) {
                    let from_cls = classify_path(vault_root, from_abs);
                    let to_cls = classify_path(vault_root, to_abs);
                    self.apply_rename_pair(from_cls, to_cls, to_abs);
                }
            }

            EventKind::Modify(ModifyKind::Name(RenameMode::From)) => {
                let tracker = event.tracker();
                for abs in &event.paths {
                    let cls = classify_path(vault_root, abs);
                    if matches!(cls, PathClassification::Ignored) {
                        continue;
                    }
                    if let Some(id) = tracker {
                        if let Some(prev) = self.pending_from_tracked.insert(id, cls) {
                            self.flush_unmatched_from(prev);
                        }
                    } else {
                        self.pending_from_untracked.push(cls);
                    }
                }
            }

            EventKind::Modify(ModifyKind::Name(RenameMode::To)) => {
                let tracker = event.tracker();
                for abs in &event.paths {
                    let to_cls = classify_path(vault_root, abs);
                    let matched_from = tracker
                        .and_then(|id| self.pending_from_tracked.remove(&id))
                        .or_else(|| {
                            if self.pending_from_untracked.len() == 1 {
                                self.pending_from_untracked.pop()
                            } else {
                                None
                            }
                        });

                    if let Some(from_cls) = matched_from {
                        self.apply_rename_pair(from_cls, to_cls, abs);
                    } else {
                        self.record_path(to_cls, abs, false);
                    }
                }
            }

            EventKind::Modify(ModifyKind::Name(RenameMode::Any | RenameMode::Other)) => {
                for abs in &event.paths {
                    let cls = classify_path(vault_root, abs);
                    self.record_path(cls, abs, true);
                }
            }

            EventKind::Create(create_kind) => {
                for abs in &event.paths {
                    let cls = classify_path(vault_root, abs);
                    if matches!(cls, PathClassification::Ignored) {
                        continue;
                    }
                    if create_kind == CreateKind::Folder {
                        // A newly created directory may already have files inside before
                        // recursive inotify attaches a watch to it; request incremental scan.
                        self.tree_changed = true;
                        self.needs_full_rescan = true;
                        continue;
                    }
                    self.record_path(cls, abs, false);
                }
            }

            EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Any | ModifyKind::Other) => {
                for abs in &event.paths {
                    if abs.is_dir() {
                        continue;
                    }
                    match classify_path(vault_root, abs) {
                        PathClassification::Note(rel) => {
                            self.touched_notes.insert(rel);
                        }
                        PathClassification::AttachmentOrOther => {
                            self.attachments_changed = true;
                        }
                        PathClassification::Ignored => {}
                    }
                }
            }

            EventKind::Remove(remove_kind) => {
                for abs in &event.paths {
                    let cls = classify_path(vault_root, abs);
                    if matches!(cls, PathClassification::Ignored) {
                        continue;
                    }
                    if remove_kind == RemoveKind::Folder {
                        self.tree_changed = true;
                        self.needs_full_rescan = true;
                        continue;
                    }
                    match cls {
                        PathClassification::Note(rel) => {
                            self.touched_notes.insert(rel);
                            self.tree_changed = true;
                        }
                        PathClassification::AttachmentOrOther => {
                            self.attachments_changed = true;
                            if remove_kind == RemoveKind::Any {
                                // On platforms that emit RemoveKind::Any for directories, the
                                // path is already gone so is_dir() cannot distinguish folders.
                                self.tree_changed = true;
                                self.needs_full_rescan = true;
                            }
                        }
                        PathClassification::Ignored => {}
                    }
                }
            }

            EventKind::Any | EventKind::Other => {
                for abs in &event.paths {
                    let cls = classify_path(vault_root, abs);
                    self.record_path(cls, abs, true);
                }
            }
        }
    }

    fn apply_rename_pair(
        &mut self,
        from_cls: PathClassification,
        to_cls: PathClassification,
        to_abs: &Path,
    ) {
        if to_abs.is_dir() {
            if !matches!(from_cls, PathClassification::Ignored)
                || !matches!(to_cls, PathClassification::Ignored)
            {
                self.tree_changed = true;
                self.needs_full_rescan = true;
            }
            return;
        }

        match (from_cls, to_cls) {
            (PathClassification::Note(from_rel), PathClassification::Note(to_rel)) => {
                self.touched_notes.insert(from_rel.clone());
                self.touched_notes.insert(to_rel.clone());
                self.push_rename(from_rel, to_rel);
                self.tree_changed = true;
            }
            (PathClassification::Ignored, PathClassification::Note(to_rel)) => {
                // Atomic save (e.g. `.tmpXXXXXX` -> `note.md`).
                self.touched_notes.insert(to_rel);
                self.tree_changed = true;
            }
            (PathClassification::Note(from_rel), PathClassification::Ignored) => {
                self.touched_notes.insert(from_rel);
                self.tree_changed = true;
            }
            (PathClassification::Note(from_rel), PathClassification::AttachmentOrOther) => {
                self.touched_notes.insert(from_rel);
                self.tree_changed = true;
                self.attachments_changed = true;
            }
            (PathClassification::AttachmentOrOther, PathClassification::Note(to_rel)) => {
                self.touched_notes.insert(to_rel);
                self.tree_changed = true;
                self.attachments_changed = true;
            }
            (PathClassification::Ignored, PathClassification::Ignored) => {}
            (
                PathClassification::AttachmentOrOther | PathClassification::Ignored,
                PathClassification::AttachmentOrOther | PathClassification::Ignored,
            ) => {
                self.attachments_changed = true;
                self.tree_changed = true;
                if !to_abs.is_file() {
                    self.needs_full_rescan = true;
                }
            }
        }
    }

    fn record_path(
        &mut self,
        cls: PathClassification,
        abs: &Path,
        rescan_if_missing_non_note: bool,
    ) {
        if matches!(cls, PathClassification::Ignored) {
            return;
        }
        if abs.is_dir() {
            self.tree_changed = true;
            self.needs_full_rescan = true;
            return;
        }
        match cls {
            PathClassification::Note(rel) => {
                self.touched_notes.insert(rel);
                self.tree_changed = true;
            }
            PathClassification::AttachmentOrOther => {
                self.attachments_changed = true;
                if rescan_if_missing_non_note && !abs.is_file() {
                    self.tree_changed = true;
                    self.needs_full_rescan = true;
                }
            }
            PathClassification::Ignored => {}
        }
    }

    fn flush_unmatched_from(&mut self, cls: PathClassification) {
        match cls {
            PathClassification::Note(rel) => {
                self.touched_notes.insert(rel);
                self.tree_changed = true;
            }
            PathClassification::AttachmentOrOther => {
                // An unmatched moved-out non-.md path may be a directory moved outside the Vault.
                self.tree_changed = true;
                self.attachments_changed = true;
                self.needs_full_rescan = true;
            }
            PathClassification::Ignored => {}
        }
    }

    fn push_rename(&mut self, from: String, to: String) {
        push_chained_rename(&mut self.raw_renames, from, to);
    }

    fn finalize(&mut self, vault_root: &Path) -> VaultChangeBatch {
        let tracked = std::mem::take(&mut self.pending_from_tracked);
        for (_, cls) in tracked {
            self.flush_unmatched_from(cls);
        }
        let untracked = std::mem::take(&mut self.pending_from_untracked);
        for cls in untracked {
            self.flush_unmatched_from(cls);
        }

        let touched = std::mem::take(&mut self.touched_notes);
        let raw_renames = std::mem::take(&mut self.raw_renames);
        let tree_changed = std::mem::take(&mut self.tree_changed);
        let attachments_changed = std::mem::take(&mut self.attachments_changed);
        let needs_full_rescan = std::mem::take(&mut self.needs_full_rescan);

        let mut upserted_notes = Vec::new();
        let mut removed_notes = Vec::new();

        for rel in touched {
            let full = vault_root.join(&rel);
            if full.is_file() {
                upserted_notes.push(rel);
            } else {
                removed_notes.push(rel);
            }
        }

        let mut renamed_notes = Vec::new();
        for (from, to) in raw_renames {
            if from == to {
                continue;
            }
            let from_exists = vault_root.join(&from).is_file();
            let to_exists = vault_root.join(&to).is_file();
            if !from_exists
                && to_exists
                && !renamed_notes.iter().any(|(f, t)| f == &from && t == &to)
            {
                renamed_notes.push((from, to));
            }
        }

        VaultChangeBatch {
            upserted_notes,
            removed_notes,
            renamed_notes,
            tree_changed,
            attachments_changed,
            needs_full_rescan,
        }
    }
}

fn classify_path(vault_root: &Path, abs_path: &Path) -> PathClassification {
    let Some(rel) = normalize_relative_path(vault_root, abs_path) else {
        return PathClassification::Ignored;
    };
    if is_ignored_relative_path(&rel) {
        return PathClassification::Ignored;
    }
    let file_name = rel.rsplit('/').next().unwrap_or(&rel);
    if has_encrypted_suffix(file_name) {
        return PathClassification::Ignored;
    }
    if strip_markdown_extension(file_name).is_some() {
        PathClassification::Note(rel)
    } else {
        PathClassification::AttachmentOrOther
    }
}

fn push_chained_rename(renames: &mut Vec<(String, String)>, from: String, to: String) {
    if let Some(existing) = renames.iter_mut().find(|(_, dst)| dst == &from) {
        existing.1 = to;
    } else if !renames.iter().any(|(f, t)| f == &from && t == &to) {
        renames.push((from, to));
    }
}

fn strip_vault_prefix(vault_root: &Path, candidate: &Path) -> Option<PathBuf> {
    if let Ok(rel) = candidate.strip_prefix(vault_root) {
        return Some(rel.to_path_buf());
    }
    // Handle verbatim `\\?\` prefix mismatches cleanly (e.g. Windows canonical vs raw paths).
    let root_str = vault_root.to_str()?;
    let cand_str = candidate.to_str()?;
    let root_clean = root_str.strip_prefix(r"\\?\").unwrap_or(root_str);
    let cand_clean = cand_str.strip_prefix(r"\\?\").unwrap_or(cand_str);
    Path::new(cand_clean)
        .strip_prefix(Path::new(root_clean))
        .ok()
        .map(Path::to_path_buf)
}

fn normalize_relative_path(vault_root: &Path, abs_path: &Path) -> Option<String> {
    let stripped = if let Some(rel) = strip_vault_prefix(vault_root, abs_path) {
        rel
    } else {
        // Walk up ancestors to find the nearest existing ancestor (handles deleted or
        // renamed-from paths under a symlinked Vault root), canonicalize it, and
        // re-append the non-existent suffix segments.
        let mut suffix_rev: Vec<&std::ffi::OsStr> = Vec::new();
        let mut current = Some(abs_path);
        let canonical_rebuilt = loop {
            let p = current?;
            if let Ok(canon) = fs::canonicalize(p) {
                let mut rebuilt = canon;
                for seg in suffix_rev.into_iter().rev() {
                    rebuilt.push(seg);
                }
                break rebuilt;
            }
            let name = p.file_name()?;
            suffix_rev.push(name);
            current = p.parent();
        };
        strip_vault_prefix(vault_root, &canonical_rebuilt)?
    };

    let mut parts = Vec::new();
    for comp in stripped.components() {
        match comp {
            Component::Normal(os) => {
                let s = os.to_str()?;
                parts.push(s);
            }
            Component::CurDir => {}
            _ => return None,
        }
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn is_ignored_relative_path(rel: &str) -> bool {
    let mut last_seg = "";
    for seg in rel.split('/') {
        if seg.is_empty() || seg.starts_with('.') {
            return true;
        }
        last_seg = seg;
    }
    is_temp_or_swap_filename(last_seg)
}

fn is_temp_or_swap_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with('.')
        || lower.ends_with('~')
        || lower.ends_with(".swp")
        || lower.ends_with(".swo")
        || lower.ends_with(".tmp")
        || lower.ends_with(".part")
        || lower.ends_with(".crdownload")
    {
        return true;
    }
    // Emacs auto-save files: `#foo#`
    if name.len() >= 2 && name.starts_with('#') && name.ends_with('#') {
        return true;
    }
    false
}

fn has_encrypted_suffix(file_name: &str) -> bool {
    let bytes = file_name.as_bytes();
    let suffix = ENCRYPTED_NOTE_SUFFIX.as_bytes();
    bytes.len() >= suffix.len() && bytes[bytes.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[cfg(unix)]
    #[test]
    fn normalize_relative_path_handles_deleted_nested_paths_under_symlinked_root() {
        let tmp = TempDir::new().expect("tempdir");
        let real_vault = tmp.path().join("real-vault");
        fs::create_dir_all(real_vault.join("sub")).expect("mkdir");
        let link_vault = tmp.path().join("link-vault");
        std::os::unix::fs::symlink(&real_vault, &link_vault).expect("symlink vault");

        let canonical_root = fs::canonicalize(&real_vault).expect("canonicalize root");

        // Non-existent deleted file inside an existing subdirectory via symlinked root.
        let deleted_file = link_vault.join("sub/deleted.md");
        assert_eq!(
            normalize_relative_path(&canonical_root, &deleted_file).as_deref(),
            Some("sub/deleted.md")
        );

        // Non-existent deleted file inside a deleted nested directory via symlinked root.
        let deleted_nested = link_vault.join("gone-dir/deep/renamed-from.md");
        assert_eq!(
            normalize_relative_path(&canonical_root, &deleted_nested).as_deref(),
            Some("gone-dir/deep/renamed-from.md")
        );

        // Path outside the Vault root still returns None.
        let outside = tmp.path().join("other/note.md");
        assert_eq!(normalize_relative_path(&canonical_root, &outside), None);
    }

    #[test]
    fn strip_vault_prefix_handles_verbatim_prefix_mismatch() {
        #[cfg(windows)]
        {
            let root = Path::new(r"\\?\C:\Vaults\Notes");
            let cand = Path::new(r"C:\Vaults\Notes\sub\a.md");
            assert_eq!(
                strip_vault_prefix(root, cand),
                Some(PathBuf::from(r"sub\a.md"))
            );
        }
        #[cfg(not(windows))]
        {
            let root = Path::new(r"\\?\/vaults/notes");
            let cand = Path::new("/vaults/notes/sub/a.md");
            assert_eq!(
                strip_vault_prefix(root, cand),
                Some(PathBuf::from("sub/a.md"))
            );
        }
    }
}
