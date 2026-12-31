use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::{params, types::Value as SqlValue, Connection};
use serde::{Deserialize, Serialize};

use crate::attachment::{validate_attachments_folder, validate_relative_config_path};
use crate::error::CoreError;
use crate::markdown::{
    extract_links, extract_tags, is_external_url, is_markdown_note_href, normalize_tag,
    parse_frontmatter, parse_wikilink_inner, percent_decode, strip_frontmatter, LinkKind,
    NotePropertyEntry, PropertyValueKind,
};
use crate::vault::{strip_markdown_extension, Vault, LOCAL_DIR, OPEN_NOTES_DIR};

pub const INDEX_FILE: &str = "index.sqlite3";
pub const INDEX_SCHEMA_VERSION: i32 = 2;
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

/// Hierarchical Vault-wide Tag tree node with deduplicated aggregated Note counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagTreeNode {
    pub name: String,
    pub full_tag: String,
    pub note_count: usize,
    pub children: Vec<TagTreeNode>,
}

/// A single link occurrence within a Backlink source Note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BacklinkOccurrence {
    pub snippet: String,
    pub byte_offset: usize,
}

/// Incoming Backlinks grouped by source Note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BacklinkGroup {
    pub source_path: String,
    pub source_title: String,
    pub count: usize,
    pub occurrences: Vec<BacklinkOccurrence>,
}

/// Input describing a link clicked or followed by the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTargetInput {
    /// Raw interior of `[[...]]` (may contain `#heading` and/or `|display`).
    Wikilink(String),
    /// Raw href from `[label](href)` (may be external URL or relative path with `#heading`).
    MarkdownHref(String),
}

/// Actionable outcome of resolving a link from a source Note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkResolution {
    OpenExisting(String),
    CreateNote(String),
    OpenExternal(String),
    Invalid(String),
}

/// In-memory snapshot of eligible Notes and their Note Aliases for deterministic link resolution.
#[derive(Debug, Clone, Default)]
pub(crate) struct ResolutionSnapshot {
    /// All Vault-relative Note paths sorted deterministically (case-insensitive, then exact).
    pub notes: Vec<String>,
    /// Exact relative_path set for O(1) lookup.
    pub exact_set: HashSet<String>,
    /// Lowercase relative_path -> first matching canonical path.
    pub lower_map: HashMap<String, String>,
    /// `(alias_lower -> Vec<relative_path>)` sorted deterministically.
    pub aliases: HashMap<String, Vec<String>>,
}

impl ResolutionSnapshot {
    pub(crate) fn from_entries(mut notes: Vec<String>, alias_pairs: Vec<(String, String)>) -> Self {
        notes.sort_by(|a, b| {
            a.to_lowercase()
                .cmp(&b.to_lowercase())
                .then_with(|| a.cmp(b))
        });
        notes.dedup();

        let mut exact_set = HashSet::with_capacity(notes.len());
        let mut lower_map = HashMap::with_capacity(notes.len());
        for path in &notes {
            exact_set.insert(path.clone());
            lower_map
                .entry(path.to_lowercase())
                .or_insert_with(|| path.clone());
        }

        let mut aliases: HashMap<String, Vec<String>> = HashMap::new();
        for (rel_path, alias) in alias_pairs {
            let lower = alias.to_lowercase();
            let list = aliases.entry(lower).or_default();
            if !list.iter().any(|existing| existing == &rel_path) {
                list.push(rel_path);
            }
        }
        for list in aliases.values_mut() {
            list.sort_by(|a, b| {
                a.to_lowercase()
                    .cmp(&b.to_lowercase())
                    .then_with(|| a.cmp(b))
            });
        }

        Self {
            notes,
            exact_set,
            lower_map,
            aliases,
        }
    }

