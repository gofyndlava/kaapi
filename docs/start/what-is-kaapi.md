---
type: Overview
title: What Kaapi is
description: A free, offline voice typing app that writes Kannada, Telugu, Tamil and ten more Indian languages into any app.
tags: [overview, users]
resource: https://gofyndlava.github.io/kaapi
status: stable
x-kaapi-audience: everyone
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# In one breath

You hold a shortcut, say what you want to write, let go, and the words appear wherever your cursor is. In your language, in its own script, without the internet.

```mermaid
flowchart LR
    A["🎙️ You speak<br/><i>ನಾಳೆ ಬೆಳಿಗ್ಗೆ ಮೀಟಿಂಗ್ ಇದೆ</i>"] --> B["☕ Kaapi<br/>listens on your computer"]
    B --> C["⌨️ Text appears<br/>in Gmail, WhatsApp Web,<br/>Docs, Notes, VS Code…"]
```

# Who it's for

People who think and talk in an Indian language but write on a laptop. Today that usually means a transliteration tool, a phonetic keyboard you have to learn, or typing on your phone and sending it to yourself. Kaapi replaces all three with your voice.

# What makes it different

| | Kaapi | Typical alternatives |
|---|---|---|
| Works offline | Yes, always | Usually needs internet |
| Where your voice goes | Stays on your computer | Often sent to a server |
| Works in which apps | Any app with a cursor | Often one website or one app |
| Indian scripts | Native script output | Often Latin transliteration |
| Price | Free, open source (GPL v3) | Free with limits, or paid |

# What it can't do yet

- **One language per recording.** Pick the language first; sentences that mix English words into Kannada, Telugu or Tamil aren't handled well yet.
- **Unsigned installers.** macOS and Windows show a warning the first time. [Install guides](install-macos.md) show the one extra click.
- **Wayland shortcuts on Linux.** Use the tray icon there. See [Linux install](install-linux.md).

The full list lives on the [roadmap](../project/roadmap.md).

# Where to go next

- New here? [Install on macOS](install-macos.md), [Windows](install-windows.md) or [Linux](install-linux.md), then do your [first dictation](first-dictation.md).
- Curious how it works? Start with the [architecture](../how-it-works/architecture.md).
- Want to help? Read [build from source](../build/build-from-source.md).
