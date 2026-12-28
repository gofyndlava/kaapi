<p align="center">
  <a href="https://gofyndlava.github.io/kaapi"><img src="site/og.png" alt="A yellow railway station name board reading Kaapi in Kannada, Telugu, Tamil and English" width="720"></a>
</p>

<h3 align="center">Speak in your language. Kaapi types it for you.</h3>

<p align="center">
  Free, offline voice typing and meeting transcripts for ಕನ್ನಡ Kannada, తెలుగు Telugu, தமிழ் Tamil, മലയാളം Malayalam, हिन्दी Hindi and eight more languages.<br>
  macOS · Windows · Linux
</p>

<p align="center">
  <a href="https://gofyndlava.github.io/kaapi"><b>Download</b></a> ·
  <a href="docs/start/first-dictation.md">Get started</a> ·
  <a href="docs/index.md">Documentation</a> ·
  <a href="docs/project/roadmap.md">Roadmap</a> ·
  <a href="https://github.com/gofyndlava/kaapi/issues/new/choose">Report a problem</a>
</p>

<p align="center">
  <a href="https://github.com/gofyndlava/kaapi/actions/workflows/ci.yml"><img src="https://github.com/gofyndlava/kaapi/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="https://github.com/gofyndlava/kaapi/releases"><img src="https://img.shields.io/github/v/release/gofyndlava/kaapi?include_prereleases&label=release&color=F5C400" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-black" alt="GPL-3.0 licence"></a>
</p>

> [!NOTE]
> **Early preview.** Installers aren't signed by Apple or Microsoft yet, so your computer warns you the first time. The install guides show the one extra click. Please [tell us](https://github.com/gofyndlava/kaapi/issues/new/choose) when something breaks or a word comes out wrong.

## What it does

**Dictation.** Hold `Ctrl` `Shift` `Space`, speak, let go. The words appear wherever your cursor is: Gmail, WhatsApp Web, Google Docs, Word, Notes, your code editor. Your clipboard is put back afterwards.

**Meetings** *(next release)*. Record a Zoom, Meet or Teams call, or a conversation in the room, without a bot. Kaapi transcribes **You** (your mic) and **Them** (the call audio) live, and saves the meeting as Markdown and subtitle files you own.

**Private by design.** Speech becomes text on your computer. No account, no server, no tracking. It works on a train with no signal.

```mermaid
flowchart LR
    A["🎙️ You speak<br/>ನಾಳೆ ಬೆಳಿಗ್ಗೆ ಮೀಟಿಂಗ್ ಇದೆ"] --> B["☕ Kaapi<br/>on your computer"]
    B --> C["⌨️ Text at your cursor"]
    B --> D["📝 Meeting transcript<br/>You · Them, timed"]
```

## Install

| Your computer | Download | Guide |
|---|---|---|
| Mac with Apple chip | `Kaapi_x.y.z_aarch64.dmg` | [macOS](docs/start/install-macos.md) |
| Mac with Intel | `Kaapi_x.y.z_x64.dmg` | [macOS](docs/start/install-macos.md) |
| Windows 10 / 11 | `Kaapi_x.y.z_x64-setup.exe` or `.msi` | [Windows](docs/start/install-windows.md) |
| Linux | `.AppImage`, `.deb`, `.rpm` | [Linux](docs/start/install-linux.md) |

Get them from the [website](https://gofyndlava.github.io/kaapi) or the [releases page](https://github.com/gofyndlava/kaapi/releases). Then try [your first dictation](docs/start/first-dictation.md).

## Languages

| Included | Added from inside the app, about 30 MB once |
|---|---|
| ಕನ್ನಡ Kannada · తెలుగు Telugu · தமிழ் Tamil · മലയാളം Malayalam | हिन्दी Hindi · मराठी Marathi · اردو Urdu · বাংলা Bengali · ગુજરાતી Gujarati · ਪੰਜਾਬੀ Punjabi · ଓଡ଼ିଆ Odia · অসমীয়া Assamese · English |

All 22 scheduled Indian languages are [on the roadmap](docs/project/meetings-and-languages-plan.md#reaching-all-22-scheduled-languages).

## Documentation

The [`docs/`](docs/index.md) folder is an [Open Knowledge Format](https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md) bundle: plain Markdown with a small metadata header, readable by people and by AI tools.

| If you want to… | Read |
|---|---|
| Install and start | [Start here](docs/start/index.md) |
| Record meetings | [Record a meeting](docs/start/meetings.md) |
| Fix something | [Troubleshooting](docs/help/troubleshooting.md) · [FAQ](docs/help/faq.md) |
| Know what happens to your data | [Privacy](docs/help/privacy.md) |
| Understand the code | [Architecture](docs/how-it-works/architecture.md) · [Dictation flow](docs/how-it-works/dictation-flow.md) · [Meetings pipeline](docs/how-it-works/meetings-pipeline.md) |
| Build, test or release | [Build from source](docs/build/build-from-source.md) · [Testing](docs/build/testing.md) · [Releasing](docs/build/releasing.md) |

## Build from source

```bash
git clone https://github.com/gofyndlava/kaapi.git && cd kaapi
bash scripts/macos-local-signing.sh   # macOS only, once: keeps permissions across rebuilds
bash scripts/build-local.sh           # fetches the model, builds and bundles
```

Details, Windows and Linux prerequisites: [build from source](docs/build/build-from-source.md).

## Contributing

The most useful thing you can do is use Kaapi in your language and report where it gets words wrong. Code, docs and translations are welcome too: see [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits and licence

Kaapi is free software under the [GNU GPL v3](LICENSE). Speech recognition by [tinyasr](https://github.com/dkaraush/tinyasr); app framework by [Tauri](https://tauri.app); website type by [Ek Type](https://github.com/EkType/Anek). Full list: [third-party notices](docs/project/third-party.md).

Named after South Indian filter coffee. ☕
