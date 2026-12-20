---
status: accepted
---

# Native and WASM Capability-Based Plugin Architecture

Plugins are mediated by the Rust Core through an explicit **Capability** contract declared in each **Plugin**'s manifest (`notes:read`, `notes:write`, `notes:read-protected`, `index:query`, `ui:view`, `ui:command`, `storage:plugin`, `network:http`, `mcp:serve`, etc.), with no direct filesystem or index access outside the Core API. With the desktop shell migrated from Tauri v2 to native GPU-rendered Rune (ADR-0005), the runtime adopts native Rust first-party **Plugins** in v0.1 (e.g. local MCP, **Backup**) and reserves a future declarative/WASM sandboxed UI model under the exact same per-**Vault** enablement and **Capability** gate.

## Considered Options

- **Two-tier JS/TS WebView + Rust Plugins (former ADR-0002)**: Designed for the Tauri v2 WebView shell, allowing JS/TS UI extensions (e.g. Calendar, Kanban) alongside Rust system modules. Dropped with the migration to Rune because there is no embedded WebView/JavaScript runtime in the desktop binary.
- **Unrestricted native or scripted plugins**: Fast authoring, but grants arbitrary filesystem and network access, conflicting with Open Notes' privacy and selective-encryption boundaries (ADR-0001).
- **Full WASM UI sandbox in v0.1**: Strong isolation upfront, but adds substantial engineering overhead before the **Plugin** API and core **Vault** workflows stabilize.

## Consequences

- Privacy boundaries and per-**Vault** **Plugin** permissions remain enforced in `open-notes-core` from v0.1, independent of any GUI runtime.
- First-party system integrations (MCP, **Backup**) remain optional native Rust modules disabled by default.
- Future third-party UI **Plugins** will target a declarative view or WASM sandboxed runtime mediated by the same **Capability** manifests, avoiding WebView memory overhead.
