// Kaapi — menu-bar dictation for Kannada, Telugu and Tamil, powered by tinyasr (on-device).
// Press your shortcut (default: Right ⌘) → speak → press again (or release if you held it) → text is pasted at the cursor.

import Cocoa
import AVFoundation
import ApplicationServices
import ServiceManagement

// MARK: - Config

let tinyDir = ProcessInfo.processInfo.environment["TINYASR_DIR"] ?? (NSHomeDirectory() + "/src/tinyasr")
let cacheDir = NSHomeDirectory() + "/Library/Application Support/Kaapi/models"
let logPath = NSHomeDirectory() + "/Library/Logs/Kaapi.log"

/// Model folder: $TINYASR_DIR/models if set, else models bundled inside the app, else ~/src/tinyasr/models.
let modelsDir: String = {
    if ProcessInfo.processInfo.environment["TINYASR_DIR"] != nil { return tinyDir + "/models" }
    if let r = Bundle.main.resourcePath, FileManager.default.fileExists(atPath: r + "/models/silero_vad.onnx") {
        return r + "/models"
    }
    return tinyDir + "/models"
}()

func log(_ s: String) {
    let line = "\(ISO8601DateFormatter().string(from: Date())) \(s)\n"
    FileHandle.standardError.write(Data(line.utf8))
    if let h = FileHandle(forWritingAtPath: logPath) {
        h.seekToEndOfFile(); h.write(Data(line.utf8)); h.closeFile()
    } else {
        FileManager.default.createFile(atPath: logPath, contents: Data(line.utf8))
    }
}

struct Lang {
    let code: String   // tinyasr language code
    let name: String
    let pack: String   // model pack file (without .tzf.gz)
}

let languages: [Lang] = [
    // All three live in one model pack, so switching between them is instant (no reload).
    Lang(code: "kn", name: "Kannada · ಕನ್ನಡ", pack: "ta-te-kn-ml"),
    Lang(code: "te", name: "Telugu · తెలుగు", pack: "ta-te-kn-ml"),
    Lang(code: "ta", name: "Tamil · தமிழ்", pack: "ta-te-kn-ml"),
]

struct AppError: Error { let message: String }

extension Notification.Name {
    static let kaapiSettingsChanged = Notification.Name("kaapi.settings.changed")
}

// MARK: - Settings

enum Mode: String, CaseIterable {
    case both, toggle, hold
    var title: String {
        switch self {
        case .both: return "Tap to toggle, or hold to talk"
        case .toggle: return "Tap to start / tap to stop"
        case .hold: return "Hold to talk"
        }
    }
}

struct Shortcut: Codable, Equatable {
    var keyCode: UInt16
    var modifiers: UInt      // device-independent modifier flags (combos only)
    var modifierOnly: Bool   // a single modifier key such as Right ⌘
    var label: String
}

let relevantMods: NSEvent.ModifierFlags = [.command, .option, .control, .shift]
let defaultShortcut = Shortcut(keyCode: 54, modifiers: 0, modifierOnly: true, label: "Right ⌘")

func flagFor(keyCode: UInt16) -> NSEvent.ModifierFlags? {
    switch keyCode {
    case 54, 55: return .command
    case 58, 61: return .option
    case 59, 62: return .control
    case 56, 60: return .shift
    case 63: return .function
    default: return nil
    }
}

func modifierLabel(_ keyCode: UInt16) -> String {
    switch keyCode {
    case 54: return "Right ⌘"
    case 55: return "Left ⌘"
    case 58: return "Left ⌥"
    case 61: return "Right ⌥"
    case 59: return "Left ⌃"
    case 62: return "Right ⌃"
    case 56: return "Left ⇧"
    case 60: return "Right ⇧"
    case 63: return "fn"
    default: return "Key \(keyCode)"
    }
}

let functionKeyNames: [UInt16: String] = [
    122: "F1", 120: "F2", 99: "F3", 118: "F4", 96: "F5", 97: "F6",
    98: "F7", 100: "F8", 101: "F9", 109: "F10", 103: "F11", 111: "F12",
]

func comboLabel(_ e: NSEvent) -> String {
    var s = ""
    let m = e.modifierFlags
    if m.contains(.control) { s += "⌃" }
    if m.contains(.option) { s += "⌥" }
    if m.contains(.shift) { s += "⇧" }
    if m.contains(.command) { s += "⌘" }
    let special: [UInt16: String] = [49: "Space", 36: "Return", 48: "Tab", 51: "Delete"]
    if let n = special[e.keyCode] ?? functionKeyNames[e.keyCode] { return s + n }
    return s + (e.charactersIgnoringModifiers ?? "?").uppercased()
}

final class Settings {
    static let shared = Settings()
    private let d = UserDefaults.standard

    private func bool(_ k: String, _ def: Bool) -> Bool { d.object(forKey: k) as? Bool ?? def }