    pub(crate) fn resolve_wikilink(
        &self,
        source_path: &str,
        raw_target: &str,
    ) -> Option<(String, bool)> {
        let cleaned = raw_target.trim().replace('\\', "/");
        let cleaned = cleaned.trim_start_matches("./");
        if cleaned.is_empty() {
            return None;
        }

        let candidate_with_md = if strip_markdown_extension(cleaned).is_some() {
            cleaned.to_string()
        } else {
            format!("{cleaned}.md")
        };

        // 1. Exact Vault-relative path (exact case before case-insensitive).
        if self.exact_set.contains(&candidate_with_md) {
            return Some((candidate_with_md, false));
        }
        if let Some(found) = self.lower_map.get(&candidate_with_md.to_lowercase()) {
            return Some((found.clone(), false));
        }

        // If the target specifies a folder path, don't fall back to bare stem matching;
        // still allow alias match in case an alias contains `/`.
        let source_dir = parent_dir(source_path);
        if !cleaned.contains('/') {
            let target_stem = strip_markdown_extension(cleaned).unwrap_or(cleaned);
            let target_stem_lower = target_stem.to_lowercase();

            // 2. Same-folder stem match (exact case before case-insensitive).
            if let Some(found) =
                self.find_stem_match(target_stem, &target_stem_lower, Some(source_dir))
            {
                return Some((found, false));
            }

            // 3. Lexicographically smallest Vault path with matching stem (exact before case-insensitive).
            if let Some(found) = self.find_stem_match(target_stem, &target_stem_lower, None) {
                return Some((found, false));
            }
        }

        // 4. Note Alias match (same-folder before lexicographically smallest path).
        let alias_key = cleaned.to_lowercase();
        if let Some(candidates) = self.aliases.get(&alias_key) {
            if let Some(same_folder) = candidates.iter().find(|p| parent_dir(p) == source_dir) {
                return Some((same_folder.clone(), true));
            }
            if let Some(first) = candidates.first() {
                return Some((first.clone(), true));
            }
        }

        None
    }

    pub(crate) fn resolve_relative_link(
        &self,
        source_path: &str,
        decoded_target: &str,
    ) -> Option<String> {
        let resolved = resolve_relative_vault_path_core(source_path, decoded_target)?;
        let candidate_with_md = if strip_markdown_extension(&resolved).is_some() {
            resolved
        } else {
            format!("{resolved}.md")
        };

        if self.exact_set.contains(&candidate_with_md) {
            return Some(candidate_with_md);
        }
        self.lower_map
            .get(&candidate_with_md.to_lowercase())
            .cloned()
    }

    fn find_stem_match(
        &self,
        exact_stem: &str,
        lower_stem: &str,
        required_dir: Option<&str>,
    ) -> Option<String> {
        let mut ci_fallback: Option<&String> = None;
        for path in &self.notes {
            if let Some(dir) = required_dir {
                if parent_dir(path) != dir {
                    continue;
                }
            }
            let file_name = path.rsplit('/').next().unwrap_or(path);
            let Some(stem) = strip_markdown_extension(file_name) else {
                continue;
            };
            if stem == exact_stem {
                return Some(path.clone());
            }
            if ci_fallback.is_none() && stem.to_lowercase() == lower_stem {
                ci_fallback = Some(path);
            }
        }
        ci_fallback.cloned()
    }
}

pub(crate) fn parent_dir(relative_path: &str) -> &str {
    relative_path
        .rsplit_once('/')
        .map_or("", |(parent, _)| parent)
}

/// Resolves a Vault-relative path from `source_path`'s parent directory, returning `None`
/// if the path attempts traversal outside the Vault root or contains invalid segments.
pub(crate) fn resolve_relative_vault_path_core(
    source_path: &str,
    decoded_href: &str,
) -> Option<String> {
    let trimmed = decoded_href.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains('\\')
    {
        return None;
    }

    let mut parts: Vec<String> = source_path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    // Drop the source filename to start from its parent directory.
    let _ = parts.pop();

    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop()?;
            continue;
        }
        if seg.contains('/') || seg.contains('\\') {
            return None;
        }
        parts.push(seg.to_string());
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

struct ExistingRow {
    mtime_ns: i64,
    size_bytes: i64,
    content_hash: String,
}

pub(crate) struct DiskCandidate {
    pub(crate) relative_path: String,
    pub(crate) title: String,
    pub(crate) abs_path: PathBuf,
    pub(crate) mtime_ns: i64,
    pub(crate) size_bytes: i64,
}

pub(crate) struct IndexFilters {
    pub(crate) excluded_folder: Option<String>,
    pub(crate) protected_paths: Vec<String>,
}

pub(crate) fn load_index_filters(vault: &Vault) -> Result<IndexFilters, CoreError> {
    let cfg = vault.config()?;
    let excluded_folder = validate_attachments_folder(&cfg.attachments_folder).ok();
    Ok(IndexFilters {
        excluded_folder,
        protected_paths: cfg.protected_paths,
    })
}

