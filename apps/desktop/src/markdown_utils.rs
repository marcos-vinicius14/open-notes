pub fn split_crlf(raw: &str) -> (String, bool) {
    let uses_crlf = raw.contains("\r\n");
    if uses_crlf {
        (raw.replace("\r\n", "\n"), true)
    } else {
        (raw.to_string(), false)
    }
}

pub fn restore_line_endings(lf_text: &str, uses_crlf: bool) -> String {
    if !uses_crlf {
        return lf_text.to_string();
    }
    let normalized = lf_text.replace("\r\n", "\n");
    normalized.replace('\n', "\r\n")
}

pub fn extract_markdown_image_urls(markdown: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = markdown;
    while let Some(start) = rest.find("![") {
        let after_bang = &rest[start + 2..];
        let Some(close_bracket) = after_bang.find("](") else {
            rest = after_bang;
            continue;
        };
        let after_paren = &after_bang[close_bracket + 2..];
        let Some(close_paren) = after_paren.find(')') else {
            break;
        };
        let raw_url = after_paren[..close_paren].trim();
        if !raw_url.is_empty() {
            urls.push(raw_url.to_string());
        }
        rest = &after_paren[close_paren + 1..];
    }
    urls
}

pub fn resolve_relative_vault_path(note_relative_path: &str, raw_href: &str) -> Option<String> {
    let trimmed = raw_href.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains("://")
        || trimmed.starts_with("data:")
    {
        return None;
    }

    // Strip optional query/fragment
    let clean = trimmed.split(['?', '#']).next().unwrap_or(trimmed).trim();
    if clean.is_empty() {
        return None;
    }

    let mut parts: Vec<String> = note_relative_path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    // Remove note filename to start from its parent directory.
    let _ = parts.pop();

    for seg in clean.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop()?;
            continue;
        }
        let decoded = percent_decode(seg);
        if decoded.contains('/') || decoded.contains('\\') || decoded == ".." {
            return None;
        }
        parts.push(decoded);
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

pub fn toggle_task_checkbox(source: &str, marker_offset: usize, checked: bool) -> Option<String> {
    let bytes = source.as_bytes();
    if marker_offset + 2 >= bytes.len() {
        return None;
    }
    if bytes[marker_offset] != b'[' || bytes[marker_offset + 2] != b']' {
        return None;
    }
    let replacement = if checked { "x" } else { " " };
    let mut updated = String::with_capacity(source.len());
    updated.push_str(&source[..marker_offset + 1]);
    updated.push_str(replacement);
    updated.push_str(&source[marker_offset + 2..]);
    Some(updated)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatAction {
    Bold,
    Italic,
    InlineCode,
    BulletList,
    OrderedList,
    Checklist,
    Link,
}

pub fn count_words(markdown: &str) -> usize {
    let body = strip_frontmatter(markdown);
    body.split_whitespace()
        .filter(|tok| !matches!(*tok, "[x]" | "[X]") && tok.chars().any(|c| c.is_alphanumeric()))
        .count()
}

pub fn extract_tags(markdown: &str) -> Vec<String> {
    let mut tags = Vec::new();
    let mut push_unique = |raw: &str| {
        let cleaned = raw
            .trim()
            .trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ';'))
            .trim_start_matches('#');
        if cleaned.is_empty()
            || !cleaned
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/'))
            || cleaned.chars().all(|c| c.is_ascii_digit())
        {
            return;
        }
        if !tags.iter().any(|existing: &String| existing == cleaned) {
            tags.push(cleaned.to_string());
        }
    };

    let (frontmatter, body) = split_frontmatter(markdown);
    if let Some(fm) = frontmatter {
        let mut in_tags_list = false;
        for line in fm.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("tags:") {
                let rest = rest.trim();
                if rest.is_empty() {
                    in_tags_list = true;
                } else if rest.starts_with('[') && rest.ends_with(']') {
                    in_tags_list = false;
                    for item in rest[1..rest.len() - 1].split(',') {
                        push_unique(item);
                    }
                } else {
                    in_tags_list = false;
                    for item in rest.split([',', ' ']) {
                        push_unique(item);
                    }
                }
            } else if in_tags_list {
                if let Some(item) = trimmed.strip_prefix("- ") {
                    push_unique(item);
                } else if !trimmed.is_empty() {
                    in_tags_list = false;
                }
            }
        }
    }

    let mut in_fence = false;
    let mut fence_marker = "";
    for line in body.lines() {
        let trimmed_start = line.trim_start();
        if let Some(marker) = ["```", "~~~"]
            .into_iter()
            .find(|m| trimmed_start.starts_with(m))
        {
            if !in_fence {
                in_fence = true;
                fence_marker = marker;
            } else if trimmed_start.starts_with(fence_marker) {
                in_fence = false;
                fence_marker = "";
            }
            continue;
        }
        if in_fence {
            continue;
        }

        let mut in_inline_code = false;
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let mut i = 0;
        while i < chars.len() {
            let (byte_idx, ch) = chars[i];
            if ch == '`' {
                in_inline_code = !in_inline_code;
                i += 1;
                continue;
            }
            if !in_inline_code && ch == '#' {
                let prev_is_boundary = i == 0 || {
                    let prev = chars[i - 1].1;
                    prev.is_whitespace() || matches!(prev, '(' | '[' | '{' | ',' | ';')
                };
                if prev_is_boundary {
                    let start = byte_idx + ch.len_utf8();
                    let mut end_i = i + 1;
                    while end_i < chars.len() {
                        let c = chars[end_i].1;
                        if c.is_alphanumeric() || matches!(c, '-' | '_' | '/') {
                            end_i += 1;
                        } else {
                            break;
                        }
                    }
                    if end_i > i + 1 {
                        let end = if end_i < chars.len() {
                            chars[end_i].0
                        } else {
                            line.len()
                        };
                        push_unique(&line[start..end]);
                        i = end_i;
                        continue;
                    }
                }
            }
            i += 1;
        }
    }

    tags
}