    var shortcut: Shortcut {
        get {
            if let data = d.data(forKey: "shortcut"), let s = try? JSONDecoder().decode(Shortcut.self, from: data) { return s }
            return defaultShortcut
        }
        set { d.set(try? JSONEncoder().encode(newValue), forKey: "shortcut") }
    }
    var mode: Mode {
        get { Mode(rawValue: d.string(forKey: "mode") ?? "") ?? .both }
        set { d.set(newValue.rawValue, forKey: "mode") }
    }
    var langCode: String {
        get { d.string(forKey: "lang") ?? "kn" }
        set { d.set(newValue, forKey: "lang") }
    }
    var autoPaste: Bool { get { bool("autoPaste", true) } set { d.set(newValue, forKey: "autoPaste") } }
    var overlay: Bool { get { bool("overlay", true) } set { d.set(newValue, forKey: "overlay") } }
    var sounds: Bool { get { bool("sounds", true) } set { d.set(newValue, forKey: "sounds") } }
    var history: [String] {
        get { d.stringArray(forKey: "history") ?? [] }
        set { d.set(Array(newValue.prefix(30)), forKey: "history") }
    }
    var lang: Lang { languages.first { $0.code == langCode } ?? languages[0] }
}

// MARK: - Recognizer (tinyasr)

final class Recognizer {
    let queue = DispatchQueue(label: "kaapi.asr", qos: .userInitiated)
    private var models: OpaquePointer?
    private var loadedPack: String?

    /// Returns a path to an uncompressed .tzf for the pack (decompressing once into the cache).
    private func tzfPath(_ pack: String) throws -> String {
        let raw = "\(modelsDir)/\(pack).tzf"
        if FileManager.default.fileExists(atPath: raw) { return raw }
        let gz = "\(modelsDir)/\(pack).tzf.gz"
        guard FileManager.default.fileExists(atPath: gz) else {
            throw AppError(message: "Model not found: \(gz)")
        }
        try FileManager.default.createDirectory(atPath: cacheDir, withIntermediateDirectories: true)
        let dst = "\(cacheDir)/\(pack).tzf"
        if FileManager.default.fileExists(atPath: dst) { return dst }
        let tmp = dst + ".tmp"
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/bin/sh")
        p.arguments = ["-c", "/usr/bin/gunzip -c \"$1\" > \"$2\"", "sh", gz, tmp]
        try p.run()
        p.waitUntilExit()
        guard p.terminationStatus == 0 else { throw AppError(message: "Could not decompress \(pack)") }
        try FileManager.default.moveItem(atPath: tmp, toPath: dst)
        return dst
    }

    private func performanceCores() -> UInt32 {
        var n: Int32 = 0
        var size = MemoryLayout<Int32>.size
        if sysctlbyname("hw.perflevel0.physicalcpu", &n, &size, nil, 0) == 0, n > 0 { return UInt32(n) }
        return 4
    }

    /// Call on `queue`.
    func ensureLoaded(pack: String) throws -> OpaquePointer {
        if let m = models, loadedPack == pack { return m }
        if let m = models { tinyasr_free(m); models = nil; loadedPack = nil }
        let tzf = try tzfPath(pack)
        let vad = "\(modelsDir)/silero_vad.onnx"
        var err = [CChar](repeating: 0, count: 512)
        guard let m = tinyasr_load_file(tzf, vad, &err, err.count) else {
            throw AppError(message: "Load failed: " + String(cString: err))
        }
        tinyasr_set_threads(m, performanceCores())
        models = m
        loadedPack = pack
        return m
    }

    func languageCodes(_ m: OpaquePointer) -> [String] {
        var out: [String] = []
        for i in 0..<tinyasr_lang_count(m) {
            if let c = tinyasr_lang(m, i) { out.append(String(cString: c)) }
        }
        return out
    }

    /// Match our short code ("kn") to the model's own code (exact, else prefix).
    func resolveLang(_ m: OpaquePointer, _ code: String) -> String {
        let codes = languageCodes(m)
        let c = code.lowercased()
        return codes.first { $0.lowercased() == c } ?? codes.first { $0.lowercased().hasPrefix(c) } ?? code
    }

    /// Call on `queue`. pcm: mono float 16 kHz.
    func transcribe(_ pcm: [Float], lang: Lang) throws -> String {
        let m = try ensureLoaded(pack: lang.pack)
        var err = [CChar](repeating: 0, count: 512)
        let code = resolveLang(m, lang.code)
        guard let f = tinyasr_file_new(m, code, 0, &err, err.count) else {
            throw AppError(message: "Language '\(lang.code)': " + String(cString: err))
        }
        defer { tinyasr_file_free(f) }

        var pieces: [String] = []
        func drain() {
            while let c = tinyasr_file_next(f) {
                let json = String(cString: c)
                if let data = json.data(using: .utf8),
                   let arr = try? JSONSerialization.jsonObject(with: data) as? [[String: Any]] {
                    for item in arr { if let t = item["text"] as? String { pieces.append(t) } }
                }
            }
        }
        let chunk = 16000 * 5
        var i = 0
        while i < pcm.count {
            let end = min(i + chunk, pcm.count)
            pcm[i..<end].withUnsafeBufferPointer { tinyasr_file_push(f, $0.baseAddress, $0.count) }
            drain()
            i = end
        }
        tinyasr_file_finish(f)
        drain()
        return pieces.joined(separator: " ").trimmingCharacters(in: .whitespacesAndNewlines)
    }
}

