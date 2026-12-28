---
type: Guide
title: Record a meeting
description: Record a Zoom, Meet, Teams or in-person conversation without a bot, and get a timed transcript in your language.
tags: [meetings, users]
status: draft
x-kaapi-audience: users
generated: { by: claude/opus-5.5, at: 2026-12-28T18:00:00Z }
---

> **New, early preview.** Meetings arrive in the version after 0.1.0. Expect rough edges and tell us what breaks.

# What it does

Kaapi records two things side by side:

| Track | What it is | Labelled |
|---|---|---|
| Your microphone | What you say | **You** |
| Your computer's sound | Everyone else on the call | **Them** |

No bot joins the call and nobody has to admit anything. Speech becomes text on your computer while the call runs, and the finished meeting is saved as plain files you own.

```mermaid
flowchart LR
    Y[🎙️ Your mic] --> K[Kaapi]
    T[🔊 Call audio] --> K
    K --> L[Live transcript<br/>You / Them, timed]
    L --> F[📁 Kaapi Meetings folder<br/>meeting.md · .srt · .vtt]
```

# Before your first meeting

1. **Pick the language** people will speak, on the **Dictation** tab. A meeting is transcribed in one language.
2. **On macOS**, allow **Screen Recording** when asked (System Settings → Privacy & Security → Screen Recording). macOS uses this permission for any app that hears system sound. Kaapi never looks at your screen. Without it, Kaapi records only your microphone.
3. **On Linux**, call audio comes from PipeWire or PulseAudio through `parec`. Most desktops have it; if not, install `pulseaudio-utils`.
4. **Use headphones if you can.** Otherwise your microphone also picks up the other side, and their words may appear twice.

# Record

1. Open Kaapi → **Meetings** tab, or use the tray menu → **Start / stop meeting**.
2. Optionally type a title, then **Start recording**.
3. While it runs you can:
   - **Pause** (nothing is recorded, the clock stops),
   - **Mute my mic** (the call is still recorded),
   - watch lines appear a moment after each person stops talking.
4. **Stop and save.** Kaapi finishes the last sentence and opens the saved meeting.

# What you get

Each meeting is a folder in `Documents/Kaapi Meetings`:

| File | Use it for |
|---|---|
| `meeting.md` | Reading, sharing, pasting into notes. Has a small header with title, date, language and length. |
| `meeting.srt`, `meeting.vtt` | Subtitles for a video recording of the same call |
| `meeting.json` | Kaapi's own copy, used for the list in the app |

Audio is never saved.

# Keeping and deleting

Under **Keep meetings** choose *Never*, *After 30 days*, *After 7 days* or *After 24 hours*. Kaapi only ever removes folders it created. **Delete** in the list removes one meeting straight away.

# What's coming

AI notes and summaries on your computer, templates, search, call detection and all 22 scheduled languages. See the [meetings plan](../project/meetings-and-languages-plan.md).
