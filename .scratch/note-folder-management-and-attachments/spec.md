# Note & Folder Management + Attachments Specification

Status: ready-for-agent

## Problem Statement

Users can currently open or create a **Vault**, browse existing folders and **Notes**, create a **Note** at the **Vault** root, and edit/save Markdown content. However, they cannot organize their knowledge hierarchy from inside Open Notes—creating nested **Notes** or folders, renaming items, moving them across folders, or safely deleting them requires switching to an external file manager. Likewise, users studying or documenting technical work cannot paste screenshots or attach reference files (such as PDFs) into a **Note** without manually copying files into the **Vault** and hand-writing relative Markdown links, nor can they see embedded images inline while reading in Live Preview. Finally, keyboard-driven users need efficient Vim-style file tree navigation and actions, along with a discoverable way to inspect the default shortcuts.

## Solution

Open Notes adds full hierarchical **Note** and folder management directly in the file tree, paired with self-contained **Attachment** workflows inside the Markdown editor:

- Users can create **Notes** and folders at the **Vault** root or inside any folder, rename them inline, move them via a keyboard-accessible **"Move to…"** selector, and safely delete them to the operating system Trash after explicit confirmation.
- Power users can navigate and manage the file tree without leaving the keyboard using Vim-style shortcuts (`j`/`k`/`h`/`l`, `o`/`Enter`, `a`, `A`, `r`, `m`, `d`) alongside standard arrow keys and a context menu (`...` button and right-click), with a **Keyboard Shortcuts** help modal (`?` or sidebar button) documenting all default shortcuts.
- Users can paste clipboard images, click **"Attach file"**, or drag and drop external files into the editor. Open Notes saves each **Attachment** into the **Vault**'s configurable attachments folder (defaulting to `attachments` at the **Vault** root, hidden from the file tree by default), inserts a portable relative Markdown embed or link at the cursor, and renders local images inline in Live Preview mode.
- A minimal **Vault Settings** modal allows users to view and configure the **Vault**'s attachments folder directly from the UI without editing configuration files by hand.

## User Stories

### Creating Notes and Folders

1. As a user, I want to create a new **Note** at the **Vault** root from the sidebar header, so that I can capture quick thoughts immediately.
2. As a user, I want to create a new **Note** inside a specific folder via the folder's context menu or keyboard shortcut, so that new **Notes** land directly where they belong.
3. As a user, I want to create a new folder at the **Vault** root or inside any existing folder, so that I can structure my **Vault** hierarchically.
4. As a user, I want `.md` to be appended automatically when I create a **Note** without an extension, so that I do not have to type file extensions manually.
5. As a user, I want clear inline validation feedback if I enter an empty name, an invalid filename character, a hidden dotfiles name, or a name that already exists in the target folder, so that I never accidentally overwrite an existing **Note** or folder.
6. As a user, I want a newly created **Note** to open immediately in the editor and expand its parent folder in the file tree, so that I can start writing right away.

### Renaming Notes and Folders

7. As a user, I want to rename a **Note** or folder inline in the file tree via the context menu or the `r` shortcut, so that I can refine titles and folder names without leaving my flow.
8. As a user, I want renaming the currently open **Note** (or any ancestor folder containing it) to flush any pending unsaved edits first and keep the **Note** open under its new path, so that I never lose work or get kicked out of the editor.
9. As a user, I want renaming to reject collisions with existing **Notes** or folders in the same directory, so that existing content is never silently overwritten.
10. As a user, I want pressing `Escape` during inline creation or renaming to cancel the operation cleanly without modifying disk, so that I can back out effortlessly.

### Moving Notes and Folders