pub(crate) fn collect_eligible_candidates(
    vault: &Vault,
) -> Result<(IndexFilters, Vec<DiskCandidate>), CoreError> {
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
    Ok((filters, candidates))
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
        let (_filters, candidates) = collect_eligible_candidates(vault)?;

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

            let Some((raw_content, content_hash)) = read_note_body_and_hash(&candidate.abs_path)
            else {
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
                upsert_row(&tx, &candidate, &content_hash, &raw_content)?;
                seen.insert(candidate.relative_path);
                stats.updated += 1;
            } else {
                upsert_row(&tx, &candidate, &content_hash, &raw_content)?;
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

        if stats.indexed > 0 || stats.updated > 0 || stats.removed > 0 {
            re_resolve_all_links(&tx)?;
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
                "DROP TABLE IF EXISTS note_links;
                 DROP TABLE IF EXISTS note_properties;
                 DROP TABLE IF EXISTS note_aliases;
                 DROP TABLE IF EXISTS note_tags;
                 DROP TABLE IF EXISTS notes_fts;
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

        let Some((raw_content, content_hash)) = read_note_body_and_hash(&candidate.abs_path) else {
            self.remove_note(relative_path)?;
            return Ok(false);
        };

        let tx = self.conn.transaction().map_err(map_sql)?;
        upsert_row(&tx, &candidate, &content_hash, &raw_content)?;
        re_resolve_all_links(&tx)?;
        tx.commit().map_err(map_sql)?;
        Ok(true)
    }

    pub fn remove_note(&mut self, relative_path: &str) -> Result<(), CoreError> {
        let tx = self.conn.transaction().map_err(map_sql)?;
        delete_row(&tx, relative_path)?;
        re_resolve_all_links(&tx)?;
        tx.commit().map_err(map_sql)?;
        Ok(())
    }

    /// Atomically applies a batch of incremental Note upserts and removals in a single
    /// SQLite transaction, respecting Protected Notes and attachments exclusions, and
    /// re-resolves links once at the end.
    pub(crate) fn apply_incremental_changes(
        &mut self,
        vault: &Vault,
        upserts: &[String],
        removals: &[String],
    ) -> Result<(usize, usize), CoreError> {
        if upserts.is_empty() && removals.is_empty() {
            return Ok((0, 0));
        }

        let filters = load_index_filters(vault)?;
        let tx = self.conn.transaction().map_err(map_sql)?;

        let mut removed_count = 0usize;
        for rel in removals {
            let deleted = delete_row_counted(&tx, rel)?;
            if deleted {
                removed_count += 1;
            }
        }

        let mut upserted_count = 0usize;
        for rel in upserts {
            let Some(candidate) = resolve_eligible_note(vault.root(), rel, &filters) else {
                if delete_row_counted(&tx, rel)? {
                    removed_count += 1;
                }
                continue;
            };
            let Some((raw_content, content_hash)) = read_note_body_and_hash(&candidate.abs_path)
            else {
                if delete_row_counted(&tx, rel)? {
                    removed_count += 1;
                }
                continue;
            };
            upsert_row(&tx, &candidate, &content_hash, &raw_content)?;
            upserted_count += 1;
        }

        if upserted_count > 0 || removed_count > 0 {
            re_resolve_all_links(&tx)?;
        }

        tx.commit().map_err(map_sql)?;
        Ok((upserted_count, removed_count))
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchResult>, CoreError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let limit_i64 = limit.min(i64::MAX as usize) as i64;
        let parsed = parse_search_query(query);

        if parsed.tags.is_empty() && parsed.free_text.is_empty() {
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

        let fts_query = if parsed.free_text.is_empty() {
            None
        } else {
            match build_fts_query(&parsed.free_text) {
                Some(q) => Some(q),
                None => {
                    if parsed.tags.is_empty() {
                        return Ok(Vec::new());
                    }
                    None
                }
            }
        };

        let mut sql = String::new();
        let mut bound: Vec<SqlValue> = Vec::new();

        if let Some(fts) = fts_query {
            sql.push_str(
                "SELECT
                     n.relative_path,
                     n.title,
                     snippet(notes_fts, 4, '', '', '…', 12) AS snip,
                     bm25(notes_fts, 10.0, 5.0, 8.0, 3.0, 1.0) AS score
                 FROM notes_fts
                 JOIN notes n ON n.relative_path = notes_fts.relative_path
                 WHERE notes_fts MATCH ?",
            );
            bound.push(SqlValue::Text(fts));
            append_tag_filters(&mut sql, &mut bound, &parsed.tags);
            sql.push_str(
                " ORDER BY score ASC, LOWER(n.relative_path) ASC, n.relative_path ASC LIMIT ?",
            );
            bound.push(SqlValue::Integer(limit_i64));

            let mut stmt = self.conn.prepare(&sql).map_err(map_sql)?;
            let rows = stmt
                .query_map(rusqlite::params_from_iter(bound), |row| {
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
        } else {
            sql.push_str("SELECT n.relative_path, n.title FROM notes n WHERE 1=1");
            append_tag_filters(&mut sql, &mut bound, &parsed.tags);
            sql.push_str(" ORDER BY LOWER(n.relative_path) ASC, n.relative_path ASC LIMIT ?");
            bound.push(SqlValue::Integer(limit_i64));

            let mut stmt = self.conn.prepare(&sql).map_err(map_sql)?;
            let rows = stmt
                .query_map(rusqlite::params_from_iter(bound), |row| {
                    Ok(SearchResult {
                        relative_path: row.get(0)?,
                        title: row.get(1)?,
                        snippet: String::new(),
                        rank: 0.0,
                    })
                })
                .map_err(map_sql)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sql)
        }
    }

    /// Returns parsed Frontmatter properties for an indexed Note in original key order.
    pub fn get_note_properties(
        &self,
        relative_path: &str,
    ) -> Result<Vec<NotePropertyEntry>, CoreError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT prop_order, prop_key, prop_value, value_kind
                 FROM note_properties
                 WHERE relative_path = ?1
                 ORDER BY prop_order ASC, rowid ASC",
            )
            .map_err(map_sql)?;

        let rows = stmt
            .query_map(params![relative_path], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(map_sql)?;

        let mut grouped: Vec<(i64, NotePropertyEntry)> = Vec::new();
        for item in rows {
            let (order, key, val, kind_str) = item.map_err(map_sql)?;
            if let Some((last_order, entry)) = grouped.last_mut() {
                if *last_order == order && entry.key == key {
                    entry.values.push(val);
                    continue;
                }
            }
            grouped.push((
                order,
                NotePropertyEntry {
                    key,
                    values: vec![val],
                    value_kind: PropertyValueKind::from_db(&kind_str),
                },
            ));
        }

        Ok(grouped.into_iter().map(|(_, e)| e).collect())
    }

    /// Returns the Vault-wide hierarchical Tag tree with deduplicated aggregated Note counts.
    pub fn list_tag_tree(&self) -> Result<Vec<TagTreeNode>, CoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT relative_path, tag FROM note_tags")
            .map_err(map_sql)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(map_sql)?;

        let mut root = TagTreeBuilder::default();
        for item in rows {
            let (path, tag) = item.map_err(map_sql)?;
            let segments: Vec<&str> = tag.split('/').filter(|s| !s.is_empty()).collect();
            if segments.is_empty() {
                continue;
            }
            root.insert(&segments, &path);
        }

        Ok(root.finish())
    }

    /// Returns incoming explicit Backlinks targeting `target_relative_path`,
    /// grouped by source Note in deterministic order.
    pub fn get_backlinks(
        &self,
        target_relative_path: &str,
    ) -> Result<Vec<BacklinkGroup>, CoreError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT l.source_path, n.title, l.snippet, l.byte_offset
                 FROM note_links l
                 JOIN notes n ON n.relative_path = l.source_path
                 WHERE l.target_path = ?1
                 ORDER BY LOWER(l.source_path) ASC, l.source_path ASC, l.byte_offset ASC",
            )
            .map_err(map_sql)?;

        let rows = stmt
            .query_map(params![target_relative_path], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .map_err(map_sql)?;

        let mut groups: Vec<BacklinkGroup> = Vec::new();
        for item in rows {
            let (source_path, source_title, snippet, byte_offset) = item.map_err(map_sql)?;
            let occ = BacklinkOccurrence {
                snippet,
                byte_offset: byte_offset.max(0) as usize,
            };
            if let Some(last) = groups.last_mut() {
                if last.source_path == source_path {
                    last.count += 1;
                    last.occurrences.push(occ);
                    continue;
                }
            }
            groups.push(BacklinkGroup {
                source_path,
                source_title,
                count: 1,
                occurrences: vec![occ],
            });
        }

        Ok(groups)
    }

    /// Resolves a clicked or cursor-targeted link into an actionable navigation/creation outcome.
    pub fn resolve_link_action(
        &self,
        vault: &Vault,
        source_path: &str,
        link: &LinkTargetInput,
    ) -> LinkResolution {
        let snapshot = load_resolution_snapshot(&self.conn).unwrap_or_default();
        resolve_link_action_with_snapshot(vault, source_path, link, &snapshot)
    }
}

