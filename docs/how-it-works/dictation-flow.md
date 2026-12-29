---
type: Process
title: Dictation flow
description: What happens from the moment you press the shortcut to the moment text appears, including every failure path.
tags: [architecture, flow, contributors]
status: stable
x-kaapi-audience: contributors
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# States

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Listening: shortcut or tray Start
    Listening --> Idle: Cancel recording
    Listening --> Transcribing: released after a hold, or pressed again
    Transcribing --> Pasting: text not empty
    Listening --> Idle: too short
    Transcribing --> Idle: nothing recognised
    Pasting --> Idle: pasted
    Pasting --> CopiedOnly: cannot paste, text copied
    CopiedOnly --> Idle: user pastes manually
```

# Step by step

```mermaid
sequenceDiagram
    autonumber
    actor U as You
    participant HK as Shortcut
    participant D as Dictation
    participant R as Recorder
    participant E as Engine (tinyasr)
    participant P as Paste
    participant A as Target app

    U->>HK: hold Option (Ctrl+Space on Windows / Linux)
    HK->>D: on_press
    D->>R: start(level callback)
    D->>E: load model in the background (0.2–0.3 s, while you talk)
    D-->>U: overlay "ಕನ್ನಡ · Kannada"
    loop ~20 times a second
        R-->>D: level 0..1 → overlay bars
    end
    U->>HK: release (held > 0.45 s)
    HK->>D: on_release → stop
    D->>R: stop
    R-->>D: mono PCM, 16 kHz
    D-->>U: overlay "Transcribing…"
    D->>E: transcribe(pcm, kn)
    Note over E: ~0.2 s for 5 s of speech,<br/>model freed after 2 min idle
    E-->>D: "ನಾಳೆ ಬೆಳಿಗ್ಗೆ ..."
    D->>D: save to history
    D->>P: paste(text)
    P->>P: remember clipboard, write text
    P->>A: ⌘V / Ctrl+V
    P->>P: after 900 ms, restore old clipboard
    D-->>U: overlay shows the text, then hides
```

# Failure paths, and what the user sees

| What failed | Detected by | What Kaapi does | Overlay says |
|---|---|---|---|
| Shortcut taken by another app | `apply_shortcut` | Keeps running; tray still works | Nothing. Settings shows *Cannot use "…". Pick another shortcut.* |
| Still busy with the last clip | busy flag | Ignores the press | Still transcribing the last clip… |
| Language pack missing | `ModelStore` lookup | Doesn't record | Download the Kannada model first |
| No microphone permission | permission check | Doesn't record | Microphone permission needed |
| Released almost instantly | sample count | Drops the clip | Too short |
| Recognised nothing | empty transcript | Doesn't paste | Didn't catch that |
| No Accessibility (macOS) or paste failed | AX check / enigo error | Copies only | Copied — paste with ⌘V / Ctrl+V |
| User cancelled | tray **Cancel recording** | Throws the clip away | Cancelled |

# Guarantees

1. **Words are never lost.** History is written before paste is attempted.
2. **The clipboard is restored**, unless you copy something else within the 900 ms window.
3. **One recording at a time.** A press while transcribing is ignored, and key auto-repeat never starts a second recording.
