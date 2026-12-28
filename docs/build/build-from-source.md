---
type: Guide
title: Build from source
description: Get a working Kaapi build on your own Mac, Windows or Linux machine, including stable signing on macOS.
tags: [build, contributors]
status: stable
x-kaapi-audience: contributors
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# What you need

| | All platforms | macOS | Windows | Linux (Debian/Ubuntu) |
|---|---|---|---|---|
| Rust | stable, via [rustup](https://rustup.rs) | ✓ | ✓ | ✓ |
| C toolchain | — | Xcode Command Line Tools | Visual Studio Build Tools (C++) | `build-essential` |
| System libraries | — | — | WebView2 (preinstalled on 10/11) | `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libasound2-dev libx11-dev libxtst-dev libxrandr-dev libxkbcommon-dev libxkbcommon-x11-dev libssl-dev` |
| Tauri CLI | `cargo install tauri-cli --version "^2" --locked` | | | |

# Quick start

```bash
git clone https://github.com/gofyndlava/kaapi.git
cd kaapi
bash scripts/fetch-models.sh        # puts the ta-te-kn-ml pack into src-tauri/resources/models
cargo tauri dev                     # runs Kaapi with live reload of ui/
```

# A real build on macOS

macOS ties Microphone and Accessibility to the app's signature. Build with a stable identity once, and your permissions survive every rebuild.

```bash
bash scripts/macos-local-signing.sh   # once: creates "Kaapi Local Signing" in your login keychain
bash scripts/build-local.sh           # fetches models, picks an identity, builds, bundles
```

`build-local.sh` picks the signing identity in this order:

```mermaid
flowchart TD
    A{APPLE_SIGNING_IDENTITY set?} -- yes --> USE1[Use it]
    A -- no --> B{Exactly one<br/>Apple Development cert?}
    B -- yes --> USE2[Use it]
    B -- no --> C{Kaapi Local Signing<br/>in keychain?}
    C -- yes --> USE3[Use it]
    C -- no --> ADHOC[Ad-hoc sign and warn:<br/>permissions reset each build]
```

Output lands in `target/release/bundle/` (`macos/Kaapi.app`, `dmg/`, `msi/`, `nsis/`, `appimage/`, `deb/`, `rpm/` depending on the platform).

# Repository map

```
kaapi/
├── crates/kaapi-core/   speech, models, audio, hotkey logic, settings (no UI, fully tested)
├── src-tauri/           the desktop app: recorder, paste, tray, overlay, permissions
├── ui/                  settings window and overlay (plain HTML/CSS/JS)
├── site/                the website (built from site/src by scripts/build-site.py)
├── docs/                this documentation, an OKF bundle
├── scripts/             model fetch, local signing, builds, site build, docs check
├── tests/ui/            settings window tests (jsdom)
├── legacy/              the archived Swift prototype
└── .github/             CI, release, Pages, issue and PR templates
```

Next: [testing](testing.md), then [contributing](https://github.com/gofyndlava/kaapi/blob/main/CONTRIBUTING.md).