/// Resolves a link action when the SQLite Index is unavailable (graceful degradation).
pub fn resolve_link_action_without_index(
    vault: &Vault,
    source_path: &str,
    link: &LinkTargetInput,
) -> LinkResolution {
    resolve_link_action_with_snapshot(vault, source_path, link, &ResolutionSnapshot::default())
}

/// Resolves a link action even when the SQLite Index is unavailable by using the provided snapshot.
pub(crate) fn resolve_link_action_with_snapshot(
    vault: &Vault,
    source_path: &str,
    link: &LinkTargetInput,
    snapshot: &ResolutionSnapshot,
) -> LinkResolution {
    let filters = load_index_filters(vault).ok();

    match link {
        LinkTargetInput::Wikilink(raw_inner) => {
            let trimmed_inner = raw_inner.trim();
            if let Some(after_hash) = trimmed_inner.strip_prefix('#') {
                let heading_part = after_hash.split('|').next().unwrap_or("").trim();
                if !heading_part.is_empty() {
                    return LinkResolution::OpenExisting(source_path.to_string());
                }
            }
            let Some((target, _heading, _display)) = parse_wikilink_inner(raw_inner) else {
                return LinkResolution::Invalid("empty wikilink target".to_string());
            };
            if target.contains('\\') || target.starts_with('/') {
                return LinkResolution::Invalid(format!("invalid link path: {target}"));
            }
            if has_encrypted_suffix(&target) {
                return LinkResolution::Invalid(format!(
                    "cannot open encrypted Protected Note as plaintext: {target}"
                ));
            }

            if let Some((resolved, _via_alias)) = snapshot.resolve_wikilink(source_path, &target) {
                return LinkResolution::OpenExisting(resolved);
            }

            let candidate_rel = if target.contains('/') {
                normalize_new_note_target(&target)
            } else {
                let dir = parent_dir(source_path);
                let joined = if dir.is_empty() {
                    target.clone()
                } else {
                    format!("{dir}/{target}")
                };
                normalize_new_note_target(&joined)
            };

            finalize_unresolved_or_protected_path(vault, candidate_rel, filters.as_ref())
        }
        LinkTargetInput::MarkdownHref(raw_href) => {
            let trimmed = raw_href.trim();
            if is_external_url(trimmed) {
                return LinkResolution::OpenExternal(trimmed.to_string());
            }
            if let Some(fragment) = trimmed.strip_prefix('#') {
                if !fragment.trim().is_empty() {
                    return LinkResolution::OpenExisting(source_path.to_string());
                }
            }
            let without_query = trimmed.split('?').next().unwrap_or(trimmed);
            let path_part = without_query
                .split('#')
                .next()
                .unwrap_or(without_query)
                .trim();
            if path_part.is_empty() {
                return LinkResolution::Invalid("empty link target".to_string());
            }
            let decoded = percent_decode(path_part);
            if has_encrypted_suffix(&decoded) {
                return LinkResolution::Invalid(format!(
                    "cannot open encrypted Protected Note as plaintext: {decoded}"
                ));
            }

            if let Some(resolved) = snapshot.resolve_relative_link(source_path, &decoded) {
                return LinkResolution::OpenExisting(resolved);
            }

            if !is_markdown_note_href(&decoded) {
                return LinkResolution::Invalid(format!(
                    "link does not target a Markdown Note: {decoded}"
                ));
            }

            let Some(rel) = resolve_relative_vault_path_core(source_path, &decoded) else {
                return LinkResolution::Invalid(format!("invalid relative link path: {decoded}"));
            };
            let candidate_rel = normalize_new_note_target(&rel);
            finalize_unresolved_or_protected_path(vault, candidate_rel, filters.as_ref())
        }
    }
}

