use std::fs;
use std::path::Path;

use open_notes_core::index::{LinkResolution, LinkTargetInput, VaultIndex};
use open_notes_core::markdown::{link_at_offset, LinkKind};
use open_notes_core::rewrite::{move_entry_with_rewrites, rename_entry_with_rewrites};
use open_notes_core::vault::Vault;
use tempfile::TempDir;

fn write_file(path: &Path, content: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(path, content).expect("write file");
}

#[test]
fn wikilink_and_relative_links_resolve_deterministically_and_populate_grouped_backlinks() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");

    // Two notes sharing stem "Guide" in different folders + an aliased note.
    write_file(&tmp.path().join("a/Guide.md"), b"# Guide A\n");
    write_file(&tmp.path().join("b/Guide.md"), b"# Guide B\n");
    write_file(
        &tmp.path().join("docs/architecture.md"),
        b"---\naliases: [ADR-1, ArchCore]\n---\n# Architecture\n",
    );
    write_file(&tmp.path().join("docs/my note.md"), b"# Spaced Note\n");

    // Note in `b/` linking bare `[[Guide]]` -> same-folder `b/Guide.md`.
    write_file(
        &tmp.path().join("b/local.md"),
        b"See [[Guide]] and explicit [[a/Guide|A Guide]].\n",
    );

    // Root note linking bare `[[Guide]]` -> lexicographically smallest `a/Guide.md`,
    // plus alias link `[[ADR-1#decisions|Decision One]]`, relative link with %20,
    // multiple links to architecture, and ignored embeds/code/external links.
    write_file(
        &tmp.path().join("hub.md"),
        concat!(
            "First ref [[Guide]] and [[ADR-1#decisions|Decision One]].\n",
            "Second ref [Arch](docs/architecture.md#overview) and [Spaced](docs/my%20note.md).\n",
            "Ignored ![[docs/architecture]] and ![img](attachments/pic.png) and [web](https://example.com).\n",
            "Inline `[[ADR-1]]` is ignored.\n",
            "```\n[[ADR-1]]\n[x](docs/architecture.md)\n```\n",
        )
        .as_bytes(),
    );

    // Protected note linking to architecture must NEVER appear in Backlinks.
    fs::write(
        tmp.path().join(".open-notes/config.json"),
        r#"{ "schemaVersion": 1, "attachmentsFolder": "attachments", "protectedPaths": ["secret"] }"#,
    )
    .expect("write config");
    write_file(
        &tmp.path().join("secret/private.md"),
        b"---\naliases: [SecretTarget]\n---\nLinks [[ADR-1]] and [[a/Guide]].\n",
    );

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("scan");

    // b/Guide.md gets backlink only from b/local.md (same-folder precedence).
    let b_guide = index
        .get_backlinks("b/Guide.md")
        .expect("backlinks b/Guide");
    assert_eq!(b_guide.len(), 1);
    assert_eq!(b_guide[0].source_path, "b/local.md");
    assert_eq!(b_guide[0].count, 1);

    // a/Guide.md gets backlinks from b/local.md (explicit path) and hub.md (lexicographically smallest).
    let a_guide = index
        .get_backlinks("a/Guide.md")
        .expect("backlinks a/Guide");
    let a_sources: Vec<&str> = a_guide.iter().map(|g| g.source_path.as_str()).collect();
    assert_eq!(a_sources, vec!["b/local.md", "hub.md"]);

    // docs/architecture.md gets ONE grouped backlink from hub.md with count 2 (alias + relative),
    // excluding inline code, fenced code, embed, and protected note.
    let arch_bl = index
        .get_backlinks("docs/architecture.md")
        .expect("backlinks arch");
    assert_eq!(arch_bl.len(), 1);
    assert_eq!(arch_bl[0].source_path, "hub.md");
    assert_eq!(arch_bl[0].source_title, "hub");
    assert_eq!(arch_bl[0].count, 2);
    assert_eq!(arch_bl[0].occurrences.len(), 2);
    assert!(arch_bl[0].occurrences[0].snippet.contains("ADR-1"));
    assert!(arch_bl[0].occurrences[1]
        .snippet
        .contains("docs/architecture.md"));

    // Spaced percent-decoded relative link resolved cleanly.
    let spaced_bl = index
        .get_backlinks("docs/my note.md")
        .expect("backlinks my note");
    assert_eq!(spaced_bl.len(), 1);
    assert_eq!(spaced_bl[0].source_path, "hub.md");

    // Protected alias is never resolved by the index.
    let secret_alias_res = index.resolve_link_action(
        &vault,
        "hub.md",
        &LinkTargetInput::Wikilink("SecretTarget".to_string()),
    );
    assert_eq!(
        secret_alias_res,
        LinkResolution::CreateNote("SecretTarget.md".to_string())
    );
}

