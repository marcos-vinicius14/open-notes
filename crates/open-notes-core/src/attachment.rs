use std::fs;
use std::io::Write;
use std::path::Path;

use chrono::Local;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::error::CoreError;

pub const DEFAULT_ATTACHMENTS_FOLDER: &str = "attachments";

/// Result of saving an Attachment into a Vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAttachment {
    pub relative_path: String,
    pub file_name: String,
    pub is_image: bool,
    pub markdown: String,
}

/// Validates and normalizes a clean Vault-relative forward-slash path for configuration fields.
pub(crate) fn validate_relative_config_path(field: &str, raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    let invalid = |reason: &str| CoreError::InvalidConfigValue {
        field: field.to_string(),
        reason: reason.to_string(),
    };

    if trimmed.is_empty() {
        return Err(invalid("path cannot be empty"));
    }
    if trimmed.starts_with('/') || trimmed.ends_with('/') || trimmed.contains('\\') {
        return Err(invalid(
            "must be a relative forward-slash path inside the Vault",
        ));
    }

    let mut normalized_segments = Vec::new();
    for segment in trimmed.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(invalid("path cannot contain empty, '.', or '..' segments"));
        }
        if segment.starts_with('.') {
            return Err(invalid(
                "path cannot use hidden or internal metadata directories",
            ));
        }
        if segment.chars().any(is_illegal_segment_char) {
            return Err(invalid("path contains illegal filename characters"));
        }
        normalized_segments.push(segment);
    }

    Ok(normalized_segments.join("/"))
}

/// Validates and normalizes the `attachmentsFolder` setting as a clean Vault-relative path.
pub fn validate_attachments_folder(raw: &str) -> Result<String, CoreError> {
    validate_relative_config_path("attachmentsFolder", raw)
}

pub fn is_image_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "avif"
    )
}

pub fn extension_from_mime(mime: &str) -> Option<&'static str> {
    let normalized = mime.split(';').next()?.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        "image/svg+xml" => Some("svg"),
        "image/bmp" => Some("bmp"),
        "image/avif" => Some("avif"),
        "application/pdf" => Some("pdf"),
        "text/plain" => Some("txt"),
        _ => None,
    }
}

pub fn compute_relative_markdown_url(
    note_relative_path: &str,
    target_relative_path: &str,
) -> String {
    let note_segments: Vec<&str> = note_relative_path
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let note_dir = if note_segments.len() > 1 {
        &note_segments[..note_segments.len() - 1]
    } else {
        &[]
    };
    let target_segments: Vec<&str> = target_relative_path
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();

    let mut common = 0;
    while common < note_dir.len()
        && common < target_segments.len().saturating_sub(1)
        && note_dir[common] == target_segments[common]
    {
        common += 1;
    }

    let mut rel_parts: Vec<String> = Vec::new();
    for _ in common..note_dir.len() {
        rel_parts.push("..".to_string());
    }
    for seg in &target_segments[common..] {
        rel_parts.push(percent_encode_segment(seg));
    }

    rel_parts.join("/")
}

pub(crate) fn save_attachment_bytes(
    vault_root: &Path,
    attachments_folder: &str,
    note_relative_path: &str,
    bytes: &[u8],
    suggested_name: Option<&str>,
    mime_type: Option<&str>,
) -> Result<SavedAttachment, CoreError> {
    let normalized_folder = validate_attachments_folder(attachments_folder)?;
    validate_note_relative_path_segments(note_relative_path)?;

    let mut dest_dir = vault_root.to_path_buf();
    for seg in normalized_folder.split('/') {
        dest_dir.push(seg);
    }
    fs::create_dir_all(&dest_dir)?;
    let canonical_dest = fs::canonicalize(&dest_dir)?;
    if !canonical_dest.starts_with(vault_root) {
        return Err(CoreError::InvalidPath(normalized_folder));
    }

    let (base_stem, ext) = derive_stem_and_extension(suggested_name, mime_type);
    let mut attempt: u32 = 1;
    let final_file_name = loop {
        let candidate_name = match (attempt, &ext) {
            (1, Some(e)) => format!("{base_stem}.{e}"),
            (1, None) => base_stem.clone(),
            (n, Some(e)) => format!("{base_stem}-{n}.{e}"),
            (n, None) => format!("{base_stem}-{n}"),
        };
        let candidate_path = canonical_dest.join(&candidate_name);
        if fs::symlink_metadata(&candidate_path).is_ok() {
            attempt += 1;
            continue;
        }

        let mut temp = NamedTempFile::new_in(&canonical_dest)?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        match temp.persist_noclobber(&candidate_path) {
            Ok(_) => break candidate_name,
            Err(err) if err.error.kind() == std::io::ErrorKind::AlreadyExists => {
                attempt += 1;
                continue;
            }
            Err(err) => return Err(CoreError::Io(err.error)),
        }
    };

    let relative_path = format!("{normalized_folder}/{final_file_name}");
    let is_image = ext.as_deref().is_some_and(is_image_extension);
    let url = compute_relative_markdown_url(note_relative_path, &relative_path);
    let markdown = if is_image {
        let alt = final_file_name
            .rsplit_once('.')
            .map(|(stem, _)| stem)
            .unwrap_or(&final_file_name);
        format!("![{alt}]({url})")
    } else {
        format!("[{final_file_name}]({url})")
    };

    Ok(SavedAttachment {
        relative_path,
        file_name: final_file_name,
        is_image,
        markdown,
    })
}

pub(crate) fn save_attachment_from_path(
    vault_root: &Path,
    attachments_folder: &str,
    note_relative_path: &str,
    source_path: &Path,
) -> Result<SavedAttachment, CoreError> {
    if !source_path.is_file() {
        return Err(CoreError::AttachmentSourceNotFound(
            source_path.to_path_buf(),
        ));
    }
    let bytes = fs::read(source_path)?;
    let suggested_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string);
    save_attachment_bytes(
        vault_root,
        attachments_folder,
        note_relative_path,
        &bytes,
        suggested_name.as_deref(),
        None,
    )
}

fn derive_stem_and_extension(
    suggested_name: Option<&str>,
    mime_type: Option<&str>,
) -> (String, Option<String>) {
    if let Some(raw) = suggested_name {
        let cleaned = sanitize_filename(raw);
        if !cleaned.is_empty() {
            if let Some((stem, ext)) = cleaned.rsplit_once('.') {
                if !stem.is_empty() && !ext.is_empty() {
                    return (stem.to_string(), Some(ext.to_string()));
                }
            }
            let ext = mime_type.and_then(extension_from_mime).map(str::to_string);
            return (cleaned, ext);
        }
    }

    let timestamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let ext = mime_type
        .and_then(extension_from_mime)
        .unwrap_or("png")
        .to_string();
    (format!("pasted-image-{timestamp}"), Some(ext))
}

fn sanitize_filename(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('.');
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        if is_illegal_segment_char(ch) {
            out.push('-');
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn validate_note_relative_path_segments(relative_path: &str) -> Result<(), CoreError> {
    if relative_path.is_empty()
        || relative_path.starts_with('/')
        || relative_path.ends_with('/')
        || relative_path.contains('\\')
    {
        return Err(CoreError::InvalidPath(relative_path.to_string()));
    }
    for seg in relative_path.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(CoreError::InvalidPath(relative_path.to_string()));
        }
    }
    Ok(())
}

fn is_illegal_segment_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

fn percent_encode_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.as_bytes() {
        let b = *byte;
        let safe = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if safe {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
