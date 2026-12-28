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
  if [ -z "${APPLE_SIGNING_IDENTITY:-}" ]; then
    apple="$(security find-identity -v -p codesigning 2>/dev/null | awk '/"Apple Development: /{print $2}')"
    if [ "$(echo "$apple" | awk 'NF{c++} END{print c+0}')" = "1" ]; then APPLE_SIGNING_IDENTITY="$apple"
    elif security find-identity -p codesigning 2>/dev/null | grep -q "Kaapi Local Signing"; then APPLE_SIGNING_IDENTITY="Kaapi Local Signing"
    else APPLE_SIGNING_IDENTITY="-"; fi
  fi
  export APPLE_SIGNING_IDENTITY
  if [ "$APPLE_SIGNING_IDENTITY" = "-" ]; then
    echo "!! Ad-hoc signing: macOS will forget Microphone/Accessibility after every rebuild."
    echo "!! Run once:  bash scripts/macos-local-signing.sh   then build again."
  else
    echo "Signing with: $APPLE_SIGNING_IDENTITY"
  fi
fi

cargo tauri build "$@"
echo
echo "Installers are in: $HERE/target/release/bundle/"
