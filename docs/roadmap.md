# Roadmap — MVP (v0.1)

Source spec: [.scratch/mvp/spec.md](../.scratch/mvp/spec.md). Each ticket is a vertical slice; full acceptance criteria live in `.scratch/mvp/issues/`.

```mermaid
flowchart LR
  T00["00 Setup"] --> T01["01 Guardrails"] --> T02["02 Vault + Editor"]
  T02 --> T03["03 Notes & Attachments"]
  T02 --> T04["04 Index & Search"]
  T03 --> T05["05 Links & Backlinks"]
  T04 --> T05
  T04 --> T06["06 Watcher & Conflicts"]
  T04 --> T07["07 Plugins & Capabilities"]
  T05 --> T08["08 MCP Read + Stdio"]
  T07 --> T08
  T08 --> T09["09 MCP Writes & Change Proposals"]
```

| # | Ticket | Blocked by | Delivers |
|---|--------|-----------|----------|
| 00 | [Repository & Workspace Setup](../.scratch/mvp/issues/00-repository-monorepo-and-tauri-setup.md) | — | Git repo, README, MIT license, Cargo workspace (originally Tauri v2 + React; migrated to pure Rust/Rune in ADR-0005) |
| 01 | [Engineering Guardrails](../.scratch/mvp/issues/01-engineering-guardrails.md) | 00 | `rustfmt`, `clippy -D warnings`, unified `make verify` / `make test-e2e`, shell `.githooks/pre-commit` |
| 02 | [Open/Create Vault & Markdown Editor](../.scratch/mvp/issues/02-vault-and-editor-tracer-bullet.md) | 01 | Open/create/switch **Vaults**, file tree, faithful Markdown Source + Preview editor (Rune) |
| 03 | [Note & Folder Management + Attachments](../.scratch/mvp/issues/03-note-folder-management-and-attachments.md) | 02 | CRUD/Move/OS Trash for **Notes** and folders, Vim shortcuts, picker/drop/clipboard **Attachments** |
| 04 | [Index, Search & Quick Switcher](../.scratch/mvp/issues/04-index-search-and-quick-switcher.md) | 02 | Rebuildable FTS5 **Index**, search, Quick Switcher, Command Palette, **Protected Note** exclusion |
| 05 | [Frontmatter, Tags, Wikilinks & Backlinks](../.scratch/mvp/issues/05-frontmatter-tags-links-backlinks.md) | 03, 04 | **Frontmatter**, tags, link navigation, **Backlinks** panel, link rewriting on rename |
| 06 | [Filesystem Watcher & Conflicts](../.scratch/mvp/issues/06-filesystem-watcher-and-conflicts.md) | 04 | Live sync with external edits, auto-reload, conflict banner |
| 07 | [Plugin Registry & Capability Gate](../.scratch/mvp/issues/07-plugin-registry-and-capability-gate.md) | 04 | Per-**Vault** **Plugins**, **Capability** gate, protected boundary, settings view |
| 08 | [MCP Read Tools & Stdio Bridge](../.scratch/mvp/issues/08-mcp-read-tools-and-stdio-bridge.md) | 05, 07 | Authenticated local MCP server, read tools, `open-notes-mcp` with closed-app read-only fallback |
| 09 | [MCP Writes & Change Proposals](../.scratch/mvp/issues/09-mcp-writes-and-change-proposals.md) | 08 | Controlled writes, **Change Proposals** with diff approval UI |

## After MVP

- Declarative/WASM sandboxed UI **Plugin** runtime under the same **Capability** gate (ADR-0006), first UI **Plugin** (Calendar or Kanban)
- Inline Live Preview enhancements for the Rune Markdown editor
- Native OS installer packaging (`.deb`, `.AppImage`, `.dmg`, `.msi`)
- Selective encryption for **Protected Notes** (ADR-0001)
- **Backup** plugins (Google Drive, GitHub), later **Sync**
