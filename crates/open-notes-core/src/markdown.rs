use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use yaml_rust2::{Yaml, YamlLoader};

/// Kind of value stored for a parsed YAML Frontmatter property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PropertyValueKind {
    String,
    Number,
    Boolean,
    List,
    Json,
}

impl PropertyValueKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::List => "list",
            Self::Json => "json",
        }
    }

    pub fn from_db(raw: &str) -> Self {
        match raw {
            "number" => Self::Number,
            "boolean" => Self::Boolean,
            "list" => Self::List,
            "json" => Self::Json,
            _ => Self::String,
        }
    }
}

/// Ordered Frontmatter property entry suitable for indexing and read-only UI display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotePropertyEntry {
    pub key: String,
    pub values: Vec<String>,
    pub value_kind: PropertyValueKind,
}

/// Structured metadata extracted from a Note's leading YAML Frontmatter block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedFrontmatter {
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub properties: Vec<NotePropertyEntry>,
}

/// Tags extracted from both Frontmatter and inline Markdown body.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtractedTags {
    /// Display tags deduplicated case-insensitively in first-seen order (without leading `#`).
    pub display: Vec<String>,
    /// Normalized lowercase unique tags in first-seen order (without leading `#`).
    pub normalized: Vec<String>,
}

/// Kind of internal Note link extracted from Markdown content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkKind {
    Wikilink,
    MarkdownRelative,
}

impl LinkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wikilink => "wikilink",
            Self::MarkdownRelative => "markdownRelative",
        }
    }

    pub fn from_db(raw: &str) -> Self {
        match raw {
            "markdownRelative" => Self::MarkdownRelative,
            _ => Self::Wikilink,
        }
    }
}

/// An outgoing Wikilink or relative Markdown Note link extracted from a Note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedLink {
    pub start: usize,
    pub end: usize,
    pub kind: LinkKind,
    /// Raw target before `#heading` and `|display` (percent-decoded for Markdown links).
    pub raw_target: String,
    /// Optional `#heading` fragment (without leading `#`).
    pub heading: Option<String>,
    /// Optional display text (`|display` for Wikilinks, `[label]` for Markdown links).
    pub display_text: Option<String>,
    /// Whether the original target contained a `/` folder separator.
    pub has_path_separator: bool,
    /// Trimmed single-line context snippet around the link for Backlinks display.
    pub snippet: String,
}

/// Match returned by [`extract_wikilink_runs`] for Preview text-run linking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikilinkRunMatch {
    pub start: usize,
    pub end: usize,
    /// Raw inner text inside `[[...]]` before optional `|display` (may include `#heading`).
    pub target_with_heading: String,
    /// Clean label rendered in Preview (`display` if provided, otherwise target).
    pub display_label: String,
}

/// Relative Markdown link or image span (`[label](href)` or `![alt](href)`) for move rewrites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeMarkdownSpan {
    pub is_image: bool,
    pub href_start: usize,
    pub href_end: usize,
    pub raw_href: String,
    pub decoded_path: String,
    pub heading: Option<String>,
}

/// Splits CRLF line endings into LF for uniform parsing, returning whether CRLF was present.
pub fn split_crlf(raw: &str) -> (String, bool) {
    let uses_crlf = raw.contains("\r\n");
    if uses_crlf {
        (raw.replace("\r\n", "\n"), true)
    } else {
        (raw.to_string(), false)
    }
}