pub fn apply_markdown_format(
    text: &str,
    sel_start: usize,
    sel_end: usize,
    action: FormatAction,
) -> (String, usize, usize) {
    let a = clamp_char_boundary(text, sel_start);
    let b = clamp_char_boundary(text, sel_end);
    let (start, end) = if a <= b { (a, b) } else { (b, a) };

    match action {
        FormatAction::Bold => wrap_selection(text, start, end, "**", "**", "bold"),
        FormatAction::Italic => wrap_selection(text, start, end, "*", "*", "italic"),
        FormatAction::InlineCode => wrap_selection(text, start, end, "`", "`", "code"),
        FormatAction::Link => {
            if start == end {
                let snippet = "[link text](url)";
                let mut out = String::with_capacity(text.len() + snippet.len());
                out.push_str(&text[..start]);
                out.push_str(snippet);
                out.push_str(&text[end..]);
                (out, start + 1, start + 1 + "link text".len())
            } else {
                let selected = &text[start..end];
                let snippet = format!("[{selected}](url)");
                let mut out = String::with_capacity(text.len() + snippet.len());
                out.push_str(&text[..start]);
                out.push_str(&snippet);
                out.push_str(&text[end..]);
                let url_start = start + 1 + selected.len() + 2;
                (out, url_start, url_start + "url".len())
            }
        }
        FormatAction::BulletList => prefix_lines(text, start, end, LinePrefix::Bullet),
        FormatAction::OrderedList => prefix_lines(text, start, end, LinePrefix::Ordered),
        FormatAction::Checklist => prefix_lines(text, start, end, LinePrefix::Checklist),
    }
}

#[derive(Clone, Copy)]
enum LinePrefix {
    Bullet,
    Ordered,
    Checklist,
}

fn wrap_selection(
    text: &str,
    start: usize,
    end: usize,
    before: &str,
    after: &str,
    placeholder: &str,
) -> (String, usize, usize) {
    let inner = if start == end {
        placeholder
    } else {
        &text[start..end]
    };
    let mut out = String::with_capacity(text.len() + before.len() + inner.len() + after.len());
    out.push_str(&text[..start]);
    out.push_str(before);
    out.push_str(inner);
    out.push_str(after);
    out.push_str(&text[end..]);
    let new_start = start + before.len();
    let new_end = new_start + inner.len();
    (out, new_start, new_end)
}

