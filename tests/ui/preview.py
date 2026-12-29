#!/usr/bin/env python3
"""Render the settings window outside the app, with a mock backend, for visual checks.

    python3 tests/ui/preview.py OUT_DIR [pane ...]

Writes OUT_DIR/kaapi-<pane>.html: the real ui/index.html, style.css, app.js and meetings.js inlined into one
file, with window.__TAURI__ replaced by an in-memory mock holding realistic data. Open the files in any browser.
"""
import json, pathlib, sys, time

ROOT = pathlib.Path(__file__).resolve().parents[2]
UI = ROOT / "ui"
now = int(time.time())

LANGS = [("kn", "Kannada", "ಕನ್ನಡ", "ta-te-kn-ml"), ("te", "Telugu", "తెలుగు", "ta-te-kn-ml"), ("ta", "Tamil", "தமிழ்", "ta-te-kn-ml"),
         ("ml", "Malayalam", "മലയാളം", "ta-te-kn-ml"), ("hi", "Hindi", "हिन्दी", "hi-mr-ur"), ("mr", "Marathi", "मराठी", "hi-mr-ur"),
         ("ur", "Urdu", "اردو", "hi-mr-ur"), ("bn", "Bengali", "বাংলা", "bn"), ("gu", "Gujarati", "ગુજરાતી", "gu-bn-pa-si-or-as"),
         ("pa", "Punjabi", "ਪੰਜਾਬੀ", "gu-bn-pa-si-or-as"), ("or", "Odia", "ଓଡ଼ିଆ", "gu-bn-pa-si-or-as"), ("as", "Assamese", "অসমীয়া", "gu-bn-pa-si-or-as"),
         ("en", "English", "English", "en-es-it-pt")]
STATE = {
    "version": "0.2.0",
    "settings": {"shortcut": "option", "version": 1, "mode": "both", "language": "kn", "auto_paste": True, "overlay": True,
                 "onboarded": True, "launch_at_login": False, "history_limit": 200, "meetings_dir": "", "meeting_retention": "forever",
                 "history_retention": "week", "microphone": "", "prefer_builtin_mic": True, "sounds": "soft", "sound_volume": 0.5,
                 "indicator": "top", "show_in_dock": True, "paste_last_shortcut": "option+shift+v", "call_detection": "ask", "stop_when_call_ends": True, "call_ignore": ["com.google.Chrome"]},
    "languages": [{"code": c, "name": n, "native": v, "pack": p} for c, n, v, p in LANGS],
    "packs": [{"name": "ta-te-kn-ml", "installed": True, "downloading": False, "size_mb": 37, "bundled": True},
              {"name": "hi-mr-ur", "installed": True, "downloading": False, "size_mb": 30, "bundled": True},
              {"name": "bn", "installed": False, "downloading": False, "size_mb": 34, "bundled": False},
              {"name": "gu-bn-pa-si-or-as", "installed": True, "downloading": False, "size_mb": 37, "bundled": False},
              {"name": "en-es-it-pt", "installed": True, "downloading": False, "size_mb": 31, "bundled": True}],
    "permissions": {"platform": "macos", "microphone": True, "accessibility": True, "screen_recording": False},
    "history": [
        {"id": 5, "ts": now - 40, "lang": "kn", "text": "ಇವಾಗ ನಾನು ಕನ್ನಡದಲ್ಲಿ ಮಾತಾಡುತ್ತಿದ್ದೇನೆ, ಇದು ಪರೀಕ್ಷಿಸುತ್ತಿದ್ದೇನೆ.", "secs": 6.2, "pack": "ta-te-kn-ml"},
        {"id": 4, "ts": now - 900, "lang": "ta", "text": "இப்ப தமிழ்ல பேசலாமா.", "secs": 3.1, "pack": "ta-te-kn-ml"},
        {"id": 3, "ts": now - 5400, "lang": "hi", "text": "कल सुबह दस बजे मीटिंग है, सब समय पर आना।", "secs": 4.4, "pack": "hi-mr-ur",
         "original": "कल सुबह दस बजे मीटिंग है सब समय पर आना"},
        {"id": 2, "ts": now - 90000, "lang": "en", "text": "Send the Kaapi build to the team before lunch and ask for feedback on the shortcuts.", "secs": 5.0, "pack": "en-es-it-pt"},
        {"id": 1, "ts": now - 200000, "lang": "te", "text": "రేపు ఉదయం పది గంటలకు మీటింగ్ ఉంది.", "secs": 3.6, "pack": "ta-te-kn-ml"},
    ],
    "shortcut_error": None, "shortcut_display": "⌥", "shortcut_listening": True, "paste_last_display": "⌥⇧V",
    "vocabulary": [{"term": "Kaapi", "misheard": ["coffee", "kapi"]}, {"term": "ಬೆಂಗಳೂರು", "misheard": ["ಬೆಂಗಳೂರ"]}],
    "microphones": ["MacBook Pro Microphone", "AirPods Pro"],
    "data_dir": "/Users/you/Library/Application Support/app.kaapi.voice",
    "meetings_dir": "/Users/you/Documents/Kaapi Meetings",
}
MEETINGS = [
    {"id": "m2", "title": "Weekly standup", "lang": "kn", "started_at": now - 3600, "duration_ms": 754000, "tags": [], "app_version": "0.2.0"},
    {"id": "m1", "title": "Design review with Priya", "lang": "en", "started_at": now - 90000, "duration_ms": 1810000, "tags": [], "app_version": "0.2.0"},
]
FULL = {"meta": MEETINGS[0], "segments": [
    {"track": "you", "start_ms": 1000, "end_ms": 4000, "text": "ಎಲ್ಲರಿಗೂ ನಮಸ್ಕಾರ, ಈ ವಾರದ ಕೆಲಸದ ಬಗ್ಗೆ ಮಾತನಾಡೋಣ."},
    {"track": "them", "start_ms": 5200, "end_ms": 9000, "text": "ನಿನ್ನೆ ಹೊಸ ಶಾರ್ಟ್‌ಕಟ್ ಮುಗಿಸಿದೆ, ಇವತ್ತು ಪರೀಕ್ಷೆ ಮಾಡುತ್ತೇನೆ."},
    {"track": "you", "start_ms": 10000, "end_ms": 13000, "text": "ಸರಿ, ಶುಕ್ರವಾರದ ಒಳಗೆ ಬಿಡುಗಡೆ ಮಾಡೋಣ."}]}

