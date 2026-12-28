---
type: Explanation
title: Why macOS asks for permissions, and why it sometimes forgets
description: How macOS ties Microphone and Accessibility to an app's signature, and what that means for unsigned builds.
tags: [macos, permissions, signing]
status: stable
x-kaapi-audience: everyone
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
sources:
  - id: voiceink-building
    resource: https://github.com/Beingpax/VoiceInk/blob/main/BUILDING.md
    title: VoiceInk build notes on ad-hoc signing and permissions
---

# The two permissions

- **Microphone** so Kaapi can hear you.
- **Accessibility** so Kaapi can press ⌘V in the app you're typing in. Without it Kaapi still copies the text; you paste it.
- **Screen Recording**, only if you use [Meetings](../start/meetings.md). macOS files *hearing the computer's sound* under this permission. Kaapi asks for audio only and never captures your screen.

Kaapi never asks for Full Disk Access or Input Monitoring.

# Why macOS sometimes "forgets"

macOS remembers your choices per app **signature**, not per app name. A signature is a fingerprint the app carries.

```mermaid
flowchart LR
    subgraph Signed["Signed with a stable certificate"]
        A1[Kaapi 0.1] -- same identity --> A2[Kaapi 0.2]
        A2 --> OK[✅ Permissions carry over]
    end
    subgraph Unsigned["Ad-hoc signed (early preview)"]
        B1[Kaapi 0.1<br/>fingerprint A] -- new fingerprint --> B2[Kaapi 0.2<br/>fingerprint B]
        B2 --> STALE[⚠️ Old grant points at A<br/>paste silently fails]
    end
```

Early preview builds are ad-hoc signed, so each new version has a new fingerprint. The Accessibility switch can still *look* on while it actually belongs to the old version. Kaapi notices it can't paste and copies the text instead.

**Fix:** remove Kaapi from the Accessibility list, add it again, restart Kaapi. See [troubleshooting](troubleshooting.md#text-appears-in-kaapi-but-not-in-my-app).

Other open source dictation apps hit the same wall; VoiceInk's build notes warn that ad-hoc builds may need permissions again after rebuilding.[^voiceink-building]

# The permanent fix

A Developer ID signature and Apple notarization give every release the same identity, so permissions survive updates and the first-launch warning disappears. That's on the [roadmap](../project/roadmap.md); the mechanics are in [code signing](../build/code-signing.md) and the reasoning in [decision 0003](../project/decisions/0003-stable-signing.md).

[^voiceink-building]: VoiceInk build notes on ad-hoc signing and permissions