#[test]
fn unresolved_links_connect_automatically_when_target_note_is_created_and_validate_paths() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");

    fs::write(
        tmp.path().join(".open-notes/config.json"),
        r#"{ "schemaVersion": 1, "attachmentsFolder": "attachments", "protectedPaths": ["secret"] }"#,
    )
    .expect("write config");
    write_file(
        &tmp.path().join("secret/vault-key.md"),
        b"Sensitive plain note",
    );
    write_file(&tmp.path().join("secret/locked.md.enc"), b"ciphertext");
    write_file(
        &tmp.path().join("study/start.md"),
        b"Next: [[Fresh Idea]] and [[deep/nested/Topic]] and [rel](../other/Target.md).\n",
    );

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("scan");

    // Bare unresolved wikilink resolves to CreateNote in the current Note's folder.
    assert_eq!(
        index.resolve_link_action(
            &vault,
            "study/start.md",
            &LinkTargetInput::Wikilink("Fresh Idea".into())
        ),
        LinkResolution::CreateNote("study/Fresh Idea.md".into())
    );

    // Path-qualified wikilink resolves relative to Vault root.
    assert_eq!(
        index.resolve_link_action(
            &vault,
            "study/start.md",
            &LinkTargetInput::Wikilink("deep/nested/Topic#intro".into())
        ),
        LinkResolution::CreateNote("deep/nested/Topic.md".into())
    );

    // Relative Markdown link resolves relative to source folder.
    assert_eq!(
        index.resolve_link_action(
            &vault,
            "study/start.md",
            &LinkTargetInput::MarkdownHref("../other/Target.md#top".into())
        ),
        LinkResolution::CreateNote("other/Target.md".into())
    );

    // Explicit link to existing plain .md inside protectedPaths opens existing file (no collision).
    assert_eq!(
        index.resolve_link_action(
            &vault,
            "study/start.md",
            &LinkTargetInput::Wikilink("secret/vault-key".into())
        ),
        LinkResolution::OpenExisting("secret/vault-key.md".into())
    );

    // Encrypted .md.enc is rejected (never opened/created as plaintext).
    assert!(matches!(
        index.resolve_link_action(
            &vault,
            "study/start.md",
            &LinkTargetInput::MarkdownHref("../secret/locked.md.enc".into())
        ),
        LinkResolution::Invalid(_)
    ));

    // External URLs delegate to OpenExternal.
    assert_eq!(
        index.resolve_link_action(
            &vault,
            "study/start.md",
            &LinkTargetInput::MarkdownHref("https://example.com/docs".into())
        ),
        LinkResolution::OpenExternal("https://example.com/docs".into())
    );

    // Same-page heading anchors (`#secao` or `[[#secao]]`) resolve cleanly to the current Note
    // without surfacing an "empty link target" error.
    assert_eq!(
        index.resolve_link_action(
            &vault,
            "study/start.md",
            &LinkTargetInput::MarkdownHref("#secao".into())
        ),
        LinkResolution::OpenExisting("study/start.md".into())
    );
    assert_eq!(
        index.resolve_link_action(
            &vault,
            "study/start.md",
            &LinkTargetInput::Wikilink("#secao".into())
        ),
        LinkResolution::OpenExisting("study/start.md".into())
    );

    // Path traversal, hidden segments, attachments folder, and illegal names are rejected.
    for bad in [
        LinkTargetInput::MarkdownHref("../../etc/passwd".into()),
        LinkTargetInput::Wikilink("../escape".into()),
        LinkTargetInput::Wikilink(".hidden/note".into()),
        LinkTargetInput::Wikilink("attachments/sneaky".into()),
        LinkTargetInput::Wikilink("bad:name".into()),
    ] {
        assert!(
            matches!(
                index.resolve_link_action(&vault, "study/start.md", &bad),
                LinkResolution::Invalid(_)
            ),
            "expected Invalid for {bad:?}"
        );
    }

    // Creating the target Note via Vault::create_note_at_path creates intermediate folders
    // and upserting it immediately connects existing unresolved backlinks.
    let created = vault
        .create_note_at_path("deep/nested/Topic.md")
        .expect("create nested note");
    assert_eq!(created.relative_path, "deep/nested/Topic.md");
    assert!(tmp.path().join("deep/nested/Topic.md").is_file());
    assert!(vault.create_note_at_path("deep/nested/Topic.md").is_err());

    index
        .upsert_note(&vault, "deep/nested/Topic.md")
        .expect("upsert created note");
    let bl = index
        .get_backlinks("deep/nested/Topic.md")
        .expect("backlinks after creation");
    assert_eq!(bl.len(), 1);
    assert_eq!(bl[0].source_path, "study/start.md");

    // Deleting the target Note removes its backlink resolution cleanly.
    index
        .remove_note("deep/nested/Topic.md")
        .expect("remove note");
    assert!(index
        .get_backlinks("deep/nested/Topic.md")
        .unwrap()
        .is_empty());
}

