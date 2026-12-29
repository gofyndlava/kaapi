---
type: Playbook
title: Troubleshooting
description: Symptom-first fixes for the problems people actually hit, from no paste to no sound.
tags: [help, troubleshooting, users]
status: stable
x-kaapi-audience: users
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

Find your symptom, try the fixes in order, and stop when it works. Still stuck? [Open an issue](https://github.com/imlava/kaapi/issues/new/choose) with your OS, Kaapi version and the last lines of the [log file](../start/settings-and-shortcuts.md#where-kaapi-keeps-things).

```mermaid
flowchart TD
    S{What happens when<br/>you use the shortcut?}
    S -- Nothing at all --> N[Shortcut not reaching Kaapi]
    S -- "Bar shows, but no text anywhere" --> H[Kaapi hears nothing]
    S -- "Text in Kaapi history,<br/>not in my app" --> P[Paste is blocked]
    S -- "Text appears, but wrong words" --> W[Recognition quality]
    N --> N1[See: The shortcut does nothing]
    H --> H1[See: Kaapi hears nothing]
    P --> P1[See: Text appears in Kaapi but not in my app]
    W --> W1[See: The words come out wrong]
```

# The shortcut does nothing

Kaapi watches the keyboard with an event tap, like Hex and Handy. macOS only lets it see your keys when it has:

1. **Accessibility** (System Settings › Privacy & Security › Accessibility), and on **macOS 27.3 and later** also the keystroke switch under **Privacy & Security › System & App Protection Override**. Kaapi only appears in that list after it asks, so press **Allow…** in Kaapi first.
2. **Input Monitoring** (Privacy & Security › Input Monitoring).

Then check:

- **Is the new Kaapi the one running?** Quit Kaapi from the menu bar before opening a newly installed copy; otherwise the old one keeps running.
- **Switches that look on but don't work.** A rebuilt or re-signed Kaapi can leave entries that belong to the old copy. In Kaapi, **General › Reset…** (or `tccutil reset Accessibility app.kaapi.voice`, then `PostEvent` and `ListenEvent`), then allow again.
- **The log.** `~/Library/Logs/app.kaapi.voice/Kaapi.log` shows a `macOS permissions:` line at start, and `keyboard listener: key presses are arriving` once macOS delivers keys. If that second line never appears, a permission is still missing.
- **Secure Input.** While a password field or a terminal with *Secure Keyboard Entry* is focused, macOS hides keys from every app.
- **Linux:** see the Linux hint in General (keyboard access needs the `input` group or the .deb / .rpm rule).

# Kaapi hears nothing

1. **Microphone permission.**
   - macOS: System Settings → Privacy & Security → Microphone → Kaapi on.
   - Windows: Settings → Privacy & security → Microphone → *Let desktop apps access your microphone* on.
2. **Right input device.** Kaapi uses the system's default microphone. Pick the one you want in your system sound settings, then try again.
3. **Muted or too far away?** The level bars in the overlay move when you talk. Flat bars mean no audio is arriving.

# Text appears in Kaapi but not in my app

Kaapi wrote the text and put it on your clipboard, but couldn't press paste for you. You can always paste it yourself with ⌘V or Ctrl+V right away.

**On macOS** this is almost always Accessibility:

1. System Settings → Privacy & Security → **Accessibility**.
2. Select Kaapi and remove it with the **–** button.
3. Add it again with **+** (Applications → Kaapi) and switch it on.
4. **Quit and reopen Kaapi.**

This often happens after installing a new version of an unsigned build. [Why that happens](permissions-macos.md).

**Elsewhere:** check **Paste at the cursor** is on in Kaapi's settings, and that the target window still had focus when you let go of the keys.

# The words come out wrong

- **Check the language.** Kaapi recognises only the language selected in settings.
- **Speak in one language.** Mixed English and Kannada/Telugu/Tamil sentences aren't handled well yet.
- **Reduce noise.** Fans, traffic and music hurt. A headset mic helps a lot.
- **Report it.** Use the [wrong words report](https://github.com/imlava/kaapi/issues/new?template=wrong-words.yml): what you said and what came out. These reports are the most useful thing you can send.

# A language download fails

The download comes from Hugging Face. Check your connection, then click **Download** again; a half-finished file is thrown away and started fresh. Corporate networks sometimes block `huggingface.co`.

# macOS: "Kaapi can't be opened"

Control-click Kaapi in Applications → **Open** → **Open**. Only needed the first time. Details in [install on macOS](../start/install-macos.md).

# Windows: "Windows protected your PC"

Choose **More info** → **Run anyway**. The installer isn't code signed yet.
