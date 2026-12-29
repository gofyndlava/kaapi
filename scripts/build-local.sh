#!/bin/bash
# Build Kaapi on YOUR machine (macOS / Linux) with a signing identity that keeps macOS permissions between builds.
#
#   bash scripts/macos-local-signing.sh   ONE TIME on macOS: creates the "Kaapi Local Signing" identity
#   bash scripts/build-local.sh           builds the app + installer into target/release/bundle
#
# Why the identity matters (macOS): Microphone / Accessibility permissions are tied to the app's code signature.
# An ad-hoc signature changes on every rebuild, so permissions silently stop working. VoiceInk's local build
# uses the same approach (a stable Apple Development identity).
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
cd "$HERE"

command -v cargo >/dev/null || { echo "Install Rust first: https://rustup.rs"; exit 1; }
cargo tauri --version >/dev/null 2>&1 || { echo "Installing the Tauri CLI (one time)..."; cargo install tauri-cli --version '^2' --locked; }
bash scripts/fetch-models.sh

if [ "$(uname)" = "Darwin" ]; then
  # macOS remembers permissions (Accessibility, keystrokes, Input Monitoring, Microphone) per code signature.
  # An ad-hoc signature changes on every build, so each build becomes a *new* app in System Settings and every
  # switch has to be turned on again (that is how "Kaapi · 5 apps" happens). So: always sign with one stable
  # identity. KAAPI_ALLOW_ADHOC=1 skips this (CI only).
  if [ -z "${APPLE_SIGNING_IDENTITY:-}" ]; then
    apple="$(security find-identity -v -p codesigning 2>/dev/null | awk '/"Apple Development: /{print $2}')"
    if [ "$(echo "$apple" | awk 'NF{c++} END{print c+0}')" = "1" ]; then APPLE_SIGNING_IDENTITY="$apple"
    elif security find-identity -p codesigning 2>/dev/null | grep -q "Kaapi Local Signing"; then APPLE_SIGNING_IDENTITY="Kaapi Local Signing"
    elif [ "${KAAPI_ALLOW_ADHOC:-}" = "1" ]; then APPLE_SIGNING_IDENTITY="-"
    else
      echo "No stable signing identity yet; creating \"Kaapi Local Signing\" (macOS asks for your password once)."
      bash "$HERE/scripts/macos-local-signing.sh"
      APPLE_SIGNING_IDENTITY="Kaapi Local Signing"
    fi
  fi
  export APPLE_SIGNING_IDENTITY
  echo "Signing with: $APPLE_SIGNING_IDENTITY"
fi

cargo tauri build "$@"

if [ "$(uname)" = "Darwin" ]; then
  app="$(find "$HERE/target" -maxdepth 5 -type d -path '*/bundle/macos/Kaapi.app' 2>/dev/null | head -1)"
  mnt=""
  if [ -z "$app" ]; then
    # only a dmg was built: check the app inside it
    dmg="$(ls -t "$HERE"/target/*/bundle/dmg/*.dmg "$HERE"/target/*/*/bundle/dmg/*.dmg 2>/dev/null | head -1 || true)"
    if [ -n "$dmg" ]; then
      mnt="$(hdiutil attach -nobrowse -readonly "$dmg" 2>/dev/null | awk -F'\t' '/\/Volumes\//{print $NF}' | tail -1 || true)"
      [ -n "$mnt" ] && app="$mnt/Kaapi.app"
    fi
  fi
  if [ -n "$app" ] && [ -d "$app" ]; then
    info="$(codesign -dv --verbose=2 "$app" 2>&1 || true)"
    echo
    echo "$info" | grep -E "^(Identifier|Authority|Signature)=" | sed 's/^/  /' || true
    if echo "$info" | grep -q "Signature=adhoc"; then
      echo "!! This build is ad-hoc signed: macOS will treat it as a new app and forget its permissions."
      [ -n "$mnt" ] && hdiutil detach -quiet "$mnt"
      [ "${KAAPI_ALLOW_ADHOC:-}" = "1" ] || exit 1
    fi
  fi
  [ -n "$mnt" ] && hdiutil detach -quiet "$mnt" 2>/dev/null
fi
echo
echo "Installers are in: $HERE/target/release/bundle/"
echo "Before opening the new Kaapi: quit the running one (menu bar icon > Quit Kaapi)."
