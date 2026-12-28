---
type: Architecture
title: Architecture
description: The pieces of Kaapi, what each one owns, and how they talk to each other.
tags: [architecture, contributors]
resource: https://github.com/gofyndlava/kaapi
status: stable
x-kaapi-audience: contributors
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# The big picture

Kaapi is a small desktop app built with **Tauri 2**: a Rust core with a plain HTML settings window. All the speech work happens in a separate, UI-free Rust crate so it can be tested on its own.

```mermaid
flowchart TB
    subgraph OS["Your operating system"]
        MIC[(Microphone)]
        KEYS[(Global shortcut)]
        CLIP[(Clipboard)]
        TARGET[(App with the cursor)]
    end

    subgraph APP["src-tauri · the desktop app"]
        HK[Shortcut handler<br/>tauri-plugin-global-shortcut]
        DICT[Dictation<br/>state machine]
        REC[Recorder<br/>cpal, own thread]
        PASTE[Paste<br/>clipboard + enigo]
        PERM[Permissions<br/>macOS plugin]
        TRAY[Tray / menu bar]
        UI[Settings window<br/>ui/*.html]
        OVL[Overlay pill<br/>ui/overlay.html]
    end

    subgraph CORE["crates/kaapi-core · no UI"]
        HOT[hotkey::Logic<br/>tap vs hold]
        AUD[audio<br/>downmix + resample to 16 kHz]
        ASR[asr::Engine<br/>tinyasr]
        MOD[models::ModelStore<br/>find, unpack, download]
        LANG[lang<br/>13 languages, 5 packs]
        STORE[store<br/>settings + history JSON]
    end

    KEYS --> HK --> DICT
    TRAY --> DICT
    DICT <--> HOT
    DICT --> REC
    MIC --> REC
    REC --> AUD --> ASR
    MOD --> ASR
    LANG --> MOD
    ASR --> DICT
    DICT --> PASTE --> CLIP
    PASTE --> TARGET
    DICT --> STORE
    DICT --> OVL
    UI <--> DICT
    UI --> PERM
```

# Who owns what

| Piece | Path | Owns | Doesn't do |
|---|---|---|---|
| Dictation | `src-tauri/src/dictation.rs` | The start → record → transcribe → paste cycle, overlay, history | Audio math, recognition |
| Recorder | `src-tauri/src/recorder.rs` | Microphone capture on its own thread, 5 minute cap, level meter | Resampling |
| Paste | `src-tauri/src/paste.rs` | Clipboard write, ⌘V / Ctrl+V, clipboard restore after 900 ms | Deciding *whether* to paste |
| Permissions | `src-tauri/src/permissions.rs` | macOS Microphone and Accessibility checks; no-op elsewhere | — |
| App shell | `src-tauri/src/lib.rs` | Commands for the UI, tray, overlay window, startup | Business logic |
| hotkey | `crates/kaapi-core/src/hotkey.rs` | Tap vs hold decisions (0.45 s threshold) | Listening to keys |
| audio | `crates/kaapi-core/src/audio.rs` | Downmix to mono, windowed-sinc resample to 16 kHz, level | Capture |
| asr | `crates/kaapi-core/src/asr.rs` | Loading tinyasr, transcribing PCM, cleaning output | Downloading |
| models | `crates/kaapi-core/src/models.rs` | Finding bundled packs, unpacking `.gz`, downloading missing ones | Choosing a language |
| store | `crates/kaapi-core/src/store.rs` | Settings and history as atomic JSON files | — |
| meeting | `crates/kaapi-core/src/meeting.rs` | Meeting segmenting, transcript model, files, retention | Capturing audio |
| Meetings | `src-tauri/src/meetings.rs`, `meeting_capture.rs` | Meeting sessions, mic + system audio capture | Recognition |
| UI | `ui/` | Settings, checklist, shortcut recorder, history (no build step) | Anything the Rust side can do |

# Design rules

- **The core has no UI and no OS calls** beyond files and optional downloads. Everything in it is unit tested, and real speech is tested end to end in CI.
- **Never lose the user's words.** If paste can't happen, the text is still on the clipboard and in history.
- **Offline first.** The only network call is a model download the user asked for.
- **Boring dependencies.** Each one is widely used: Tauri, cpal, enigo, tinyasr.

# Read next

- The moment-by-moment flow: [dictation flow](dictation-flow.md)
- The recogniser: [speech engine](speech-engine.md)
- How text gets into other apps: [paste and clipboard](paste-and-clipboard.md)
- Recording calls: [meetings pipeline](meetings-pipeline.md)
- Why Tauri and not Swift: [decision 0001](../project/decisions/0001-tauri-cross-platform.md)
