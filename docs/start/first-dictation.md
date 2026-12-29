---
type: Guide
title: Your first dictation
description: Two minutes from a fresh install to your first Kannada, Telugu or Tamil sentence in a real app.
tags: [getting-started, users]
status: stable
x-kaapi-audience: users
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# 1. Pick your language

Open Kaapi from its icon in the menu bar (macOS) or system tray (Windows, Linux) → **Open Kaapi**. Under **Language**, choose yours. Kannada, Telugu, Tamil and Malayalam are already installed; for the others, download their pack once under **Language models** (about 30 MB).

# 2. Put your cursor somewhere

Click into any text box: a WhatsApp Web chat, a Gmail draft, a Google Doc, Notes. Kaapi types wherever the cursor is.

# 3. Hold, talk, let go

Hold **⌥ Option** on a Mac (**Ctrl + Space** on Windows and Linux), speak a sentence at a normal pace, then let go. To talk longer without holding a key, double-tap the shortcut, speak, and press it once more to finish. **Esc** throws a recording away.

- While you speak, a small bar at the bottom of the screen shows your language, like **ಕನ್ನಡ · Kannada**, with level bars that move with your voice.
- When you let go it says **Transcribing…**, then shows the text as it lands at your cursor.
- Your clipboard is put back to whatever it held before.

Prefer not to hold keys? **Tap** the shortcut once to start and tap again to stop. Both work in the default mode, *Tap to toggle, or hold to talk*; see [settings and shortcuts](settings-and-shortcuts.md).

```mermaid
sequenceDiagram
    actor You
    participant K as Kaapi
    participant App as Your app
    You->>K: hold Option
    K-->>You: overlay "ಕನ್ನಡ · Kannada"
    You->>K: speak, then let go
    K->>K: turn speech into text (on your computer)
    K->>App: paste at the cursor
    K-->>You: clipboard restored
```

# Tips for clean results

- **Quiet room, normal voice.** You don't need to speak slowly.
- **One language per recording.** Switch languages between recordings, not mid-sentence.
- **Short to medium sentences** come out best. Kaapi keeps the first five minutes of a recording.
- **Read it before you send.** Names and English words are where mistakes happen.
- **Changed your mind?** Tray menu → **Cancel recording** throws the recording away.

# What the overlay tells you

| Message | Meaning |
|---|---|
| ಕನ್ನಡ · Kannada | Listening, in that language |
| Transcribing… | Turning your speech into text |
| *your text* | Pasted at the cursor |
| Copied — paste with ⌘V / Ctrl+V | Couldn't paste for you; the text is on the clipboard |
| Didn't catch that | Heard no speech |
| Too short | Let go too quickly; hold a little longer |
| Download the … model first | That language's pack isn't installed yet |
| Microphone permission needed | Allow the microphone, see your install guide |
| Cancelled | You chose **Cancel recording** |

Something off? See [troubleshooting](../help/troubleshooting.md).
