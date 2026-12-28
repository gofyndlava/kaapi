---
type: Guide
title: Install on Linux
description: Pick AppImage, .deb or .rpm, and know the Wayland limits.
tags: [install, linux, users]
status: stable
x-kaapi-audience: users
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# Pick a package

| Package | Best for | Install |
|---|---|---|
| `.AppImage` | Any distribution, no install | `chmod +x Kaapi_*.AppImage && ./Kaapi_*.AppImage` |
| `.deb` | Ubuntu, Debian, Mint, Pop!_OS | `sudo apt install ./Kaapi_*_amd64.deb` |
| `.rpm` | Fedora, openSUSE | `sudo dnf install ./Kaapi-*.x86_64.rpm` |

All are 64 bit x86. Download them from the [website](https://gofyndlava.github.io/kaapi/#download).

# X11 or Wayland?

Run `echo $XDG_SESSION_TYPE`.

- **x11**: everything works, including the global shortcut and automatic paste.
- **wayland**: Wayland doesn't let apps grab global shortcuts or type into other windows. Use the tray icon's **Start / stop dictation**, or bind a key in your desktop's keyboard settings to the same action. The text is copied, so you paste it with Ctrl+V.

# Then

Follow [your first dictation](first-dictation.md). If the mic isn't picked up, check that PipeWire or PulseAudio shows Kaapi as a recording client.

# Uninstall

Remove the package (or delete the AppImage). Data lives in `~/.local/share/app.kaapi.voice`.
