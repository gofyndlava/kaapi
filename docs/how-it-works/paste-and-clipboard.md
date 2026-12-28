---
type: Component
title: Paste and clipboard
description: How Kaapi types into other apps by borrowing the clipboard for a moment, per platform.
tags: [paste, clipboard, platforms, contributors]
status: stable
x-kaapi-audience: contributors
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# Why the clipboard

Typing a long Kannada sentence key by key is slow and breaks on conjuncts. Pasting is instant and keeps every character exactly as tinyasr wrote it. So Kaapi borrows the clipboard for under a second.

```mermaid
sequenceDiagram
    participant K as Kaapi
    participant C as Clipboard
    participant A as Target app
    K->>C: read and remember current contents
    K->>C: write dictated text
    K->>A: press paste keys
    A->>C: read text
    Note over K: wait 900 ms
    K->>C: put the old contents back
```

# Per platform

| Platform | Paste keys | Extra permission | Known limits |
|---|---|---|---|
| macOS | ⌘ + V (virtual key 9) | Accessibility | Grants reset on unsigned updates. See [permissions on macOS](../help/permissions-macos.md) |
| Windows | Ctrl + V (VK 0x56) | None | Apps running as administrator ignore paste from a normal app |
| Linux X11 | Ctrl + V | None | Works through XTest |
| Linux Wayland | Not possible | — | Kaapi copies only; you paste |

Paste runs on the app's main thread, because macOS requires synthetic key events to come from it.

# When Kaapi copies instead of pasting

- **Paste at the cursor** is off in settings.
- macOS Accessibility isn't granted.
- Sending the key press failed.

In every case the text is on the clipboard and in history, and the overlay tells you.