11. As a user, I want to move a **Note** or folder to another folder (or back to the **Vault** root) using a keyboard-accessible **"Move to…"** modal triggered from the context menu or the `m` shortcut, so that I can reorganize my **Vault** without needing drag-and-drop.
12. As a user, I want the **"Move to…"** modal to filter out invalid destinations (such as the item's current parent, the folder itself, or any descendant of a folder being moved), so that I cannot trigger impossible or cyclic moves.
13. As a user, I want moving the currently open **Note** (or an ancestor folder containing it) to flush pending autosaves first and keep the **Note** open at its updated path, so that my editing session continues seamlessly.
14. As a user, I want moving an item to fail with a clear error if a **Note** or folder with the same name already exists in the destination folder, so that no files are silently overwritten.

### Safe Deletion

15. As a user, I want deleting a **Note** or folder (via context menu or the `d` shortcut) to always ask for explicit confirmation first, so that I never delete content by accident.
16. As a user, I want the confirmation dialog for a non-empty folder to clearly warn me that the folder and all of its contents will be moved to the operating system Trash, so that I understand the blast radius before confirming.
17. As a user, I want confirmed deletions to move the **Note** or folder to the operating system Trash / Recycle Bin rather than permanently erasing it, so that I can recover from mistakes.
18. As a user, I want Open Notes to surface a clear error if the operating system Trash is unavailable and never silently fall back to permanent deletion, offering an explicit **"Delete permanently"** confirmation option only if I choose it, so that irreversible data loss never happens unexpectedly.
19. As a user, I want deleting the currently open **Note** (or an ancestor folder containing it) to cancel any pending autosave timer and close the **Note** in the editor, so that the deleted file is never accidentally recreated on disk.

### Vim-Style File Tree Navigation & Shortcuts Help

20. As a keyboard-driven user, I want to navigate the file tree with Vim-style keys (`j` down, `k` up, `h` collapse folder or jump to parent, `l` expand folder or move to first child, `o` or `Enter` open **Note** / toggle folder) alongside standard arrow keys, so that I can browse my **Vault** rapidly without touching the mouse.
21. As a keyboard-driven user, I want to trigger file tree actions with Vim-style keys (`a` new **Note**, `A` new folder, `r` rename, `m` move, `d` delete) relative to the currently focused tree item, so that organizing my **Vault** feels fast and natural.
22. As a user, I want file tree Vim shortcuts to stay strictly scoped to the file tree and never fire while I am typing in the Markdown editor, an inline rename input, or a modal dialog, so that normal typing is never intercepted.
23. As a user, I want to open a **Keyboard Shortcuts** help modal by pressing `?` (when focus is outside inputs and the editor) or by clicking a `?` / Shortcuts button in the sidebar footer, so that I can discover and check all default shortcuts at any time.

### Attachments & Vault Settings

24. As a user, I want to paste an image from my clipboard (`Ctrl/Cmd+V`) directly into an open **Note** and have it saved automatically into the **Vault**'s attachments folder and embedded as `![alt](relative/path)`, so that capturing screenshots while studying is frictionless.
25. As a user, I want to click an **"Attach file"** button in the editor header to choose any file (such as a PNG or PDF) via the native file dialog and have it copied into the attachments folder and linked at the cursor, so that reference materials live self-contained inside my **Vault**.
26. As a user, I want to drag and drop one or more files from my operating system directly into the editor to save them as **Attachments** and insert their Markdown embeds or links at the drop/cursor position, so that attaching files feels native to the desktop.
27. As a user, I want image **Attachments** to be inserted as Markdown image embeds (`![alt](relative/path)`) and non-image **Attachments** (such as PDFs) to be inserted as standard Markdown links (`[filename](relative/path)`), with URL-encoded paths relative to the **Note**'s folder, so that my **Notes** remain portable across GitHub, VS Code, and other Markdown tools.
28. As a user, I want pasted clipboard images without a filename to be named deterministically (`pasted-image-YYYYMMDD-HHmmss.<ext>`) and any filename collision in the attachments folder to receive a numeric suffix (`-2`, `-3`, …), so that an existing **Attachment** is never overwritten.
29. As a user, I want local image **Attachments** referenced in a **Note** to render inline inside the editor when in Live Preview mode while showing pure Markdown in Source mode, so that I can read visual notes comfortably without sacrificing plain-text fidelity.
30. As a user, I want the configured attachments folder (default `attachments` at the **Vault** root) to be created lazily on first **Attachment** save and hidden from the file tree by default, so that my file tree stays focused on **Notes** and new **Vaults** stay uncluttered.
31. As a user, I want to open a **Vault Settings** modal from the sidebar to view and change the **Vault**'s attachments folder path (persisted in portable **Vault** config), with validation ensuring the path stays inside the **Vault** root and does not target internal metadata directories, so that I can customize where new **Attachments** are stored safely.
32. As a user, I want changing the attachments folder in **Vault Settings** to apply only to newly saved **Attachments** without moving existing files or rewriting existing links, so that configuration changes remain predictable and non-destructive.

## Implementation Decisions

### Core Library (`open-notes-core`)

- **Vault tree and configuration**:
  - Extend portable **Vault** configuration (`VaultConfig`, persisted in `.open-notes/config.json`) with an optional `attachmentsFolder` string field that defaults to `"attachments"` when omitted.
  - Validate `attachmentsFolder` as a clean **Vault**-relative forward-slash path containing only normal path segments (rejecting empty paths, leading/trailing slashes, backslashes, `.` / `..`, absolute paths, and `.open-notes` or any hidden dot-prefixed segment).
  - Expose core methods to read and update `VaultConfig` atomically, preserving any unknown `extra` fields already present in `config.json`.
  - Update `Vault::list_tree()` to exclude the configured `attachmentsFolder` path (in addition to hidden dot-prefixed entries and non-Markdown files) so the tree remains focused on **Notes** and folders.
- **Note and folder filesystem operations**:
  - Extend **Note** creation to accept an optional `parent_relative_path` (creating at **Vault** root when omitted, or inside the validated target folder).
  - Add folder creation (`create_folder(parent_relative_path, raw_name)`) with the same strict segment validation (no illegal filename characters, no leading `.`, no collisions, canonical path verified inside **Vault** root).
  - Add rename operations for **Notes** and folders (`rename_note`, `rename_folder` or unified entry rename with explicit kind) that validate the new segment, auto-append `.md` for **Notes**, reject overwriting any existing target (including case-preserving checks where applicable), and reject paths escaping the **Vault** root.
  - Add move operations (`move_note`, `move_folder`) that move an entry into a validated destination folder (or **Vault** root), reject moving a folder into itself or any of its descendants, and reject collisions at the destination.
  - Add delete operations (`delete_note`, `delete_folder`) backed by an injectable **Trash** abstraction (`TrashProvider` trait, defaulting to the OS Trash via the `trash` crate).
    - Default deletion sends the validated target to the OS Trash.
    - If the OS Trash returns an error/unavailable condition, return a dedicated typed error code (e.g., `TrashUnavailable`) without deleting the target permanently.
    - Expose an explicit permanent-delete flag/method (`permanent: true`) invoked only after explicit user confirmation in the fallback flow, using `remove_file` / `remove_dir_all` strictly after canonical **Vault**-boundary checks (never following symlinks outside the **Vault** and never allowing `.open-notes` or the **Vault** root to be deleted).
- **Attachment storage & relative Markdown link generation**:
  - Add core operations to save an **Attachment** from raw bytes (for clipboard paste) or from an external source file path (for native file picker and OS drag-and-drop), targeting the active **Vault**'s configured `attachmentsFolder`.
  - Create `attachmentsFolder` lazily via `create_dir_all` only when saving an **Attachment** (never on **Vault** open/create).
  - Generate filenames as follows:
    - Clipboard images without an explicit name use `pasted-image-YYYYMMDD-HHmmss.<ext>` (derived from MIME type / extension).
    - Provided filenames are sanitized to remove illegal filesystem characters and leading dots.
    - On name collision inside `attachmentsFolder`, append `-2`, `-3`, … before the extension until an unused filename is found, using atomic no-clobber persistence so existing **Attachments** are never overwritten.
  - Return a structured result containing the saved **Attachment**'s **Vault**-relative path, display name, whether it is an image (by extension allowlist: `png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`, `bmp`, `avif`), and the precomputed Markdown snippet (`![alt](relative-url)` for images, `[filename](relative-url)` for non-images) where `relative-url` is computed relative to the target **Note**'s parent directory and percent-encoded for spaces and unsafe Markdown link characters.

### Tauri Desktop Shell (`open-notes-desktop`)

- Wire typed IPC commands for every new core operation:
  - `create_note(name, parentRelativePath?)`
  - `create_folder(name, parentRelativePath?)`
  - `rename_entry(relativePath, newName)`
  - `move_entry(relativePath, destinationFolder)` (where `destinationFolder` is `null` or `""` for **Vault** root)
  - `delete_entry(relativePath, permanent?)` (returning updated tree and structured `TrashUnavailable` error when trash fails)
  - `get_vault_config()` / `update_vault_config(attachmentsFolder)`
  - `save_attachment_bytes(noteRelativePath, bytes, suggestedName?, mimeType?)`
  - `save_attachment_from_path(noteRelativePath, sourcePath)`
- Return the refreshed `TreeEntry[]` (and updated `NoteDocument` / `relativePath` where applicable) from mutating IPC commands so the frontend stays consistent with disk in a single round trip.
- Enable Tauri's asset protocol scope (or a safe local asset URL helper scoped to the active **Vault** root) so Live Preview can load local **Attachment** images without opening arbitrary filesystem access outside the active **Vault**.

### Frontend UI & Editor (`apps/desktop`)

- **Vault session state (`useVaultSession`)**:
  - Extend `VaultClient` with the new IPC methods plus a native file picker (`pickFiles`) and local image URL resolver (`resolveAssetUrl`).
  - Coordinate active **Note** lifecycle across tree mutations:
    - Before renaming or moving the active **Note** (or an ancestor folder of it), flush any pending autosave; on success, update `activeNote.relativePath` (and `activeNote.name` when renamed) without resetting editor undo history unnecessarily.
    - Before deleting the active **Note** (or an ancestor folder of it), cancel any pending autosave debounce timer and clear `pendingEditRef`; on success, set `activeNote` to `null` and reset save status to `"saved"`.
- **File Tree interactions & Vim-style shortcuts**:
  - Add a per-row context menu triggered via right-click or an accessible `...` action button, with actions: **New Note** (folders), **New Folder** (folders), **Rename**, **Move to…**, and **Delete**.
  - Support inline creation (for **Notes** and folders, at root or nested inside a target folder) and inline renaming directly in the tree, with `Enter` to confirm and `Escape` to cancel.
  - Add a keyboard-accessible **"Move to…"** modal listing **Vault** root plus all valid destination folders (excluding current parent, self, and descendants of a moved folder).
  - Add a **Delete Confirmation** modal displaying the target name, a content warning for non-empty folders, and—if the IPC returns `TrashUnavailable`—a clear explanation with an explicit **"Delete permanently"** secondary confirmation step.
  - Implement Vim-style keybindings when focus is inside the File Tree (and not inside an `<input>`, `<textarea>`, `contenteditable`, or modal):
    - `j` / `k`: move focus down / up (in parallel with `ArrowDown` / `ArrowUp`)
    - `h`: collapse expanded folder, or jump focus to parent folder (in parallel with `ArrowLeft`)
    - `l`: expand collapsed folder, or move focus to first child (in parallel with `ArrowRight`)
    - `o` / `Enter`: open **Note** or toggle folder
    - `a`: create new **Note** in focused folder (or parent folder of focused **Note**)
    - `A`: create new folder in focused folder (or parent folder of focused **Note**)
    - `r`: rename focused item inline
    - `m`: open **"Move to…"** modal for focused item
    - `d`: open **Delete Confirmation** modal for focused item
- **Keyboard Shortcuts Help & Vault Settings modals**:
  - Add a sidebar footer with two icon/text buttons: **Vault Settings** and **Shortcuts (`?`)**.
  - Pressing `?` anywhere outside text inputs, the CodeMirror editor, or open modals opens the **Keyboard Shortcuts** modal listing all default File Tree (Vim + Arrow), Editor, and Global shortcuts.
  - The **Vault Settings** modal displays and updates `attachmentsFolder`, surfacing core validation errors inline and refreshing the file tree on save so the newly configured folder is hidden from the tree.
- **Editor Attachment flows & Live Preview image rendering**:
  - Handle `paste` events in CodeMirror: when `clipboardData` contains an image file/item, prevent default paste, read its bytes, invoke `saveAttachmentBytes`, and insert the returned Markdown embed at the current selection/cursor.
  - Handle OS file `drop` events on the editor surface: extract dropped files, save them as **Attachments**, and insert each returned Markdown embed/link at the drop/cursor position.
  - Add an **"Attach file"** button to the editor header that opens the native file picker, saves the selected file(s) via `saveAttachmentFromPath`, and inserts the returned Markdown embed/link at the current editor cursor.
  - Extend the CodeMirror Live Preview plugin to render inline `<img>` widgets below/replacing Markdown image syntax (`![alt](url)`) for local **Vault**-relative image links when the cursor is not on that line, resolving the relative path against the active **Note**'s directory and active **Vault** root. In Source mode, render pure Markdown text only.

## Testing Decisions

### What Makes a Good Test

- Tests assert **external, observable behavior** at high-level boundaries (disk state, returned IPC payloads, rendered DOM/ARIA state, editor document text), never internal helper functions, private CSS classes, or internal state shapes.
- Core tests run against **real temporary directories on disk** (`TempDir`) with no filesystem mocking, while injecting a deterministic fake `TrashProvider` so tests never touch the developer's real OS Trash.
- UI tests drive the full React application and CodeMirror editor over the thin fake IPC transport (`FakeVaultClient`), simulating real user interactions (clicks, keyboard events, clipboard paste, file drop, modal submissions).

### Testing Seams

1. **Rust Core Seam (`Vault` on real temporary directories)**:
   - *Prior art*: existing `Vault` seam tests in `open-notes-core` (`vault_seam`).
   - Covers: nested **Note** and folder creation, rename and move (including cyclic-move rejection, collision rejection, `.md` auto-append, and **Vault**-boundary enforcement), trash-by-default deletion, `TrashUnavailable` without silent permanent deletion, explicit permanent deletion, `VaultConfig` `attachmentsFolder` persistence/validation and tree exclusion, lazy creation of `attachmentsFolder`, clipboard timestamp naming, `-2`/`-3` collision avoidance, and URL-encoded relative Markdown link generation from nested **Notes**.
2. **Frontend UI Seam (`<App />` over `FakeVaultClient` + `MarkdownEditor`)**:
   - *Prior art*: existing UI integration tests (`App.test.tsx`, `fakeVaultClient.ts`, `MarkdownEditor.test.tsx`).
   - Covers: File Tree CRUD and **"Move to…"** flows via context menu and modals, delete confirmation (non-empty folder warning and explicit permanent-delete fallback), Vim-style File Tree navigation and action shortcuts (`j`/`k`/`h`/`l`, `o`/`Enter`, `a`, `A`, `r`, `m`, `d`) including non-interference when typing in inputs/editor, **Keyboard Shortcuts** help modal (`?` and sidebar button), **Vault Settings** modal (`attachmentsFolder`), active **Note** autosave flush on rename/move and autosave cancellation on delete, and editor **Attachment** paste / Attach button / drop + Live Preview inline image rendering vs Source mode raw Markdown.

## Out of Scope

- **Automatic link rewriting on rename/move**: Updating wikilinks and relative Markdown links across other **Notes** when a **Note** is renamed or moved is deferred to Ticket 05 (when the link parser and **Index** are introduced).
- **Drag-and-drop reordering/moving inside the File Tree**: Moving items in the file tree is handled via the **"Move to…"** modal in this ticket; tree drag-and-drop may be added later.
- **Vim modal editing inside the CodeMirror Markdown editor**: Vim keybindings in this ticket apply strictly to the File Tree (plus `?` for Shortcuts Help); editor Vim mode is out of scope.
- **Migrating existing Attachments when changing `attachmentsFolder`**: Changing the configured attachments folder applies only to newly saved **Attachments**.
- **Orphan Attachment cleanup / Attachment browser**: Deleting a **Note** does not automatically delete referenced **Attachments**, and viewing/managing non-Markdown files inside the file tree is out of scope.
- **PDF inline preview or media transcoding**: Non-image **Attachments** are inserted as standard Markdown links without embedded document viewers.

## Further Notes

- Canonical domain terminology (including the newly added **Attachment** term) is maintained in `GLOSSARY.md`.
- This specification expands MVP Ticket 03 (`03-note-folder-management-and-attachments.md`) and respects the existing architectural boundaries in ADR-0001, ADR-0002, and ADR-0003.
