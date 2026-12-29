# Changelog

Everything that changes for people using Kaapi, newest first. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions: [SemVer](https://semver.org).

## [Unreleased]

## [0.2.0] - 2026-12-28

First public release.

### Added
- **Meetings.** Record a call or an in-person conversation without a bot. Your microphone is transcribed as *You* and the call audio as *Them*, live, in any of the 13 languages. Pause, mute your mic, and save as Markdown, SRT and VTT in `Documents/Kaapi Meetings`. Choose how long meetings are kept.
- Tray menu item **Start / stop meeting**.
- Documentation rebuilt as an Open Knowledge Format bundle in `docs/`, with diagrams.
- Website: a Meetings section with a playable sample standup in Kannada, Telugu, Tamil, Malayalam and Hindi, showing the live You / Them transcript and the saved `meeting.md` and `.srt` files.

### Changed
- **Lighter in the background.** The speech model is no longer loaded at startup. It loads when you press the shortcut (0.2–0.3 s, while you are still talking) and is freed after 2 minutes without use, so Kaapi waiting in the menu bar no longer holds the model's 55 MB or more.
- Memory used by a transcription is handed back to the system straight away (measured: 114 MB → 75 MB after an 11 s clip).
- Microphone audio is kept at 16 kHz mono while recording: a 5-minute clip now needs at most 19 MB instead of 115 MB.
- Audio resampling is 17 times faster.
- The settings window is created when you open it and freed when you close it.
- macOS 13 Ventura or newer is now required (call audio uses ScreenCaptureKit).
- One Mac download for both Apple chip and Intel (`Kaapi_0.2.0_universal.dmg`) instead of two.
- Releases are built into a draft first and published only after the installers have been tested.

## [0.1.0] - 2026-12-28

First early preview. Never published: its Mac builds could not get a build machine.

### Added
- Dictation in Kannada, Telugu, Tamil, Malayalam, Hindi, Marathi, Urdu, Bengali, Gujarati, Punjabi, Odia, Assamese and English, fully offline.
- Hold or tap `Ctrl+Shift+Space` (changeable); text is pasted at the cursor and your clipboard restored.
- Getting-ready checklist for macOS Microphone and Accessibility permissions.
- Installers for macOS (Apple chip and Intel), Windows and Linux.
- Download website at https://imlava.github.io/kaapi.

[Unreleased]: https://github.com/imlava/kaapi/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/imlava/kaapi/releases/tag/v0.2.0
[0.1.0]: https://github.com/imlava/kaapi/releases/tag/v0.1.0
