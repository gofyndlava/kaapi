# Changelog

Everything that changes for people using Kaapi, newest first. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions: [SemVer](https://semver.org).

## [Unreleased]

### Added
- **Kaapi notices calls, like Hex.** When Zoom, Teams, a Slack huddle, Google Meet (in any browser) or another call starts using the microphone, a card offers to record it; the recording stops and saves when the call ends. Choose *Ask me*, *Record automatically* or *Do nothing*, and *Never for this app*. macOS 14.2+ and Linux (PipeWire); Windows later.
- English and Hindi, which come with the installer, are ready the first time you pick them (unpacked locally, no download).
- `scripts/doctor-macos.sh`: a report of signing, installed copies and permissions; `--reset` clears stale permission entries.

### Fixed
- macOS 27.3: Kaapi asks for, and checks, the separate keystroke permission (System & App Protection Override) that the shortcut and pasting need, and Input Monitoring; each missing switch is listed on its own. Local builds are always signed with the same identity, so permissions survive rebuilds.
- **A new settings window, laid out like Hex.** A sidebar with General, History, Meetings, Vocabulary, Languages, Shortcuts and About; search every setting with ⌘K (Ctrl+K); light and dark; a first-run tour (language, permissions, a practice dictation).
- **History you can manage.** Search, open a dictation, copy it, edit it (the first version is kept), delete it, or clear all. Choose how long dictations are kept (1, 7 or 30 days, or forever; 7 days by default, as in Hex).
- **Vocabulary.** Names and terms Kaapi should spell your way, with the ways they get misheard. Kaapi biases recognition toward them (tinyasr's context biasing) and fixes the mishearings. Saved as you type.
- **Paste last dictation** with ⌥⇧V (Ctrl+Alt+V on Windows and Linux), changeable, and from the menu bar.
- **Dictation sounds** when recording starts and stops, with three sets and a volume.
- **Microphone choice**, and *Use the computer's microphone instead of Bluetooth* so AirPods don't drop to call quality.
- **Recording indicator** at the top or bottom of the screen, or off. **Show in Dock** on macOS.
- **Meetings**: search, rename (double-click the title), two-step delete, a live entry while recording, settings on their own page.
- **Languages**: download, choose and remove language packs in one place.
- **English and Hindi (with Marathi and Urdu) now come with the installer**, alongside Kannada, Telugu, Tamil and Malayalam.

### Changed
- **Shortcuts work like Hex.** Hold **⌥ Option** on a Mac (**Ctrl+Space** on Windows and Linux), speak, let go. Double-tap to keep recording hands-free and press once more to finish. **Esc** throws a recording away. A single quick tap does nothing, and typing ⌥E while holding Option is treated as typing, not dictation. If you never changed the old Ctrl+Shift+Space, Kaapi switches you to the new default once.
- Any shortcut can be recorded, including a modifier on its own (⌥, Right ⌥, fn, Right ⌘): press **Change…** and press the keys. It uses a real keyboard listener (handy-keys, from Handy) instead of the system's global-shortcut API, which cannot see modifiers on their own. On macOS it uses the Accessibility permission Kaapi already asks for.
- Linux: the .deb and .rpm install a udev rule so the shortcut works on Wayland as well as X11.

### Fixed
- **Text not appearing after dictation.** Transcription often finishes before you let go of the shortcut; Kaapi pressed ⌘V while your Ctrl / Shift / Option were still down, which apps don't treat as paste. It now waits for them to be released, holds ⌘ a little longer, and finds the paste key in your current keyboard layout (from Handy).
- Stray `'.` at the end of some sentences (`ಇದು.'.` → `ಇದು.`).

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
