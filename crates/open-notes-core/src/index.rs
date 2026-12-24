use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::attachment::{validate_attachments_folder, validate_relative_config_path};
use crate::error::CoreError;
use crate::vault::{strip_markdown_extension, Vault, LOCAL_DIR, OPEN_NOTES_DIR};

pub const INDEX_FILE: &str = "index.sqlite3";
pub const INDEX_SCHEMA_VERSION: i32 = 1;
const ENCRYPTED_NOTE_SUFFIX: &str = ".md.enc";

/// Summary counts returned by incremental scans and full rebuilds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStats {
    pub indexed: usize,
    pub updated: usize,
    pub removed: usize,
    pub skipped: usize,
    pub total: usize,
}

/// Ranked search result returned by [`VaultIndex::search`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub relative_path: String,
    pub title: String,
    pub snippet: String,
    pub rank: f64,
}

struct ExistingRow {
    mtime_ns: i64,
    size_bytes: i64,
    content_hash: String,
}

struct DiskCandidate {
    relative_path: String,
    title: String,
    abs_path: PathBuf,
    mtime_ns: i64,
    size_bytes: i64,
}

struct IndexFilters {
    excluded_folder: Option<String>,
    protected_paths: Vec<String>,
}

fn load_index_filters(vault: &Vault) -> Result<IndexFilters, CoreError> {
    let cfg = vault.config()?;
    let excluded_folder = validate_attachments_folder(&cfg.attachments_folder).ok();
    Ok(IndexFilters {
        excluded_folder,
        protected_paths: cfg.protected_paths,
    })
}

fn read_note_body_and_hash(path: &Path) -> Option<(String, String)> {
    let bytes = fs::read(path).ok()?;
    let body = std::str::from_utf8(&bytes).ok()?.to_string();
    let content_hash = blake3::hash(&bytes).to_hex().to_string();
    Some((body, content_hash))
}

fn normalize_relative_for_match(raw: &str) -> String {
    raw.trim()
        .replace('\\', "/")
        .split('/')
        .filter(|seg| !seg.is_empty() && *seg != ".")
        .collect::<Vec<_>>()
        .join("/")
}

/// Returns `true` if a Vault-relative path is a Protected Note artifact (`.md.enc`)
/// or matches an entry in `protected_paths` (exact file or full folder-segment prefix).
pub fn is_protected_path(relative_path: &str, protected_paths: &[String]) -> bool {
    let rel = normalize_relative_for_match(relative_path);
    if rel.is_empty() {
        return false;
    }
    if has_encrypted_suffix(&rel) {
        return true;
    }
    for raw in protected_paths {
        let Ok(clean) = validate_relative_config_path("protectedPaths", raw) else {
            continue;
        };
        if rel == clean {
            return true;
        }
        if let Some(rest) = rel.strip_prefix(&clean) {
            if rest.starts_with('/') {
                return true;
            }
        }
    }
    false
}

pub struct VaultIndex {
    conn: Connection,
}

impl std::fmt::Debug for VaultIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VaultIndex").finish_non_exhaustive()
    }
}

impl VaultIndex {
    pub fn index_path(vault: &Vault) -> PathBuf {
        vault
            .root()
            .join(OPEN_NOTES_DIR)
            .join(LOCAL_DIR)
            .join(INDEX_FILE)
    }

