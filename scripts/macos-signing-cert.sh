#!/usr/bin/env bash
set -euo pipefail

name="${1:-RustCord Code Signing}"
out="${2:-rustcord-signing}"
umask 077
mkdir -p "$out"

openssl req -x509 -newkey rsa:3072 -sha256 -days 7300 -nodes \
  -keyout "$out/key.pem" -out "$out/cert.pem" -subj "/CN=$name" \
  -addext "basicConstraints=critical,CA:false" \
  -addext "keyUsage=critical,digitalSignature" \
  -addext "extendedKeyUsage=critical,codeSigning"

password="$(openssl rand -base64 24)"
legacy=()
openssl pkcs12 -help 2>&1 | grep -q -- -legacy && legacy=(-legacy)
openssl pkcs12 -export ${legacy[@]+"${legacy[@]}"} -inkey "$out/key.pem" -in "$out/cert.pem" \
  -name "$name" -out "$out/rustcord-signing.p12" -passout "pass:$password"
printf '%s' "$password" > "$out/p12-password.txt"
base64 < "$out/rustcord-signing.p12" | tr -d '\n' > "$out/p12-base64.txt"
rm "$out/key.pem"

echo "Created $out/rustcord-signing.p12"
echo "GitHub secret MACOS_SIGNING_P12      = contents of $out/p12-base64.txt"
echo "GitHub secret MACOS_SIGNING_PASSWORD = contents of $out/p12-password.txt"
echo "Local signing: security import $out/rustcord-signing.p12 -k ~/Library/Keychains/login.keychain-db -P \"\$(cat $out/p12-password.txt)\" -T /usr/bin/codesign"
