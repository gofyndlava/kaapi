# Signing, permissions & releases

## Why permissions break
macOS TCC stores Microphone/Accessibility grants against the app's **code signature**. An ad-hoc signature (`-`) differs on each build, so a rebuilt app is a "new" app and old grants no longer apply. Synthetic ⌘V then fails silently.

## Local builds
`bash scripts/macos-local-signing.sh` creates a self-signed "Kaapi Local Signing" identity once. `scripts/build-local.sh` picks, in order: `APPLE_SIGNING_IDENTITY` → a single "Apple Development" cert → "Kaapi Local Signing" → ad-hoc (warns).

## Public releases (macOS)
Requires an Apple Developer account ($99/yr). Create a *Developer ID Application* certificate, export as .p12, and add GitHub secrets:

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | base64 of the .p12 (`base64 -i cert.p12`) |
| `APPLE_CERTIFICATE_PASSWORD` | .p12 password |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Name (TEAMID)` |
| `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID` | notarization (app-specific password) |

Without them the release workflow still builds (ad-hoc); users right-click → Open once.

## Windows
Unsigned installers trigger SmartScreen. Options: Azure Trusted Signing, an OV/EV certificate, or SignPath (free for OSS).

## Cutting a release
`git tag v0.1.0 && git push --tags` → `release.yml` builds macOS (arm64+x64), Windows, Linux and creates a **draft** release; review and publish. `pages.yml` deploys `site/` (set `REPO` in `scripts/build-site.py` and rebuild).