    pub fn open(vault: &Vault) -> Result<Self, CoreError> {
        let path = Self::index_path(vault);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| index_err(format!("create local dir: {e}")))?;
        }

        match open_and_verify(&path) {
            Ok(conn) => Ok(Self { conn }),
            Err(_first_err) => {
                remove_index_files(&path);
                let conn = open_and_verify(&path)?;
                Ok(Self { conn })
            }
        }
    }

    pub fn scan(&mut self, vault: &Vault) -> Result<IndexStats, CoreError> {
        let filters = load_index_filters(vault)?;

        let mut candidates = Vec::new();
        let mut visited_dirs = HashSet::new();
        visited_dirs.insert(vault.root().to_path_buf());
        collect_candidates(
            vault.root(),
            vault.root(),
            "",
            &filters,
            &mut visited_dirs,
            &mut candidates,
        )?;

        let existing = load_existing_rows(&self.conn)?;
        let tx = self.conn.transaction().map_err(map_sql)?;

        let mut stats = IndexStats::default();
        let mut seen: HashSet<String> = HashSet::with_capacity(candidates.len());

        for candidate in candidates {
            if let Some(prev) = existing.get(&candidate.relative_path) {
                if prev.mtime_ns == candidate.mtime_ns && prev.size_bytes == candidate.size_bytes {
                    seen.insert(candidate.relative_path);
                    stats.skipped += 1;
                    continue;
                }
            }

            let Some((body, content_hash)) = read_note_body_and_hash(&candidate.abs_path) else {
                continue;
            };

            if let Some(prev) = existing.get(&candidate.relative_path) {
                if prev.content_hash == content_hash {
                    tx.execute(
                        "UPDATE notes SET mtime_ns = ?1, size_bytes = ?2 WHERE relative_path = ?3",
                        params![
                            candidate.mtime_ns,
                            candidate.size_bytes,
                            candidate.relative_path
                        ],
                    )
                    .map_err(map_sql)?;
                    seen.insert(candidate.relative_path);
                    stats.skipped += 1;
                    continue;
                }
                upsert_row(&tx, &candidate, &content_hash, &body)?;
                seen.insert(candidate.relative_path);
                stats.updated += 1;
            } else {
                upsert_row(&tx, &candidate, &content_hash, &body)?;
                seen.insert(candidate.relative_path);
                stats.indexed += 1;
            }
        }

        for old_path in existing.keys() {
            if !seen.contains(old_path) {
                delete_row(&tx, old_path)?;
                stats.removed += 1;
            }
        }

        stats.total = tx
            .query_row("SELECT COUNT(*) FROM notes", [], |row| row.get::<_, i64>(0))
            .map_err(map_sql)? as usize;

        tx.commit().map_err(map_sql)?;
        Ok(stats)
    }

    /// Drops and recreates the Index schema, then performs a full scan.
    pub fn rebuild(&mut self, vault: &Vault) -> Result<IndexStats, CoreError> {
        {
            let tx = self.conn.transaction().map_err(map_sql)?;
            tx.execute_batch(
                "DROP TABLE IF EXISTS notes_fts;
                 DROP TABLE IF EXISTS notes;",
            )
            .map_err(map_sql)?;
            create_schema(&tx)?;
            tx.commit().map_err(map_sql)?;
        }
        self.scan(vault)
    }

    pub fn upsert_note(&mut self, vault: &Vault, relative_path: &str) -> Result<bool, CoreError> {
        let filters = load_index_filters(vault)?;

        let Some(candidate) = resolve_eligible_note(vault.root(), relative_path, &filters) else {
            self.remove_note(relative_path)?;
            return Ok(false);
        };

        let Some((body, content_hash)) = read_note_body_and_hash(&candidate.abs_path) else {
            self.remove_note(relative_path)?;
            return Ok(false);
        };

        let tx = self.conn.transaction().map_err(map_sql)?;
        upsert_row(&tx, &candidate, &content_hash, &body)?;
        tx.commit().map_err(map_sql)?;
        Ok(true)
    }

    pub fn remove_note(&mut self, relative_path: &str) -> Result<(), CoreError> {
        let tx = self.conn.transaction().map_err(map_sql)?;
        delete_row(&tx, relative_path)?;
        tx.commit().map_err(map_sql)?;
        Ok(())
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchResult>, CoreError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let limit_i64 = limit.min(i64::MAX as usize) as i64;

        let trimmed = query.trim();
        if trimmed.is_empty() {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT relative_path, title
                     FROM notes
                     ORDER BY LOWER(relative_path) ASC, relative_path ASC
                     LIMIT ?1",
                )
                .map_err(map_sql)?;
            let rows = stmt
                .query_map(params![limit_i64], |row| {
                    Ok(SearchResult {
                        relative_path: row.get(0)?,
                        title: row.get(1)?,
                        snippet: String::new(),
                        rank: 0.0,
                    })
                })
                .map_err(map_sql)?;
            return rows.collect::<Result<Vec<_>, _>>().map_err(map_sql);
        }

        let Some(fts_query) = build_fts_query(trimmed) else {
            return Ok(Vec::new());
        };

        let mut stmt = self
            .conn
            .prepare(
                "SELECT
                     n.relative_path,
                     n.title,
                     snippet(notes_fts, 2, '', '', '…', 12) AS snip,
                     bm25(notes_fts, 10.0, 5.0, 1.0) AS score
                 FROM notes_fts
                 JOIN notes n ON n.relative_path = notes_fts.relative_path
                 WHERE notes_fts MATCH ?1
                 ORDER BY score ASC, LOWER(n.relative_path) ASC, n.relative_path ASC
                 LIMIT ?2",
            )
            .map_err(map_sql)?;
        let rows = stmt
            .query_map(params![fts_query, limit_i64], |row| {
                let raw_snip: String = row.get(2)?;
                Ok(SearchResult {
                    relative_path: row.get(0)?,
                    title: row.get(1)?,
                    snippet: normalize_snippet(&raw_snip),
                    rank: row.get(3)?,
                })
            })
            .map_err(map_sql)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql)
    }
}

