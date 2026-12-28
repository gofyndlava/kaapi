# ☕ Kaapi — voice typing for Kannada, Telugu, Tamil & more

Press a shortcut, speak, and Kaapi types your words into **any app**. Free, open source, and **100% offline**.

**Website and downloads:** https://gofyndlava.github.io/kaapi

> **Early preview.** Kaapi is new and its installers are not yet signed by Apple or Microsoft. Expect rough edges, and please [open an issue](https://github.com/gofyndlava/kaapi/issues) when something breaks or a word comes out wrong.

- Languages: ಕನ್ನಡ Kannada · తెలుగు Telugu · தமிழ் Tamil · മലയാളം Malayalam · हिन्दी Hindi · मराठी · বাংলা · ગુજરાતી · ਪੰਜਾਬੀ · ଓଡ଼ିଆ · অসমীয়া · اردو · English
- Platforms: macOS 12+, Windows 10/11, Linux (X11; Wayland via tray)
- Engine: [tinyasr](https://github.com/dkaraush/tinyasr) (~37 MB model, ~25× faster than real time on CPU)
- Modes: tap to start / tap to stop, or hold to talk. Previous clipboard is restored after pasting.

## Install

Download the installer for your OS from the **Releases** page (or the download site):

| OS | File |
|---|---|
| macOS (Apple Silicon / Intel) | `Kaapi_x.y.z_aarch64.dmg` / `_x64.dmg` — drag to Applications |
| Windows | `Kaapi_x.y.z_x64-setup.exe` (or `.msi`) |
| Linux | `.AppImage`, `.deb`, `.rpm` |

**macOS first run:** open Kaapi and grant **Microphone** and **Accessibility** (Kaapi's "Getting ready" list walks you through it). If the build isn't notarized, right-click → Open once.

## Build from source

Prereqs: Rust (stable), and on Linux `libwebkit2gtk-4.1-dev libgtk-3-dev libasound2-dev libxdo-dev libxkbcommon-dev`.

```bash
# macOS only, once: create a stable local signing identity so permissions survive rebuilds
bash scripts/macos-local-signing.sh

bash scripts/build-local.sh      # fetches the model, builds, signs, bundles
# dev mode:
cargo install tauri-cli --version "^2" --locked
bash scripts/fetch-models.sh && cargo tauri dev
```

Why the signing step? macOS ties Microphone/Accessibility grants to the app's code signature. Ad-hoc builds get a new signature on every rebuild, so grants go stale and paste silently fails (text only reaches history/clipboard). A stable identity fixes that. See [docs/SIGNING.md](docs/SIGNING.md).

## Tests

```bash
cargo test -p kaapi-core                      # unit tests
KAAPI_TEST_MODELS=... KAAPI_TEST_SAMPLES=... cargo test -p kaapi-core --release --test e2e   # real speech
(cd tests/ui && npm i && node ui.test.js)     # settings UI
```

## Troubleshooting

- **Text shows in history but isn't pasted (macOS):** Accessibility isn't granted for *this* build. System Settings → Privacy & Security → Accessibility → remove Kaapi (−), re-add it, restart Kaapi. Build with a stable identity to avoid repeating this.
- **No audio / empty text:** check Microphone permission and the selected input device; speak in the language selected in Kaapi.
- **Linux/Wayland:** global shortcuts and synthetic paste are limited; use the tray's Start/stop item.

## Limitations / roadmap

One language per recording (no code-mixing yet) · modifier-only shortcuts (e.g. Right ⌘) · auto-update · sounds · language auto-detect.

## Website

The download site lives in `site/`. Edit the sources in `site/src/` (`index.html`, `privacy.html`, `404.html`, shared `base.css`), set `REPO` at the top of `scripts/build-site.py`, then run:

```bash
pip install fonttools brotli pillow
python3 scripts/build-site.py     # writes site/*.html, favicon.svg, apple-touch-icon.png, og.png
cd site && python3 -m http.server 8080
```

The build inlines the Anek typeface (Ek Type, SIL OFL), subset to the characters each page uses, so Kannada, Telugu, Tamil, Malayalam and Hindi render the same on every computer.

Design skills used for the site (unslop, Impeccable, elayadesign landing-page-design and others) are installed for local use in `.claude/skills/`, which is not committed.

## Docs

[Architecture](docs/ARCHITECTURE.md) · [Signing & releases](docs/SIGNING.md) · [Contributing](CONTRIBUTING.md) · [Third-party notices](THIRD_PARTY.md) · `legacy/` holds the earlier Swift prototype.

## License

GPL-3.0-or-later (required by tinyasr). See [LICENSE](LICENSE).
