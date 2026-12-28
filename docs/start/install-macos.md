---
type: Guide
title: Install on macOS
description: Download the right .dmg, open Kaapi for the first time, and grant Microphone and Accessibility.
tags: [install, macos, users]
status: stable
x-kaapi-audience: users
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# Before you start

- macOS 13 Ventura or newer.
- About 150 MB of free space.
- Know your chip: Apple menu → **About This Mac**. "Apple M1/M2/M3/M4/M5" means Apple chip; "Intel" means Intel.

# Steps

1. **Download** from the [website](https://gofyndlava.github.io/kaapi/#download). It picks the right file for you:
   - Apple chip → `Kaapi_x.y.z_aarch64.dmg`
   - Intel → `Kaapi_x.y.z_x64.dmg`
2. **Open the .dmg** and drag **Kaapi** onto **Applications**.
3. **First launch.** Because the early preview isn't notarized by Apple yet, double-clicking shows *"Kaapi can't be opened"*. Instead:
   - In Applications, hold **Control** and click Kaapi → **Open** → **Open**.
   - You only do this once.
4. **Grant two permissions.** Kaapi opens a *Getting ready* checklist:

| Permission | Why Kaapi needs it | Where |
|---|---|---|
| Microphone | To hear you | System Settings → Privacy & Security → Microphone |
| Accessibility | To press ⌘V for you so text lands at your cursor | System Settings → Privacy & Security → Accessibility |

   After switching Accessibility on, **quit and reopen Kaapi** once. macOS only applies it on restart.

5. **Try it.** Follow [your first dictation](first-dictation.md).

```mermaid
flowchart TD
    D[Download .dmg] --> M[Drag to Applications]
    M --> O{Double-click opens?}
    O -- "No: can't be opened" --> R[Control-click → Open → Open]
    O -- Yes --> P
    R --> P[Grant Microphone]
    P --> A[Grant Accessibility]
    A --> Q[Quit and reopen Kaapi]
    Q --> T[✅ Ready: press Ctrl Shift Space]
```

# If something goes wrong

- Text shows up in Kaapi's history but not in your app → [Accessibility got out of sync](../help/troubleshooting.md#text-appears-in-kaapi-but-not-in-my-app).
- No sound is picked up → [microphone checks](../help/troubleshooting.md#kaapi-hears-nothing).
- Why macOS asks again after an update → [permissions on macOS](../help/permissions-macos.md).

# Uninstall

Drag Kaapi from Applications to the Bin. To remove settings, history and downloaded languages too, delete `~/Library/Application Support/app.kaapi.voice`.
