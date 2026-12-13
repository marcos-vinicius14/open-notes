---
status: accepted
---

# Desktop E2E Testing with `tauri-driver` and WebdriverIO

Open Notes runs desktop end-to-end tests against the compiled Tauri binary (`open-notes-desktop`) using `tauri-driver` and WebdriverIO over W3C WebDriver (`WebKitWebDriver` on Linux, wrapped with `xvfb-run` when headless). Each test session isolates `XDG_CONFIG_HOME` and `XDG_DATA_HOME` in temporary directories so recent **Vault** configuration and FreeDesktop OS Trash operations run against real disk paths without touching the developer's environment. Only native OS folder/file pickers (`pickFolder`, `pickFiles`) are stubbed through a `window` queue guarded by `VITE_E2E_MODE=1`, which Vite eliminates from production builds.

## Considered Options

- **Playwright against the Vite dev server with mocked IPC**: Fast and cross-platform (including macOS), but bypasses the Tauri shell, JavaScript-to-Rust IPC serialization, `open-notes-core` disk operations, OS Trash integration, and local **Attachment** image loading over the Tauri asset protocol.
- **Native OS GUI automation (e.g., xdotool / accessibility drivers)**: Can click native GTK file dialogs, but is fragile across desktop environments, slow, and difficult to maintain in CI.

## Consequences

- E2E tests prove real UI-to-disk behavior, including Tauri IPC contracts, real FreeDesktop Trash moves, and `asset://` image rendering in WebKitGTK.
- E2E runs on Linux and Windows only (`tauri-driver` does not support macOS WKWebView); CI runs E2E in a dedicated `ubuntu-latest` job separate from the fast `verify` checks.
- Native OS file/folder dialogs are bypassed exclusively in `VITE_E2E_MODE=1` builds, while production bundles contain zero test-only dialog code.
- External OS drag-and-drop and external OS clipboard copy/paste remain outside WebDriver's scope and stay covered by seam tests and manual verification.