fn has_encrypted_suffix(path: &str) -> bool {
    let bytes = path.as_bytes();
    let suffix = ENCRYPTED_NOTE_SUFFIX.as_bytes();
    bytes.len() >= suffix.len() && bytes[bytes.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

fn is_under_folder(relative_path: &str, folder: &str) -> bool {
    if relative_path == folder {
        return true;
    }
    relative_path
        .strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn open_and_verify(path: &Path) -> Result<Connection, CoreError> {
    let conn = Connection::open(path).map_err(map_sql)?;
    conn.busy_timeout(std::time::Duration::from_millis(2000))
        .map_err(map_sql)?;

    let check: String = conn
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(map_sql)?;
    if check != "ok" {
        return Err(index_err(format!("integrity check failed: {check}")));
    }

    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(map_sql)?;
    let has_tables = table_exists(&conn, "notes")? && table_exists(&conn, "notes_fts")?;

    if version == 0 && !has_tables {
        create_schema(&conn)?;
    } else if version != INDEX_SCHEMA_VERSION || !has_tables {
        return Err(index_err(format!(
            "incompatible schema version {version} (expected {INDEX_SCHEMA_VERSION})"
        )));
    }

    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;",
    )
    .map_err(map_sql)?;

    Ok(conn)
}

fn table_exists(conn: &Connection, name: &str) -> Result<bool, CoreError> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![name],
            |row| row.get(0),
        )
        .map_err(map_sql)?;
    Ok(count > 0)
}

fn create_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS notes (
             relative_path TEXT PRIMARY KEY,
             title TEXT NOT NULL,
             mtime_ns INTEGER NOT NULL,
             size_bytes INTEGER NOT NULL,
             content_hash TEXT NOT NULL
         );
         CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
             title,
             relative_path,
             body,
             tokenize = 'unicode61 remove_diacritics 2'
         );
         PRAGMA user_version = {INDEX_SCHEMA_VERSION};"
    ))
    .map_err(map_sql)
}

fn remove_index_files(path: &Path) {
    let _ = fs::remove_file(path);
    let mut wal = path.as_os_str().to_os_string();
    wal.push("-wal");
    let _ = fs::remove_file(PathBuf::from(wal));
    let mut shm = path.as_os_str().to_os_string();
    shm.push("-shm");
    let _ = fs::remove_file(PathBuf::from(shm));
}

fn load_existing_rows(conn: &Connection) -> Result<HashMap<String, ExistingRow>, CoreError> {
    let mut stmt = conn
        .prepare("SELECT relative_path, mtime_ns, size_bytes, content_hash FROM notes")
        .map_err(map_sql)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                ExistingRow {
                    mtime_ns: row.get(1)?,
                    size_bytes: row.get(2)?,
                    content_hash: row.get(3)?,
                },
            ))
        })
        .map_err(map_sql)?;

    let mut out = HashMap::new();
    for item in rows {
        let (path, row) = item.map_err(map_sql)?;
        out.insert(path, row);
    }
    Ok(out)
}

fn upsert_row(
    conn: &Connection,
    candidate: &DiskCandidate,
    content_hash: &str,
    body: &str,
) -> Result<(), CoreError> {
    conn.execute(
        "DELETE FROM notes_fts WHERE relative_path = ?1",
        params![candidate.relative_path],
    )
    .map_err(map_sql)?;
    conn.execute(
        "INSERT INTO notes (relative_path, title, mtime_ns, size_bytes, content_hash)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(relative_path) DO UPDATE SET
             title = excluded.title,
             mtime_ns = excluded.mtime_ns,
             size_bytes = excluded.size_bytes,
             content_hash = excluded.content_hash",
        params![
            candidate.relative_path,
            candidate.title,
            candidate.mtime_ns,
            candidate.size_bytes,
            content_hash,
        ],
    )
    .map_err(map_sql)?;
    conn.execute(
        "INSERT INTO notes_fts (title, relative_path, body) VALUES (?1, ?2, ?3)",
        params![candidate.title, candidate.relative_path, body],
    )
    .map_err(map_sql)?;
    Ok(())
}