/// Restores CRLF line endings when `uses_crlf` is true, otherwise returns LF text unchanged.
pub fn restore_line_endings(lf_text: &str, uses_crlf: bool) -> String {
    if !uses_crlf {
        return lf_text.to_string();
    }
    lf_text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Splits leading YAML Frontmatter (`---` ... `---`) from the Markdown body.
/// Returns `(Some(yaml_block), body)` when a valid opening and closing fence exist.
pub fn split_frontmatter(markdown: &str) -> (Option<&str>, &str) {
    let after_open = if let Some(rest) = markdown.strip_prefix("---\n") {
        rest
    } else if let Some(rest) = markdown.strip_prefix("---\r\n") {
        rest
    } else {
        return (None, markdown);
    };

    let mut offset = 0;
    for line in after_open.split_inclusive('\n') {
        let trimmed_line = line.trim_end_matches(['\r', '\n']);
        if trimmed_line == "---" {
            let fm = &after_open[..offset];
            let body = &after_open[offset + line.len()..];
            return (Some(fm), body);
        }
        offset += line.len();
    }

    // Handle closing `---` at EOF without a trailing newline.
    let remainder = &after_open[offset..];
    if remainder == "---" {
        return (Some(&after_open[..offset]), "");
    }

    (None, markdown)
}

/// Returns the Markdown body after stripping any leading YAML Frontmatter block.
pub fn strip_frontmatter(markdown: &str) -> &str {
    split_frontmatter(markdown).1
}

/// Parses leading YAML Frontmatter into tags, Note Aliases, and ordered custom properties.
/// Malformed YAML or non-mapping top-level YAML returns empty metadata silently.
pub fn parse_frontmatter(markdown: &str) -> ParsedFrontmatter {
    let (Some(raw_fm), _) = split_frontmatter(markdown) else {
        return ParsedFrontmatter::default();
    };
    if raw_fm.trim().is_empty() {
        return ParsedFrontmatter::default();
    }

    let Ok(docs) = YamlLoader::load_from_str(raw_fm) else {
        return ParsedFrontmatter::default();
    };
    let Some(Yaml::Hash(map)) = docs.first() else {
        return ParsedFrontmatter::default();
    };

    let mut out = ParsedFrontmatter::default();
    let mut seen_aliases_lower = HashSet::new();

    for (raw_key, val) in map {
        let Some(key) = yaml_key_to_string(raw_key) else {
            continue;
        };
        let key_lower = key.to_ascii_lowercase();

        if matches!(key_lower.as_str(), "tags" | "tag") {
            collect_yaml_tag_strings(val, &mut out.tags);
            continue;
        }

        if matches!(key_lower.as_str(), "aliases" | "alias") {
            let aliases = collect_yaml_scalar_list(val);
            let mut prop_values = Vec::new();
            for alias in aliases {
                let cleaned = alias.trim();
                if cleaned.is_empty() {
                    continue;
                }
                if seen_aliases_lower.insert(cleaned.to_lowercase()) {
                    out.aliases.push(cleaned.to_string());
                }
                prop_values.push(cleaned.to_string());
            }
            if !prop_values.is_empty() {
                let kind = if matches!(val, Yaml::Array(_)) {
                    PropertyValueKind::List
                } else {
                    PropertyValueKind::String
                };
                out.properties.push(NotePropertyEntry {
                    key,
                    values: prop_values,
                    value_kind: kind,
                });
            }
            continue;
        }

        if let Some((values, kind)) = yaml_value_to_property(val) {
            out.properties.push(NotePropertyEntry {
                key,
                values,
                value_kind: kind,
            });
        }
    }

    out
}

/// Validates and cleans a candidate tag string (without leading `#`).
pub fn clean_tag(raw: &str) -> Option<String> {
    let cleaned = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ';'))
        .trim_start_matches('#');

    if cleaned.is_empty()
        || cleaned.starts_with('/')
        || cleaned.ends_with('/')
        || cleaned.contains("//")
    {
        return None;
    }

    if !cleaned
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/'))
    {
        return None;
    }

    if cleaned.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    if !cleaned.chars().any(char::is_alphanumeric) {
        return None;
    }

    Some(cleaned.to_string())
}

/// Normalizes a valid tag candidate to lowercase for indexing and filtering.
pub fn normalize_tag(raw: &str) -> Option<String> {
    clean_tag(raw).map(|t| t.to_lowercase())
}

/// Extracts Frontmatter and inline Markdown tags, ignoring fenced code blocks,
/// indented code blocks, inline code spans, Markdown link anchors, headings,
/// URL fragments, pure digits, and invalid slashes.
pub fn extract_tags(markdown: &str) -> ExtractedTags {
    let fm = parse_frontmatter(markdown);
    let (_, body) = split_frontmatter(markdown);

    let mut out = ExtractedTags::default();
    let mut seen_lower = HashSet::new();

    let mut push_candidate = |raw: &str| {
        let Some(display) = clean_tag(raw) else {
            return;
        };
        let lower = display.to_lowercase();
        if seen_lower.insert(lower.clone()) {
            out.display.push(display);
            out.normalized.push(lower);
        }
    };

    for tag in &fm.tags {
        push_candidate(tag);
    }

    for_each_non_code_line(body, |_offset, line| {
        scan_line_for_tags(line, &mut push_candidate);
    });

    out
}

