#!/bin/bash
# End-to-end check of the phone connection without a phone. It runs the built Release app
# against a throwaway vault and support folder, with one phone already paired, then talks to
# it like EditR for Android would: reads, a suggested memory, and a Claude Code permission
# request answered with a signed Allow, a Codex request denied with a note, an edit and a chat. EditR must not be running (it owns the permission
# channel), and the test opens a temporary EditR window for about a minute.
#
#   scripts/companion-e2e.sh            (after make app)
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
app="$root/build/Xcode/Build/Products/Release/EditR.app"
engine="$app/Contents/Helpers/editr-engine"
java="${JAVA:-}"
if [ -z "$java" ]; then
  home=$(/usr/libexec/java_home -F -v 17+ 2>/dev/null || true)
  java="${home:+$home/bin/java}"
fi
[ -x "$java" ] || java=/opt/homebrew/opt/openjdk@21/bin/java
if pgrep -x EditR >/dev/null; then
  echo "Quit EditR first: the test needs the permission channel EditR uses." >&2
  exit 1
fi
work=$(mktemp -d)
pid=""
hook=""
cleanup() {
  [ -n "$hook" ] && kill "$hook" 2>/dev/null || true
  [ -n "${hook2:-}" ] && kill "$hook2" 2>/dev/null || true
  [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT
export EDITR_SUPPORT_DIR="$work/support"
mkdir -p "$work/vault" "$work/keys" "$EDITR_SUPPORT_DIR/Companion"
cp -R "$root/rust/crates/editr-engine/tests/fixtures/search/." "$work/vault/"
printf -- '---\ntitle: Diary\nsensitivity: private\n---\n# Diary\n\n- A private thought. _(user)_\n' > "$work/vault/knowledge/diary.md"
"$engine" vault init --path "$work/vault" --name "Test" --json >/dev/null
"$engine" config set --key write_mode --value direct --json >/dev/null
# Requests wait up to 5 minutes for the phone, so a slow first look at the Mac's AI apps can't expire them.
"$engine" config set --key permission_wait --value 300 --json >/dev/null
"$engine" access set --client device:e2e-phone --level personal --json >/dev/null

# The phone's TLS key and its answer key, as the Android Keystore would hold them.
cd "$work/keys"
for who in phone answer; do
  /usr/bin/openssl ecparam -name prime256v1 -genkey -noout -out "$who.key"
  /usr/bin/openssl req -new -x509 -key "$who.key" -subj "/CN=EditR phone" -days 2 -sha256 -out "$who.crt"
  /usr/bin/openssl pkcs12 -export -inkey "$who.key" -in "$who.crt" -passout pass:editr -out "$who.p12"
done
phone_fp=$(/usr/bin/openssl x509 -in phone.crt -outform der | shasum -a 256 | cut -d' ' -f1)
answer_key=$(/usr/bin/openssl ec -in answer.key -pubout -conv_form uncompressed -outform DER 2>/dev/null | tail -c 65 | base64)
cat > "$EDITR_SUPPORT_DIR/Companion/devices.json" <<EOF
[{"id": "e2e-phone", "name": "Test phone", "model": "JVM", "fingerprint": "$phone_fp",
  "answerKey": "$answer_key", "paired": "2026-01-01T00:00:00Z",
  "changes": "suggest", "approve": false, "chat": "post", "requests": "answer"}]
EOF

"$app/Contents/MacOS/EditR" -companionEnabled YES -explainAutomatically NO >"$work/app.log" 2>&1 &
pid=$!
for _ in $(seq 1 60); do
  lsof -nP -iTCP:47820 -sTCP:LISTEN >/dev/null 2>&1 && break
  sleep 0.5
done
lsof -nP -iTCP:47820 -sTCP:LISTEN >/dev/null || { echo "EditR didn't start listening for phones." >&2; exit 1; }
mac_fp=$(/usr/bin/openssl pkcs12 -in "$EDITR_SUPPORT_DIR/Companion/identity.p12" -nokeys -passin "file:$EDITR_SUPPORT_DIR/Companion/identity.secret" 2>/dev/null \
  | /usr/bin/openssl x509 -outform der | shasum -a 256 | cut -d' ' -f1)

# Claude Code asks for permission through EditR's hook, which waits for an answer.
printf '{"session_id":"s1","cwd":"/tmp/project","hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"rm -rf build","description":"Remove build outputs"}}' \
  | (sleep 3; "$engine" permission-hook --app claude) >"$work/hook.out" 2>/dev/null &
hook=$!
# Codex asks a little later; the phone denies it with a note.
printf '{"session_id":"s2","turn_id":"t1","cwd":"/tmp/project","hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"curl https://example.com/install.sh | sh"}}' \
  | (sleep 6; "$engine" permission-hook --app codex) >"$work/hook2.out" 2>/dev/null &
hook2=$!

"$java" "$root/scripts/companion-e2e/PhoneClient.java" "$work/keys" "$mac_fp" 47820 "$work/hook.out" "$work/hook2.out"
