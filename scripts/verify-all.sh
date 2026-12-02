#!/bin/bash
# End-to-end verification. The smoke tests and the Release app use the same helper binary.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
export CARGO_HOME="${EDITR_CARGO_HOME:-${CARGO_HOME:-$root/rust/.cargo-cache}}"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
work=$(mktemp -d)
export EDITR_SUPPORT_DIR="$work/support"
trap 'rm -rf "$work"' EXIT

cd "$root/rust"
cargo test --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
/usr/bin/python3 crates/editr-core/tests/sql_resources.py

# Build exactly as Xcode's script phase does, then test a frozen copy of that binary.
"$root/scripts/build-rust.sh"
tested="$work/editr-engine"
cp target/aarch64-apple-darwin/release/editr-engine "$tested"
ls -lh "$tested"
/usr/bin/python3 "$root/scripts/mcp-smoke.py" "$tested"
/usr/bin/python3 "$root/scripts/atlas-smoke.py" "$tested"

"$root/scripts/swift-regressions.sh"
"$root/scripts/build-macos.sh"
app="$root/build/Xcode/Build/Products/Release/EditR.app"
engine="$app/Contents/Helpers/editr-engine"
test -x "$app/Contents/MacOS/EditR"
test -x "$engine"
cmp "$tested" "$engine" || {
  echo "The embedded helper differs from the smoke-tested binary." >&2
  exit 1
}
"$engine" --help >/dev/null
EDITR_SUPPORT_DIR="$work/support" "$engine" config get --json | /usr/bin/python3 -c 'import json,sys; x=json.load(sys.stdin); assert x["ok"] and x["data"]["write_mode"]=="approval" and not x["data"]["enable_menu_bar_utility"]'
/usr/bin/codesign --verify --deep --strict "$app"
printf 'Verified %s\n' "$app"

# EditR for Android, when the Android SDK is installed.
if [ -d "${ANDROID_HOME:-$HOME/Library/Android/sdk}/platforms" ]; then
  make -C "$root" android
else
  echo "Android SDK not found: skipping EditR for Android."
fi
