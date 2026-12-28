# Architecture

- `crates/kaapi-core` — UI-free, testable: language list, model store (download/unpack), ASR engine wrapper around tinyasr, audio resampling, hotkey tap/hold logic, settings/history store.
- `src-tauri` — Tauri v2 shell: cpal recorder (own thread), global shortcut, paste (clipboard → ⌘V/Ctrl+V → restore clipboard; falls back to copy-only), permissions (macOS plugin), tray, non-focusable overlay window, commands.
- `ui/` — static HTML/JS settings window and overlay (no build step).
- Flow: shortcut → `Dictation` state machine → Recorder → `to_mono_16k` → `Engine::transcribe(lang)` → history → paste/copy.
- Models: `ta-te-kn-ml` bundled in installers; other packs downloaded on demand from Hugging Face (`TelegramMessenger/TinyASR`).
