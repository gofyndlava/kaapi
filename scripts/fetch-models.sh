#!/bin/bash
# Download the model files that installers bundle (Kannada / Telugu / Tamil / Malayalam pack + VAD) into
# src-tauri/resources/models, so a local build works offline from the first launch.
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$HERE/src-tauri/resources/models"
BASE="https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models"
mkdir -p "$DEST"
for f in ta-te-kn-ml.tzf.gz silero_vad.onnx.gz; do
  if [ -s "$DEST/$f" ]; then echo "have $f"; continue; fi
  echo "downloading $f ..."
  curl -fL --retry 3 -o "$DEST/$f.part" "$BASE/$f"
  mv "$DEST/$f.part" "$DEST/$f"
done
# sanity: the pack is ~37 MB
size=$(wc -c < "$DEST/ta-te-kn-ml.tzf.gz")
[ "$size" -gt 20000000 ] || { echo "model download looks wrong ($size bytes)"; exit 1; }
echo "ok: $(ls "$DEST")"
