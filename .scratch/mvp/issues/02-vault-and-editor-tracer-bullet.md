# 02: Open/Create Vault & Markdown Editor Tracer Bullet

**What to build:** The first usable flow: create or open any folder as a **Vault**, switch between recently opened **Vaults**, browse the file tree, and open, edit, and save **Notes** in a Markdown-first CodeMirror 6 editor with Live Preview that preserves exact Markdown on disk.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] Creating or opening a folder as a **Vault** initializes portable config and a gitignored local-state directory under `.open-notes`
- [ ] Opening an existing folder of `.md` files works without converting or modifying them
- [ ] Recent **Vaults** are remembered and the user can switch between them
- [ ] File tree lists folders and **Notes** of the active **Vault**
- [ ] Editing and saving a **Note** writes faithful plain Markdown (round-trip leaves untouched content byte-identical)
- [ ] Core seam tests run against real temporary **Vaults**; UI seam tests cover open/edit/save
