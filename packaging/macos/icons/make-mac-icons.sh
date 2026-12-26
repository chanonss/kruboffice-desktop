#!/usr/bin/env bash
# Render KrubOffice's own macOS icon (a 1024 px PNG, committed; build-app.sh packs it into .icns).
#
# The programs' icons beside it (<app>-macos-1024.png) are 3D glass renders: packaging/logo/install.py writes them.
# All of them sit on Apple's grid: an 824/1024 rounded square with a transparent margin, the size of the other apps
# in the Dock. Don't feed build-app.sh the full-bleed <app>-512.png or the web's maskable icon: macOS then shows
# those icons too large (the apps) or as a small logo in a white square (KrubOffice).
#
# Needs resvg (brew install resvg):
#   packaging/macos/icons/make-mac-icons.sh
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
command -v resvg >/dev/null || { echo "error: resvg not found (brew install resvg)" >&2; exit 1; }
resvg -w 1024 -h 1024 "$DIR/kruboffice-macos.svg" "$DIR/kruboffice-macos-1024.png"