fn normalize_new_note_target(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.ends_with('/')
        || trimmed.contains('\\')
    {
        return Err(format!("invalid note path: {raw}"));
    }

    let segments: Vec<&str> = trimmed.split('/').collect();
    let (last, parents) = segments
        .split_last()
        .ok_or_else(|| format!("invalid note path: {raw}"))?;

    if has_encrypted_suffix(last) {
        return Err(format!("cannot create encrypted Protected Note: {raw}"));
    }

    let mut clean_parts = Vec::with_capacity(segments.len());
    for seg in parents {
        let s = seg.trim();
        if s.is_empty()
            || s == "."
            || s == ".."
            || s.starts_with('.')
            || s.chars().any(is_illegal_link_char)
        {
            return Err(format!("invalid folder segment in link: {raw}"));
        }
        clean_parts.push(s.to_string());
    }

    let last_trimmed = last.trim();
    if last_trimmed.is_empty()
        || last_trimmed == "."
        || last_trimmed == ".."
        || last_trimmed.starts_with('.')
        || last_trimmed.chars().any(is_illegal_link_char)
    {
        return Err(format!("invalid note name in link: {raw}"));
    }

    let file_name = if let Some(stem) = strip_markdown_extension(last_trimmed) {
        if stem.trim().is_empty() {
            return Err(format!("invalid note name in link: {raw}"));
        }
        last_trimmed.to_string()
    } else {
        format!("{last_trimmed}.md")
    };

    clean_parts.push(file_name);
    Ok(clean_parts.join("/"))
}

