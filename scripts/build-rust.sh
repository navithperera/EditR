#!/bin/bash
# Build the editr-engine helper for Apple Silicon and install it.
# Xcode's script phase and verify-all.sh both call this script. Cargo runs in a pinned,
# minimal environment so both callers produce the same binary. Xcode otherwise exports
# SDKROOT, deployment and compiler settings which would trigger a different rebuild.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
# Find the cargo the caller would use (Homebrew, rustup or a CI toolchain), then build with a
# minimal PATH around it so the system linker and tools are the same for every caller.
cargo_bin="$(PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH" command -v cargo)" ||
  { echo "Install Rust: cargo was not found." >&2; exit 1; }
build_path="$(dirname "$cargo_bin"):/usr/bin:/bin:/usr/sbin:/sbin"
cargo_home="${EDITR_CARGO_HOME:-${CARGO_HOME:-$root/rust/.cargo-cache}}"
developer_dir="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
target=aarch64-apple-darwin
cd "$root/rust"
env -i HOME="$HOME" PATH="$build_path" TMPDIR="${TMPDIR:-/tmp}" CARGO_HOME="$cargo_home" \
  ${RUSTUP_HOME:+RUSTUP_HOME="$RUSTUP_HOME"} ${RUSTUP_TOOLCHAIN:+RUSTUP_TOOLCHAIN="$RUSTUP_TOOLCHAIN"} \
  ${CARGO_NET_OFFLINE:+CARGO_NET_OFFLINE="$CARGO_NET_OFFLINE"} DEVELOPER_DIR="$developer_dir" MACOSX_DEPLOYMENT_TARGET=26.0 \
  "$cargo_bin" build --locked --release -p editr-engine --target "$target"
# Hardened Runtime: other processes can't inject code into the helper, which AI apps run directly.
# Signing the build output keeps the smoke-tested copy and the embedded copy byte-identical.
/usr/bin/codesign --force --options runtime --sign - "target/$target/release/editr-engine"
if [[ -n "${TARGET_BUILD_DIR:-}" ]]; then
  destination="$TARGET_BUILD_DIR/$CONTENTS_FOLDER_PATH/Helpers"
else
  destination="$root/build/Helpers"
fi
mkdir -p "$destination"
install -m 755 "target/$target/release/editr-engine" "$destination/editr-engine"