fn scan_line_for_tags(line: &str, push_candidate: &mut impl FnMut(&str)) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        if bytes[i] == b'`' {
            i = skip_inline_code_span(bytes, i);
            continue;
        }

        // Skip Markdown link/image destinations (`](...)`) so `[Jump](#section)` is never a tag.
        if bytes[i] == b']' && i + 1 < len && bytes[i + 1] == b'(' {
            if let Some(close_paren) = find_closing_paren(bytes, i + 1) {
                i = close_paren + 1;
                continue;
            }
        }

        if bytes[i] == b'#' {
            let prev_is_boundary = if i == 0 {
                true
            } else {
                line[..i].chars().next_back().is_some_and(|prev| {
                    prev.is_whitespace() || matches!(prev, '(' | '[' | '{' | ',' | ';')
                })
            };
            if prev_is_boundary {
                let start = i + 1;
                let mut end = start;
                for (rel_idx, c) in line[start..].char_indices() {
                    if c.is_alphanumeric() || matches!(c, '-' | '_' | '/') {
                        end = start + rel_idx + c.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > start {
                    push_candidate(&line[start..end]);
                    i = end;
                    continue;
                }
            }
        }

        let ch_len = line[i..].chars().next().map_or(1, char::len_utf8);
        i += ch_len;
    }
}

