#!/bin/bash
# Measure the Apple Intelligence organizer on fixture exports. Needs Apple Intelligence.
# Usage: scripts/organizer-eval.sh [runs per mode, default 3]
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
runs="${1:-3}"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
engine="$root/rust/target/aarch64-apple-darwin/release/editr-engine"
test -x "$engine" || "$root/scripts/build-rust.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
eval_dir="$root/scripts/organizer-eval"
xcrun swiftc -swift-version 6 -target arm64-apple-macos26.0 -O -o "$work/organizer-eval" \
  "$eval_dir/main.swift" "$root/macos/EditR/Intelligence/MemoryOrganizerService.swift" \
  "$root/macos/EditR/Bridge/EditrEngineClient.swift"
fixtures="$eval_dir/fixtures"
failed=0
total=0
for mode in direct approval; do
  for i in $(seq "$runs"); do
    run="$work/$mode-$i"
    total=$((total + 1))
    echo "== $mode, run $i"
    "$work/organizer-eval" "$engine" "$mode" "$run" "$fixtures/chatgpt-export.md" \
      "$fixtures/chatgpt-export.md" "$fixtures/gemini-export.md" || exit $?
    /usr/bin/python3 "$eval_dir/score.py" "$run" --gemini || failed=$((failed + 1))
    # Exports that put a date before each line, with "about me" sections such as Identity.
    dated="$work/$mode-$i-dated"
    total=$((total + 1))
    "$work/organizer-eval" "$engine" "$mode" "$dated" "$fixtures/dated-lines-export.md" || exit $?
    /usr/bin/python3 "$eval_dir/score.py" "$dated" --dated || failed=$((failed + 1))
    # A project export with roles, outcomes, teammates, a combined statement and a finished project.
    projects="$work/$mode-$i-projects"
    total=$((total + 1))
    "$work/organizer-eval" "$engine" "$mode" "$projects" "$fixtures/project-details-export.md" || exit $?
    /usr/bin/python3 "$eval_dir/score.py" "$projects" --projects || failed=$((failed + 1))
  done
done
echo "$((total - failed)) of $total runs scored full marks."
[[ $failed -eq 0 ]]