// MARK: - Microphone → 16 kHz mono float

final class Recorder {
    private let engine = AVAudioEngine()
    private let lock = NSLock()
    private var samples: [Float] = []
    var onLevel: ((Float) -> Void)?

    func start() throws {
        lock.lock(); samples.removeAll(keepingCapacity: true); lock.unlock()
        let input = engine.inputNode
        let inFmt = input.outputFormat(forBus: 0)
        guard inFmt.sampleRate > 0,
              let outFmt = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 16000, channels: 1, interleaved: false),
              let conv = AVAudioConverter(from: inFmt, to: outFmt)
        else { throw AppError(message: "No microphone input available") }

        input.removeTap(onBus: 0)
        input.installTap(onBus: 0, bufferSize: 2048, format: inFmt) { [weak self] buf, _ in
            guard let self = self else { return }
            let ratio = 16000.0 / inFmt.sampleRate
            let cap = AVAudioFrameCount(Double(buf.frameLength) * ratio) + 64
            guard let out = AVAudioPCMBuffer(pcmFormat: outFmt, frameCapacity: cap) else { return }
            var consumed = false
            var convErr: NSError?
            conv.convert(to: out, error: &convErr) { _, status in
                if consumed { status.pointee = .noDataNow; return nil }
                consumed = true
                status.pointee = .haveData
                return buf
            }
            if let ch = out.floatChannelData?[0], out.frameLength > 0 {
                let n = Int(out.frameLength)
                var sum: Float = 0
                for i in 0..<n { sum += ch[i] * ch[i] }
                let rms = (sum / Float(n)).squareRoot()
                self.lock.lock()
                self.samples.append(contentsOf: UnsafeBufferPointer(start: ch, count: n))
                self.lock.unlock()
                self.onLevel?(min(1, rms * 10))
            }
        }
        engine.prepare()
        try engine.start()
    }

    func stop() -> [Float] {
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        lock.lock(); defer { lock.unlock() }
        return samples
    }
}

// MARK: - Output (paste at cursor / copy)

func copyToClipboard(_ text: String) {
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(text, forType: .string)
}

/// Puts text on the clipboard and sends ⌘V. Returns false (text stays on the clipboard) if macOS
/// has not granted Accessibility, which is required to send keystrokes.
@discardableResult
func pasteAtCursor(_ text: String) -> Bool {
    let trusted = AXIsProcessTrusted()
    log("paste: chars=\(text.count) accessibilityTrusted=\(trusted)")
    let pb = NSPasteboard.general
    let saved = pb.string(forType: .string)
    copyToClipboard(text)
    guard trusted else { return false }

    // Small delay so the pasteboard is settled before the target app reads it.
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.08) {
        let src = CGEventSource(stateID: .hidSystemState)
        let down = CGEvent(keyboardEventSource: src, virtualKey: 9, keyDown: true)   // 9 = "V"
        let up = CGEvent(keyboardEventSource: src, virtualKey: 9, keyDown: false)
        down?.flags = .maskCommand
        up?.flags = .maskCommand
        down?.post(tap: .cghidEventTap)
        up?.post(tap: .cghidEventTap)
        log("paste: \u{2318}V posted (event created: \(down != nil && up != nil))")
    }
    // Restore the previous clipboard once the target app has had time to read ours.
    DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) {
        if let saved = saved { copyToClipboard(saved) }
    }
    return true
}

var askedForAccessibility = false
func requestAccessibility() {
    let opts = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
    _ = AXIsProcessTrustedWithOptions(opts)
    askedForAccessibility = true
}

// MARK: - Recording overlay (small floating pill)

final class LevelView: NSView {
    var level: CGFloat = 0 { didSet { needsDisplay = true } }
    override func draw(_ dirtyRect: NSRect) {
        let shape: [CGFloat] = [0.55, 0.85, 1.0, 0.85, 0.55]
        let w: CGFloat = 4, gap: CGFloat = 3
        let total = CGFloat(shape.count) * w + CGFloat(shape.count - 1) * gap
        var x = (bounds.width - total) / 2
        NSColor.systemRed.setFill()
        for s in shape {
            let h = max(4, bounds.height * min(1, max(0.12, level) * s))
            let r = NSRect(x: x, y: (bounds.height - h) / 2, width: w, height: h)
            NSBezierPath(roundedRect: r, xRadius: 2, yRadius: 2).fill()
            x += w + gap
        }
    }
}