fn prefix_lines(text: &str, start: usize, end: usize, kind: LinePrefix) -> (String, usize, usize) {
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
    let block = &text[line_start..line_end];

    let mut replaced = String::with_capacity(block.len() + 16);
    for (idx, line) in block.split('\n').enumerate() {
        if idx > 0 {
            replaced.push('\n');
        }
        match kind {
            LinePrefix::Bullet => replaced.push_str("- "),
            LinePrefix::Ordered => replaced.push_str(&format!("{}. ", idx + 1)),
            LinePrefix::Checklist => replaced.push_str("- [ ] "),
        }
        replaced.push_str(line);
    }

    let mut out = String::with_capacity(text.len() + replaced.len());
    out.push_str(&text[..line_start]);
    out.push_str(&replaced);
    out.push_str(&text[line_end..]);
    let new_end = line_start + replaced.len();
    (out, new_end, new_end)
}

fn clamp_char_boundary(s: &str, raw: usize) -> usize {
    let mut idx = raw.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn split_frontmatter(markdown: &str) -> (Option<&str>, &str) {
    let normalized_start = markdown
        .strip_prefix("---\n")
        .or_else(|| markdown.strip_prefix("---\r\n"));
    let Some(after_open) = normalized_start else {
        return (None, markdown);
    };
    if let Some(close_pos) = after_open.find("\n---") {
        let after_close = &after_open[close_pos + 4..];
        let body = after_close
            .strip_prefix('\n')
            .or_else(|| after_close.strip_prefix("\r\n"))
            .unwrap_or(after_close);
        (Some(&after_open[..close_pos]), body)
    } else {
        (None, markdown)
    }
}

pub fn strip_frontmatter(markdown: &str) -> &str {
    split_frontmatter(markdown).1
}

fn percent_decode(input: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crlf_round_trips_faithfully() {
        let raw = "# Title\r\n\r\nLine one\r\nLine two\r\n";
        let (lf, uses_crlf) = split_crlf(raw);
        assert!(uses_crlf);
        assert!(!lf.contains('\r'));
        let restored = restore_line_endings(&lf, uses_crlf);
        assert_eq!(restored, raw);

        let lf_raw = "# Title\nLine one\n";
        let (lf2, uses_crlf2) = split_crlf(lf_raw);
        assert!(!uses_crlf2);
        assert_eq!(restore_line_endings(&lf2, uses_crlf2), lf_raw);
    }

    #[test]
    fn relative_vault_path_blocks_traversal_and_external_urls() {
        assert_eq!(
            resolve_relative_vault_path("study/lesson.md", "../assets/media/diagram.png"),
            Some("assets/media/diagram.png".to_string())
        );
        assert_eq!(
            resolve_relative_vault_path("note.md", "attachments/my%20image.png"),
            Some("attachments/my image.png".to_string())
        );
        assert_eq!(
            resolve_relative_vault_path("study/lesson.md", "../../etc/passwd"),
            None
        );
        assert_eq!(
            resolve_relative_vault_path("note.md", "/absolute/path.png"),
            None
        );
        assert_eq!(
            resolve_relative_vault_path("note.md", "https://example.com/a.png"),
            None
        );
        assert_eq!(
            resolve_relative_vault_path("note.md", "data:image/png;base64,AAA"),
            None
        );
        assert_eq!(
            resolve_relative_vault_path("note.md", "%2e%2e/secret.png"),
            None
        );
    }

    #[test]
    fn toggle_task_checkbox_flips_only_target_marker() {
        let src = "- [ ] First\n- [x] Second\n";
        let first_offset = src.find("[ ]").expect("first marker");
        let toggled = toggle_task_checkbox(src, first_offset, true).expect("toggle on");
        assert_eq!(toggled, "- [x] First\n- [x] Second\n");

        let back = toggle_task_checkbox(&toggled, first_offset, false).expect("toggle off");
        assert_eq!(back, src);

        assert_eq!(toggle_task_checkbox(src, 999, true), None);
    }

    #[test]
    fn extracts_markdown_image_urls() {
        let md = "Text ![one](a.png) and ![two](../assets/b%20c.png)\n[link](doc.pdf)";
        assert_eq!(
            extract_markdown_image_urls(md),
            vec!["a.png".to_string(), "../assets/b%20c.png".to_string()]
        );
    }

    #[test]
    fn count_words_skips_frontmatter_and_markdown_punctuation() {
        assert_eq!(count_words(""), 0);
        assert_eq!(count_words("   \n\t  "), 0);
        let md = "---\ntags: [open-notes, spike]\n---\n\n# Cajueiro Spike\n\n- [x] One two **three**!\n> four\n";
        assert_eq!(count_words(md), 6);
    }

    #[test]
    fn extract_tags_reads_frontmatter_and_inline_ignoring_code_and_headings() {
        let md = concat!(
            "---\n",
            "title: Demo\n",
            "tags: [open-notes, \"spike\"]\n",
            "---\n\n",
            "# Heading #not-in-heading\n\n",
            "Body with #rust, #open-notes, `#inline-code`, #123 and https://example.com#frag.\n\n",
            "```rust\n",
            "let s = \"#inside-fence\";\n",
            "```\n",
        );
        assert_eq!(
            extract_tags(md),
            vec![
                "open-notes".to_string(),
                "spike".to_string(),
                "not-in-heading".to_string(),
                "rust".to_string(),
            ]
        );

        let list_fm = "---\ntags:\n  - study\n  - '#rust'\n  - study\n---\nNo inline tags.\n";
        assert_eq!(
            extract_tags(list_fm),
            vec!["study".to_string(), "rust".to_string()]
        );

        assert!(extract_tags("# Just a heading\n\nPlain text.").is_empty());
    }

    #[test]
    fn apply_markdown_format_wraps_and_prefixes_utf8_safely() {
        // Bold wrapping selection
        let (out, s, e) = apply_markdown_format("Olá mundo", 0, 4, FormatAction::Bold);
        assert_eq!(out, "**Olá** mundo");
        assert_eq!(&out[s..e], "Olá");

        // Bold empty selection inserts placeholder selected
        let (out, s, e) = apply_markdown_format("a b", 2, 2, FormatAction::Bold);
        assert_eq!(out, "a **bold**b");
        assert_eq!(&out[s..e], "bold");

        // Italic, inline code, link
        let (out, s, e) = apply_markdown_format("hi", 0, 2, FormatAction::Italic);
        assert_eq!(out, "*hi*");
        assert_eq!(&out[s..e], "hi");

        let (out, s, e) = apply_markdown_format("code", 0, 4, FormatAction::InlineCode);
        assert_eq!(out, "`code`");
        assert_eq!(&out[s..e], "code");

        let (out, s, e) = apply_markdown_format("Open Notes", 0, 10, FormatAction::Link);
        assert_eq!(out, "[Open Notes](url)");
        assert_eq!(&out[s..e], "url");

        // Line prefix actions across multiple lines
        let (out, _, _) = apply_markdown_format("one\ntwo", 0, 7, FormatAction::BulletList);
        assert_eq!(out, "- one\n- two");

        let (out, _, _) = apply_markdown_format("one\ntwo", 0, 7, FormatAction::OrderedList);
        assert_eq!(out, "1. one\n2. two");

        let (out, s, e) = apply_markdown_format("one\ntwo", 0, 7, FormatAction::Checklist);
        assert_eq!(out, "- [ ] one\n- [ ] two");
        assert_eq!((s, e), (out.len(), out.len()));

        // Mid-UTF-8 byte offset clamps cleanly without panicking
        let (out, _, _) = apply_markdown_format("çã", 1, 3, FormatAction::InlineCode);
        assert!(out.contains('`'));
    }
}
