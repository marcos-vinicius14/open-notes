use std::collections::{HashMap, HashSet};
use std::fs;

use serde::{Deserialize, Serialize};

use crate::attachment::compute_relative_markdown_url;
use crate::error::CoreError;
use crate::index::{
    collect_eligible_candidates, is_protected_path, is_under_folder, parent_dir,
    resolve_relative_vault_path_core, IndexFilters, ResolutionSnapshot, VaultIndex,
};
use crate::markdown::{
    extract_links, extract_relative_markdown_targets, parse_frontmatter, restore_line_endings,
    split_crlf, LinkKind,
};
use crate::vault::{strip_markdown_extension, EntryKind, EntryLocation, Vault};

/// Summary of link rewrites applied across the Vault after a rename or move.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewriteSummary {
    pub updated_links: usize,
    pub updated_notes: usize,
    pub rewritten_paths: Vec<String>,
}

/// Combined outcome of renaming or moving a Vault entry and rewriting affected links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewriteEntryOutcome {
    pub location: EntryLocation,
    pub rewrite: RewriteSummary,
}

struct RewritePreState {
    eligible_notes: Vec<String>,
    pre_snapshot: ResolutionSnapshot,
    aliases_by_note: HashMap<String, HashSet<String>>,
    filters: IndexFilters,
}

struct RewriteContext<'a> {
    vault: &'a Vault,
    old_entry_path: &'a str,
    location: &'a EntryLocation,
    pre: &'a RewritePreState,
    post_snapshot: &'a ResolutionSnapshot,
    moved_map: &'a HashMap<String, String>,
    post_stem_counts: &'a HashMap<String, usize>,
}

/// Renames a Note or folder and rewrites matching Wikilinks and relative Markdown links
/// across all eligible (non-protected) Notes in the Vault, then refreshes the Index if provided.
pub fn rename_entry_with_rewrites(
    vault: &Vault,
    index: Option<&mut VaultIndex>,
    relative_path: &str,
    new_name: &str,
) -> Result<RewriteEntryOutcome, CoreError> {
    let pre = capture_pre_state(vault)?;
    let location = vault.rename_entry(relative_path, new_name)?;
    finish_rewrites(vault, index, pre, relative_path, location)
}

/// Moves a Note or folder into `destination_folder` (or Vault root when `None`),
/// rewrites incoming Wikilinks/relative links and outgoing relative Note/Attachment links
/// across eligible Notes, and refreshes the Index if provided.
pub fn move_entry_with_rewrites(
    vault: &Vault,
    index: Option<&mut VaultIndex>,
    relative_path: &str,
    destination_folder: Option<&str>,
) -> Result<RewriteEntryOutcome, CoreError> {
    let pre = capture_pre_state(vault)?;
    let location = vault.move_entry(relative_path, destination_folder)?;
    finish_rewrites(vault, index, pre, relative_path, location)
}