fn finalize_unresolved_or_protected_path(
    vault: &Vault,
    candidate_rel: Result<String, String>,
    filters: Option<&IndexFilters>,
) -> LinkResolution {
    let rel = match candidate_rel {
        Ok(r) => r,
        Err(msg) => return LinkResolution::Invalid(msg),
    };

    if has_encrypted_suffix(&rel) {
        return LinkResolution::Invalid(format!(
            "cannot open encrypted Protected Note as plaintext: {rel}"
        ));
    }

    if let Some(f) = filters {
        if f.excluded_folder
            .as_deref()
            .is_some_and(|ex| is_under_folder(&rel, ex))
        {
            return LinkResolution::Invalid(format!(
                "cannot create Note inside attachments folder: {rel}"
            ));
        }
    }

    // Check if an existing plain `.md` file already lives at this path on disk (for instance,
    // inside `protectedPaths`, which is intentionally absent from the Index).
    let disk_path = vault.root().join(&rel);
    if let Ok(canonical) = fs::canonicalize(&disk_path) {
        if canonical.starts_with(vault.root()) && canonical.is_file() {
            return LinkResolution::OpenExisting(rel);
        }
    }

    LinkResolution::CreateNote(rel)
}

fn is_illegal_link_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

fn load_resolution_snapshot(conn: &Connection) -> Result<ResolutionSnapshot, CoreError> {
    let mut note_stmt = conn
        .prepare("SELECT relative_path FROM notes")
        .map_err(map_sql)?;
    let notes = note_stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(map_sql)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sql)?;

    let mut alias_stmt = conn
        .prepare("SELECT relative_path, alias FROM note_aliases")
        .map_err(map_sql)?;
    let aliases = alias_stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(map_sql)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sql)?;

    Ok(ResolutionSnapshot::from_entries(notes, aliases))
}

fn re_resolve_all_links(conn: &Connection) -> Result<(), CoreError> {
    let snapshot = load_resolution_snapshot(conn)?;

    let mut stmt = conn
        .prepare(
            "SELECT rowid, source_path, link_kind, raw_target, target_path, resolved_via_alias
             FROM note_links",
        )
        .map_err(map_sql)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })
        .map_err(map_sql)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sql)?;

    let mut update = conn
        .prepare("UPDATE note_links SET target_path = ?1, resolved_via_alias = ?2 WHERE rowid = ?3")
        .map_err(map_sql)?;

    for (rowid, source_path, kind_str, raw_target, prev_target, prev_via_alias) in rows {
        let (new_target, new_via_alias) = match LinkKind::from_db(&kind_str) {
            LinkKind::Wikilink => match snapshot.resolve_wikilink(&source_path, &raw_target) {
                Some((t, via_alias)) => (Some(t), i64::from(via_alias)),
                None => (None, 0),
            },
            LinkKind::MarkdownRelative => {
                (snapshot.resolve_relative_link(&source_path, &raw_target), 0)
            }
        };

        if new_target != prev_target || new_via_alias != prev_via_alias {
            update
                .execute(params![new_target, new_via_alias, rowid])
                .map_err(map_sql)?;
        }
    }

    Ok(())
}

