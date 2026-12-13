#!/bin/bash
# Creates "EditR Local Signing", a self-signed code-signing identity in the login keychain, so
# local builds keep the same signature and macOS keeps Screen Recording and Accessibility for
# EditR across reinstalls. Ad-hoc builds get a new identity each time, so macOS forgets them.
# Run once per Mac. The private key never leaves the keychain, and only codesign may use it.
set -euo pipefail
name="EditR Local Signing"
keychain="$HOME/Library/Keychains/login.keychain-db"
if security find-certificate -c "$name" "$keychain" >/dev/null 2>&1; then
  echo "$name already exists."
  exit 0
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# LibreSSL's PKCS#12 is the format `security import` reads on every macOS.
ssl=/usr/bin/openssl
cat > "$work/cert.cnf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $name
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
EOF
"$ssl" req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$work/cert.cnf" \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
pass=$("$ssl" rand -hex 24)
"$ssl" pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -name "$name" \
  -out "$work/identity.p12" -passout "pass:$pass"
security import "$work/identity.p12" -k "$keychain" -P "$pass" -T /usr/bin/codesign >/dev/null
echo "Created $name in the login keychain."