#[test]
fn link_at_offset_finds_enclosing_wikilink_or_relative_markdown_link_ignoring_code() {
    let md =
        "---\ntitle: Test\n---\n\nSee [[Alpha|Display]] and [Beta](sub/beta.md#h) and `[[No]]`.\n";

    let wiki_pos = md.find("Alpha").unwrap();
    let wiki = link_at_offset(md, wiki_pos).expect("wikilink at offset");
    assert_eq!(wiki.kind, LinkKind::Wikilink);
    assert_eq!(wiki.raw_target, "Alpha");
    assert_eq!(wiki.display_text.as_deref(), Some("Display"));

    let rel_pos = md.find("sub/beta").unwrap();
    let rel = link_at_offset(md, rel_pos).expect("markdown link at offset");
    assert_eq!(rel.kind, LinkKind::MarkdownRelative);
    assert_eq!(rel.raw_target, "sub/beta.md");
    assert_eq!(rel.heading.as_deref(), Some("h"));

    let code_pos = md.find("[[No]]").unwrap() + 2;
    assert!(link_at_offset(md, code_pos).is_none());

    let fm_pos = md.find("Test").unwrap();
    assert!(link_at_offset(md, fm_pos).is_none());
}

#[test]
fn renaming_note_rewrites_incoming_links_preserves_aliases_crlf_code_and_protected_notes() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    fs::write(
        tmp.path().join(".open-notes/config.json"),
        r#"{ "schemaVersion": 1, "attachmentsFolder": "attachments", "protectedPaths": ["secret"] }"#,
    )
    .expect("write config");

    write_file(
        &tmp.path().join("docs/OldSpec.md"),
        b"---\naliases: [SpecAlias]\n---\n# Old Spec\n",
    );
    // Another note whose stem will collide when we later test ambiguity.
    write_file(&tmp.path().join("archive/Unique.md"), b"# Archive Unique\n");

    let crlf_caller = concat!(
        "---\r\ntitle: Caller\r\n---\r\n\r\n",
        "Bare [[OldSpec#s1|Custom]], qualified [[docs/OldSpec]], alias [[SpecAlias#s2]].\r\n",
        "Rel [Read](docs/OldSpec.md#top).\r\n",
        "Code `[[OldSpec]]` and fence:\r\n",
        "```\r\n[[OldSpec]]\r\n[Read](docs/OldSpec.md)\r\n```\r\n",
    );
    write_file(&tmp.path().join("caller.md"), crlf_caller.as_bytes());

    let protected_caller = "Protected [[OldSpec]] and [p](../docs/OldSpec.md).\n";
    write_file(
        &tmp.path().join("secret/untouched.md"),
        protected_caller.as_bytes(),
    );

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("scan");

    // Rename docs/OldSpec.md -> docs/New Spec.md (unique stem).
    let outcome =
        rename_entry_with_rewrites(&vault, Some(&mut index), "docs/OldSpec.md", "New Spec")
            .expect("rename with rewrites");
    assert_eq!(outcome.location.relative_path, "docs/New Spec.md");
    assert_eq!(outcome.rewrite.updated_notes, 1);
    assert_eq!(outcome.rewrite.updated_links, 3);
    assert_eq!(outcome.rewrite.rewritten_paths, vec!["caller.md"]);

    let updated_caller = fs::read_to_string(tmp.path().join("caller.md")).unwrap();
    assert!(
        updated_caller.contains("\r\n"),
        "CRLF must be preserved: {updated_caller:?}"
    );
    assert!(updated_caller.contains("Bare [[New Spec#s1|Custom]]"));
    assert!(updated_caller.contains("qualified [[docs/New Spec]]"));
    assert!(updated_caller.contains("alias [[SpecAlias#s2]]"));
    assert!(updated_caller.contains("Rel [Read](docs/New%20Spec.md#top)"));
    assert!(updated_caller.contains("Code `[[OldSpec]]`"));
    assert!(updated_caller.contains("```\r\n[[OldSpec]]\r\n[Read](docs/OldSpec.md)\r\n```"));

    // Protected note was NOT modified on disk.
    assert_eq!(
        fs::read_to_string(tmp.path().join("secret/untouched.md")).unwrap(),
        protected_caller
    );

    // Backlinks in Index reflect the new path immediately.
    let bl = index
        .get_backlinks("docs/New Spec.md")
        .expect("backlinks new path");
    assert_eq!(bl.len(), 1);
    assert_eq!(bl[0].source_path, "caller.md");
    assert_eq!(bl[0].count, 4); // bare, qualified, alias, rel

    // Now rename docs/New Spec.md -> docs/Unique.md (collides with archive/Unique.md stem):
    // bare `[[New Spec#s1|Custom]]` MUST expand to `[[docs/Unique#s1|Custom]]` to avoid ambiguity!
    let outcome2 =
        rename_entry_with_rewrites(&vault, Some(&mut index), "docs/New Spec.md", "Unique")
            .expect("ambiguous rename");
    assert_eq!(outcome2.location.relative_path, "docs/Unique.md");
    let updated_caller2 = fs::read_to_string(tmp.path().join("caller.md")).unwrap();
    assert!(
        updated_caller2.contains("Bare [[docs/Unique#s1|Custom]]"),
        "ambiguous bare wikilink must expand to path-qualified: {updated_caller2}"
    );
}