fn yaml_key_to_string(key: &Yaml) -> Option<String> {
    match key {
        Yaml::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Yaml::Integer(n) => Some(n.to_string()),
        Yaml::Real(r) => Some(r.clone()),
        Yaml::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

fn collect_yaml_tag_strings(val: &Yaml, out: &mut Vec<String>) {
    match val {
        Yaml::String(s) => {
            for part in s.split([',', ' ']) {
                if !part.trim().is_empty() {
                    out.push(part.trim().to_string());
                }
            }
        }
        Yaml::Array(items) => {
            for item in items {
                if let Some(s) = yaml_scalar_to_string(item) {
                    out.push(s);
                }
            }
        }
        _ => {}
    }
}

fn collect_yaml_scalar_list(val: &Yaml) -> Vec<String> {
    match val {
        Yaml::Array(items) => items.iter().filter_map(yaml_scalar_to_string).collect(),
        _ => yaml_scalar_to_string(val).into_iter().collect(),
    }
}

fn yaml_scalar_to_string(val: &Yaml) -> Option<String> {
    match val {
        Yaml::String(s) => Some(s.clone()),
        Yaml::Integer(n) => Some(n.to_string()),
        Yaml::Real(r) => Some(r.clone()),
        Yaml::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

fn yaml_value_to_property(val: &Yaml) -> Option<(Vec<String>, PropertyValueKind)> {
    match val {
        Yaml::Null | Yaml::BadValue => None,
        Yaml::String(s) => Some((vec![s.clone()], PropertyValueKind::String)),
        Yaml::Integer(n) => Some((vec![n.to_string()], PropertyValueKind::Number)),
        Yaml::Real(r) => Some((vec![r.clone()], PropertyValueKind::Number)),
        Yaml::Boolean(b) => Some((vec![b.to_string()], PropertyValueKind::Boolean)),
        Yaml::Array(items) => {
            let all_scalars = items.iter().all(|it| {
                matches!(
                    it,
                    Yaml::String(_) | Yaml::Integer(_) | Yaml::Real(_) | Yaml::Boolean(_)
                )
            });
            if all_scalars {
                let vals: Vec<String> = items.iter().filter_map(yaml_scalar_to_string).collect();
                if vals.is_empty() {
                    None
                } else {
                    Some((vals, PropertyValueKind::List))
                }
            } else {
                let json = yaml_to_json(val);
                Some((vec![json.to_string()], PropertyValueKind::Json))
            }
        }
        Yaml::Hash(_) => {
            let json = yaml_to_json(val);
            Some((vec![json.to_string()], PropertyValueKind::Json))
        }
        Yaml::Alias(_) => None,
    }
}

fn yaml_to_json(val: &Yaml) -> serde_json::Value {
    match val {
        Yaml::Null | Yaml::BadValue | Yaml::Alias(_) => serde_json::Value::Null,
        Yaml::Boolean(b) => serde_json::Value::Bool(*b),
        Yaml::Integer(n) => serde_json::Value::Number((*n).into()),
        Yaml::Real(r) => r
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(serde_json::Value::Number)
            .unwrap_or_else(|| serde_json::Value::String(r.clone())),
        Yaml::String(s) => serde_json::Value::String(s.clone()),
        Yaml::Array(items) => serde_json::Value::Array(items.iter().map(yaml_to_json).collect()),
        Yaml::Hash(map) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in map {
                if let Some(key) = yaml_key_to_string(k) {
                    obj.insert(key, yaml_to_json(v));
                }
            }
            serde_json::Value::Object(obj)
        }
    }
}

/// Parses the raw interior of a Wikilink (`target#heading|display`) into `(target, heading, display)`.
pub fn parse_wikilink_inner(inner: &str) -> Option<(String, Option<String>, Option<String>)> {
    let (target_part, display) = match inner.split_once('|') {
        Some((t, d)) => {
            let d_trim = d.trim();
            (t.trim(), (!d_trim.is_empty()).then(|| d_trim.to_string()))
        }
        None => (inner.trim(), None),
    };

    let (target, heading) = match target_part.split_once('#') {
        Some((t, h)) => {
            let h_trim = h.trim();
            (t.trim(), (!h_trim.is_empty()).then(|| h_trim.to_string()))
        }
        None => (target_part, None),
    };

    if target.is_empty() {
        return None;
    }

    Some((target.to_string(), heading, display))
}

/// Returns `true` if `href` is an external URL (`http://`, `https://`, `mailto:`).
pub fn is_external_url(href: &str) -> bool {
    let trimmed = href.trim();
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

/// Extracts all Wikilinks and relative Markdown Note links outside Frontmatter and code.
pub fn extract_links(markdown: &str) -> Vec<ExtractedLink> {
    let (_, body) = split_frontmatter(markdown);
    let body_offset = markdown.len().saturating_sub(body.len());
    let mut links = Vec::new();

    for_each_non_code_line(body, |line_rel_start, line| {
        let abs_line_start = body_offset + line_rel_start;
        let snippet = normalize_context_snippet(line);
        scan_line_for_links(line, abs_line_start, &snippet, &mut links, None);
    });

    links
}

/// Extracts all relative Markdown links and images (`[label](href)` and `![alt](href)`)
/// outside Frontmatter and code blocks for outgoing path recalculation when moving Notes.
pub fn extract_relative_markdown_targets(markdown: &str) -> Vec<RelativeMarkdownSpan> {
    let (_, body) = split_frontmatter(markdown);
    let body_offset = markdown.len().saturating_sub(body.len());
    let mut out = Vec::new();

    for_each_non_code_line(body, |line_rel_start, line| {
        let abs_line_start = body_offset + line_rel_start;
        let mut ignored_links = Vec::new();
        scan_line_for_links(line, abs_line_start, "", &mut ignored_links, Some(&mut out));
    });

    out
}

/// Returns the Wikilink or relative Markdown Note link enclosing `byte_offset`, if any.
pub fn link_at_offset(markdown: &str, byte_offset: usize) -> Option<ExtractedLink> {
    let offset = byte_offset.min(markdown.len());
    extract_links(markdown)
        .into_iter()
        .find(|link| offset >= link.start && offset <= link.end)
}

/// Finds all Wikilinks inside a single parsed Preview text run (skipping `![[...]]`).
pub fn extract_wikilink_runs(run: &str) -> Vec<WikilinkRunMatch> {
    let bytes = run.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    while i + 3 < bytes.len() {
        if bytes[i] == b'[' && bytes[i + 1] == b'[' {
            let is_embed = i > 0 && bytes[i - 1] == b'!';
            if !is_embed {
                if let Some(rel_close) = run[i + 2..].find("]]") {
                    let close_idx = i + 2 + rel_close;
                    let inner = &run[i + 2..close_idx];
                    if !inner.contains('\n') && !inner.contains('[') {
                        if let Some((target, heading, display)) = parse_wikilink_inner(inner) {
                            let target_with_heading = match &heading {
                                Some(h) => format!("{target}#{h}"),
                                None => target.clone(),
                            };
                            let display_label = display.unwrap_or_else(|| match &heading {
                                Some(h) => format!("{target} > {h}"),
                                None => target.clone(),
                            });
                            out.push(WikilinkRunMatch {
                                start: i,
                                end: close_idx + 2,
                                target_with_heading,
                                display_label,
                            });
                            i = close_idx + 2;
                            continue;
                        }
                    }
                }
            }
        }
        i += 1;
    }

    out
}

/// Percent-decodes UTF-8 sequences in a Markdown link href segment.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn for_each_non_code_line(body: &str, mut f: impl FnMut(usize, &str)) {
    let mut in_fence = false;
    let mut fence_char = b'`';
    let mut fence_len = 0usize;
    let mut offset = 0usize;

    for raw_line in body.split_inclusive('\n') {
        let line = raw_line.trim_end_matches(['\r', '\n']);
        let trimmed_start = line.trim_start();
        let fence_check = detect_fence(trimmed_start);

        if let Some((ch, len)) = fence_check {
            if !in_fence {
                in_fence = true;
                fence_char = ch;
                fence_len = len;
                offset += raw_line.len();
                continue;
            } else if ch == fence_char && len >= fence_len && trimmed_start[len..].trim().is_empty()
            {
                in_fence = false;
                offset += raw_line.len();
                continue;
            }
        }

        if !in_fence && !is_indented_code_line(line) {
            f(offset, line);
        }
        offset += raw_line.len();
    }
}

fn is_indented_code_line(line: &str) -> bool {
    let indented = line.starts_with("    ") || line.starts_with('\t');
    if !indented {
        return false;
    }
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        return false;
    }
    let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    !(digits > 0
        && trimmed
            .as_bytes()
            .get(digits)
            .is_some_and(|&b| b == b'.' || b == b')')
        && trimmed.as_bytes().get(digits + 1) == Some(&b' '))
}

fn skip_inline_code_span(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let ticks = bytes[start..].iter().take_while(|&&b| b == b'`').count();
    let mut j = start + ticks;
    while j < len {
        if bytes[j] == b'`' {
            let close_ticks = bytes[j..].iter().take_while(|&&b| b == b'`').count();
            if close_ticks == ticks {
                return j + close_ticks;
            }
            j += close_ticks;
        } else {
            j += 1;
        }
    }
    start + ticks
}

fn find_closing_paren(bytes: &[u8], paren_open: usize) -> Option<usize> {
    let len = bytes.len();
    let mut k = paren_open + 1;
    let mut depth = 1usize;
    while k < len {
        if bytes[k] == b'\\' && k + 1 < len {
            k += 2;
            continue;
        }
        match bytes[k] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
        k += 1;
    }
    None
}

/// Returns `true` if a decoded relative href targets a Markdown Note (explicit `.md` extension
/// or an extensionless path segment), and `false` for non-Markdown assets like `.pdf` or `.png`.
pub fn is_markdown_note_href(decoded_path: &str) -> bool {
    let last_seg = decoded_path
        .rsplit('/')
        .next()
        .unwrap_or(decoded_path)
        .trim();
    if last_seg.is_empty() {
        return false;
    }
    let bytes = last_seg.as_bytes();
    if bytes.len() > 3 && bytes[bytes.len() - 3..].eq_ignore_ascii_case(b".md") {
        return true;
    }
    !last_seg.contains('.')
}

fn detect_fence(trimmed_start: &str) -> Option<(u8, usize)> {
    let first = *trimmed_start.as_bytes().first()?;
    if first != b'`' && first != b'~' {
        return None;
    }
    let count = trimmed_start.bytes().take_while(|&b| b == first).count();
    if count >= 3 {
        Some((first, count))
    } else {
        None
    }
}

fn scan_line_for_links(
    line: &str,
    abs_line_start: usize,
    snippet: &str,
    links: &mut Vec<ExtractedLink>,
    mut rel_spans: Option<&mut Vec<RelativeMarkdownSpan>>,
) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        // Skip inline code spans (supporting multi-backtick fences like ``code``).
        if bytes[i] == b'`' {
            i = skip_inline_code_span(bytes, i);
            continue;
        }

        // Wikilink: `[[...]]` (skipping embeds `![[...]]`).
        if i + 1 < len && bytes[i] == b'[' && bytes[i + 1] == b'[' {
            let is_embed = i > 0 && bytes[i - 1] == b'!';
            if let Some(rel_close) = line[i + 2..].find("]]") {
                let close_idx = i + 2 + rel_close;
                if !is_embed {
                    let inner = &line[i + 2..close_idx];
                    if !inner.contains('[') {
                        if let Some((raw_target, heading, display_text)) =
                            parse_wikilink_inner(inner)
                        {
                            let has_path_separator = raw_target.contains('/');
                            links.push(ExtractedLink {
                                start: abs_line_start + i,
                                end: abs_line_start + close_idx + 2,
                                kind: LinkKind::Wikilink,
                                raw_target,
                                heading,
                                display_text,
                                has_path_separator,
                                snippet: snippet.to_string(),
                            });
                        }
                    }
                }
                i = close_idx + 2;
                continue;
            }
        }

        // Markdown link or image: `[label](href)` or `![alt](href)`.
        if bytes[i] == b'[' {
            let is_image = i > 0 && bytes[i - 1] == b'!';
            if let Some(parsed) = parse_markdown_link_at(line, i) {
                let trimmed_href = parsed.raw_href.trim();
                let is_relative = is_relative_href(trimmed_href);
                if is_relative {
                    let (path_part, heading) = split_href_fragment(trimmed_href);
                    let decoded_path = percent_decode(path_part);
                    if !decoded_path.is_empty() {
                        if let Some(spans) = rel_spans.as_deref_mut() {
                            spans.push(RelativeMarkdownSpan {
                                is_image,
                                href_start: abs_line_start + parsed.href_rel_start,
                                href_end: abs_line_start + parsed.href_rel_end,
                                raw_href: trimmed_href.to_string(),
                                decoded_path: decoded_path.clone(),
                                heading: heading.clone(),
                            });
                        }
                        if !is_image && is_markdown_note_href(&decoded_path) {
                            let has_path_separator = decoded_path.contains('/');
                            links.push(ExtractedLink {
                                start: abs_line_start + i,
                                end: abs_line_start + parsed.close_paren + 1,
                                kind: LinkKind::MarkdownRelative,
                                raw_target: decoded_path,
                                heading,
                                display_text: (!parsed.label.is_empty())
                                    .then(|| parsed.label.to_string()),
                                has_path_separator,
                                snippet: snippet.to_string(),
                            });
                        }
                    }
                }
                i = parsed.close_paren + 1;
                continue;
            }
        }

        i += 1;
    }
}

