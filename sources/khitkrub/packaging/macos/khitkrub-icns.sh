#!/usr/bin/env bash
# The macOS app icon (.icns) from KhitKrub's glass ค on Apple's grid
# (assets/app-icon/khitkrub-macos-1024.png).
#
#   packaging/macos/khitkrub-icns.sh OUT.icns
set -euo pipefail
out="$1"
root="$(cd "$(dirname "$0")/../.." && pwd)"
png="$root/assets/app-icon/khitkrub-macos-1024.png"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
set="$work/KhitKrub.iconset"
mkdir -p "$set"
for s in 16 32 128 256 512; do
  sips -z "$s" "$s" "$png" --out "$set/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z "$d" "$d" "$png" --out "$set/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$out"
