---
type: Component
title: Speech engine
description: How Kaapi turns 16 kHz audio into Indian-script text with tinyasr, and how model packs are found and loaded.
tags: [asr, tinyasr, models, contributors]
resource: https://github.com/dkaraush/tinyasr
status: stable
x-kaapi-audience: contributors
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
sources:
  - id: tinyasr
    resource: https://github.com/dkaraush/tinyasr
    title: tinyasr (GPL-3.0-or-later)
  - id: hf
    resource: https://huggingface.co/TelegramMessenger/TinyASR
    title: TinyASR models
---

# What tinyasr gives us

tinyasr is a small, CPU-only speech recogniser written in Rust with a C API.[^tinyasr] Its models are grouped into multilingual packs stored as `.tzf` files, plus a shared Silero voice activity detector.[^hf] Kaapi pins a specific tinyasr commit so results don't change underneath us.

| Property | Value |
|---|---|
| Input | Mono, 16 kHz, f32 PCM |
| Languages per recognition | Exactly one, chosen by code (`kn`, `te`, …) |
| Threads | `min(CPU cores, 4)` |
| Speed (measured) | ~0.2 s for 5 s of speech on 4 cores, about 25× real time |
| Model size on disk | 30 to 37 MB per pack (43 MB unpacked) |
| Memory (measured, Kannada pack) | 55 MB loaded; 75 MB right after an 11 s clip; about 25 MB with the model freed |
| Load time (measured) | 0.15 to 0.3 s |

# Pipeline

```mermaid
flowchart LR
    MIC[Mic audio<br/>any rate, any channels] --> DM[Downmix to mono<br/>as it arrives]
    DM --> RS[Windowed-sinc resample<br/>to 16 kHz, precomputed weights]
    RS --> CH[Push in 5 s chunks]
    CH --> TA[tinyasr Transcription]
    TA --> W[Words with join hints]
    W --> J[Join into text]
    J --> CL[clean: drop stray quote marks]
    CL --> OUT[Text]
```

The `clean` step exists because tinyasr sometimes ends a sentence with an unpaired `'`; Kaapi strips it so pasted text looks right.

# Keeping it light

Kaapi is meant to sit in the menu bar all day without being noticed.

| What | How |
|---|---|
| Model only when needed | Not loaded at startup. Loading starts when you press the shortcut, while you are still talking, and the model is freed after 2 minutes without use (kept during a meeting). |
| Memory handed back | After each transcription and each unload, `kaapi_core::mem::release_free_memory` returns freed pages to the OS (`malloc_zone_pressure_relief` on macOS, `HeapCompact` on Windows, `malloc_trim` on Linux). Without it the process kept looking 40 to 90 MB bigger. |
| Recording at 16 kHz mono | The microphone is converted as it arrives: 64 KB per second of speech, capped at 5 minutes (19 MB), instead of keeping the device's 48 kHz stereo (six times more). |
| Cheap resampling | Filter weights are computed once per rate pair, so the audio thread only multiplies and adds: 60 s of 48 kHz audio in about 50 ms, 17 times faster than computing them per sample. |
| No idle window | The settings window is created when opened and destroyed when closed. |

# Finding a model pack

`ModelStore` looks in this order and stops at the first hit:

1. Kaapi's data folder (`…/app.kaapi.voice/models`): packs you downloaded before.
2. The app's bundled resources: `ta-te-kn-ml` (Kannada, Telugu, Tamil, Malayalam), `hi-mr-ur` (Hindi, Marathi, Urdu) and `en-es-it-pt` (English) ship inside every installer.
3. `KAAPI_MODELS_DIR` if set: handy for development.
4. Download from Hugging Face (only when the user clicks **Download**).

Compressed `.gz` files are streamed through gunzip into a `.part` file and renamed only when complete, so a cut connection never leaves a broken model behind.

# Testing it

`crates/kaapi-core/tests/e2e.rs` feeds real Kannada, Telugu and Tamil speech through the full pipeline and asserts the character error rate and the script. CI generates the speech with neural text-to-speech on every push. See [testing](../build/testing.md).

[^tinyasr]: tinyasr (GPL-3.0-or-later)
[^hf]: TinyASR models
