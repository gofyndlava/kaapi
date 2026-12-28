---
type: Guide
title: Code signing and notarization
description: Turn unsigned early previews into installers that open without warnings and keep macOS permissions across updates.
tags: [signing, release, macos, windows, maintainers]
status: stable
x-kaapi-audience: maintainers
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
sources:
  - id: tauri-signing
    resource: https://v2.tauri.app/distribute/sign/macos/
    title: Tauri docs, macOS code signing
---

# Where we are

| Platform | Today | Effect on users | Fix |
|---|---|---|---|
| macOS | Ad-hoc signed | First launch needs Control-click → Open; Accessibility resets on update | Developer ID + notarization |
| Windows | Unsigned | SmartScreen warning | Azure Trusted Signing, an OV/EV certificate, or SignPath (free for open source) |
| Linux | Not needed | — | — |

# macOS: Developer ID

Needs an Apple Developer Program membership (99 USD a year).[^tauri-signing]

1. Create a **Developer ID Application** certificate and export it as a `.p12` with a password.
2. Add these repository secrets (Settings → Secrets and variables → Actions):

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | `base64 -i cert.p12 \| pbcopy` |
| `APPLE_CERTIFICATE_PASSWORD` | the .p12 password |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID` | your Apple ID email |
| `APPLE_PASSWORD` | an app-specific password from appleid.apple.com |
| `APPLE_TEAM_ID` | your 10 character team ID |

3. Tag a release. `release.yml` passes the secrets to tauri-action, which signs, notarizes and staples automatically. Without them it falls back to ad-hoc signing, which still works.

```mermaid
flowchart LR
    T[git tag v*] --> B[Build on macOS runner]
    B --> S{APPLE_* secrets set?}
    S -- yes --> DS[Developer ID sign] --> N[Notarize with Apple] --> ST[Staple ticket] --> OK[Opens cleanly,<br/>permissions persist]
    S -- no --> AH[Ad-hoc sign] --> WARN[Control-click to open,<br/>permissions reset on update]
```

# Local development

You don't need any of this to develop. `scripts/macos-local-signing.sh` makes a self-signed identity that keeps *your* permissions stable between builds. See [build from source](build-from-source.md#a-real-build-on-macos).

[^tauri-signing]: Tauri docs, macOS code signing
