#!/usr/bin/env bash
# Assemble a double-clickable PhutKrub.app from the release binary you already built (ad-hoc
# signed; no DMG, no notarization).
#
#   cargo build --release -p deckcraft
#   packaging/macos/local-app.sh [DEST]          # DEST defaults to ~/Applications/PhutKrub.app
set -euo pipefail
# shellcheck source=../common.sh
. "$(dirname "${BASH_SOURCE[0]}")/../common.sh"
HERE="$ROOT/packaging/macos"
APP="${1:-$HOME/Applications/PhutKrub.app}"
SHORT_VERSION="${VERSION%%-*}"
SHA="$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"
[ "$(basename "$APP")" = "PhutKrub.app" ] || { echo "error: DEST must end in PhutKrub.app" >&2; exit 2; }

BIN="$CARGO_TARGET_DIR/release/deckcraft"
[ -x "$BIN" ] || { echo "error: $BIN not found; run: cargo build --release -p deckcraft" >&2; exit 1; }

echo "==> assembling $APP from $BIN (commit $SHA)"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/DeckCraft"
"$ROOT/packaging/macos/phutkrub-icns.sh" "$APP/Contents/Resources/DeckCraft.icns"
copy_docs "$APP/Contents/Resources"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@SHORT_VERSION@/$SHORT_VERSION/g" -e "s/@BUILD_SHA@/$SHA/g" \
  "$HERE/Info.plist.in" >"$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist"
mkdir -p "$APP/Contents/Resources/en.lproj" "$APP/Contents/Resources/th.lproj"
printf '"CFBundleDisplayName" = "PhutKrub";\n"CFBundleName" = "PhutKrub";\n' >"$APP/Contents/Resources/en.lproj/InfoPlist.strings"
printf '"CFBundleDisplayName" = "พูดครับ";\n"CFBundleName" = "พูดครับ";\n' >"$APP/Contents/Resources/th.lproj/InfoPlist.strings"
plutil -lint "$APP/Contents/Resources/en.lproj/InfoPlist.strings" "$APP/Contents/Resources/th.lproj/InfoPlist.strings"
printf 'APPL????' >"$APP/Contents/PkgInfo"

xattr -cr "$APP"
codesign --force --sign - --timestamp=none --options runtime --entitlements "$HERE/entitlements.plist" "$APP/Contents/MacOS/DeckCraft"
codesign --force --sign - --timestamp=none --options runtime --entitlements "$HERE/entitlements.plist" "$APP"
codesign --verify --strict --deep --verbose=2 "$APP"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$APP" >/dev/null 2>&1 || true
echo "==> done: $APP"
