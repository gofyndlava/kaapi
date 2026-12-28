---
type: Process
title: Meetings pipeline
description: How two live audio tracks become a timed, saved transcript, per platform, with the threading and failure behaviour.
tags: [meetings, architecture, contributors]
status: draft
x-kaapi-audience: contributors
generated: { by: claude/opus-5.5, at: 2026-12-28T18:00:00Z }
---

# Pieces

| Piece | Path | Job |
|---|---|---|
| Capture | `src-tauri/src/meeting_capture.rs` | Opens the mic and the system audio, resamples to 16 kHz mono with `StreamResampler`, hands out ~100 ms blocks |
| Session | `src-tauri/src/meetings.rs` | Start, pause, mute, stop; worker thread; events to the UI; save and retention |
| Segmenter | `crates/kaapi-core/src/meeting.rs` | Cuts each track into utterances at pauses (adaptive noise floor, 700 ms pause, 20 s cap) |
| Meeting model | same file | Time-ordered segments, Markdown with OKF-style frontmatter, SRT, VTT |
| Store | same file | One folder per meeting, list, delete, retention sweep |
| UI | `ui/meetings.js` | Meetings tab: controls, meters, live transcript, past meetings |

# Where "Them" comes from

| Platform | Source | Permission | If it fails |
|---|---|---|---|
| macOS 13+ | ScreenCaptureKit audio, Kaapi's own sound excluded | Screen Recording | Mic-only meeting, warning in the UI |
| Windows | WASAPI loopback of the default output device | None | Mic-only meeting, warning |
| Linux | `parec --device=@DEFAULT_MONITOR@` (PipeWire or PulseAudio) | None | Mic-only meeting, warning |

# Flow

```mermaid
flowchart LR
    subgraph Capture threads
        MIC[Mic · cpal] --> RS1[StreamResampler<br/>→ 16 kHz mono]
        SYS[System audio] --> RS2[StreamResampler]
    end
    RS1 -- You blocks --> LM[LiveMeeting.feed]
    RS2 -- Them blocks --> LM
    LM --> SEG1[Segmenter You]
    LM --> SEG2[Segmenter Them]
    SEG1 & SEG2 -- utterances --> Q[(job queue)]
    Q --> W[ASR worker thread<br/>tinyasr, one at a time]
    W -- meeting-segment --> UI[Meetings tab]
    W --> M[Meeting<br/>time-ordered]
    M -- on stop --> S[MeetingStore.save<br/>md · srt · vtt · json]
    S --> R[Retention sweep]
```

# Session states

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Recording: Start
    Recording --> Recording: pause, resume, mute, unmute
    Recording --> Saving: Stop, or Quit Kaapi
    Saving --> Idle: files written
```

# Rules that keep it safe

- **Never lose a meeting.** Quitting Kaapi stops and saves the meeting first.
- **Pause stops time.** While paused, blocks are dropped and the timeline doesn't advance.
- **Mute keeps time.** A muted mic is fed as silence so You and Them stay aligned.
- **One transcription at a time.** The worker shares the dictation engine, so a dictation during a meeting simply waits its turn.
- **Retention only touches Kaapi's folders**, identified by `meeting.json`.

# Tested

| Test | What it proves |
|---|---|
| `meeting::tests` (unit) | Pause detection and timestamps, noise and click rejection, long monologue splitting, ordering across tracks, mute, Markdown/SRT/VTT output, save/list/delete/expire |
| `audio::tests::stream_resampler_matches_one_shot` | Live resampling equals whole-file resampling |
| `e2e::meeting_two_tracks_real_kannada_speech` | Real Kannada speech on both tracks, fed live in 100 ms blocks, comes back word for word in the right order and is saved |
| `tests/ui` meetings section | Tab, controls, meters, live lines, saved view, retention, delete, errors |
