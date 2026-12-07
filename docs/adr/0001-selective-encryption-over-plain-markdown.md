---
status: accepted
---

# Selective Encryption Over Plain Markdown

Notes remain plain `.md` files on disk by default, while users can opt specific notes or folders into at-rest encryption as Protected Notes (e.g. `.md.enc` encrypted with XChaCha20-Poly1305 and a per-Vault master password derived via Argon2id). Protected Notes are never written in plaintext to the on-disk Index and remain invisible to Plugins (including MCP) unless a Plugin declares `notes:read-protected` and receives explicit user approval.

## Considered Options

- **Encrypt the entire Vault at rest**: Stronger default confidentiality, but breaks direct interoperability with Git, external text editors, and CLI tools.
- **Delegate disk encryption to the OS (FileVault / LUKS / BitLocker)**: Simplest implementation, but offers no application-level boundary for sensitive notes or backups.

## Consequences

- Plain Notes stay 100% portable and inspectable outside Open Notes.
- Searching Protected Notes requires in-memory search while unlocked (or a separate encrypted index) rather than sharing the plaintext FTS5 index.
- Every Plugin and MCP integration must honor the protected-note boundary from day one, even though encryption ships post-MVP.
