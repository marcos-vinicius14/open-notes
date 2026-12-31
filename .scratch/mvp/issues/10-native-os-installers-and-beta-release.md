# 10: Native OS Installers & 0.0.1-beta Release Packaging

**What to build:** Automated release packaging and native OS installers (`.deb`, `.AppImage`, `.dmg`, `.msi`) for `open-notes-desktop` (built without the `tooling` feature), plus a reproducible release workflow so users can install and test `0.0.1-beta` without compiling from source.

**Blocked by:** 05, 06

**Status:** ready-for-agent

- [ ] Linux packages (`.deb` and `.AppImage`) bundle the release `open-notes-desktop` binary (without `tooling`), `.desktop` entry, and application icon
- [ ] macOS `.dmg` bundles `Open Notes.app` with application icon and `Info.plist` metadata
- [ ] Windows `.msi` installer bundles `open-notes-desktop` with application icon, Start Menu shortcut, and clean uninstall support
- [ ] Release workflow (tag-triggered / manual GitHub Actions workflow) builds all platform installers and publishes artifacts with SHA-256 checksums
- [ ] Release verification confirms production binaries omit `--features tooling` flags and launch cleanly
- [ ] `README.md` documents installation instructions for Linux, macOS, and Windows `0.0.1-beta` packages
