# Open Notes

A local-first, modular desktop application for personal notes and study, built around plain Markdown files and optional plugins.

## Language

**Vault**:
A user-chosen directory on disk containing **Notes**, subfolders, and a local metadata store.
_Avoid_: Workspace, Notebook, Library, Project

**Note**:
A single Markdown document stored as a file inside a **Vault**.
_Avoid_: Page, File, Doc

**Attachment**:
A non-Markdown file (such as an image or PDF) stored inside a **Vault** and referenced from a **Note**.
_Avoid_: Asset, Media, Resource

**Frontmatter**:
Portable metadata stored at the top of a **Note** for properties such as **Tags**, **Note Aliases**, and **Plugin** attributes.
_Avoid_: Header, Metadata block, Properties

**Tag**:
A flat or hierarchical label declared in **Frontmatter** or inline within a **Note** to group **Notes** across folders.
_Avoid_: Label, Category, Keyword

**Note Alias**:
An alternative name declared in a **Note**'s **Frontmatter** that identifies the **Note** in search and **Wikilink** resolution.
_Avoid_: Nickname, Display text, Link alias

**Wikilink**:
A double-bracket reference from one **Note** to another **Note** in the same **Vault**, optionally carrying custom display text.
_Avoid_: Wiki link, Page link, Link alias (for the display text)

**Backlink**:
An incoming reference to a **Note** from another **Note** in the same **Vault**.
_Avoid_: Incoming link, Reverse link

**Protected Note**:
A **Note** (or folder of **Notes**) marked by the user for at-rest encryption on disk.
_Avoid_: Private note, Secret note, Locked note

**Index**:
A local, rebuildable lookup store derived from the **Notes** in a **Vault** to enable fast search and link resolution.
_Avoid_: Database, Cache

**Plugin**:
An optional module installed into the application that extends **Vault** functionality under explicit **Capabilities**.
_Avoid_: Extension, Add-on

**Capability**:
A declared permission granted to a **Plugin** that governs what **Vault** data, UI surfaces, or external services it may access.
_Avoid_: Permission, Scope, Role

**Change Proposal**:
A pending edit or deletion of an existing **Note** submitted by a **Plugin** that requires explicit user approval before being applied.
_Avoid_: Pending diff, Mutation request, Draft change

**Backup**:
A point-in-time copy of **Vault** data sent to an external destination without merging concurrent edits.
_Avoid_: Sync

**Sync**:
Two-way reconciliation of **Vault** changes across devices, including conflict resolution.
_Avoid_: Backup