final class Overlay {
    private let panel: NSPanel
    private let label = NSTextField(labelWithString: "")
    private let meter = LevelView(frame: NSRect(x: 14, y: 8, width: 36, height: 28))
    private var hideWork: DispatchWorkItem?

    init() {
        panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 330, height: 44),
                        styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.level = .statusBar
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.ignoresMouseEvents = true
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary]

        let fx = NSVisualEffectView(frame: NSRect(x: 0, y: 0, width: 330, height: 44))
        fx.material = .hudWindow
        fx.state = .active
        fx.blendingMode = .behindWindow
        fx.wantsLayer = true
        fx.layer?.cornerRadius = 22
        fx.layer?.masksToBounds = true
        panel.contentView = fx

        label.frame = NSRect(x: 58, y: 11, width: 260, height: 22)
        label.font = NSFont.systemFont(ofSize: 13, weight: .medium)
        label.textColor = .labelColor
        label.lineBreakMode = .byTruncatingTail
        fx.addSubview(meter)
        fx.addSubview(label)
    }

    func show(_ text: String, meter showMeter: Bool = false, hideAfter: TimeInterval? = nil) {
        guard Settings.shared.overlay else { return }
        hideWork?.cancel()
        label.stringValue = text
        meter.isHidden = !showMeter
        label.frame.origin.x = showMeter ? 58 : 18
        label.frame.size.width = showMeter ? 260 : 300
        if let screen = NSScreen.main {
            let f = screen.visibleFrame
            panel.setFrameOrigin(NSPoint(x: f.midX - 165, y: f.maxY - 64))
        }
        panel.orderFrontRegardless()
        if let t = hideAfter {
            let w = DispatchWorkItem { [weak self] in self?.panel.orderOut(nil) }
            hideWork = w
            DispatchQueue.main.asyncAfter(deadline: .now() + t, execute: w)
        }
    }

    func setLevel(_ l: Float) { meter.level = CGFloat(l) }

    func hide() { hideWork?.cancel(); panel.orderOut(nil) }
}

// MARK: - Global hotkey

final class HotkeyManager {
    var onPress: () -> Void = {}
    var onRelease: () -> Void = {}
    var onEscape: () -> Void = {}
    var onChord: () -> Void = {}       // another key pressed while a modifier-only shortcut is held
    var onCycleLanguage: () -> Void = {}
    private(set) var isDown = false
    private var monitor: Any?

    func start() {
        monitor = NSEvent.addGlobalMonitorForEvents(matching: [.flagsChanged, .keyDown, .keyUp]) { [weak self] e in
            self?.handle(e)
        }
    }

    private func handle(_ e: NSEvent) {
        let sc = Settings.shared.shortcut
        switch e.type {
        case .flagsChanged:
            guard sc.modifierOnly, e.keyCode == sc.keyCode, let flag = flagFor(keyCode: sc.keyCode) else { return }
            let down = e.modifierFlags.contains(flag)
            if down && !isDown { isDown = true; onPress() }
            else if !down && isDown { isDown = false; onRelease() }
        case .keyDown:
            if e.keyCode == 53 { onEscape() }
            // Ctrl+Option+L cycles Kannada → Telugu → Tamil
            if e.keyCode == 37, e.modifierFlags.intersection(relevantMods) == [.control, .option] {
                onCycleLanguage(); return
            }
            if sc.modifierOnly {
                if isDown { onChord() }
                return
            }
            guard !e.isARepeat, e.keyCode == sc.keyCode,
                  e.modifierFlags.intersection(relevantMods).rawValue == sc.modifiers else { return }
            if !isDown { isDown = true; onPress() }
        case .keyUp:
            if !sc.modifierOnly, e.keyCode == sc.keyCode, isDown { isDown = false; onRelease() }
        default: break
        }
    }
}

// MARK: - Settings window

final class SettingsController: NSObject {
    private var window: NSWindow?
    private let shortcutLabel = NSTextField(labelWithString: "")
    private let recordButton = NSButton(title: "Change…", target: nil, action: nil)
    private let modePopup = NSPopUpButton()
    private let langPopup = NSPopUpButton()
    private let pasteBox = NSButton(checkboxWithTitle: "Paste automatically at the cursor (off = copy to clipboard only)", target: nil, action: nil)
    private let overlayBox = NSButton(checkboxWithTitle: "Show recording overlay", target: nil, action: nil)
    private let soundBox = NSButton(checkboxWithTitle: "Play start / stop sounds", target: nil, action: nil)
    private let loginBox = NSButton(checkboxWithTitle: "Launch Kaapi at login", target: nil, action: nil)
    private var captureMonitor: Any?
    private var candidateModifier: UInt16?
    private let permAX = NSTextField(labelWithString: "")
    private let permMic = NSTextField(labelWithString: "")
    private let permInput = NSTextField(labelWithString: "")
    private var permTimer: Timer?

