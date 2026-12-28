---
type: Reference
title: Settings and shortcuts
description: Every option in Kaapi's settings window, its default, and what it does.
tags: [settings, shortcuts, reference, users]
status: stable
x-kaapi-audience: users
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# Settings

| Setting | Default | What it does |
|---|---|---|
| Language | Kannada | The language your next recording is understood in. |
| Shortcut | `Ctrl+Shift+Space` | Click **Change…** and press a new combination. The key combination that starts and stops dictation, system wide. Needs at least one modifier (Ctrl, Alt/Option, Shift, Cmd) plus a key, or a function key on its own. |
| Shortcut mode | Tap to toggle, or hold to talk | See the table below. |
| Paste at the cursor | On | Off means Kaapi only copies the text and you paste it yourself. |
| Show the recording overlay | On | The small bar at the bottom of the screen while recording. |
| Start Kaapi when I log in | Off | Start Kaapi when you sign in. |
| Keep meetings | Never delete | How long meeting transcripts are kept before Kaapi removes them. See [Record a meeting](meetings.md). |
| History | Last 200 | Recent dictations, kept on your computer. Copy any of them again, or **Clear** them all. |

# Shortcut modes

| Mode | Start | Stop | Good for |
|---|---|---|---|
| **Tap to toggle, or hold to talk** (default) | Press | Release if you held it for more than 0.45 s, otherwise press again | Most people |
| **Tap to start, tap to stop** | Press | Press again | Long dictation, accessibility |
| **Hold to talk** | Press | Release | Short bursts, walkie-talkie style |

```mermaid
flowchart LR
    P[Shortcut pressed] --> R[Recording starts]
    R --> Q{Released after<br/>more than 0.45 s?}
    Q -- yes --> S[Stop and type<br/>hold style]
    Q -- no --> W[Keep recording until<br/>the next press<br/>tap style]
```

# Tray and menu bar

| Item | What it does |
|---|---|
| Open Kaapi | Shows the settings window |
| Start / stop dictation | Same as the shortcut. Handy on Wayland. |
| Cancel recording | Throws away the current recording without typing anything |
| Start / stop meeting | Starts a meeting recording, or stops and saves the current one |
| Quit Kaapi | Stops Kaapi completely |

Closing the settings window doesn't quit Kaapi; it keeps listening for the shortcut in the background.

# Where Kaapi keeps things

| | macOS | Windows | Linux |
|---|---|---|---|
| Settings and history | `~/Library/Application Support/app.kaapi.voice` | `%APPDATA%\app.kaapi.voice` | `~/.local/share/app.kaapi.voice` |
| Downloaded languages | `…/app.kaapi.voice/models` | same folder | same folder |
| Log file | `~/Library/Logs/app.kaapi.voice` | `%LOCALAPPDATA%\app.kaapi.voice\logs` | `~/.local/share/app.kaapi.voice/logs` |

The log records timings and errors, never what you said. See [privacy](../help/privacy.md).