#[test]
fn moving_note_and_folder_updates_incoming_and_outgoing_relative_and_attachment_links() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");

    write_file(&tmp.path().join("attachments/pic.png"), b"png-bytes");
    write_file(&tmp.path().join("attachments/guide.pdf"), b"pdf-bytes");
    write_file(&tmp.path().join("root-target.md"), b"# Root Target\n");
    write_file(
        &tmp.path().join("projects/alpha.md"),
        concat!(
            "# Alpha\n\n",
            "Sibling [Beta](beta.md) and root [Root](../root-target.md#h).\n",
            "Img ![pic](../attachments/pic.png) and doc [pdf](../attachments/guide.pdf).\n",
        )
        .as_bytes(),
    );
    write_file(
        &tmp.path().join("projects/beta.md"),
        b"Back to [Alpha](alpha.md) and [[alpha]].\n",
    );
    write_file(
        &tmp.path().join("index.md"),
        b"Link [Alpha](projects/alpha.md) and [[projects/beta|B]].\n",
    );
    vault
        .create_folder(None, "archive")
        .expect("create archive");
    vault
        .create_folder(Some("archive"), "2026")
        .expect("create archive/2026");

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("scan");

    // Move entire folder `projects` -> `archive/2026/projects`.
    let folder_move =
        move_entry_with_rewrites(&vault, Some(&mut index), "projects", Some("archive/2026"))
            .expect("move folder");
    assert_eq!(folder_move.location.relative_path, "archive/2026/projects");

    // Incoming links in index.md updated to new folder path.
    let index_md = fs::read_to_string(tmp.path().join("index.md")).unwrap();
    assert_eq!(
        index_md,
        "Link [Alpha](archive/2026/projects/alpha.md) and [[archive/2026/projects/beta|B]].\n"
    );

    // Sibling link inside moved folder stays `beta.md`, while external links/attachments deepen to `../../../`.
    let moved_alpha =
        fs::read_to_string(tmp.path().join("archive/2026/projects/alpha.md")).unwrap();
    assert!(
        moved_alpha.contains("Sibling [Beta](beta.md)"),
        "sibling relative link should stay beta.md: {moved_alpha}"
    );
    assert!(
        moved_alpha.contains("root [Root](../../../root-target.md#h)"),
        "outgoing relative note link must adjust depth: {moved_alpha}"
    );
    assert!(
        moved_alpha.contains("Img ![pic](../../../attachments/pic.png)"),
        "outgoing image attachment link must adjust depth: {moved_alpha}"
    );
    assert!(
        moved_alpha.contains("doc [pdf](../../../attachments/guide.pdf)"),
        "outgoing file attachment link must adjust depth: {moved_alpha}"
    );

    // Move single note `archive/2026/projects/alpha.md` back to Vault root (`None`).
    let single_move = move_entry_with_rewrites(
        &vault,
        Some(&mut index),
        "archive/2026/projects/alpha.md",
        None,
    )
    .expect("move single note to root");
    assert_eq!(single_move.location.relative_path, "alpha.md");

    let root_alpha = fs::read_to_string(tmp.path().join("alpha.md")).unwrap();
    assert!(root_alpha.contains("Sibling [Beta](archive/2026/projects/beta.md)"));
    assert!(root_alpha.contains("root [Root](root-target.md#h)"));
    assert!(root_alpha.contains("Img ![pic](attachments/pic.png)"));
    assert!(root_alpha.contains("doc [pdf](attachments/guide.pdf)"));

    let beta_md = fs::read_to_string(tmp.path().join("archive/2026/projects/beta.md")).unwrap();
    assert!(beta_md.contains("Back to [Alpha](../../../alpha.md)"));
    assert!(beta_md.contains("[[alpha]]"));
}