#[derive(Default)]
struct TagTreeBuilder {
    notes: HashSet<String>,
    children: BTreeMap<String, TagTreeBuilder>,
}

impl TagTreeBuilder {
    fn insert(&mut self, segments: &[&str], note_path: &str) {
        let Some((first, rest)) = segments.split_first() else {
            return;
        };
        let child = self.children.entry((*first).to_string()).or_default();
        child.notes.insert(note_path.to_string());
        if !rest.is_empty() {
            child.insert(rest, note_path);
        }
    }

    fn finish(self) -> Vec<TagTreeNode> {
        self.finish_with_prefix("")
    }

    fn finish_with_prefix(self, prefix: &str) -> Vec<TagTreeNode> {
        self.children
            .into_iter()
            .map(|(name, builder)| {
                let full_tag = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}/{name}")
                };
                let note_count = builder.notes.len();
                let children = builder.finish_with_prefix(&full_tag);
                TagTreeNode {
                    name,
                    full_tag,
                    note_count,
                    children,
                }
            })
            .collect()
    }
}

struct ParsedSearchQuery {
    tags: Vec<String>,
    free_text: String,
}

fn parse_search_query(raw: &str) -> ParsedSearchQuery {
    let mut tags = Vec::new();
    let mut seen_tags = HashSet::new();
    let mut text_parts = Vec::new();

    for token in raw.split_whitespace() {
        let maybe_tag = if let Some(rest) = token.strip_prefix('#') {
            normalize_tag(rest)
        } else if token.len() > 4 && token[..4].eq_ignore_ascii_case("tag:") {
            normalize_tag(&token[4..])
        } else {
            None
        };

        if let Some(tag) = maybe_tag {
            if seen_tags.insert(tag.clone()) {
                tags.push(tag);
            }
        } else {
            text_parts.push(token);
        }
    }

    ParsedSearchQuery {
        tags,
        free_text: text_parts.join(" "),
    }
}

fn append_tag_filters(sql: &mut String, bound: &mut Vec<SqlValue>, tags: &[String]) {
    for tag in tags {
        sql.push_str(
            " AND EXISTS (
                SELECT 1 FROM note_tags t
                WHERE t.relative_path = n.relative_path
                  AND (t.tag = ? OR t.tag LIKE ? ESCAPE '\\')
            )",
        );
        bound.push(SqlValue::Text(tag.clone()));
        bound.push(SqlValue::Text(format!("{}/%", escape_like(tag))));
    }
}