MOCK = """
window.__TAURI__ = (() => {
  let st = %(state)s; const meetings = %(meetings)s; const full = %(full)s;
  const handlers = {};
  const invoke = async (cmd, a) => {
    switch (cmd) {
      case 'get_state': return JSON.parse(JSON.stringify(st));
      case 'save_settings': st.settings = a.settings; return JSON.parse(JSON.stringify(st));
      case 'check_permissions': return st.permissions;
      case 'history_update': { const h = st.history.find(x => x.id === a.id); h.original = h.original || h.text; h.text = a.text; return h; }
      case 'history_delete': st.history = st.history.filter(x => x.id !== a.id); return st.history;
      case 'clear_history': st.history = []; return null;
      case 'vocabulary_save': st.vocabulary = a.entries; return a.entries;
      case 'meetings_list': return meetings;
      case 'meeting_get': return a.id === 'm2' ? full : { meta: meetings[1], segments: [{ track: 'them', start_ms: 2000, end_ms: 5000, text: 'Can we keep the sidebar exactly like Hex?' }] };
      case 'meeting_rename': { const m = meetings.find(x => x.id === a.id); m.title = a.title; return { meta: m, segments: a.id === 'm2' ? full.segments : [] }; }
      case 'meeting_delete': { const i = meetings.findIndex(x => x.id === a.id); meetings.splice(i, 1); return meetings; }
      case 'meeting_state': return { phase: 'idle', paused: false, muted: false, elapsed_ms: 0, them_error: null, segments: 0 };
      default: return null;
    }
  };
  return { core: { invoke }, event: { listen: (n, f) => { handlers[n] = f; } }, _handlers: handlers };
})();
"""


def build(out: pathlib.Path, pane: str, dark: bool = False, extra: str = ""):
    html = (UI / "index.html").read_text(encoding="utf-8")
    css = (UI / "style.css").read_text(encoding="utf-8")
    if dark:  # force the dark tokens
        css = css.replace("@media (prefers-color-scheme: dark) {", "@media all {")
    js = (UI / "app.js").read_text(encoding="utf-8") + "\n" + (UI / "meetings.js").read_text(encoding="utf-8")
    mock = MOCK % {"state": json.dumps(STATE, ensure_ascii=False), "meetings": json.dumps(MEETINGS), "full": json.dumps(FULL, ensure_ascii=False)}
    html = html.replace('<link rel="stylesheet" href="style.css" />', f"<style>{css}</style>")
    html = html.replace('<script src="app.js"></script>', f"<script>{mock}</script><script>{js}\nsetTimeout(() => {{ go('{pane}'); {extra} }}, 60);</script>")
    html = html.replace('<script src="meetings.js"></script>', "")
    name = f"kaapi-{pane}{'-dark' if dark else ''}{'-tour' if extra else ''}.html"
    (out / name).write_text(html, encoding="utf-8")
    return out / name


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
    panes = sys.argv[2:] or ["general", "history", "meetings", "vocabulary", "languages", "shortcuts", "about"]
    for p in panes:
        print(build(out, p))
    print(build(out, "history", dark=True))
    print(build(out, "general", extra="tourOpen=true;tourStep=0;renderTour()"))
