# Changelog

Everything that changes for people using Kaapi, newest first. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions: [SemVer](https://semver.org).

## [Unreleased]

### Added
- **Meetings.** Record a call or an in-person conversation without a bot. Your microphone is transcribed as *You* and the call audio as *Them*, live, in any of the 13 languages. Pause, mute your mic, and save as Markdown, SRT and VTT in `Documents/Kaapi Meetings`. Choose how long meetings are kept.
- Tray menu item **Start / stop meeting**.
- Documentation rebuilt as an Open Knowledge Format bundle in `docs/`, with diagrams.
- Website: a Meetings section with a playable sample standup in Kannada, Telugu, Tamil, Malayalam and Hindi, showing the live You / Them transcript and the saved `meeting.md` and `.srt` files.

### Changed
- macOS 13 Ventura or newer is now required (call audio uses ScreenCaptureKit).

## [0.1.0] - 2026-12-28

First early preview.

### Added
- Dictation in Kannada, Telugu, Tamil, Malayalam, Hindi, Marathi, Urdu, Bengali, Gujarati, Punjabi, Odia, Assamese and English, fully offline.
- Hold or tap `Ctrl+Shift+Space` (changeable); text is pasted at the cursor and your clipboard restored.
- Getting-ready checklist for macOS Microphone and Accessibility permissions.
- Installers for macOS (Apple chip and Intel), Windows and Linux.
- Download website at https://gofyndlava.github.io/kaapi.

[Unreleased]: https://github.com/gofyndlava/kaapi/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/gofyndlava/kaapi/releases/tag/v0.1.0
