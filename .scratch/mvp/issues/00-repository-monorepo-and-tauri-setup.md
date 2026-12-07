# 00: Repository, Monorepo & Tauri v2 Initial Setup

**What to build:** A public-ready open-source repository for Open Notes: Git initialized, a project README, an open-source license, and a working monorepo with a Rust workspace (core library, Tauri v2 desktop shell, `open-notes-mcp` bridge binary) and a TypeScript/React frontend workspace, proven end to end by one typed IPC "hello" command rendered in the desktop window.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Git repository initialized at the repo root with a sensible root `.gitignore` (Rust targets, Node modules, build output, OS/editor files); no commits or pushes made without maintainer authorization
- [ ] README describes the project (local-first, Markdown **Notes** in **Vaults**, capability-based **Plugins**, local MCP), its status (pre-alpha), tech stack, prerequisites, and how to build/run in development
- [ ] MIT license file added at the repo root and referenced from the README and package/crate manifests (`license = "MIT"`)
- [ ] Rust Cargo workspace with three members: core library (no Tauri dependency), Tauri v2 desktop shell, and `open-notes-mcp` binary
- [ ] Frontend workspace with TypeScript + React wired into the Tauri v2 shell
- [ ] One typed IPC command flows from the core library through the Tauri shell to the React UI and renders in the desktop window
- [ ] `open-notes-mcp` builds and runs, printing its version
- [ ] README documents the dev commands that build and launch the app on Linux, macOS, and Windows
