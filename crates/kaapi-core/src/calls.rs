//! Call detection, as in Hex: notice when a call app (Zoom, Teams, a Slack huddle, Google Meet in a browser …)
//! starts using the microphone, offer to record it, and notice when it ends.
//!
//! The platform layer reports, every second or so, which apps are capturing the microphone (macOS: Core Audio's
//! process list; Linux: PipeWire). Only that list is read, never audio. [`Detector`] turns the snapshots into
//! [`CallEvent`]s:
//!
//! * an app must hold the microphone steadily before it is offered: 2 s for dedicated call apps, 20 s for apps
//!   that also record voice notes or clips (Slack desktop, WhatsApp, Telegram, browsers), Hex's thresholds;
//! * a call ends once its app has let go of the microphone for a few seconds (calls blip while muting);
//! * each call is offered once; dismissing it, or a "never for this app", is remembered.

use std::collections::HashMap;

/// A known calling app.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CallApp {
    /// Canonical id (macOS bundle id, also used for Linux / Windows executables).
    pub id: String,
    /// "Slack huddle", "Zoom meeting", "Call in Chrome" …
    pub label: String,
    /// Seconds of steady microphone use before offering.
    pub stability_secs: f64,
}

/// (bundle id / executable, label, needs the long threshold)
const DESKTOP: &[(&str, &str, bool)] = &[
    ("us.zoom.xos", "Zoom meeting", false),
    ("zoom", "Zoom meeting", false),
    ("com.microsoft.teams2", "Microsoft Teams meeting", false),
    ("com.microsoft.teams", "Microsoft Teams meeting", false),
    ("ms-teams", "Microsoft Teams meeting", false),
    ("teams", "Microsoft Teams meeting", false),
    ("com.tinyspeck.slackmacgap", "Slack huddle", true), // Slack also records clips: 20 s, as in Hex
    ("slack", "Slack huddle", true),
    ("com.apple.FaceTime", "FaceTime call", false),
    ("com.webex.meetingmanager", "Webex meeting", false),
    ("com.cisco.webexmeetingsapp", "Webex meeting", false),
    ("com.hnc.Discord", "Discord call", false),
    ("discord", "Discord call", false),
    ("net.whatsapp.WhatsApp", "WhatsApp call", true),
    ("ru.keepcoder.Telegram", "Telegram call", true),
    ("org.whispersystems.signal-desktop", "Signal call", true),
    ("com.google.GoogleChat", "Google Chat call", true),
    ("app.tuple.app", "Tuple call", false),
    ("com.ringcentral.glip", "RingCentral call", false),
    ("com.electron.dialpad", "Dialpad call", false),
    ("com.logmein.goto", "GoTo meeting", false),
    ("com.gather.GatherV2", "Gather call", true),
    ("com.amazon.Amazon-Chime", "Amazon Chime meeting", false),
    ("com.bluejeans.BlueJeans", "BlueJeans meeting", false),
    ("com.skype.skype", "Skype call", false),
    ("com.apple.mobilephone", "Phone call", false),
];

/// Browsers: a call in a tab (Google Meet, Teams on the web, Zoom web, Jitsi …). 20 s, so a voice search or a
/// site's voice note is not offered.
const BROWSERS: &[(&str, &str)] = &[
    ("com.google.Chrome", "Chrome"),
    ("google-chrome", "Chrome"),
    ("chrome", "Chrome"),
    ("com.apple.Safari", "Safari"),
    ("com.apple.WebKit.GPU", "Safari"), // Safari captures audio in WebKit's GPU process
    ("com.microsoft.edgemac", "Edge"),
    ("msedge", "Edge"),
    ("org.mozilla.firefox", "Firefox"),
    ("firefox", "Firefox"),
    ("com.brave.Browser", "Brave"),
    ("brave", "Brave"),
    ("company.thebrowser.Browser", "Arc"),
    ("com.operasoftware.Opera", "Opera"),
    ("com.vivaldi.Vivaldi", "Vivaldi"),
    ("app.zen-browser.zen", "Zen"),
    ("chromium", "Chromium"),
];

pub const SHORT_STABILITY: f64 = 2.0;
pub const LONG_STABILITY: f64 = 20.0;
/// A call has ended once its app has not used the microphone for this long.
pub const END_GRACE_SECS: f64 = 6.0;

