#!/bin/bash
# Builds and installs Kaapi.app (menu-bar dictation for Kannada, Telugu and Tamil, powered by tinyasr).
#
#   bash scripts/setup-signing.sh      ONE TIME: create a stable local signing identity (keeps macOS permissions)
#   bash scripts/build.sh              build + install to ~/Applications; models read from ~/src/tinyasr/models
#   bash scripts/build.sh --bundle     self-contained app: model (~37 MB) copied inside
#
#   TINYASR_DIR=/path          use a tinyasr checkout somewhere else
#   OUT_DIR=/path              install somewhere other than ~/Applications
#   SIGN_ID="<name or SHA>"    force a signing identity ("-" = ad-hoc)
set -euo pipefail

HERE="$(cd "$(dirname "$0")/.." && pwd)"
TINY="${TINYASR_DIR:-$HOME/src/tinyasr}"
OUT_DIR="${OUT_DIR:-$HOME/Applications}"
APP="$OUT_DIR/Kaapi.app"
BUNDLE_ID="dev.kaapi.voice"
BUNDLE=0
[ "${1:-}" = "--bundle" ] && BUNDLE=1

if [ ! -f "$TINY/Cargo.toml" ]; then
  echo "tinyasr not found at $TINY"
  echo "Get it with:  git clone https://github.com/dkaraush/tinyasr ~/src/tinyasr   (or set TINYASR_DIR)"
  exit 1
fi

# --- choose a signing identity (same idea as VoiceInk's `make local`) -------------------------------
pick_identity() {
  [ -n "${SIGN_ID:-}" ] && { echo "$SIGN_ID"; return; }
  local apple; apple="$(security find-identity -v -p codesigning 2>/dev/null | awk '/"Apple Development: /{print $2}')"
  if [ "$(echo "$apple" | awk 'NF{c++} END{print c+0}')" = "1" ]; then echo "$apple"; return; fi
  if security find-identity -p codesigning 2>/dev/null | grep -q "Kaapi Local Signing"; then echo "Kaapi Local Signing"; return; fi
  echo "-"
}
IDENTITY="$(pick_identity)"
if [ "$IDENTITY" = "-" ]; then
  echo "!! Ad-hoc signing: macOS will forget Accessibility / Input Monitoring after EVERY rebuild."
  echo "!! Run once:  bash scripts/setup-signing.sh   then rebuild."
else
  echo "Signing with stable identity: $IDENTITY"
fi

# --- tinyasr C library --------------------------------------------------------------------------------
if command -v cargo >/dev/null; then
  (cd "$TINY" && cargo build --release --features c-api 2>&1 | grep -v "^warning" || true)
fi
LIB="$TINY/target/release/libtinyasr.a"
[ -f "$LIB" ] || { echo "missing $LIB (install Rust: https://rustup.rs)"; exit 1; }

# --- compile -----------------------------------------------------------------------------------------
pkill -x Kaapi >/dev/null 2>&1 || true
mkdir -p "$OUT_DIR"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"

swiftc -O -swift-version 5 -target "$(uname -m)-apple-macos13.0" \
  -import-objc-header "$HERE/Sources/Bridge.h" -Xcc -I"$TINY/include" \
  "$HERE/Sources/main.swift" "$LIB" \
  -framework Cocoa -framework AVFoundation -framework ApplicationServices -framework ServiceManagement \
  -o "$APP/Contents/MacOS/Kaapi"

if [ "$BUNDLE" = "1" ]; then
  mkdir -p "$APP/Contents/Resources/models"
  cp "$TINY/models/ta-te-kn-ml.tzf.gz" "$TINY/models/silero_vad.onnx" "$APP/Contents/Resources/models/"
  [ -f "$HERE/LICENSE" ] && cp "$HERE/LICENSE" "$APP/Contents/Resources/LICENSE"
fi

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Kaapi</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key><string>Kaapi</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleShortVersionString</key><string>0.3.0</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Kaapi records your voice to type it as text.</string>
</dict></plist>
EOF

# --- sign (fixed identifier + entitlements) -----------------------------------------------------------
xattr -cr "$APP"
codesign --force --deep -s "$IDENTITY" --identifier "$BUNDLE_ID" \
  --entitlements "$HERE/Resources/Kaapi.entitlements" "$APP"
codesign --verify --verbose=1 "$APP" 2>&1 | sed 's/^/   /'

# Ad-hoc only: clear permission entries that no longer match this build, so macOS asks cleanly.
if [ "$IDENTITY" = "-" ] && [ "${KEEP_PERMS:-0}" != "1" ]; then
  for svc in Accessibility ListenEvent PostEvent; do
    tccutil reset "$svc" "$BUNDLE_ID" >/dev/null 2>&1 || true
  done
fi

echo
echo "Installed: $APP"
echo "Run:       open \"$APP\""
echo "Then allow Microphone, Accessibility and Input Monitoring in the Kaapi settings window."
