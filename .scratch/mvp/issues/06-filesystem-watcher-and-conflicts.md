# 06: External Filesystem Watcher & Editor Conflict Handling

**What to build:** The disk stays the source of truth while the app is open: edits, renames, and deletions made outside Open Notes (Git, other editors) update the **Index** live; an open **Note** reloads automatically when there are no unsaved edits, or shows a conflict choice when there are.

**Blocked by:** 04

**Status:** ready-for-agent

- [ ] External create/edit/rename/delete of `.md` files updates the **Index** without restarting
- [ ] An open **Note** without unsaved edits reloads automatically after an external change
- [ ] An open **Note** with unsaved edits shows a conflict banner offering keep-local or reload-from-disk; nothing is overwritten silently
- [ ] Core seam tests modify real temporary **Vaults** externally; UI seam tests cover the conflict banner
