---
type: Roadmap
title: Roadmap
description: What's shipped, what's being built, and what comes next for Kaapi, in order.
tags: [roadmap, project]
status: stable
x-kaapi-audience: everyone
generated: { by: claude/opus-5.5, at: 2026-12-28T18:00:00Z }
stale_after: 2027-03-31T00:00:00Z
---

```mermaid
timeline
    title Kaapi
    0.1 · Dictation : 13 languages offline : macOS, Windows, Linux installers : download site
    0.2 · Meetings, record : You and Them tracks, no bot : live transcript in 13 languages : Markdown, SRT, VTT, retention
    0.3 · Meetings, notes : on-device summary and action items : templates, search, call detection : MCP server for AI tools
    0.4 · All of India : IndicConformer, all 22 scheduled languages : speaker labels : chat across meetings
```

# Now

| Item | Status |
|---|---|
| Dictation in 13 languages, three platforms | ✅ shipped in 0.1 |
| Meetings: two-track recording, live transcript, files, retention | 🛠️ built, in testing |
| Signed and notarized macOS builds | ⏳ needs an Apple Developer account. See [code signing](../build/code-signing.md) |

# Next

| Item | Why |
|---|---|
| On-device AI notes for meetings | Summaries, decisions and action items without sending anything away |
| Bring your own API key (optional) | Better notes on small laptops, for people who choose it |
| IndicConformer engine | The 10 scheduled languages tinyasr doesn't cover yet |
| Code-mixed speech | Kannada, Telugu or Tamil with English words is how many people really talk |
| Roman-script output (Tanglish, Kanglish) | Many people type their language in English letters |
| Modifier-only shortcut (Right ⌘, Fn) | One-key dictation, as in Hex and Handy |
| Auto-update | So fixes reach people without a reinstall |

# Later

Mobile apps, calendar-aware meeting briefs, Wayland-native shortcuts and paste.

The detailed comparison with Granola and Hex Meetings is in the [meetings plan](meetings-and-languages-plan.md). Ideas and votes are welcome in [GitHub issues](https://github.com/gofyndlava/kaapi/issues).
