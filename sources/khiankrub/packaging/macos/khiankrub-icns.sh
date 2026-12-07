#!/usr/bin/env bash
# The macOS app icon (.icns) from KhianKrub's glass ข on Apple's grid
# (assets/app-icon/khiankrub-macos-1024.png: the 824/1024 rounded square with a transparent margin,
# the size of the other apps in the Dock), the same picture the KrubOffice launcher packs for its
# KhianKrub, so every KhianKrub shows the same icon in the Dock (owner, 2026-11-16 and 2026-12-05:
# the full-bleed khiankrub-512.png made the icon larger than other Mac apps). The PNG comes from
# kruboffice-desktop packaging/macos/icons/make-mac-icons.sh.
#
#   packaging/macos/khiankrub-icns.sh OUT.icns
set -euo pipefail
out="$1"
root="$(cd "$(dirname "$0")/../.." && pwd)"
png="$root/assets/app-icon/khiankrub-macos-1024.png"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
set="$work/KhianKrub.iconset"
mkdir -p "$set"
for s in 16 32 128 256 512; do
  sips -z "$s" "$s" "$png" --out "$set/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z "$d" "$d" "$png" --out "$set/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$out"
