#!/bin/bash
# End-to-end check of linking two Macs, with one EditR: the test app is linked to itself as
# "Studio Mac" (its own key pre-paired as a Mac device), so it serves and asks at once. An AI's
# MCP server then searches and reads both Macs' memories, labelled by device and limited to the
# AI's level here and this Mac's level there. EditR must not be running.
#
#   scripts/mac-link-e2e.sh            (after make app)
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
app="$root/build/Xcode/Build/Products/Release/EditR.app"
engine="$app/Contents/Helpers/editr-engine"
if pgrep -x EditR >/dev/null; then
  echo "Quit EditR first: the test runs its own EditR on the phone port." >&2
  exit 1
fi
work=$(mktemp -d)
pid=""
cleanup() {
  [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT
export EDITR_SUPPORT_DIR="$work/support"
companion="$EDITR_SUPPORT_DIR/Companion"
mkdir -p "$work/vault" "$companion"
cp -R "$root/rust/crates/editr-engine/tests/fixtures/search/." "$work/vault/"
printf -- '---\ntitle: Diary\nsensitivity: private\n---\n# Diary\n\n- A private thought about rowing. _(user)_\n' > "$work/vault/knowledge/diary.md"
printf -- '---\ntitle: Family\nsensitivity: personal\n---\n# Family\n\n- Sister rows at university. _(user)_\n' > "$work/vault/knowledge/family.md"
printf -- '---\ntitle: Boats\n---\n# Boats\n\n- Prefers rowing boats to sailing. _(user)_\n' > "$work/vault/knowledge/boats.md"
"$engine" vault init --path "$work/vault" --name "Test" --json >/dev/null
"$engine" access set --client device:e2e-mac --level personal --json >/dev/null
"$engine" access set --client e2e-normal-ai --level normal --json >/dev/null
"$engine" access set --client e2e-private-ai --level private --json >/dev/null

# The Mac's own key, made as EditR makes it, so it can be paired with itself before launch.
secret=$(uuidgen | tr -d -)
printf '%s' "$secret" > "$companion/identity.secret"
/usr/bin/openssl ecparam -name prime256v1 -genkey -noout -out "$work/key.pem"
/usr/bin/openssl req -new -x509 -key "$work/key.pem" -subj "/CN=EditR" -days 2 -sha256 -out "$work/cert.pem"
/usr/bin/openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -name EditR -passout "pass:$secret" -out "$companion/identity.p12"
fp=$(/usr/bin/openssl x509 -in "$work/cert.pem" -outform der | shasum -a 256 | cut -d' ' -f1)
# The key that signs answers to permission requests, as pairing sends it (unused here).
/usr/bin/openssl ecparam -name prime256v1 -genkey -noout -out "$work/answer.pem"
answer_key=$(/usr/bin/openssl ec -in "$work/answer.pem" -pubout -conv_form uncompressed -outform DER 2>/dev/null | tail -c 65 | base64)
cat > "$companion/devices.json" <<EOF
[{"id": "e2e-mac", "name": "Laptop", "model": "Mac", "kind": "mac", "fingerprint": "$fp", "answerKey": "$answer_key",
  "paired": "2026-01-01T00:00:00Z", "changes": "read", "approve": false, "chat": "off", "requests": "off"}]
EOF
cat > "$companion/links.json" <<EOF
[{"id": "e2e-mac", "name": "Studio Mac", "fingerprint": "$fp", "hosts": ["127.0.0.1"], "port": 47820,
  "paired": "2026-01-01T00:00:00Z"}]
EOF

before=$(cd "$work/vault" && find . -type f -name '*.md' -exec shasum {} + | sort | shasum)
"$app/Contents/MacOS/EditR" -companionEnabled YES -shareLinkedMac e2e-mac >"$work/app.log" 2>&1 &
pid=$!
for _ in $(seq 1 60); do
  lsof -nP -iTCP:47820 -sTCP:LISTEN >/dev/null 2>&1 && break
  sleep 0.5
done
lsof -nP -iTCP:47820 -sTCP:LISTEN >/dev/null || { echo "EditR didn't start listening." >&2; exit 1; }

python3 -I - "$engine" <<'EOF'
import json, subprocess, sys
engine = sys.argv[1]
failures = 0
def check(ok, what):
    global failures
    print(("ok   " if ok else "FAIL ") + what)
    failures += 0 if ok else 1

class AI:
    def __init__(self, name):
        self.p = subprocess.Popen([engine, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.n = 0
        self.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": name, "version": "1"}})
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n"); self.p.stdin.flush()
    def rpc(self, method, params):
        self.n += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n"); self.p.stdin.flush()
        while True:
            m = json.loads(self.p.stdout.readline())
            if m.get("id") == self.n: return m
    def tool(self, name, args):
        r = self.rpc("tools/call", {"name": name, "arguments": args})["result"]
        text = r["content"][0]["text"]
        return (not r.get("isError")), (json.loads(text) if text.startswith(("{", "[")) else text)
    def close(self): self.p.terminate()

def paths(results):
    return {r.get("path") for r in (results if isinstance(results, list) else results.get("results", []))}

ai = AI("e2e-normal-ai")
ok, view = ai.tool("get_brain_overview", {})
devices = view.get("devices", {}) if ok else {}
check(devices.get("other_devices", [{}])[0].get("device") == "Studio Mac", "the overview names the other Mac")
check("memory_map" in devices.get("other_devices", [{}])[0], "the overview carries the other Mac's memory map")
check("Studio Mac" in devices.get("how", ""), "the overview says how to tell the Macs apart")
ok, found = ai.tool("search_memory", {"query": "rowing"})
rows = found.get("devices", []) if ok else []
check(len(rows) == 2 and rows[0].get("this_device") is True and rows[1].get("device") == "Studio Mac", "search returns each Mac's results, labelled")
other = paths(rows[1].get("results", [])) if len(rows) == 2 else set()
check("knowledge/boats.md" in other, "a normal memory on the other Mac is found")
check("knowledge/family.md" not in other and "knowledge/diary.md" not in other, "a normal-level AI sees no personal or private memories there")
ok, note = ai.tool("read_note", {"path": "knowledge/boats.md", "device": "Studio Mac"})
check(ok and note.get("device") == "Studio Mac" and "rowing boats" in json.dumps(note.get("note")), "read_note reads a note from the other Mac")
ok, note = ai.tool("read_note", {"path": "knowledge/family.md", "device": "Studio Mac"})
check(not ok, "a normal-level AI can't read a personal note there")
ok, note = ai.tool("read_note", {"path": "knowledge/boats.md", "device": "Office Mac"})
check(not ok and "Studio Mac" in str(note), "a Mac that isn't open is refused, naming the one that is")
ai.close()

ai = AI("e2e-private-ai")
ok, found = ai.tool("search_memory", {"query": "rowing"})
rows = found.get("devices", []) if ok else []
mine = paths(rows[0].get("results", [])) if rows else set()
other = paths(rows[1].get("results", [])) if len(rows) == 2 else set()
check("knowledge/diary.md" in mine, "a private-level AI sees private memories on this Mac")
check("knowledge/family.md" in other, "the other Mac shares personal memories with this Mac")
check("knowledge/diary.md" not in other, "the other Mac keeps private memories it doesn't share with this Mac")
ai.close()
sys.exit(1 if failures else 0)
EOF
# Nothing from the other Mac was saved here.
after=$(cd "$work/vault" && find . -type f -name '*.md' -exec shasum {} + | sort | shasum)
[ "$before" = "$after" ] || { echo "FAIL reading the other Mac changed memories here"; exit 1; }
echo "ok   nothing from the other Mac was saved"
echo "Mac link end-to-end: all checks passed."
