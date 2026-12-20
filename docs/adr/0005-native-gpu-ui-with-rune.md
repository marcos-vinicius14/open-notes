---
status: accepted
---

# Native GPU-Rendered UI with Rune

We migrated the Open Notes desktop shell (`apps/desktop`, crate `open-notes-desktop`) from Tauri v2 (OS WebView + React 18/TypeScript/StyleX/CodeMirror 6) to `anomalyco/rune` (pinned at revision `0197d11ed457a23d5e61760fb2156a2019433f50`), a native GPU-rendered Rust UI framework using first-party direct Vulkan, Metal, and DX12 backends (no `wgpu` runtime overhead). Following the Phase 1 spike and Phase 2 full migration (Tickets 02–03 parity), the app runs as a single process inside a 100% Rust/Cargo workspace, cutting idle private RAM by 7.4× and total RSS by 4.9× compared to Tauri v2 while unifying E2E testing onto Rune's cross-platform headless script runner (ADR-0007).

## Considered Options

- **Keep Tauri v2 + React/CodeMirror 6**: Mature ecosystem, rich CodeMirror 6 Live Preview, built-in `tauri-bundler`, and JS/TS WebView **Plugins**, but incurs heavy OS WebView baseline memory (117.0 MiB `RssAnon` / 419.6 MiB total `VmRSS` across 3 processes in release), dual Node/Rust toolchain complexity, JSON-RPC IPC serialization, and Linux/Windows-only `tauri-driver` E2E testing.
- **Alternative Rust GUI toolkits (GPUI, Iced, Slint)**: Deferred in favor of Rune's built-in headless E2E pipeline (`--tree`, `--script`, `--snap`), AccessKit semantic tree, and `rune-edit`/`rune-kit` primitives.

## Phase 2 Benchmark Results (Release, Linux X11 `DISPLAY=:0.0`, no `tooling`)

### Idle Memory Comparison (after 3s settle)

| Metric | Tauri v2 (Phase 1 release) | Rune (`open-notes-desktop` Phase 2 release) | Delta |
|---|---:|---:|---:|
| **Processes** | 3 (`desktop` + `WebKitNetwork` + `WebKitWeb`) | 1 (12 threads) | −2 procs |
| **Idle `VmRSS` (total)** | 419.6 MiB (`429,652 kB`) | **85.6 MiB** (`87,628 kB`) | **4.9× less (−79.6%)** |
| **Idle `RssAnon` (private RAM)** | 117.0 MiB (`119,760 kB`) | **15.9 MiB** (`16,240 kB`) | **7.4× less (−86.4%)** |
| **Idle `RssFile` (mapped libs/exe)** | 297.0 MiB (`304,124 kB`) | 69.7 MiB (`71,376 kB`) | 4.3× less (−76.5%) |
| **Idle `RssShmem` (framebuffer/IPC)** | 5.6 MiB (`5,768 kB`) | 0.01 MiB (`12 kB`) | −99.8% |

### Release Binary Size Levers (`target/release/open-notes-desktop`, no `tooling`)

| # | Release Profile | `rune-kit/syntax` | Stripped Size (bytes) | Stripped Size (MiB) | Delta vs. Baseline |
|---:|---|---|---:|---:|---:|
| 1 | `opt-level = 3`, `lto = false`, `strip = "none"` | `on` | 49,033,984 *(unstripped: 68,342,768)* | 46.76 MiB *(65.18 MiB)* | — |
| 2 | `opt-level = 3`, `lto = "thin"`, `strip = "symbols"` | `on` | 48,965,280 | 46.70 MiB | −0.07 MiB (−0.1%) |
| 3 | `opt-level = 3`, `lto = "thin"`, `strip = "symbols"`, `codegen-units = 1` | `on` | 42,817,632 | 40.83 MiB | −5.93 MiB (−12.7%) |
| 4 | **`opt-level = "z"`, `lto = "thin"`, `strip = "symbols"`, `codegen-units = 1`** | **`on`** | **32,764,896** | **31.25 MiB** | **−15.52 MiB (−33.2%)** |
| 5 | `opt-level = "z"`, `lto = "thin"`, `strip = "symbols"`, `codegen-units = 1` | `off` | 31,587,552 | 30.12 MiB | −16.64 MiB (−35.6%) |
| 6 | `opt-level = 3`, `lto = "thin"`, `strip = "symbols"`, `codegen-units = 1` | `off` | 41,565,792 | 39.64 MiB | −7.12 MiB (−15.2%) |

**Decision on `rune-kit/syntax`:** Disabling `syntax` saves only **1.12 MiB** under `opt-level = "z"` (1.19 MiB under `opt-level = 3`), well below the 10 MiB pruning threshold. We keep `rune-kit/syntax` enabled for syntax-highlighted fenced code blocks in Preview and ship `[profile.release]` with `opt-level = "z"`, `lto = "thin"`, `strip = "symbols"`, and `codegen-units = 1` (final stripped binary: **31.25 MiB**, vs. 7.9 MB Tauri v2 which excludes ~200+ MB of mapped OS WebKitGTK libraries).

## Consequences

- `crates/open-notes-core`, `crates/open-notes-mcp`, and `GLOSSARY.md` remain completely unaffected.
- **ADR-0002** is replaced by **ADR-0006** (native Rust first-party **Plugins** in v0.1 and a future declarative/WASM sandboxed UI model under the same **Capability** gate).
- **ADR-0004** is replaced by **ADR-0007** (native headless Rune E2E suites with feature-gated `tooling`, eliminating `tauri-driver`, `WebKitWebDriver`, `xvfb-run`, and `VITE_E2E_MODE=1`).
- Node, pnpm, ESLint, Prettier, Husky-JS, and the Phase 1 `spikes/` directory are removed; the repository is 100% Cargo/Rust with a shell `.githooks/pre-commit` (`rustfmt --check` + `cargo clippy`).
- Binary size is larger on disk than Tauri v2's thin wrapper (31.25 MiB vs. 7.9 MB) because Rune bundles its own direct Vulkan/Metal/DX12 renderer, text pipeline, embedded Inter fonts, shader compiler, and `rune-highlights` lexers, while total mapped/resident memory is 4.9× lower.
- The team accepts pre-1.0 dependency risk (`anomalyco/rune` pinned by Git revision outside crates.io), defers native OS installers (`.deb`/`.AppImage`/`.dmg`/`.msi`) until v0.1 release wrap-up, and ships Markdown **Source + Preview** rather than immediate parity with CodeMirror 6 inline Live Preview.
