#!/bin/bash
# One-time: create a local, self-signed code-signing identity ("Kaapi Local Signing").
#
# Why: macOS ties Accessibility / Input Monitoring / Microphone permissions to an app's code signature.
# An ad-hoc signature (the default) changes on EVERY rebuild, so permissions silently stop working
# (text reaches history but is never pasted). A stable identity keeps the grants across rebuilds.
# VoiceInk's build uses the same idea with an Apple Development certificate.
#
# If you already have an "Apple Development" certificate (free Apple ID in Xcode), you can skip this:
# scripts/build-local.sh finds and uses it automatically.
set -euo pipefail

NAME="Kaapi Local Signing"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

if security find-identity -p codesigning 2>/dev/null | grep -q "$NAME"; then
  echo "Identity '$NAME' already exists. Nothing to do."; exit 0
fi

tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
cat > "$tmp/cert.conf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
EOF

# /usr/bin/openssl (LibreSSL) writes a .p12 that macOS 'security import' can read.
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout "$tmp/key.pem" -out "$tmp/cert.pem" -config "$tmp/cert.conf" 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey "$tmp/key.pem" -in "$tmp/cert.pem" \
  -out "$tmp/id.p12" -name "$NAME" -passout pass:kaapi

security import "$tmp/id.p12" -k "$KEYCHAIN" -P kaapi -T /usr/bin/codesign >/dev/null
echo "Trusting the certificate for code signing (macOS will ask for your password / Touch ID)..."
security add-trusted-cert -r trustRoot -p codeSign -k "$KEYCHAIN" "$tmp/cert.pem"

echo
security find-identity -p codesigning | grep "$NAME" || { echo "Identity not found after import."; exit 1; }
echo
echo "Done. Now run:  bash scripts/build-local.sh"
echo "(The first build may show a keychain prompt: choose 'Always Allow' for codesign.)"