struct ParsedMarkdownLink<'a> {
    close_paren: usize,
    label: &'a str,
    href_rel_start: usize,
    href_rel_end: usize,
    raw_href: &'a str,
}

fn parse_markdown_link_at(line: &str, open_bracket: usize) -> Option<ParsedMarkdownLink<'_>> {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut j = open_bracket + 1;
    let mut close_bracket = None;
    while j < len {
        if bytes[j] == b'\\' && j + 1 < len {
            j += 2;
            continue;
        }
        if bytes[j] == b'[' {
            return None;
        }
        if bytes[j] == b']' {
            close_bracket = Some(j);
            break;
        }
        j += 1;
    }
    let cb = close_bracket?;
    if cb + 1 >= len || bytes[cb + 1] != b'(' {
        return None;
    }

    let paren_open = cb + 1;
    let cp = find_closing_paren(bytes, paren_open)?;

    let inside = &line[paren_open + 1..cp];
    let leading_ws = inside.len() - inside.trim_start().len();
    let after_ws = &inside[leading_ws..];
    let (href_start_in_inside, href_end_in_inside, raw_href) =
        if let Some(rest) = after_ws.strip_prefix('<') {
            let end_angle = rest.find('>')?;
            (
                leading_ws + 1,
                leading_ws + 1 + end_angle,
                &rest[..end_angle],
            )
        } else {
            let end = after_ws
                .find(|c: char| c.is_whitespace())
                .unwrap_or(after_ws.len());
            (leading_ws, leading_ws + end, &after_ws[..end])
        };

    Some(ParsedMarkdownLink {
        close_paren: cp,
        label: &line[open_bracket + 1..cb],
        href_rel_start: paren_open + 1 + href_start_in_inside,
        href_rel_end: paren_open + 1 + href_end_in_inside,
        raw_href,
    })
}

fn is_relative_href(href: &str) -> bool {
    if href.is_empty()
        || href.starts_with('#')
        || href.starts_with('/')
        || href.starts_with('\\')
        || is_external_url(href)
    {
        return false;
    }
    // Reject any explicit URI scheme like `data:`, `file:`, `javascript:`, `ftp://`.
    if let Some(colon) = href.find(':') {
        let prefix = &href[..colon];
        if !prefix.is_empty()
            && !prefix.contains('/')
            && prefix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        {
            return false;
        }
    }
    true
}

fn split_href_fragment(href: &str) -> (&str, Option<String>) {
    let without_query = href.split('?').next().unwrap_or(href);
    match without_query.split_once('#') {
        Some((p, h)) => {
            let h_trim = h.trim();
            (p.trim(), (!h_trim.is_empty()).then(|| h_trim.to_string()))
        }
        None => (without_query.trim(), None),
    }
}

fn normalize_context_snippet(line: &str) -> String {
    let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
    const MAX_CHARS: usize = 160;
    if collapsed.chars().count() <= MAX_CHARS {
        collapsed
    } else {
        let mut out: String = collapsed.chars().take(MAX_CHARS - 1).collect();
        out.push('…');
        out
    }
}
