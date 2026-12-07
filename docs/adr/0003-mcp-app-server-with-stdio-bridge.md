---
status: accepted
---

# App-Hosted MCP Server with Stdio Bridge

The local MCP plugin runs an authenticated localhost server inside the running desktop app so destructive operations (`propose_edit`, `propose_delete`) can present visual Change Proposals with diff previews in the UI. A lightweight `stdio` bridge binary (`open-notes-mcp`) connects standard MCP clients (Claude Code, Codex) to the running app, falling back to read-only Vault access when the desktop app is closed.

## Considered Options

- **Standalone headless `stdio` MCP server only**: Works identically whether or not the GUI app is open, but cannot prompt the user for visual diff confirmation on edits or deletions.
- **Localhost HTTP/SSE server only (no `stdio` bridge)**: Simplifies packaging, but many coding agents expect a `stdio` MCP entrypoint by default.

## Consequences

- Coding agents get full read + controlled write + visual diff approval whenever Open Notes is open.
- Read-only consultation of past decisions still works when the desktop app is closed, without compromising write safety.
- Local MCP authentication tokens live under `.open-notes/local/` (gitignored) so they are never committed or backed up.
