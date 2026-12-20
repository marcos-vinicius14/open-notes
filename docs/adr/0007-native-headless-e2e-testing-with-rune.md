---
status: accepted
---

# Native Headless E2E Testing with Rune

Open Notes runs desktop end-to-end tests directly against the compiled `open-notes-desktop` binary built with the optional `tooling` feature (`--features tooling`), using Rune's native headless script runner (`--script`, `--tree` / `--tree-at`, `--snap`) under Mesa software rendering (`LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe`). Each test isolates `XDG_CONFIG_HOME` and `XDG_DATA_HOME` in temporary directories so recent **Vault** configuration, theme preferences, and FreeDesktop OS Trash moves run against real disk paths without touching the developer's environment.

## Considered Options

- **Tauri v2 `tauri-driver` + WebdriverIO (former ADR-0004)**: Drove the real WebKitGTK binary over W3C WebDriver with `xvfb-run` and a `VITE_E2E_MODE=1` dialog queue. Dropped with the migration to Rune because it was Linux/Windows-only, slow to boot, required Node/WebdriverIO tooling, and could not exercise external drag-and-drop or OS clipboard image paste.
- **In-memory state tests only**: Fast and deterministic, but bypasses Rune layout, focus routing, AccessKit semantics, modal overlay trapping, real OS Trash integration, and rendered Markdown/image output.

## Consequences

- All four E2E suites run in a few seconds across Linux, macOS, and Windows with zero `xvfb`, WebDriver, or Node dependencies.
- Headless scripts cover native `file-dialog`, `drop_files`, and PNG `clipboard` paste against real `open-notes-core` disk writes and isolated FreeDesktop OS Trash, plus offscreen PNG snapshot verification under `llvmpipe`.
- Production release builds omit `--features tooling`, ensuring zero test/automation CLI flags ship to end users.
- Interactive OS-level smoke tests (real GTK/portal folder picker, file manager drag, and screenshot clipboard paste) remain complementary manual checks.
