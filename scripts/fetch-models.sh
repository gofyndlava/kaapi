#!/bin/bash
# Download the model files that installers bundle into
# src-tauri/resources/models, so a local build works offline from the first launch.
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$HERE/src-tauri/resources/models"
BASE="https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models"
mkdir -p "$DEST"
# Kannada / Telugu / Tamil / Malayalam, Hindi / Marathi / Urdu, English (+ Spanish, Italian, Portuguese), and the VAD.
# Must match lang::BUNDLED_PACKS.
for f in ta-te-kn-ml.tzf.gz hi-mr-ur.tzf.gz en-es-it-pt.tzf.gz silero_vad.onnx.gz; do
  if [ -s "$DEST/$f" ]; then echo "have $f"; continue; fi
  echo "downloading $f ..."
  curl -fL --retry 3 -o "$DEST/$f.part" "$BASE/$f"
  mv "$DEST/$f.part" "$DEST/$f"
done
# sanity: each pack is 30-38 MB
for p in ta-te-kn-ml hi-mr-ur en-es-it-pt; do
  size=$(wc -c < "$DEST/$p.tzf.gz")
  [ "$size" -gt 20000000 ] || { echo "model download $p looks wrong ($size bytes)"; exit 1; }
done
echo "ok: $(ls "$DEST")"
