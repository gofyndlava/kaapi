#!/bin/bash
# Kaapi doctor (macOS): everything that decides whether the shortcut and pasting work, in one report.
#
#   bash scripts/doctor-macos.sh          writes ~/Library/Logs/app.kaapi.voice/doctor.txt and prints it
#   bash scripts/doctor-macos.sh --reset  also clears every stale Kaapi permission entry (all builds, and the old
#                                         Swift prototype), so macOS asks afresh for the copy you open next
#
# Reads only. --reset runs `tccutil reset All` for Kaapi's two bundle ids; nothing else is changed.
set -uo pipefail
OUT="$HOME/Library/Logs/app.kaapi.voice/doctor.txt"
mkdir -p "$(dirname "$OUT")"
IDS=("app.kaapi.voice" "dev.kaapi.voice")

{
echo "# Kaapi doctor  $(date '+%Y-%m-%d %H:%M:%S %z')"
echo
echo "## macOS"
sw_vers 2>/dev/null
uname -m

echo
echo "## Signing identities (a stable one keeps permissions across rebuilds)"
security find-identity -p codesigning 2>/dev/null | grep -E "Kaapi Local Signing|Apple Development|Developer ID" || echo "none: local builds would be ad-hoc"

echo
echo "## Kaapi copies on this Mac"
for id in "${IDS[@]}"; do
  mdfind "kMDItemCFBundleIdentifier == '$id'" 2>/dev/null | while read -r app; do
    echo "- $app  ($id)"
    codesign -dv --verbose=2 "$app" 2>&1 | grep -E "^(Identifier|Authority|Signature|CDHash|TeamIdentifier)=" | sed 's/^/    /'
    codesign -d -r- "$app" 2>&1 | grep -E "designated" | sed 's/^/    /'
    /usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$app/Contents/Info.plist" 2>/dev/null | sed 's/^/    version /'
  done
done

echo
echo "## Running"
pgrep -fl "Kaapi.app/Contents/MacOS" 2>/dev/null || echo "Kaapi is not running"

echo
echo "## Permissions as Kaapi last saw them (from its log)"
LOG="$HOME/Library/Logs/app.kaapi.voice/Kaapi.log"
grep -E "macOS permissions|key presses are arriving|shortcut listener|keyboard listener|new .*shortcut recorded|shortcut (pressed|released)|not pasted|tccutil" "$LOG" 2>/dev/null | tail -25

echo
echo "## Permission database (needs Full Disk Access for Terminal; skipped otherwise)"
for db in "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "/Library/Application Support/com.apple.TCC/TCC.db"; do
  sqlite3 "$db" "select service, client, auth_value from access where client like '%kaapi%';" 2>&1 | head -20 | sed "s|^|  $(basename "$(dirname "$(dirname "$db")")"): |"
done

echo
echo "## Models"
ls -la "$HOME/Library/Application Support/app.kaapi.voice/models" 2>/dev/null | awk 'NR>1{print "  "$5"  "$9}'
} > "$OUT" 2>&1

if [ "${1:-}" = "--reset" ]; then
  echo >> "$OUT"; echo "## Reset" >> "$OUT"
  osascript -e 'tell application "Kaapi" to quit' >/dev/null 2>&1
  for id in "${IDS[@]}"; do
    tccutil reset All "$id" >> "$OUT" 2>&1 && echo "cleared all permission entries for $id" >> "$OUT"
  done
  echo "Now open the newly installed Kaapi and allow each permission it asks for." >> "$OUT"
fi

cat "$OUT"
echo
echo "Saved to $OUT (Claude can read it there)."
