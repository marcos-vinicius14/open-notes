# 08: Local MCP Plugin — Read-Only Tools & Stdio Bridge

**What to build:** A coding agent (Claude Code, Codex) connects via the `open-notes-mcp` stdio entrypoint and searches, lists, and reads authorized **Notes** and their **Backlinks**; with the app open it goes through the authenticated app-hosted localhost server, and with the app closed it falls back to read-only access (ADR-0003).

**Blocked by:** 05, 07

**Status:** ready-for-agent

- [ ] MCP **Plugin** can be enabled per **Vault**, with folder allowlist/denylist configuration
- [ ] App-hosted server listens on 127.0.0.1 and requires a per-**Vault** token stored in gitignored local state
- [ ] Tools `search_notes`, `read_note`, `list_notes`, `get_backlinks` respect folder rules and never expose **Protected Notes**
- [ ] `open-notes-mcp` speaks MCP over stdio, forwards to the running app, and falls back to read-only access when the app is closed (write calls return a clear error)
- [ ] README documents how to register `open-notes-mcp` in Claude Code and Codex
- [ ] MCP protocol seam tests exercise both transports against real temporary **Vaults**