fn finish_rewrites(
    vault: &Vault,
    index: Option<&mut VaultIndex>,
    pre: RewritePreState,
    old_entry_path: &str,
    location: EntryLocation,
) -> Result<RewriteEntryOutcome, CoreError> {
    if location.relative_path == old_entry_path {
        return Ok(RewriteEntryOutcome {
            location,
            rewrite: RewriteSummary::default(),
        });
    }

    let moved_map = build_moved_map(&pre.eligible_notes, old_entry_path, &location);
    if moved_map.is_empty() {
        if let Some(idx) = index {
            let _ = idx.scan(vault)?;
        }
        return Ok(RewriteEntryOutcome {
            location,
            rewrite: RewriteSummary::default(),
        });
    }

    let mut note_pairs: Vec<(String, String)> = Vec::with_capacity(pre.eligible_notes.len());
    let mut post_notes: Vec<String> = Vec::with_capacity(pre.eligible_notes.len());
    let mut post_alias_pairs: Vec<(String, String)> = Vec::new();
    let mut post_stem_counts: HashMap<String, usize> = HashMap::new();

    for pre_path in &pre.eligible_notes {
        let post_path = moved_map
            .get(pre_path)
            .cloned()
            .unwrap_or_else(|| pre_path.clone());
        if let Some(file_name) = post_path.rsplit('/').next() {
            if let Some(stem) = strip_markdown_extension(file_name) {
                *post_stem_counts.entry(stem.to_lowercase()).or_insert(0) += 1;
            }
        }
        if let Some(aliases) = pre.aliases_by_note.get(pre_path) {
            for alias in aliases {
                post_alias_pairs.push((post_path.clone(), alias.clone()));
            }
        }
        post_notes.push(post_path.clone());
        note_pairs.push((pre_path.clone(), post_path));
    }

    let post_snapshot = ResolutionSnapshot::from_entries(post_notes, post_alias_pairs);

    let ctx = RewriteContext {
        vault,
        old_entry_path,
        location: &location,
        pre: &pre,
        post_snapshot: &post_snapshot,
        moved_map: &moved_map,
        post_stem_counts: &post_stem_counts,
    };

    let mut summary = RewriteSummary::default();

    for (pre_path, post_path) in &note_pairs {
        if is_protected_path(post_path, &pre.filters.protected_paths) {
            continue;
        }
        if pre
            .filters
            .excluded_folder
            .as_deref()
            .is_some_and(|ex| is_under_folder(post_path, ex))
        {
            continue;
        }

        let Ok(doc) = vault.read_note(post_path) else {
            continue;
        };
        let (lf_text, uses_crlf) = split_crlf(&doc.content);
        let edits = ctx.collect_note_edits(&lf_text, pre_path, post_path);
        if edits.is_empty() {
            continue;
        }

        let rewritten_lf = apply_edits(&lf_text, &edits);
        let final_text = restore_line_endings(&rewritten_lf, uses_crlf);
        if final_text != doc.content {
            vault.write_note(post_path, &final_text)?;
            summary.updated_notes += 1;
            summary.updated_links += edits.len();
            summary.rewritten_paths.push(post_path.clone());
        }
    }

    summary.rewritten_paths.sort();

    if let Some(idx) = index {
        let _ = idx.scan(vault)?;
    }

    Ok(RewriteEntryOutcome {
        location,
        rewrite: summary,
    })
}

impl RewriteContext<'_> {
    fn collect_note_edits(
        &self,
        lf_text: &str,
        pre_path: &str,
        post_path: &str,
    ) -> Vec<(usize, usize, String)> {
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        let note_dir_changed = parent_dir(pre_path) != parent_dir(post_path);

        // 1. Incoming Wikilinks targeting any moved/renamed Note.
        for link in extract_links(lf_text) {
            if link.kind != LinkKind::Wikilink {
                continue;
            }
            let Some((old_target, via_alias)) = self
                .pre
                .pre_snapshot
                .resolve_wikilink(pre_path, &link.raw_target)
            else {
                continue;
            };
            let Some(new_target) = self.moved_map.get(&old_target) else {
                continue;
            };

            if via_alias {
                // Keep alias Wikilink untouched only when post-move resolution still
                // resolves it to the exact same target Note (not shadowed by another Note).
                let still_resolves_to_same = self
                    .post_snapshot
                    .resolve_wikilink(post_path, &link.raw_target)
                    .is_some_and(|(resolved, _)| resolved == *new_target);
                if still_resolves_to_same {
                    continue;
                }
            }

            let new_path_no_ext = strip_markdown_extension(new_target).unwrap_or(new_target);
            let new_stem = new_path_no_ext
                .rsplit('/')
                .next()
                .unwrap_or(new_path_no_ext);
            let is_unique = self
                .post_stem_counts
                .get(&new_stem.to_lowercase())
                .copied()
                .unwrap_or(0)
                == 1;

            let target_str = if !link.has_path_separator && is_unique {
                new_stem
            } else {
                new_path_no_ext
            };

            let mut replacement = String::from("[[");
            replacement.push_str(target_str);
            if let Some(heading) = &link.heading {
                replacement.push('#');
                replacement.push_str(heading);
            }
            if let Some(display) = &link.display_text {
                replacement.push('|');
                replacement.push_str(display);
            }
            replacement.push_str("]]");

            if replacement != lf_text[link.start..link.end] {
                edits.push((link.start, link.end, replacement));
            }
        }

        // 2. Incoming and outgoing relative Markdown links and images (`[...](href)` / `![...](href)`).
        for span in extract_relative_markdown_targets(lf_text) {
            if !span.is_image {
                if let Some(old_note_target) = self
                    .pre
                    .pre_snapshot
                    .resolve_relative_link(pre_path, &span.decoded_path)
                {
                    let target_moved = self.moved_map.contains_key(&old_note_target);
                    if target_moved || note_dir_changed {
                        let post_target = self
                            .moved_map
                            .get(&old_note_target)
                            .map(String::as_str)
                            .unwrap_or(old_note_target.as_str());
                        let new_href =
                            build_markdown_href(post_path, post_target, span.heading.as_deref());
                        if new_href != span.raw_href {
                            edits.push((span.href_start, span.href_end, new_href));
                        }
                    }
                    continue;
                }
            }

            if let Some(pre_file_rel) =
                resolve_relative_vault_path_core(pre_path, &span.decoded_path)
            {
                let post_file_rel =
                    remap_non_note_path(&pre_file_rel, self.old_entry_path, self.location);
                let target_moved = post_file_rel != pre_file_rel;
                if !note_dir_changed && !target_moved {
                    continue;
                }
                if file_exists_inside_vault(self.vault, &post_file_rel) {
                    let new_href =
                        build_markdown_href(post_path, &post_file_rel, span.heading.as_deref());
                    if new_href != span.raw_href {
                        edits.push((span.href_start, span.href_end, new_href));
                    }
                }
            }
        }

        edits
    }
}

