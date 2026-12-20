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
}
