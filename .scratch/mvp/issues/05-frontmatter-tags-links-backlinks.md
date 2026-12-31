# 05: Frontmatter, Tags, Wikilinks & Backlinks

**What to build:** Connected knowledge: YAML **Frontmatter**, inline and hierarchical tags, wikilinks and relative Markdown links are indexed; clicking a link navigates to (or creates) the target **Note**; a panel shows **Backlinks** and tags; renaming or moving a **Note** rewrites links pointing to it.

**Blocked by:** 03, 04

**Status:** done

- [x] **Frontmatter** properties (tags, aliases, custom properties) are indexed and preserved on save
- [x] Inline tags (including hierarchical, e.g. `#study/rust`) and **Frontmatter** tags are searchable and filterable
- [x] Wikilinks (with optional alias) and relative Markdown links are resolved; clicking navigates or creates the target **Note**
- [x] **Backlinks** panel lists every **Note** linking to the open **Note**
- [x] Renaming or moving a **Note** inside Open Notes rewrites matching wikilinks and relative links across the **Vault**
- [x] Core seam tests cover parsing, resolution, and link rewriting; UI seam tests cover navigation and the panel