/// Helper processes report ids like `com.google.Chrome.helper.Renderer`; map them to the app.
pub fn canonical_id(raw: &str) -> String {
    let raw = raw.trim();
    let lower = raw.to_ascii_lowercase();
    for (id, _, _) in DESKTOP {
        if lower == id.to_ascii_lowercase() || lower.starts_with(&format!("{}.", id.to_ascii_lowercase())) {
            return id.to_string();
        }
    }
    for (id, _) in BROWSERS {
        if lower == id.to_ascii_lowercase() || lower.starts_with(&format!("{}.", id.to_ascii_lowercase())) {
            return id.to_string();
        }
    }
    // executables on Windows / Linux: "Zoom.exe", "/usr/bin/slack"
    let base = lower.rsplit(['/', '\\']).next().unwrap_or(&lower).trim_end_matches(".exe").to_string();
    base
}

/// The calling app an id belongs to, if it is one.
pub fn lookup(raw_id: &str) -> Option<CallApp> {
    let id = canonical_id(raw_id);
    if let Some((cid, label, long)) = DESKTOP.iter().find(|(d, _, _)| d.eq_ignore_ascii_case(&id)) {
        return Some(CallApp {
            id: cid.to_string(),
            label: label.to_string(),
            stability_secs: if *long { LONG_STABILITY } else { SHORT_STABILITY },
        });
    }
    if let Some((bid, name)) = BROWSERS.iter().find(|(b, _)| b.eq_ignore_ascii_case(&id)) {
        return Some(CallApp { id: bid.to_string(), label: format!("Call in {name}"), stability_secs: LONG_STABILITY });
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub enum CallEvent {
    /// A call app has held the microphone long enough: offer to record it.
    Started(CallApp),
    /// The call app let go of the microphone (the call ended).
    Ended(CallApp),
}

#[derive(Debug, Clone)]
struct Seen {
    app: CallApp,
    since: f64,
    last: f64,
    offered: bool,
}

/// Feed it snapshots of who holds the microphone; it reports calls starting and ending.
#[derive(Debug, Default)]
pub struct Detector {
    seen: HashMap<String, Seen>,
    /// Apps the user said never to offer.
    pub ignored: Vec<String>,
}

impl Detector {
    pub fn new(ignored: Vec<String>) -> Self {
        Detector { seen: HashMap::new(), ignored }
    }

    /// `now`: seconds on any monotonic clock. `holders`: ids of the apps capturing the microphone right now
    /// (Kaapi itself excluded by the caller).
    pub fn update(&mut self, now: f64, holders: &[String]) -> Vec<CallEvent> {
        let mut out = Vec::new();
        for raw in holders {
            let Some(app) = lookup(raw) else { continue };
            if self.ignored.iter().any(|i| i.eq_ignore_ascii_case(&app.id)) {
                continue;
            }
            let e = self.seen.entry(app.id.clone()).or_insert(Seen { app: app.clone(), since: now, last: now, offered: false });
            e.last = now;
            if !e.offered && now - e.since >= e.app.stability_secs {
                e.offered = true;
                out.push(CallEvent::Started(e.app.clone()));
            }
        }
        let gone: Vec<String> = self.seen.iter().filter(|(_, s)| now - s.last >= END_GRACE_SECS).map(|(k, _)| k.clone()).collect();
        for k in gone {
            if let Some(s) = self.seen.remove(&k) {
                if s.offered {
                    out.push(CallEvent::Ended(s.app));
                }
            }
        }
        out
    }

    /// Whether an app is in a call right now (offered and still holding the microphone).
    pub fn in_call(&self, id: &str) -> bool {
        self.seen.get(id).map(|s| s.offered).unwrap_or(false)
    }
}

/// Microphone users from `pw-dump` output (Linux, PipeWire): the `application.process.binary` (or name) of every
/// running capture stream, except streams that capture an output's monitor (system audio, not a microphone).
pub fn parse_pw_dump(json: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let mut out = Vec::new();
    for obj in v.as_array().into_iter().flatten() {
        if obj.get("type").and_then(|t| t.as_str()) != Some("PipeWire:Interface:Node") {
            continue;
        }
        let info = &obj["info"];
        let props = &info["props"];
        if props.get("media.class").and_then(|c| c.as_str()) != Some("Stream/Input/Audio") {
            continue;
        }
        if info.get("state").and_then(|s| s.as_str()) != Some("running") {
            continue;
        }
        if props.get("stream.capture.sink").map(|v| v == true || v == "true").unwrap_or(false) {
            continue;
        }
        let name = props
            .get("application.process.binary")
            .or_else(|| props.get("application.name"))
            .and_then(|n| n.as_str())
            .unwrap_or("");
        if !name.is_empty() && !out.iter().any(|o: &String| o == name) {
            out.push(name.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn catalog_knows_the_usual_calls() {
        assert_eq!(lookup("us.zoom.xos").unwrap().label, "Zoom meeting");
        assert_eq!(lookup("com.microsoft.teams2").unwrap().stability_secs, SHORT_STABILITY);
        let slack = lookup("com.tinyspeck.slackmacgap").unwrap();
        assert_eq!((slack.label.as_str(), slack.stability_secs), ("Slack huddle", LONG_STABILITY));
        assert_eq!(lookup("com.google.Chrome.helper.Renderer").unwrap().label, "Call in Chrome", "helpers map to the app");
        assert_eq!(lookup("Zoom.exe").unwrap().label, "Zoom meeting");
        assert_eq!(lookup("/usr/bin/slack").unwrap().label, "Slack huddle");
        assert_eq!(lookup("com.apple.WebKit.GPU").unwrap().label, "Call in Safari");
        assert!(lookup("com.apple.VoiceMemos").is_none());
        assert!(lookup("app.kaapi.voice").is_none());
    }

    #[test]
    fn offers_a_zoom_call_after_two_seconds_once() {
        let mut d = Detector::default();
        assert!(d.update(0.0, &ids(&["us.zoom.xos"])).is_empty());
        assert!(d.update(1.0, &ids(&["us.zoom.xos"])).is_empty());
        let ev = d.update(2.0, &ids(&["us.zoom.xos"]));
        assert!(matches!(&ev[..], [CallEvent::Started(a)] if a.label == "Zoom meeting"));
        assert!(d.update(30.0, &ids(&["us.zoom.xos"])).is_empty(), "offered once");
        assert!(d.in_call("us.zoom.xos"));
    }

    #[test]
    fn slack_clip_is_not_a_huddle() {
        let mut d = Detector::default();
        for t in 0..10 {
            assert!(d.update(t as f64, &ids(&["com.tinyspeck.slackmacgap"])).is_empty());
        }
        // released after 10 s: a voice clip, never offered, so no "ended" either
        assert!(d.update(20.0, &[]).is_empty());
        // a real huddle holds on past 20 s
        let mut offered = false;
        for t in 30..55 {
            offered |= !d.update(t as f64, &ids(&["com.tinyspeck.slackmacgap"])).is_empty();
        }
        assert!(offered);
    }

    #[test]
    fn call_ends_after_grace_not_on_a_blip() {
        let mut d = Detector::default();
        d.update(0.0, &ids(&["com.microsoft.teams2"]));
        d.update(3.0, &ids(&["com.microsoft.teams2"]));
        assert!(d.update(5.0, &[]).is_empty(), "a 2 s gap (muting) is not the end");
        d.update(6.0, &ids(&["com.microsoft.teams2"]));
        let ev = d.update(13.0, &[]);
        assert!(matches!(&ev[..], [CallEvent::Ended(a)] if a.id == "com.microsoft.teams2"));
        assert!(!d.in_call("com.microsoft.teams2"));
    }

    #[test]
    fn ignored_apps_are_never_offered() {
        let mut d = Detector::new(ids(&["com.google.Chrome"]));
        for t in 0..40 {
            assert!(d.update(t as f64, &ids(&["com.google.Chrome.helper"])).is_empty());
        }
    }

    #[test]
    fn pipewire_capture_streams() {
        let json = r#"[
          {"type":"PipeWire:Interface:Node","info":{"state":"running","props":{"media.class":"Stream/Input/Audio","application.process.binary":"zoom"}}},
          {"type":"PipeWire:Interface:Node","info":{"state":"running","props":{"media.class":"Stream/Input/Audio","application.process.binary":"kaapi","stream.capture.sink":true}}},
          {"type":"PipeWire:Interface:Node","info":{"state":"idle","props":{"media.class":"Stream/Input/Audio","application.process.binary":"slack"}}},
          {"type":"PipeWire:Interface:Node","info":{"state":"running","props":{"media.class":"Stream/Output/Audio","application.process.binary":"firefox"}}}
        ]"#;
        assert_eq!(parse_pw_dump(json), vec!["zoom".to_string()]);
        assert!(parse_pw_dump("not json").is_empty());
    }
}
