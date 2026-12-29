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

The window has a sidebar like Hex's: **General**, **History**, **Meetings**, **Vocabulary**, **Languages**, **Shortcuts** and **About**. Press **⌘K** (Ctrl+K) to search every setting.

## General

| Setting | Default | What it does |
|---|---|---|
| Dictation shortcut | **⌥ Option** (Mac), **Ctrl+Space** (Windows, Linux) | Click **Change…** and press what you want: a modifier on its own (⌥, Right ⌥, fn, Right ⌘), modifiers together (⌃⇧), or modifiers plus a key (⌃Space). Esc cancels. Same defaults as Hex. |
| Shortcut mode | Hold, double-tap to lock | See the table below. |
| Paste last dictation | **⌥⇧V** (Mac), **Ctrl+Alt+V** | Puts your most recent dictation at the cursor again. Also in the menu bar. |
| Dictation language | Kannada | The language your next recording is understood in. |
| Vocabulary | none | Opens the Vocabulary pane. |
| Microphone | System default | What Kaapi records with. |
| Use the computer's microphone instead of Bluetooth | On | A Bluetooth mic switches headphones like AirPods to low-quality call audio. |
| Dictation sounds | Soft, 50 % | Played when recording starts and stops. Soft, Pop, Click or Off. |
| Paste at the cursor | On | Off: Kaapi only copies the text and you paste it. |
| Recording indicator | Top | The pill that shows Kaapi is listening: top or bottom of the screen, or off. |
| Open Kaapi at login | Off | |
| Show in Dock (macOS) | On | Kaapi always stays in the menu bar. Takes effect when Kaapi restarts. |

## History

Every dictation, newest first, kept for 7 days by default (**Keep** menu: 1, 7 or 30 days, or forever). Search it, open one to **Copy**, **Edit** (the first version is kept underneath) or **Delete**, or **Clear all history**. Deleting asks first.

## Vocabulary

One row per term: **Spell as** (how it should be written) and **Misheard as** (ways it comes out wrong, separated by commas). Kaapi biases recognition toward the terms while it listens, then replaces any whole-word mishearing with the term. Changes save when you stop typing.

## Languages

Kannada, Telugu, Tamil, Malayalam, Hindi, Marathi, Urdu and English come with Kaapi. Other languages download once (about 30 to 37 MB) and can be removed again to free space. Click a language to dictate in it.

# Shortcut modes

| Mode | Start | Stop | Good for |
|---|---|---|---|
| **Hold, double-tap to lock** (default, as in Hex) | Hold, or double-tap for hands-free | Let go; or after a double-tap, press once more | Most people |
| **Tap to start and stop** | Press | Press again | Long dictation, accessibility |
| **Hold only** | Press | Release | Short bursts, walkie-talkie style |

In every mode **Esc** throws the recording away. With a modifier on its own as the shortcut, pressing another key while holding it (⌥E types é) also throws it away: you were typing, not dictating. A single quick tap does nothing.

```mermaid
flowchart LR
    P[Shortcut pressed] --> R[Recording starts]
    R --> Q{Released after<br/>more than 0.3 s?}
    Q -- yes --> S[Stop and type]
    Q -- no --> T{Pressed again<br/>within 0.4 s?}
    T -- yes --> L[Hands-free: keep recording<br/>until the next press]
    T -- no --> X[Nothing happens]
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
