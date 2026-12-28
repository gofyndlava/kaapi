---
type: Policy
title: Privacy
description: Kaapi collects nothing; your voice and text stay on your computer.
tags: [privacy, policy]
resource: https://gofyndlava.github.io/kaapi/privacy.html
status: stable
x-kaapi-audience: everyone
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

**Short version: Kaapi doesn't collect anything.** Your voice and your text stay on your computer. The same text is on the [website's privacy page](https://gofyndlava.github.io/kaapi/privacy.html).

# What stays on your computer

| Data | Kept? | Where | You can |
|---|---|---|---|
| Audio from your microphone | Only in memory while recording | Never written to disk, never uploaded | — |
| Text you dictated | Last 200 entries | History file in Kaapi's folder | Clear it in settings |
| Meeting transcripts | Until you delete them, or your *Keep meetings* setting does | `Documents/Kaapi Meetings` | Delete in the app or the folder |
| Meeting audio | Only in memory while recording | Never written to disk, never uploaded | — |
| Settings | Yes | Settings file in Kaapi's folder | Delete the folder |
| Log | Timings and errors only, never your words | Kaapi's log folder | Delete it |

Folder locations: [settings and shortcuts](../start/settings-and-shortcuts.md#where-kaapi-keeps-things).

# When Kaapi uses the network

```mermaid
flowchart LR
    K[Kaapi app] -- "only when you add a language" --> HF[(huggingface.co<br/>model file download)]
    K -. "never" .-> X[(Any Kaapi server<br/>doesn't exist)]
```

- **Adding a language** downloads its model file from Hugging Face, an ordinary file download.
- Nothing else. No account, analytics, crash reporting or update checks.

# The website

No cookies, analytics or tracking scripts. To list the latest downloads, your browser asks GitHub's public API for recent releases. The site is hosted on GitHub Pages, whose own privacy statement covers those requests.

# Check it yourself

The code is public. The network code lives in `crates/kaapi-core/src/models.rs` (behind the `download` feature), and audio never leaves `src-tauri/src/recorder.rs`.
