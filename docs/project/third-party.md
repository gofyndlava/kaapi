---
type: Reference
title: Third-party notices
description: The open source projects, models and fonts Kaapi is built on, and their licences.
tags: [licences, credits]
status: stable
x-kaapi-audience: everyone
generated: { by: claude/opus-5.5, at: 2026-12-28T18:00:00Z }
---

Kaapi is licensed under the **GNU GPL v3** (see `LICENSE`). It stands on these projects:

| Project | Used for | Licence |
|---|---|---|
| [tinyasr](https://github.com/dkaraush/tinyasr) | Speech recognition | GPL-3.0-or-later |
| [TinyASR models](https://huggingface.co/TelegramMessenger/TinyASR) | Language packs; trained on YODAS v3 | Model terms on Hugging Face; YODAS v3 is CC BY 3.0 |
| [Silero VAD](https://github.com/snakers4/silero-vad) | Voice activity detection inside tinyasr | MIT |
| [Tauri](https://tauri.app) and its plugins | Desktop app framework | MIT or Apache-2.0 |
| [cpal](https://github.com/RustAudio/cpal) | Microphone and loopback audio | Apache-2.0 |
| [enigo](https://github.com/enigo-rs/enigo) | Pressing the paste keys | MIT |
| [handy-keys](https://github.com/handy-computer/handy-keys) | The global shortcut: modifier-only shortcuts such as holding Option, press and release, recording a new shortcut | MIT |
| [Handy](https://github.com/cjpais/Handy) | Kaapi's layout-aware ⌘V (`src-tauri/src/paste.rs`) is ported from Handy's `input.rs`; shortcut design follows Handy and [Hex](https://github.com/anomalyco/hex) | MIT |
| [screencapturekit-rs](https://github.com/doom-fish/screencapturekit-rs) | Call audio on macOS | MIT or Apache-2.0 |
| [Inter](https://github.com/rsms/inter), [Fraunces](https://github.com/undercasetype/Fraunces), [Noto](https://github.com/notofonts) (via [Fontsource](https://fontsource.org)) | Website typefaces | SIL OFL 1.1 |
| [edge-tts](https://github.com/rany2/edge-tts) | Generating test speech in CI only (not shipped) | See its repository |

Thank you to everyone who built these.