fn delete_row(conn: &Connection, relative_path: &str) -> Result<(), CoreError> {
    conn.execute(
        "DELETE FROM notes_fts WHERE relative_path = ?1",
        params![relative_path],
    )
    .map_err(map_sql)?;
    conn.execute(
        "DELETE FROM notes WHERE relative_path = ?1",
        params![relative_path],
    )
    .map_err(map_sql)?;
    Ok(())
}

fn collect_candidates(
    vault_root: &Path,
    dir: &Path,
    rel_prefix: &str,
    filters: &IndexFilters,
    visited_dirs: &mut HashSet<PathBuf>,
    out: &mut Vec<DiskCandidate>,
) -> Result<(), CoreError> {
    let entries = fs::read_dir(dir).map_err(|e| index_err(format!("read dir: {e}")))?;
    for item in entries {
        let Ok(item) = item else {
            continue;
        };
        let file_name_os = item.file_name();
        let Some(file_name) = file_name_os.to_str() else {
            continue;
        };
        if file_name.starts_with('.') {
            continue;
        }

        let path = item.path();
        let Ok(canonical) = fs::canonicalize(&path) else {
            continue;
        };
        if !canonical.starts_with(vault_root) {
            continue;
        }

        let relative_path = if rel_prefix.is_empty() {
            file_name.to_string()
        } else {
            format!("{rel_prefix}/{file_name}")
        };

        if canonical.is_dir() {
            if filters
                .excluded_folder
                .as_deref()
                .is_some_and(|ex| is_under_folder(&relative_path, ex))
            {
                continue;
            }
            if is_protected_path(&relative_path, &filters.protected_paths) {
                continue;
            }
            if !visited_dirs.insert(canonical.clone()) {
                continue;
            }
            collect_candidates(
                vault_root,
                &path,
                &relative_path,
                filters,
                visited_dirs,
                out,
            )?;
            visited_dirs.remove(&canonical);
        } else if canonical.is_file() {
            if is_protected_path(&relative_path, &filters.protected_paths) {
                continue;
            }
            let Some(stem) = strip_markdown_extension(file_name) else {
                continue;
            };
            let Ok(meta) = fs::metadata(&canonical) else {
                continue;
            };
            let (mtime_ns, size_bytes) = file_fingerprint(&meta);
            out.push(DiskCandidate {
                relative_path,
                title: stem.to_string(),
                abs_path: canonical,
                mtime_ns,
                size_bytes,
            });
        }
    }
    Ok(())
}

fn resolve_eligible_note(
    vault_root: &Path,
    relative_path: &str,
    filters: &IndexFilters,
) -> Option<DiskCandidate> {
    let clean = validate_relative_config_path("notePath", relative_path).ok()?;
    if is_protected_path(&clean, &filters.protected_paths) {
        return None;
    }
    if filters
        .excluded_folder
        .as_deref()
        .is_some_and(|ex| is_under_folder(&clean, ex))
    {
        return None;
    }
    let file_name = clean.rsplit('/').next()?;
    let title = strip_markdown_extension(file_name)?.to_string();

    let target = vault_root.join(&clean);
    let canonical = fs::canonicalize(&target).ok()?;
    if !canonical.starts_with(vault_root) || !canonical.is_file() {
        return None;
    }
    let meta = fs::metadata(&canonical).ok()?;
    let (mtime_ns, size_bytes) = file_fingerprint(&meta);

    Some(DiskCandidate {
        relative_path: clean,
        title,
        abs_path: canonical,
        mtime_ns,
        size_bytes,
    })
}

fn file_fingerprint(meta: &fs::Metadata) -> (i64, i64) {
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos().min(i64::MAX as u128) as i64)
        .unwrap_or(0);
    let size_bytes = meta.len().min(i64::MAX as u64) as i64;
    (mtime_ns, size_bytes)
}

fn build_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty())
        .map(|t| t.replace('"', ""))
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.is_empty() {
        return None;
    }

    let last = tokens.len() - 1;
    let parts: Vec<String> = tokens
        .into_iter()
        .enumerate()
        .map(|(idx, tok)| {
            if idx == last {
                format!("\"{tok}\"*")
            } else {
                format!("\"{tok}\"")
            }
        })
        .collect();
    Some(parts.join(" "))
}

fn normalize_snippet(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn index_err(message: String) -> CoreError {
    CoreError::Index(message)
}

fn map_sql(err: rusqlite::Error) -> CoreError {
    CoreError::Index(err.to_string())
}
