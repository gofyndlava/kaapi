---
type: Guide
title: Install on Windows
description: Run the installer, get past SmartScreen once, and start dictating.
tags: [install, windows, users]
status: stable
x-kaapi-audience: users
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# Before you start

- Windows 10 or 11, 64 bit.
- About 150 MB of free space.
- A microphone (built-in laptop mics are fine).

# Steps

1. **Download** `Kaapi_x.y.z_x64-setup.exe` from the [website](https://gofyndlava.github.io/kaapi/#download). Computers managed by an IT team can use the `.msi` instead.
2. **Run it.** The early preview isn't code signed yet, so Windows may show *"Windows protected your PC"*. Choose **More info** → **Run anyway**.
3. **Finish the installer.** Kaapi starts and appears in the system tray (bottom right, near the clock; it may be under the ^ arrow).
4. **Allow the microphone** if Windows asks. If it doesn't work later, check Settings → Privacy & security → Microphone → *Let desktop apps access your microphone*.
5. **Try it.** Follow [your first dictation](first-dictation.md).

Windows doesn't need an Accessibility permission: Kaapi can press Ctrl+V for you straight away.

# Uninstall

Settings → Apps → Installed apps → Kaapi → Uninstall. Settings, history and downloaded languages live in `%APPDATA%\app.kaapi.voice`; delete that folder to remove them too.
