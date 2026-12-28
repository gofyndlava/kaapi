---
type: Playbook
title: Releasing a new version
description: From version bump to published installers and an updated website, with the manual check that guards each release.
tags: [release, maintainers]
status: stable
x-kaapi-audience: maintainers
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# The pipeline

```mermaid
flowchart TD
    V[Bump version in Cargo.toml<br/>and src-tauri/tauri.conf.json] --> CL[Add a CHANGELOG.md entry]
    CL --> PR[Merge to main · CI green]
    PR --> TAG["git tag vX.Y.Z && git push origin vX.Y.Z"]
    TAG --> RW[release.yml]
    RW --> MA[macOS Apple chip .dmg]
    RW --> MI[macOS Intel .dmg]
    RW --> WI[Windows .exe + .msi]
    RW --> LI[Linux .AppImage .deb .rpm]
    MA & MI & WI & LI --> DR[Draft release<br/>marked pre-release]
    DR --> MC[Manual check on real machines]
    MC --> PUB[Publish]
    PUB --> SITE[Website download buttons<br/>pick it up automatically]
```

# Checklist

1. **Version.** Same number in `Cargo.toml` (`[workspace.package] version`) and `src-tauri/tauri.conf.json`.
2. **Changelog.** Move items from *Unreleased* into a new `## [X.Y.Z] - YYYY-MM-DD` section in `CHANGELOG.md`.
3. **Green main.** All CI jobs pass.
4. **Tag and push.** `git tag vX.Y.Z && git push origin vX.Y.Z`
5. **Wait for the draft.** About 20 to 30 minutes for all four builds.
6. **Manual check** (below) on at least one Mac and one Windows machine.
7. **Edit the draft.** Paste the changelog section into the release notes.
8. **Publish.** Untick *pre-release* once signing is in place and the build is solid.
9. **Check the website.** The download section should show the new version within a minute.

# Manual check

| # | Check | macOS | Windows | Linux |
|---|---|---|---|---|
| 1 | Installer opens and installs | | | |
| 2 | First-run checklist appears | | | |
| 3 | Microphone permission granted, level bars move | | | |
| 4 | Kannada sentence pastes into a browser text box | | | |
| 5 | Telugu and Tamil also paste | | | |
| 6 | Clipboard holds its old contents afterwards | | | |
| 7 | Tap mode and hold mode both work | | | |
| 8 | Downloading Hindi works, then dictating Hindi | | | |
| 9 | Quit and reopen: settings and history kept | | | |
| 10 | Upgrading over the previous version keeps permissions (signed builds) | | | |

# If a build fails

Open the failed job in Actions, fix on `main`, then move the tag:

```bash
git tag -d vX.Y.Z && git push origin :refs/tags/vX.Y.Z   # remove the tag
# delete the draft release on GitHub, then
git tag vX.Y.Z && git push origin vX.Y.Z                  # tag the fixed commit
```