    func refreshPerms() {
        func mark(_ ok: Bool) -> String { ok ? "✅" : "❌" }
        permAX.stringValue = mark(AXIsProcessTrusted()) + "  Accessibility — paste text at the cursor"
        permMic.stringValue = mark(AVCaptureDevice.authorizationStatus(for: .audio) == .authorized) + "  Microphone — hear you"
        permInput.stringValue = mark(CGPreflightListenEventAccess()) + "  Input Monitoring — detect your shortcut"
    }

    static var allPermissionsGranted: Bool {
        AXIsProcessTrusted() && AVCaptureDevice.authorizationStatus(for: .audio) == .authorized && CGPreflightListenEventAccess()
    }

    @objc private func grantAX() {
        requestAccessibility()
        NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!)
    }
    @objc private func grantMic() {
        AVCaptureDevice.requestAccess(for: .audio) { _ in }
        NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")!)
    }
    @objc private func grantInput() {
        _ = CGRequestListenEventAccess()
        NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")!)
    }

    private func permRow(_ label: NSTextField, _ action: Selector) -> NSStackView {
        let b = NSButton(title: "Open…", target: self, action: action)
        let s = NSStackView(views: [label, b])
        s.spacing = 10
        return s
    }

    func show() {
        if window == nil { build() }
        refresh()
        refreshPerms()
        if permTimer == nil {
            permTimer = Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { [weak self] _ in
                if self?.window?.isVisible == true { self?.refreshPerms() }
            }
        }
        NSApp.activate(ignoringOtherApps: true)
        window?.makeKeyAndOrderFront(nil)
    }

    private func row(_ title: String, _ control: NSView, extra: NSView? = nil) -> NSStackView {
        let l = NSTextField(labelWithString: title)
        l.widthAnchor.constraint(equalToConstant: 90).isActive = true
        let views: [NSView] = extra == nil ? [l, control] : [l, control, extra!]
        let s = NSStackView(views: views)
        s.orientation = .horizontal
        s.spacing = 10
        s.alignment = .centerY
        return s
    }

    private func build() {
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 520, height: 470),
                         styleMask: [.titled, .closable], backing: .buffered, defer: false)
        w.title = "Kaapi Settings"
        w.isReleasedWhenClosed = false
        w.center()

        shortcutLabel.font = NSFont.monospacedSystemFont(ofSize: 13, weight: .semibold)
        recordButton.target = self; recordButton.action = #selector(beginCapture)
        modePopup.addItems(withTitles: Mode.allCases.map { $0.title })
        modePopup.target = self; modePopup.action = #selector(changed)
        langPopup.addItems(withTitles: languages.map { $0.name })
        langPopup.target = self; langPopup.action = #selector(changed)
        for b in [pasteBox, overlayBox, soundBox, loginBox] { b.target = self; b.action = #selector(changed) }

        let hint = NSTextField(wrappingLabelWithString:
            "Esc cancels a recording.  ⌃⌥L cycles Kannada → Telugu → Tamil.\nAfter granting a permission you may need to quit and reopen Kaapi.")
        hint.font = NSFont.systemFont(ofSize: 11)
        hint.textColor = .secondaryLabelColor

        let permTitle = NSTextField(labelWithString: "Permissions (all three are needed)")
        permTitle.font = NSFont.boldSystemFont(ofSize: 12)

        let stack = NSStackView(views: [
            row("Shortcut", shortcutLabel, extra: recordButton),
            row("Mode", modePopup),
            row("Language", langPopup),
            pasteBox, overlayBox, soundBox, loginBox,
            permTitle,
            permRow(permAX, #selector(grantAX)),
            permRow(permMic, #selector(grantMic)),
            permRow(permInput, #selector(grantInput)),
            hint,
        ])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 12
        stack.edgeInsets = NSEdgeInsets(top: 20, left: 20, bottom: 20, right: 20)
        w.contentView = stack
        window = w
    }

    private func refresh() {
        let s = Settings.shared
        shortcutLabel.stringValue = s.shortcut.label
        recordButton.title = "Change…"
        modePopup.selectItem(at: Mode.allCases.firstIndex(of: s.mode) ?? 0)
        langPopup.selectItem(at: languages.firstIndex { $0.code == s.langCode } ?? 0)
        pasteBox.state = s.autoPaste ? .on : .off
        overlayBox.state = s.overlay ? .on : .off
        soundBox.state = s.sounds ? .on : .off
        if #available(macOS 13.0, *) { loginBox.state = SMAppService.mainApp.status == .enabled ? .on : .off }
    }

    @objc private func changed() {
        let s = Settings.shared
        s.mode = Mode.allCases[max(0, modePopup.indexOfSelectedItem)]
        s.langCode = languages[max(0, langPopup.indexOfSelectedItem)].code
        s.autoPaste = pasteBox.state == .on
        s.overlay = overlayBox.state == .on
        s.sounds = soundBox.state == .on
        if #available(macOS 13.0, *) {
            do {
                if loginBox.state == .on { try SMAppService.mainApp.register() }
                else { try SMAppService.mainApp.unregister() }
            } catch { NSSound.beep() }
        }
        NotificationCenter.default.post(name: .kaapiSettingsChanged, object: nil)
    }

    @objc private func openAX() {
        NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!)
    }
    @objc private func openMic() {
        NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")!)
    }

    // Shortcut capture: tap a single modifier (e.g. Right ⌘) or press a key combo (e.g. ⌥Space, F5).
    @objc private func beginCapture() {
        endCapture(nil)
        shortcutLabel.stringValue = "Press the new shortcut…  (Esc to cancel)"
        recordButton.title = "Listening…"
        candidateModifier = nil
        captureMonitor = NSEvent.addLocalMonitorForEvents(matching: [.flagsChanged, .keyDown]) { [weak self] e in
            guard let self = self else { return e }
            if e.type == .keyDown {
                if e.keyCode == 53 { self.endCapture(nil); return nil }
                let mods = e.modifierFlags.intersection(relevantMods)
                if mods.isEmpty && functionKeyNames[e.keyCode] == nil {
                    NSSound.beep()   // a bare letter key would trigger while typing
                    return nil
                }
                self.endCapture(Shortcut(keyCode: e.keyCode, modifiers: mods.rawValue, modifierOnly: false, label: comboLabel(e)))
                return nil
            }
            if let flag = flagFor(keyCode: e.keyCode) {
                if e.modifierFlags.contains(flag) { self.candidateModifier = e.keyCode }
                else if self.candidateModifier == e.keyCode {
                    self.endCapture(Shortcut(keyCode: e.keyCode, modifiers: 0, modifierOnly: true, label: modifierLabel(e.keyCode)))
                }
            }
            return e
        }
    }

    private func endCapture(_ sc: Shortcut?) {
        if let m = captureMonitor { NSEvent.removeMonitor(m); captureMonitor = nil }
        if let sc = sc {
            Settings.shared.shortcut = sc
            NotificationCenter.default.post(name: .kaapiSettingsChanged, object: nil)
        }
        refresh()
    }
}

