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

# Steps

1. **Download** `Kaapi_x.y.z_universal.dmg` from the [website](https://imlava.github.io/kaapi/#download). The one file works on Macs with an Apple chip and with Intel.
2. **Open the .dmg** and drag **Kaapi** onto **Applications**.
3. **First launch.** Because Kaapi isn't notarized by Apple yet, double-clicking shows *"Kaapi can't be opened"*. Instead:
   - In Applications, hold **Control** and click Kaapi → **Open** → **Open**.
   - You only do this once.
4. **Grant two permissions.** Kaapi opens a *Getting ready* checklist:

| Permission | Why Kaapi needs it | Where |
|---|---|---|
| Microphone | To hear you | System Settings → Privacy & Security → Microphone |
| Accessibility | To see your shortcut and press ⌘V for you | System Settings → Privacy & Security → Accessibility |
| Keystrokes (macOS 27.3 and later) | Without it the shortcut and pasting silently do nothing | System Settings → Privacy & Security → **System & App Protection Override** → click ⓘ next to Kaapi → turn it on |
| Input Monitoring | To see your shortcut in every app | System Settings → Privacy & Security → Input Monitoring |

   Kaapi's **General** page lists only the switches that are still off, with a button for each. Kaapi appears in the System & App Protection Override list only after it has asked, so press **Open…** in Kaapi first.

   **More than one Kaapi in a list** (for example "Kaapi · 5 apps"): each differently signed copy counts as a new app, and a switch can belong to an old one. Press **Reset…** in Kaapi (or run `bash scripts/doctor-macos.sh --reset`), then allow each permission again for the copy you have open. Builds made with `scripts/build-local.sh` are always signed with the same identity, so this happens once.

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
    Q --> T[✅ Ready: hold Option and speak]
```

# If something goes wrong

- Text shows up in Kaapi's history but not in your app → [Accessibility got out of sync](../help/troubleshooting.md#text-appears-in-kaapi-but-not-in-my-app).
- No sound is picked up → [microphone checks](../help/troubleshooting.md#kaapi-hears-nothing).
- Why macOS asks again after an update → [permissions on macOS](../help/permissions-macos.md).

# Uninstall

Drag Kaapi from Applications to the Bin. To remove settings, history and downloaded languages too, delete `~/Library/Application Support/app.kaapi.voice`.