fn escape_like(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn has_encrypted_suffix(path: &str) -> bool {
    let bytes = path.as_bytes();
    let suffix = ENCRYPTED_NOTE_SUFFIX.as_bytes();
    bytes.len() >= suffix.len() && bytes[bytes.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

pub(crate) fn is_under_folder(relative_path: &str, folder: &str) -> bool {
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
    let has_tables = table_exists(&conn, "notes")?
        && table_exists(&conn, "notes_fts")?
        && table_exists(&conn, "note_tags")?
        && table_exists(&conn, "note_aliases")?
        && table_exists(&conn, "note_properties")?
        && table_exists(&conn, "note_links")?;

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
             aliases,
             properties,
             body,
             tokenize = 'unicode61 remove_diacritics 2'
         );
         CREATE TABLE IF NOT EXISTS note_tags (
             relative_path TEXT NOT NULL,
             tag TEXT NOT NULL,
             PRIMARY KEY (relative_path, tag)
         );
         CREATE INDEX IF NOT EXISTS idx_note_tags_tag ON note_tags(tag);
         CREATE TABLE IF NOT EXISTS note_aliases (
             relative_path TEXT NOT NULL,
             alias TEXT NOT NULL,
             alias_lower TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_note_aliases_lower ON note_aliases(alias_lower);
         CREATE INDEX IF NOT EXISTS idx_note_aliases_path ON note_aliases(relative_path);
         CREATE TABLE IF NOT EXISTS note_properties (
             relative_path TEXT NOT NULL,
             prop_order INTEGER NOT NULL,
             prop_key TEXT NOT NULL,
             prop_value TEXT NOT NULL,
             value_kind TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_note_properties_path ON note_properties(relative_path);
         CREATE TABLE IF NOT EXISTS note_links (
             source_path TEXT NOT NULL,
             byte_offset INTEGER NOT NULL,
             link_kind TEXT NOT NULL,
             raw_target TEXT NOT NULL,
             target_path TEXT,
             display_text TEXT,
             heading TEXT,
             resolved_via_alias INTEGER NOT NULL DEFAULT 0,
             snippet TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_note_links_source ON note_links(source_path);
         CREATE INDEX IF NOT EXISTS idx_note_links_target ON note_links(target_path);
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
    raw_content: &str,
) -> Result<(), CoreError> {
    let fm = parse_frontmatter(raw_content);
    let tags = extract_tags(raw_content);
    let body = strip_frontmatter(raw_content);

    let aliases_text = fm.aliases.join(" ");
    let mut prop_texts = Vec::new();
    for prop in &fm.properties {
        if !matches!(prop.key.to_ascii_lowercase().as_str(), "aliases" | "alias") {
            prop_texts.extend(prop.values.iter().cloned());
        }
    }
    let properties_text = prop_texts.join(" ");

    delete_note_metadata(conn, &candidate.relative_path)?;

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
        "INSERT INTO notes_fts (title, relative_path, aliases, properties, body)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            candidate.title,
            candidate.relative_path,
            aliases_text,
            properties_text,
            body
        ],
    )
    .map_err(map_sql)?;

    for tag in &tags.normalized {
        conn.execute(
            "INSERT OR IGNORE INTO note_tags (relative_path, tag) VALUES (?1, ?2)",
            params![candidate.relative_path, tag],
        )
        .map_err(map_sql)?;
    }

    for alias in &fm.aliases {
        conn.execute(
            "INSERT INTO note_aliases (relative_path, alias, alias_lower) VALUES (?1, ?2, ?3)",
            params![candidate.relative_path, alias, alias.to_lowercase()],
        )
        .map_err(map_sql)?;
    }

    for (order, prop) in fm.properties.iter().enumerate() {
        let kind_str = prop.value_kind.as_str();
        for val in &prop.values {
            conn.execute(
                "INSERT INTO note_properties (relative_path, prop_order, prop_key, prop_value, value_kind)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![candidate.relative_path, order as i64, prop.key, val, kind_str],
            )
            .map_err(map_sql)?;
        }
    }

    for link in extract_links(raw_content) {
        conn.execute(
            "INSERT INTO note_links (
                 source_path, byte_offset, link_kind, raw_target,
                 target_path, display_text, heading, resolved_via_alias, snippet
             ) VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, 0, ?7)",
            params![
                candidate.relative_path,
                link.start as i64,
                link.kind.as_str(),
                link.raw_target,
                link.display_text,
                link.heading,
                link.snippet,
            ],
        )
        .map_err(map_sql)?;
    }

    Ok(())
}

fn delete_note_metadata(conn: &Connection, relative_path: &str) -> Result<(), CoreError> {
    conn.execute(
        "DELETE FROM notes_fts WHERE relative_path = ?1",
        params![relative_path],
    )
    .map_err(map_sql)?;
    conn.execute(
        "DELETE FROM note_tags WHERE relative_path = ?1",
        params![relative_path],
    )
    .map_err(map_sql)?;
    conn.execute(
        "DELETE FROM note_aliases WHERE relative_path = ?1",
        params![relative_path],
    )
    .map_err(map_sql)?;
    conn.execute(
        "DELETE FROM note_properties WHERE relative_path = ?1",
        params![relative_path],
    )
    .map_err(map_sql)?;
    conn.execute(
        "DELETE FROM note_links WHERE source_path = ?1",
        params![relative_path],
    )
    .map_err(map_sql)?;
    Ok(())
}

fn delete_row(conn: &Connection, relative_path: &str) -> Result<(), CoreError> {
    let _ = delete_row_counted(conn, relative_path)?;
    Ok(())
}

fn delete_row_counted(conn: &Connection, relative_path: &str) -> Result<bool, CoreError> {
    delete_note_metadata(conn, relative_path)?;
    let affected = conn
        .execute(
            "DELETE FROM notes WHERE relative_path = ?1",
            params![relative_path],
        )
        .map_err(map_sql)?;
    Ok(affected > 0)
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
