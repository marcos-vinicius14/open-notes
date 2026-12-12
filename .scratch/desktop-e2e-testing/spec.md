# Desktop End-to-End Testing & Agent E2E Guideline Specification

Status: ready-for-agent

## Problem Statement

Open Notes currently relies on separate layer-level seam tests: Rust integration tests exercise the core library and desktop command state against temporary directories, while frontend tests exercise React components and the CodeMirror 6 editor in jsdom against an in-memory fake client. Because no test exercises the compiled desktop application end to end, regressions at the real boundaries go undetected until manual testing—including JavaScript-to-Rust IPC serialization mismatches, local **Attachment** image loading through the Tauri asset protocol inside WebKitGTK, real FreeDesktop Trash integration, and native window keyboard/focus behavior.

In addition, the repository's agent guidelines do not yet require end-to-end test coverage when new user-facing workflows or desktop IPC commands are introduced, which allows new capabilities to land without real user-behavior verification. Finally, running the existing frontend test suite under Node 26 fails because `window.localStorage` is unavailable in the current jsdom test setup, blocking local verification on newer Node runtimes.

## Solution

Open Notes introduces a real desktop end-to-end (E2E) test suite driven by `tauri-driver` and WebdriverIO against the compiled Tauri desktop binary, paired with explicit agent governance and an Architecture Decision Record:

- A dedicated E2E test runner launches the compiled desktop binary inside an isolated temporary XDG environment (isolating recent **Vault** configuration and the OS Trash from the developer's personal directories) and drives real user interactions through W3C WebDriver (`WebKitWebDriver`, automatically using headless display wrapping when no graphical display is available).
- Only the native OS file/folder picker boundary is stubbed—strictly under an explicit E2E build flag that is stripped from production builds—so all UI rendering, keyboard navigation, Tauri IPC commands, filesystem mutations, **Vault** configuration, OS Trash behavior, and local **Attachment** image rendering run unmodified.
- An initial suite of E2E specs verifies all existing desktop user journeys end to end: onboarding and **Vault** lifecycle, **Note** and folder management with Vim-style tree shortcuts, editor modes and **Keyboard Shortcuts** help, and **Attachment** workflows with **Vault Settings** and inline Live Preview image loading.
- The CI pipeline runs the E2E suite in a dedicated Linux job while keeping the fast local verification command separate for rapid day-to-day feedback.
- Agent guidelines are updated to mandate E2E coverage for every new user-facing workflow or desktop IPC command, an ADR documents the E2E stack and platform/isolation trade-offs, and the jsdom test setup is repaired so frontend tests pass reliably on Node 26+.

## User Stories

### E2E Infrastructure & Isolation

1. As a developer, I want to run a single workspace command to build the desktop app in E2E mode and execute the full E2E suite, so that I can verify real application behavior locally with minimal friction.
2. As a developer, I want each E2E test run to isolate XDG configuration and data directories inside temporary folders, so that running E2E tests never modifies my personal recent **Vaults** list or personal OS Trash.
3. As a developer, I want E2E tests to manage the `tauri-driver` lifecycle automatically (starting before tests and terminating cleanly afterward, even on failure), so that orphaned driver processes are never left behind.
4. As a developer, I want the E2E runner to work both on a desktop with a graphical display and in headless Linux environments (such as CI) via virtual framebuffer wrapping, so that tests run reliably everywhere on Linux.
5. As a developer, I want the native OS folder picker and file picker dialogs to be controllable from E2E tests without mocking Tauri IPC or filesystem operations, so that flows starting from native dialogs can be tested end to end.
6. As a developer, I want the E2E dialog override hook to be guarded by an explicit E2E build flag and dead-code eliminated from normal production builds, so that zero test-only code ships to end users.
7. As a developer, I want E2E tests to assert real filesystem side effects (such as **Note** contents on disk, `.open-notes/config.json` updates, saved **Attachments**, and trashed items in the isolated XDG Trash), so that tests prove actual persistence rather than only UI state.

### Vault Onboarding & Lifecycle E2E Coverage

8. As a user, I want an E2E test covering the Welcome screen when no recent **Vault** exists and creating a new **Vault** on disk, so that first-run onboarding is verified end to end.
9. As a user, I want an E2E test covering opening an existing **Vault** containing **Notes** and subfolders, so that existing folders are guaranteed to load intact without corrupting Markdown files.
10. As a user, I want an E2E test covering switching between multiple recent **Vaults** from the **Vault** switcher, so that multi-**Vault** workflows are verified through real IPC and state transitions.
11. As a user, I want an E2E test covering restarting the desktop app and confirming it automatically reopens the last active **Vault**, so that startup persistence is verified end to end.

### Note & Folder Management + Vim Shortcuts E2E Coverage

12. As a user, I want an E2E test covering creating folders at the **Vault** root and nested inside existing folders using the Vim-style shortcut, so that hierarchical organization works end to end.
13. As a user, I want an E2E test covering creating a **Note** inside a folder (with automatic `.md` suffix), editing its content in CodeMirror 6, and saving via both debounced autosave and manual save shortcut, so that real disk writes are verified.
14. As a user, I want an E2E test covering Vim-style file tree navigation (`j`, `k`, `h`, `l`, `o`/`Enter`) inside the real WebKitGTK window, so that keyboard focus and tree expansion work reliably outside jsdom.
15. As a user, I want an E2E test covering inline renaming of an open **Note** and its parent folder (`r`), confirming pending edits are flushed and the **Note** remains open at its updated path on disk.
16. As a user, I want an E2E test covering moving a **Note** or folder via the **"Move to…"** modal (`m`) and confirming invalid destinations (current parent, self, descendants) are excluded, so that reorganization works safely end to end.
17. As a user, I want an E2E test covering deleting a **Note** or folder (`d`) through the confirmation dialog and verifying the item moves to the isolated OS Trash while an open deleted **Note** closes without being recreated on disk.

### Editor Modes, Layout & Shortcuts Help E2E Coverage

18. As a user, I want an E2E test covering toggling between Live Preview and Source mode, toggling the sidebar, and switching between Light and Dark themes, so that core workspace controls are verified in the real desktop shell.
19. As a user, I want an E2E test covering opening the **Keyboard Shortcuts** help modal via `?` (outside editor/inputs) and confirming Vim tree shortcuts do not fire while typing inside the editor, so that keyboard scoping is verified end to end.

### Attachments & Vault Settings E2E Coverage

20. As a user, I want an E2E test covering opening **Vault Settings**, verifying invalid **Attachment** folder paths (such as traversal or hidden dot-prefixed segments) are rejected with clear feedback, and saving a valid custom folder persisted to **Vault** configuration on disk.
21. As a user, I want an E2E test covering attaching both an image **Attachment** and a non-image **Attachment** (such as a PDF) via the **"Attach file"** action, verifying files are copied into the configured **Attachment** folder, the folder remains hidden from the file tree, and relative Markdown embeds/links are inserted into the **Note**.
22. As a user, I want an E2E test verifying that an embedded local image **Attachment** actually loads and renders with non-zero dimensions inside Live Preview via the Tauri asset protocol, so that asset scope configuration and image rendering are proven in WebKitGTK.

### CI, Agent Governance, ADR & Vitest Compatibility

23. As a maintainer, I want a dedicated Linux E2E job in CI that installs the required WebDriver and headless display packages and runs the E2E suite on pull requests and main branch pushes, so that regressions are caught automatically before merge.
24. As a maintainer, I want the E2E command to stay separate from the fast verification command, so that quick local format/lint/typecheck/unit checks remain fast while full E2E verification is one command away.
25. As a maintainer, I want the repository's agent instructions to require E2E coverage for every new user-facing workflow or desktop IPC command (testing real UI-to-disk behavior without mocking IPC), so that future contributions consistently preserve end-to-end quality.
26. As a maintainer, I want an accepted ADR documenting the choice of `tauri-driver` + WebdriverIO, the Linux/Windows platform boundary (no native macOS WKWebView support), and the native-dialog isolation strategy, so that future contributors understand the trade-offs.
27. As a developer running Node 26+, I want the Vitest jsdom test setup to provide a working `window.localStorage` fallback when the runtime does not expose one cleanly, so that the fast frontend verification suite passes on modern Node versions.

## Implementation Decisions

### E2E Testing Architecture & Tooling

- **Runner and driver stack**: Use `tauri-driver` paired with WebdriverIO (Mocha test runner, TypeScript specs) against the compiled debug binary of the desktop application (`--no-bundle`). This exercises the real WebKitGTK WebView, Tauri IPC bridge, Rust core library, filesystem, and local asset protocol.
- **Process and display lifecycle**: The WebdriverIO configuration spawns `tauri-driver` before test workers start and tears it down cleanly on exit. The workspace E2E script builds the frontend in E2E mode, compiles the desktop debug binary, and wraps execution with `xvfb-run` automatically when running without an active graphical display (e.g., CI or headless shells).
- **Environment isolation**: Each E2E test session creates fresh temporary directories for `XDG_CONFIG_HOME` and `XDG_DATA_HOME` (and cleans them up afterward). This isolates both the recent **Vaults** store and the FreeDesktop Trash directory (`$XDG_DATA_HOME/Trash`) so real OS Trash deletions are tested safely without affecting the developer's machine.
- **Native OS dialog boundary**: Because W3C WebDriver cannot drive native GTK/OS dialog windows outside the WebView, the desktop IPC client's directory-picker and file-picker functions check a test-only dialog response queue on `window` exclusively when compiled with an explicit E2E build flag (`VITE_E2E_MODE=1`). Under standard development or production builds, the branch is statically false and eliminated by the bundler. No Tauri IPC command, filesystem operation, or Trash call is mocked.
- **Reusable E2E helpers**: Provide shared helpers for creating temporary **Vault** fixtures on disk, queueing native dialog responses via WebDriver script execution, inspecting saved files and **Vault** config on disk, and asserting trashed files inside the isolated XDG Trash directory.

### Initial E2E Spec Coverage

- Organize E2E tests into four focused user-journey specs under the desktop package's E2E directory:
  1. **Vault lifecycle**: Welcome screen, creating a new **Vault**, opening an existing **Vault**, switching recent **Vaults**, and verifying startup auto-reopen across app restarts.
  2. **Notes, folders, and Vim shortcuts**: Creating root and nested folders, creating **Notes**, editing and persisting via autosave and manual save, Vim tree navigation, inline rename of open **Notes** and ancestor folders, moving via **"Move to…"** with invalid-destination filtering, and confirmed deletion to the isolated OS Trash.
  3. **Editor controls and shortcuts help**: Live Preview vs Source toggle, sidebar toggle, Light/Dark theme switch, **Keyboard Shortcuts** modal via `?`, and verifying tree shortcuts do not intercept editor typing.
  4. **Attachments and Vault Settings**: Validating and persisting `attachmentsFolder` in **Vault Settings**, attaching image and non-image files via **"Attach file"**, verifying lazy folder creation and tree hiding, relative Markdown embed/link insertion, and verifying real inline image rendering (`complete` and `naturalWidth > 0`) over the Tauri asset protocol.

### Agent Governance & Architecture Documentation

- **Agent instructions**: Add an E2E testing section to the repository's agent instructions specifying that every new user-facing workflow (screen, modal, core keyboard/editor interaction) or desktop IPC command must ship with real E2E test coverage validating UI-to-disk behavior, keeping IPC and filesystem unmocked (stubbing only native OS dialogs via the E2E dialog hook), and requiring the E2E suite to be run when such workflows or commands change.
- **ADR**: Add an accepted ADR (`0004`) recording the decision to adopt `tauri-driver` + WebdriverIO over browser-only Playwright with IPC mocks, noting the Linux/Windows platform boundary (no native macOS WKWebView WebDriver support) and the XDG + `VITE_E2E_MODE` isolation model.
- **Domain glossary**: Do not add E2E tooling or WebDriver terminology to the domain glossary, as these are engineering implementation choices rather than product domain concepts.

### CI & Local Verification

- **Workspace scripts**: Expose a dedicated root E2E script (`test:e2e`) alongside the existing fast verification script (`verify`), keeping `verify` fast for inner-loop development.
- **CI workflow**: Add a dedicated `e2e` job on `ubuntu-latest` that installs Tauri Linux dependencies plus `webkit2gtk-driver`, `xvfb`, and `tauri-driver`, caches Cargo/pnpm artifacts, and runs the E2E suite.
- **Node 26 Vitest compatibility**: Update the desktop frontend test setup to install a minimal in-memory `Storage` polyfill on `window.localStorage` whenever `window.localStorage` is missing or lacks standard methods (such as `clear`), restoring full compatibility of the fast jsdom test suite on Node 26+.

## Testing Decisions

- **What makes a good test here**: E2E tests must interact exclusively through observable user behavior (accessible roles, labels, visible text, real keyboard shortcuts, and resulting files on disk or in the isolated OS Trash)—never reaching into React state, CodeMirror internals, or bypassing IPC. Tests must use explicit state-based waits (`waitUntil`, `waitForDisplayed`) rather than arbitrary fixed sleeps.
- **Primary seam (new)**: The compiled desktop application driven end to end through W3C WebDriver (`tauri-driver` + `WebKitWebDriver`), with only native OS file/folder pickers intercepted under the E2E build flag.
- **Secondary seam (existing, repaired)**: The frontend jsdom UI seam (`Vitest` + Testing Library + fake client) remains the right place for fast, deterministic edge-case tests that require fault injection (such as `TrashUnavailable` error handling, concurrent autosave write races, and clipboard paste events).
- **Build & workspace verification**: Existing web verification, Rust verification, and production build checks must all remain green, and production builds must not contain the E2E dialog hook.
- **Prior art**: Follows the same seam-first philosophy established by the existing core Rust integration seam tests and desktop UI seam tests.

## Out of Scope

- Native macOS E2E execution (`tauri-driver` does not support WKWebView on macOS; CI E2E runs on Linux).
- Simulating external operating-system drag-and-drop from a host file manager into the desktop window (not reliably supported by W3C WebDriver; remains covered by seam tests and manual verification).
- Simulating OS-level clipboard image copy/paste from external Linux applications (remains covered by editor seam tests and manual verification).
- Visual screenshot diffing or pixel-level regression testing.
- Changing any existing **Vault** format, **Note** format, or production IPC behavior.

## Further Notes

- Local Linux developers running `pnpm test:e2e` need `webkit2gtk-driver`, `xvfb` (for headless runs), and `tauri-driver` (`cargo install tauri-driver --locked`) installed on their machine; README prerequisites should mention these optional E2E dependencies if helpful during implementation.
- This spec complements the existing feature spec for **Note** & folder management and **Attachments**, closing the verification gap between the frontend jsdom seam and the Rust core seam.