#[test]
fn non_markdown_relative_hrefs_do_not_create_md_notes_and_shadowed_aliases_rewrite() {
    let tmp = TempDir::new().expect("tempdir");
    let vault = Vault::create(tmp.path()).expect("create vault");

    // Two notes declaring the same Note Alias `SharedAlias` in different folders:
    // `a/other.md` (lexicographically smaller) and `team/target.md` (same folder as `team/caller.md`).
    write_file(
        &tmp.path().join("a/other.md"),
        b"---\naliases: [SharedAlias]\n---\n# Other\n",
    );
    write_file(
        &tmp.path().join("team/target.md"),
        b"---\naliases: [SharedAlias]\n---\n# Target\n",
    );
    write_file(
        &tmp.path().join("team/caller.md"),
        b"Ref [[SharedAlias]] and [doc](report.pdf).\n",
    );
    vault.create_folder(None, "z_dest").expect("create z_dest");

    let mut index = VaultIndex::open(&vault).expect("open index");
    index.scan(&vault).expect("scan");

    // Non-Markdown relative href `.pdf` must NOT resolve to `CreateNote("team/report.pdf.md")`.
    assert!(matches!(
        index.resolve_link_action(
            &vault,
            "team/caller.md",
            &LinkTargetInput::MarkdownHref("report.pdf".into())
        ),
        LinkResolution::Invalid(_)
    ));

    // Moving `team/target.md` out of `team/` into `z_dest/` causes `[[SharedAlias]]` in `team/caller.md`
    // to be shadowed by `a/other.md`, so rewrite MUST replace `[[SharedAlias]]` with `[[target]]`!
    let moved =
        move_entry_with_rewrites(&vault, Some(&mut index), "team/target.md", Some("z_dest"))
            .expect("move shadowed target");
    assert_eq!(moved.location.relative_path, "z_dest/target.md");
    let updated_caller = fs::read_to_string(tmp.path().join("team/caller.md")).unwrap();
    assert!(
        updated_caller.contains("Ref [[target]]"),
        "shadowed alias wikilink must be rewritten so link does not break: {updated_caller:?}"
    );
}

#[cfg(unix)]
#[test]
fn create_note_at_path_rejects_outbound_symlink_without_creating_directories_outside_vault() {
    use std::os::unix::fs::symlink;

    let tmp = TempDir::new().expect("tempdir");
    let outside = TempDir::new().expect("outside dir");
    let vault = Vault::create(tmp.path()).expect("create vault");
    symlink(outside.path(), tmp.path().join("escape")).expect("create outbound symlink");

    assert!(vault.create_note_at_path("escape/nested/pwned.md").is_err());
    assert!(
        !outside.path().join("nested").exists(),
        "must never create directories outside the Vault via symlink"
    );
}
