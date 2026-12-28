#!/bin/bash
# One-time prep before publishing: copies the GPL-3.0 license text (from the tinyasr checkout) next to the code.
# Kaapi links tinyasr, which is GPL-3.0-or-later, so Kaapi must be released under the same license.
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
TINY="${TINYASR_DIR:-$HOME/src/tinyasr}"
[ -f "$TINY/LICENSE" ] || { echo "No LICENSE in $TINY"; exit 1; }
cp "$TINY/LICENSE" "$HERE/LICENSE"
head -3 "$HERE/LICENSE"
echo "LICENSE written. Next:  git init && git add . && git commit -m 'Kaapi 0.2.0'"
