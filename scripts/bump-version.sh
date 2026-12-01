#!/bin/bash
# Set the app version and increment the build number: scripts/bump-version.sh 0.2.3
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
version="${1:?Usage: scripts/bump-version.sh X.Y.Z}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Use X.Y.Z" >&2; exit 1; }
project="$root/macos/EditR.xcodeproj/project.pbxproj"
build=$(grep -m1 -o 'CURRENT_PROJECT_VERSION = [0-9]*' "$project" | grep -o '[0-9]*$')
next=$((build + 1))
sed -i '' -E "s/MARKETING_VERSION = [0-9.]+;/MARKETING_VERSION = $version;/; s/CURRENT_PROJECT_VERSION = [0-9]+;/CURRENT_PROJECT_VERSION = $next;/" "$project"
if ! grep -q "^## $version" "$root/CHANGELOG.md"; then
  printf '%s\n' "/^## /i" "## $version (unreleased)" "" "- " "" "." "w" "q" | ed -s "$root/CHANGELOG.md"
fi
echo "EditR $version (build $next). Describe the release in CHANGELOG.md."
