#!/bin/bash
# End-to-end test of the speech pipeline (no GUI needed):
#   macOS `say` -> audio file -> Kaapi --transcribe (tinyasr) -> text
#
#   bash scripts/test.sh                       auto-test Kannada, Telugu, Tamil using installed macOS voices
#   bash scripts/test.sh my.wav kn             transcribe your own recording (kn | te | ta)
set -uo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${OUT_DIR:-$HOME/Applications}/Kaapi.app/Contents/MacOS/Kaapi"
[ -x "$BIN" ] || { echo "Build first:  bash scripts/build.sh"; exit 1; }

if [ $# -ge 2 ]; then
  "$BIN" --transcribe "$1" "$2"; exit $?
fi

pass=0; fail=0; skip=0
check() { # name, ok(0/1)
  if [ "$2" = "0" ]; then echo "  PASS  $1"; pass=$((pass+1)); else echo "  FAIL  $1"; fail=$((fail+1)); fi
}

echo "1) Model loads and knows kn / te / ta"
out="$("$BIN" --langs 2>&1)"; echo "$out" | sed 's/^/     /'
for c in kn te ta; do echo "$out" | grep -qiE "(^|[ ,:])$c([,-]| |$)" ; check "language code '$c' present" $?; done

echo "2) Speak -> transcribe (uses macOS voices; install more in System Settings > Accessibility > Spoken Content)"
tmp="$(mktemp -d)"
run() { # code locale phrase
  local code="$1" loc="$2" phrase="$3"
  local voice; voice="$(say -v '?' | grep -i " $loc " | head -1 | sed -E 's/ +[a-z]{2}_[A-Z]{2}.*//')"
  if [ -z "$voice" ]; then echo "  SKIP  $code: no macOS voice for $loc installed"; skip=$((skip+1)); return; fi
  say -v "$voice" -o "$tmp/$code.aiff" "$phrase" 2>/dev/null
  local text; text="$("$BIN" --transcribe "$tmp/$code.aiff" "$code" 2>/dev/null)"
  echo "     $code (voice: $voice) said: $phrase"
  echo "     $code heard: $text"
  [ -n "$text" ]; check "$code produced text" $?
}
run kn kn_IN "ನಮಸ್ಕಾರ ಇದು ಒಂದು ಪರೀಕ್ಷೆ"
run te te_IN "నమస్కారం ఇది ఒక పరీక్ష"
run ta ta_IN "வணக்கம் இது ஒரு சோதனை"
rm -rf "$tmp"

echo
echo "passed=$pass failed=$fail skipped=$skip"
echo "GUI checks (menu bar app): open Kaapi.app, then menu ☕ > 'Test paste', and dictate once. See ~/Library/Logs/Kaapi.log"
[ "$fail" = "0" ]