// MARK: - App

enum State { case idle, recording, busy }

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    let statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    let recorder = Recorder()
    let asr = Recognizer()
    let overlay = Overlay()
    let hotkeys = HotkeyManager()
    let settingsUI = SettingsController()
    var state: State = .idle
    var pressedAt = Date()
    var statusText = "Ready"

    var settings: Settings { Settings.shared }

    func applicationDidFinishLaunching(_ n: Notification) {
        setTitle("☕")
        let menu = NSMenu()
        menu.delegate = self
        statusItem.menu = menu

        AVCaptureDevice.requestAccess(for: .audio) { _ in }
        let opts = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
        _ = AXIsProcessTrustedWithOptions(opts)

        recorder.onLevel = { [weak self] l in DispatchQueue.main.async { self?.overlay.setLevel(l) } }
        hotkeys.onPress = { [weak self] in self?.press() }
        hotkeys.onRelease = { [weak self] in self?.release() }
        hotkeys.onEscape = { [weak self] in self?.cancel() }
        hotkeys.onChord = { [weak self] in self?.chord() }
        hotkeys.onCycleLanguage = { [weak self] in self?.cycleLanguage() }
        hotkeys.start()

        NotificationCenter.default.addObserver(forName: .kaapiSettingsChanged, object: nil, queue: .main) { [weak self] _ in
            self?.warmUp()
        }
        warmUp()

        log("launch: AX=\(AXIsProcessTrusted()) mic=\(AVCaptureDevice.authorizationStatus(for: .audio).rawValue) input=\(CGPreflightListenEventAccess()) models=\(modelsDir)")
        if !SettingsController.allPermissionsGranted {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { self.settingsUI.show() }
        }
    }

    func setTitle(_ s: String) { statusItem.button?.title = s }

    // MARK: Menu (rebuilt every time it opens)

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        let info = NSMenuItem(title: statusText, action: nil, keyEquivalent: "")
        info.isEnabled = false
        menu.addItem(info)
        if !AXIsProcessTrusted() {
            let fix = NSMenuItem(title: "⚠︎ Accessibility not granted — click to fix (needed to paste)", action: #selector(fixAccessibility), keyEquivalent: "")
            fix.target = self
            menu.addItem(fix)
        }
        menu.addItem(.separator())

        let toggle = NSMenuItem(title: "Start / stop dictation   (\(settings.shortcut.label))", action: #selector(toggleFromMenu), keyEquivalent: "")
        toggle.target = self
        menu.addItem(toggle)

        let langMenu = NSMenu()
        for l in languages {
            let it = NSMenuItem(title: l.name, action: #selector(pickLang(_:)), keyEquivalent: "")
            it.target = self
            it.representedObject = l.code
            it.state = (l.code == settings.langCode) ? .on : .off
            langMenu.addItem(it)
        }
        let langItem = NSMenuItem(title: "Language: \(settings.lang.name)", action: nil, keyEquivalent: "")
        langItem.submenu = langMenu
        menu.addItem(langItem)

        let histMenu = NSMenu()
        let hist = settings.history
        if hist.isEmpty {
            let e = NSMenuItem(title: "Nothing yet", action: nil, keyEquivalent: "")
            e.isEnabled = false
            histMenu.addItem(e)
        }
        for t in hist {
            let title = t.count > 60 ? String(t.prefix(60)) + "…" : t
            let it = NSMenuItem(title: title, action: #selector(copyHistory(_:)), keyEquivalent: "")
            it.target = self
            it.representedObject = t
            histMenu.addItem(it)
        }
        let histItem = NSMenuItem(title: "History (click to copy)", action: nil, keyEquivalent: "")
        histItem.submenu = histMenu
        menu.addItem(histItem)

        let pasteLast = NSMenuItem(title: "Paste last transcript", action: #selector(pasteLast), keyEquivalent: "")
        pasteLast.target = self
        menu.addItem(pasteLast)

        let tp = NSMenuItem(title: "Test paste (types a sample in 3 s — click a text field)", action: #selector(testPaste), keyEquivalent: "")
        tp.target = self
        menu.addItem(tp)
        let lg = NSMenuItem(title: "Show log", action: #selector(showLog), keyEquivalent: "")
        lg.target = self
        menu.addItem(lg)
        menu.addItem(.separator())
        let st = NSMenuItem(title: "Settings…", action: #selector(openSettings), keyEquivalent: ",")
        st.target = self
        menu.addItem(st)
        menu.addItem(NSMenuItem(title: "Quit Kaapi", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q"))
    }

    @objc func toggleFromMenu() { if state == .idle { startRecording() } else if state == .recording { stopAndTranscribe() } }
    @objc func openSettings() { settingsUI.show() }
    @objc func showLog() { NSWorkspace.shared.open(URL(fileURLWithPath: logPath)) }
    @objc func fixAccessibility() {
        requestAccessibility()
        NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!)
    }
    @objc func testPaste() {
        overlay.show("Click a text field — pasting a test in 3 s…", hideAfter: 3)
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
            let ok = pasteAtCursor("Kaapi paste test ✓ ನಮಸ್ಕಾರ నమస్కారం வணக்கம்")
            if !ok { self.overlay.show("Paste failed: Accessibility not granted", hideAfter: 3) }
        }
    }
    @objc func pickLang(_ sender: NSMenuItem) {
        guard let code = sender.representedObject as? String else { return }
        settings.langCode = code
        warmUp()
    }
    @objc func copyHistory(_ sender: NSMenuItem) {
        if let t = sender.representedObject as? String { copyToClipboard(t) }
    }
    @objc func pasteLast() {
        if let t = settings.history.first {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { pasteAtCursor(t) }
        }
    }

    func cycleLanguage() {
        let i = languages.firstIndex { $0.code == settings.langCode } ?? 0
        let next = languages[(i + 1) % languages.count]
        settings.langCode = next.code
        overlay.show("Language: \(next.name)", hideAfter: 1.4)
        warmUp()
    }

    /// Load the model for the selected language in the background so the first dictation is fast.
    func warmUp() {
        let lang = settings.lang
        statusText = "Loading \(lang.name)…"
        asr.queue.async {
            do {
                _ = try self.asr.ensureLoaded(pack: lang.pack)
                DispatchQueue.main.async { self.statusText = "Ready · \(lang.name)" }
            } catch {
                let msg = (error as? AppError)?.message ?? "\(error)"
                DispatchQueue.main.async { self.statusText = "⚠︎ \(msg)" }
            }
        }
    }

    // MARK: Hotkey behaviour

    func press() {
        pressedAt = Date()
        switch state {
        case .idle: startRecording()
        case .recording: stopAndTranscribe()     // second tap stops (tap / toggle modes)
        case .busy: NSSound.beep()
        }
    }

    func release() {
        guard state == .recording else { return }
        switch settings.mode {
        case .hold: stopAndTranscribe()
        case .both: if Date().timeIntervalSince(pressedAt) > 0.45 { stopAndTranscribe() }   // held → release stops
        case .toggle: break
        }
    }

    /// Another key was pressed while the modifier shortcut is held (e.g. Right ⌘+C): not a dictation, discard.
    func chord() {
        if state == .recording, hotkeys.isDown, Date().timeIntervalSince(pressedAt) < 1.0 { cancel() }
    }

    func cancel() {
        guard state == .recording else { return }
        _ = recorder.stop()
        state = .idle
        setTitle("☕")
        overlay.show("Cancelled", hideAfter: 0.8)
    }

    // MARK: Recording → text

    func startRecording() {
        guard state == .idle else { return }
        guard AVCaptureDevice.authorizationStatus(for: .audio) == .authorized else {
            overlay.show("Microphone permission needed — open Settings", hideAfter: 3)
            NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")!)
            return
        }
        do {
            try recorder.start()
            state = .recording
            setTitle("🔴")
            overlay.show("Listening · \(settings.lang.name)", meter: true)
            if settings.sounds { NSSound(named: "Tink")?.play() }
        } catch {
            overlay.show("⚠︎ \((error as? AppError)?.message ?? "\(error)")", hideAfter: 3)
            NSSound.beep()
        }
    }

    func stopAndTranscribe() {
        guard state == .recording else { return }
        let pcm = recorder.stop()
        if settings.sounds { NSSound(named: "Pop")?.play() }
        if pcm.count < 16000 * 3 / 10 {   // < 0.3 s
            state = .idle; setTitle("☕"); overlay.show("Too short", hideAfter: 0.8); return
        }
        state = .busy
        setTitle("⏳")
        overlay.show("Transcribing…")
        let lang = settings.lang
        asr.queue.async {
            do {
                let text = try self.asr.transcribe(pcm, lang: lang)
                DispatchQueue.main.async { self.finish(text) }
            } catch {
                let msg = (error as? AppError)?.message ?? "\(error)"
                DispatchQueue.main.async {
                    self.state = .idle; self.setTitle("☕")
                    self.statusText = "⚠︎ \(msg)"
                    self.overlay.show("⚠︎ \(msg)", hideAfter: 4)
                    NSSound.beep()
                }
            }
        }
    }

    func finish(_ text: String) {
        state = .idle
        setTitle("☕")
        guard !text.isEmpty else { overlay.show("No speech heard", hideAfter: 1.2); return }
        settings.history = [text] + settings.history
        log("transcript: \(text.count) chars")

        if settings.autoPaste {
            if pasteAtCursor(text) {
                overlay.show("✓ " + text, hideAfter: 1.2)
            } else {
                overlay.show("Copied — grant Accessibility so Kaapi can paste (menu → fix)", hideAfter: 4)
                if !askedForAccessibility { requestAccessibility() }
            }
        } else {
            copyToClipboard(text)
            overlay.show("Copied to clipboard", hideAfter: 2)
        }
    }
}

// MARK: - Command-line mode (testing, scripting)
//   Kaapi --langs [pack]                      list the language codes a model pack knows
//   Kaapi --transcribe <audio file> <kn|te|ta>  transcribe a file and print the text

func loadAudio(_ path: String) throws -> [Float] {
    let f = try AVAudioFile(forReading: URL(fileURLWithPath: path))
    let inFmt = f.processingFormat
    guard let outFmt = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 16000, channels: 1, interleaved: false),
          let conv = AVAudioConverter(from: inFmt, to: outFmt),
          let inBuf = AVAudioPCMBuffer(pcmFormat: inFmt, frameCapacity: AVAudioFrameCount(f.length))
    else { throw AppError(message: "Cannot set up audio conversion") }
    try f.read(into: inBuf)
    let cap = AVAudioFrameCount(Double(f.length) * 16000 / inFmt.sampleRate) + 1024
    guard let out = AVAudioPCMBuffer(pcmFormat: outFmt, frameCapacity: cap) else { throw AppError(message: "No buffer") }
    var fed = false
    var convErr: NSError?
    conv.convert(to: out, error: &convErr) { _, status in
        if fed { status.pointee = .endOfStream; return nil }
        fed = true
        status.pointee = .haveData
        return inBuf
    }
    if let e = convErr { throw e }
    guard let ch = out.floatChannelData?[0] else { throw AppError(message: "No audio data") }
    return Array(UnsafeBufferPointer(start: ch, count: Int(out.frameLength)))
}

func runCLI(_ args: [String]) -> Never {
    let rec = Recognizer()
    do {
        switch args[1] {
        case "--langs":
            let pack = args.count > 2 ? args[2] : "ta-te-kn-ml"
            let m = try rec.ensureLoaded(pack: pack)
            print("models: \(modelsDir)\npack: \(pack)\nlanguages: \(rec.languageCodes(m).joined(separator: ", "))")
        case "--transcribe":
            guard args.count >= 4 else { print("usage: Kaapi --transcribe <audio file> <kn|te|ta>"); exit(2) }
            let lang = languages.first { $0.code == args[3] } ?? Lang(code: args[3], name: args[3], pack: "ta-te-kn-ml")
            let pcm = try loadAudio(args[2])
            let t0 = Date()
            let text = try rec.transcribe(pcm, lang: lang)
            print(text)
            FileHandle.standardError.write(Data("(\(pcm.count / 16000)s of audio, \(String(format: "%.2f", Date().timeIntervalSince(t0)))s to transcribe)\n".utf8))
        default:
            print("usage: Kaapi --langs [pack] | --transcribe <file> <kn|te|ta>"); exit(2)
        }
        exit(0)
    } catch {
        print("error: " + ((error as? AppError)?.message ?? "\(error)"))
        exit(1)
    }
}

// MARK: - Main

if CommandLine.arguments.count >= 2, CommandLine.arguments[1].hasPrefix("--") { runCLI(CommandLine.arguments) }

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