fn build_markdown_href(
    source_note_path: &str,
    target_vault_path: &str,
    heading: Option<&str>,
) -> String {
    let mut url = compute_relative_markdown_url(source_note_path, target_vault_path);
    if let Some(h) = heading {
        url.push('#');
        url.push_str(h);
    }
    url
}

fn remap_non_note_path(
    pre_file_rel: &str,
    old_entry_path: &str,
    location: &EntryLocation,
) -> String {
    if location.kind == EntryKind::Folder {
        if let Some(rest) = pre_file_rel.strip_prefix(&format!("{old_entry_path}/")) {
            return format!("{}/{rest}", location.relative_path);
        }
    }
    pre_file_rel.to_string()
}

fn file_exists_inside_vault(vault: &Vault, relative_path: &str) -> bool {
    let disk_path = vault.root().join(relative_path);
    fs::canonicalize(&disk_path)
        .map(|canonical| canonical.starts_with(vault.root()) && canonical.is_file())
        .unwrap_or(false)
}

fn build_moved_map(
    eligible_notes: &[String],
    old_entry_path: &str,
    location: &EntryLocation,
) -> HashMap<String, String> {
    let mut moved = HashMap::new();
    match location.kind {
        EntryKind::Note => {
            if eligible_notes.iter().any(|p| p == old_entry_path) {
                moved.insert(old_entry_path.to_string(), location.relative_path.clone());
            }
        }
        EntryKind::Folder => {
            let prefix = format!("{old_entry_path}/");
            for note in eligible_notes {
                if let Some(rest) = note.strip_prefix(&prefix) {
                    moved.insert(note.clone(), format!("{}/{rest}", location.relative_path));
                }
            }
        }
    }
    moved
}

fn capture_pre_state(vault: &Vault) -> Result<RewritePreState, CoreError> {
    let (filters, candidates) = collect_eligible_candidates(vault)?;
    let eligible_notes: Vec<String> = candidates.into_iter().map(|c| c.relative_path).collect();

    let mut alias_pairs = Vec::new();
    let mut aliases_by_note: HashMap<String, HashSet<String>> = HashMap::new();
    for rel_path in &eligible_notes {
        if let Ok(doc) = vault.read_note(rel_path) {
            let fm = parse_frontmatter(&doc.content);
            if !fm.aliases.is_empty() {
                let set = aliases_by_note.entry(rel_path.clone()).or_default();
                for alias in fm.aliases {
                    set.insert(alias.to_lowercase());
                    alias_pairs.push((rel_path.clone(), alias));
                }
            }
        }
    }

    let pre_snapshot = ResolutionSnapshot::from_entries(eligible_notes.clone(), alias_pairs);
    Ok(RewritePreState {
        eligible_notes,
        pre_snapshot,
        aliases_by_note,
        filters,
    })
}

fn apply_edits(source: &str, edits: &[(usize, usize, String)]) -> String {
    let mut sorted = edits.to_vec();
    sorted.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    let mut result = source.to_string();
    let mut last_start = usize::MAX;
    for (start, end, replacement) in sorted {
        if end <= last_start && start <= end && end <= result.len() {
            result.replace_range(start..end, &replacement);
            last_start = start;
        }
    }
    result
}
