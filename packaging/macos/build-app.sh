#!/usr/bin/env bash
# Build KrubOffice.app for macOS: the launcher with KhianKrub, KhitKrub, PhutKrub and KaeKrub inside.
#
#   KrubOffice.app/Contents/MacOS/kruboffice            the launcher (Start Center, file dispatch)
#   KrubOffice.app/Contents/Helpers/KhianKrub.app       documents      (from ../khiankrub)
#   KrubOffice.app/Contents/Helpers/KhitKrub.app        spreadsheets   (from ../khitkrub)
#   KrubOffice.app/Contents/Helpers/PhutKrub.app        presentations  (from ../phutkrub)
#   KrubOffice.app/Contents/Helpers/KaeKrub.app         PDF            (from ../kaekrub)
#
# KrubOffice.app declares every file type the programs open, so Finder sends those files to
# KrubOffice, which passes each to its program. The helpers declare no file types of their own,
# so Finder doesn't offer them separately.
#
# Usage: packaging/macos/build-app.sh [--skip-build] [--universal] [--out DIR]
#   --universal                                 one app for Apple silicon and Intel (needs both Rust targets)
#   KHIANKRUB_SRC, KHITKRUB_SRC, PHUTKRUB_SRC, KAEKRUB_SRC   source folders (default: siblings of this repo)
#   KAEKRUB_INPUTS                              what packaging/kaekrub-inputs.sh made (default: ../kaekrub-inputs)
#   MACOS_SIGN_IDENTITY                         codesign identity; default "-" (ad-hoc)
# Without --universal it builds for this Mac's architecture only.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SUITE_ROOT="$(cd "$ROOT/.." && pwd)"
KHIANKRUB_SRC="${KHIANKRUB_SRC:-$SUITE_ROOT/khiankrub}"
KHITKRUB_SRC="${KHITKRUB_SRC:-$SUITE_ROOT/khitkrub}"
PHUTKRUB_SRC="${PHUTKRUB_SRC:-$SUITE_ROOT/phutkrub}"
KAEKRUB_SRC="${KAEKRUB_SRC:-$SUITE_ROOT/kaekrub}"
KAEKRUB_INPUTS="${KAEKRUB_INPUTS:-$SUITE_ROOT/kaekrub-inputs}"
OUT="$ROOT/dist"
BUILD=1
UNIVERSAL=0
while [ $# -gt 0 ]; do
    case "$1" in
        --skip-build) BUILD=0 ;;
        --universal) UNIVERSAL=1 ;;
        --out) shift; OUT="$1" ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done
SIGN="${MACOS_SIGN_IDENTITY:--}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"

# The programs' own version numbers (the web releases they come from).
khian_version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$KHIANKRUB_SRC/Cargo.toml" | head -1)"
khit_version="$(sed -n 's/^pub const APP_VERSION: &str = "\(.*\)";$/\1/p' "$KHITKRUB_SRC/crates/ui-egui/src/lib.rs")"
phut_version="$(sed -n 's/^pub const APP_VERSION: &str = "\(.*\)";$/\1/p' "$PHUTKRUB_SRC/crates/ui-egui/src/lib.rs")"
kae_version="$(sed -n 's/^pub(crate) const VERSION: &str = "\(.*\)";$/\1/p' "$KAEKRUB_SRC/crates/ui-egui/src/dialogs/about.rs")"
for v in "$VERSION" "$khian_version" "$khit_version" "$phut_version" "$kae_version"; do
    [ -n "$v" ] || { echo "error: a version number is missing" >&2; exit 1; }
done
for d in craft-fonts/fonts craft-i18n/locales fonts; do
    test -d "$KAEKRUB_INPUTS/$d" || { echo "error: $KAEKRUB_INPUTS/$d is missing; run packaging/kaekrub-inputs.sh first" >&2; exit 1; }
done

# Each program's About shows its source commit (instead of "development build").
export WORDCRAFT_BUILD_SHA="$(git -C "$KHIANKRUB_SRC" rev-parse HEAD 2>/dev/null || true)"
export GRIDCRAFT_BUILD_SHA="$(git -C "$KHITKRUB_SRC" rev-parse HEAD 2>/dev/null || true)"
export DECKCRAFT_BUILD_SHA="$(git -C "$PHUTKRUB_SRC" rev-parse HEAD 2>/dev/null || true)"

# Build one program; prints the path of its binary (a universal one with --universal).
#   build_bin SRC_DIR PACKAGE BINARY [TARGET_DIR]
build_bin() {
    local src="$1" pkg="$2" bin="$3" tdir="${4:-$1/target}"
    if [ "$UNIVERSAL" = 1 ]; then
        if [ "$BUILD" = 1 ]; then
            (cd "$src" && CARGO_TARGET_DIR="$tdir" cargo build --release -p "$pkg" --target aarch64-apple-darwin --target x86_64-apple-darwin >&2)
        fi
        mkdir -p "$tdir/universal"
        lipo -create "$tdir/aarch64-apple-darwin/release/$bin" "$tdir/x86_64-apple-darwin/release/$bin" -output "$tdir/universal/$bin"
        echo "$tdir/universal/$bin"
    else
        if [ "$BUILD" = 1 ]; then
            (cd "$src" && CARGO_TARGET_DIR="$tdir" cargo build --release -p "$pkg" >&2)
        fi
        echo "$tdir/release/$bin"
    fi
}
LAUNCHER="$(build_bin "$ROOT" kruboffice kruboffice "${CARGO_TARGET_DIR:-$ROOT/target}")"
KHIAN_BIN="$(build_bin "$KHIANKRUB_SRC" wordcraft wordcraft)"
KHIT_BIN="$(build_bin "$KHITKRUB_SRC" gridcraft gridcraft)"
PHUT_BIN="$(build_bin "$PHUTKRUB_SRC" deckcraft deckcraft)"
# KaeKrub embeds its own font and translation folders, and its C code must be told the oldest macOS it runs on.
KAE_BIN="$(export CRAFT_FONTS_DIR="$KAEKRUB_INPUTS/craft-fonts" CRAFT_FONTS_REQUIRED=1 CRAFT_I18N_DIR="$KAEKRUB_INPUTS/craft-i18n" MACOSX_DEPLOYMENT_TARGET=11.0
    KAEKRUB_BUILD="$(git -C "$KAEKRUB_SRC" rev-parse --short=7 HEAD 2>/dev/null || true)"; export KAEKRUB_BUILD
    build_bin "$KAEKRUB_SRC" pdfcraft pdfcraft)"
for f in "$LAUNCHER" "$KHIAN_BIN" "$KHIT_BIN" "$PHUT_BIN" "$KAE_BIN"; do
    test -x "$f" || { echo "error: $f is missing; build first" >&2; exit 1; }
done

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# An .icns from one of our own 1024 px icons on Apple's grid (packaging/macos/icons, made by
# make-mac-icons.sh), drawn for KrubOffice; no upstream art. The Dock shows this bundle icon.
make_icns() {
    local png="$1" out="$2"
    local set
    set="$WORK/$(basename "$out" .icns).iconset"
    mkdir -p "$set"
    for s in 16 32 128 256 512; do
        sips -z "$s" "$s" "$png" --out "$set/icon_${s}x${s}.png" >/dev/null
        local d=$((s * 2))
        sips -z "$d" "$d" "$png" --out "$set/icon_${s}x${s}@2x.png" >/dev/null
    done
    iconutil -c icns "$set" -o "$out"
}

# Info.plist for a helper program (no document types: KrubOffice receives files for it).
helper_plist() {
    local name="$1" exe="$2" id="$3" version="$4"
    cat <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundleDisplayName</key><string>$name</string>
  <key>CFBundleExecutable</key><string>$exe</string>
  <key>CFBundleIdentifier</key><string>$id</string>
  <key>CFBundleIconFile</key><string>$name</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleDevelopmentRegion</key><string>th</string>
  <key>CFBundleLocalizations</key><array><string>th</string><string>en</string></array>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
EOF
}

APP="$OUT/KrubOffice.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Helpers"
cp "$LAUNCHER" "$APP/Contents/MacOS/kruboffice"
MAC_ICONS="$ROOT/packaging/macos/icons"
make_icns "$MAC_ICONS/kruboffice-macos-1024.png" "$APP/Contents/Resources/KrubOffice.icns"

# The Start Center's app icons (the apps' own glass artwork) and Sarabun (SIL OFL 1.1), its Thai
# fallback when the system has no Thai font. The font files are the ones the web apps use: from
# KhianKrub's web build when it has them, else from their source, Google Fonts' OFL repository.
mkdir -p "$APP/Contents/Resources/icons" "$APP/Contents/Resources/fonts"
cp "$KHIANKRUB_SRC/assets/app-icon/khiankrub-192.png" "$KHITKRUB_SRC/assets/app-icon/khitkrub-192.png" \
   "$PHUTKRUB_SRC/assets/app-icon/phutkrub-192.png" "$KAEKRUB_SRC/assets/app-icon/kaekrub-192.png" "$APP/Contents/Resources/icons/"
for f in Sarabun-Regular.ttf Sarabun-SemiBold.ttf OFL.txt; do
    if [ -f "$KHIANKRUB_SRC/dist/web/fonts/$f" ]; then
        cp "$KHIANKRUB_SRC/dist/web/fonts/$f" "$APP/Contents/Resources/fonts/$f"
    else
        curl -fsSL "https://raw.githubusercontent.com/google/fonts/main/ofl/sarabun/$f" -o "$APP/Contents/Resources/fonts/$f"
    fi
done

add_helper() {
    local name="$1" bin="$2" exe="$3" icon="$4" version="$5"
    local h="$APP/Contents/Helpers/$name.app"
    mkdir -p "$h/Contents/MacOS" "$h/Contents/Resources"
    cp "$bin" "$h/Contents/MacOS/$exe"
    make_icns "$icon" "$h/Contents/Resources/$name.icns"
    # KrubOffice.app's Info.plist names CFBundleTypeIconFile = $name for .docx/.xlsx/.pptx/.pdf, which
    # macOS looks for in the main bundle's Contents/Resources/.
    cp "$h/Contents/Resources/$name.icns" "$APP/Contents/Resources/$name.icns"
    helper_plist "$name" "$exe" "app.kruboffice.$(echo "$name" | tr '[:upper:]' '[:lower:]')" "$version" > "$h/Contents/Info.plist"
}
add_helper KhianKrub "$KHIAN_BIN" khiankrub "$MAC_ICONS/khiankrub-macos-1024.png" "$khian_version"
add_helper KhitKrub "$KHIT_BIN" khitkrub "$MAC_ICONS/khitkrub-macos-1024.png" "$khit_version"
add_helper PhutKrub "$PHUT_BIN" phutkrub "$MAC_ICONS/phutkrub-macos-1024.png" "$phut_version"
add_helper KaeKrub "$KAE_BIN" kaekrub "$MAC_ICONS/kaekrub-macos-1024.png" "$kae_version"

# KaeKrub's text recognition (Scan & OCR) reads its models from Contents/Resources/models, with their licences.
# It embeds Lomaputta, whose licence (GPL-2+ with the font exception) asks for its source beside it.
KAE_RES="$APP/Contents/Helpers/KaeKrub.app/Contents/Resources"
(cd "$KAEKRUB_SRC" && cargo xtask models "$KAE_RES/models" >&2)
rm -f "$KAE_RES"/models/*.part
mkdir -p "$KAE_RES/fonts"
cp "$KAEKRUB_INPUTS/fonts/LICENSE-Lomaputta.txt" "$KAEKRUB_INPUTS/fonts/LICENSE-GPL-2.0.txt" \
   "$KAEKRUB_INPUTS/fonts/Lomaputta-src-20100602.tar.gz" "$KAE_RES/fonts/"

# KrubOffice's Info.plist: one document type per program, with the extensions from the
# launcher's own table (packaging/types.txt, which a unit test keeps equal to it).
python3 -I "$ROOT/packaging/macos/info_plist.py" "$VERSION" "$khian_version" "$khit_version" "$phut_version" "$kae_version" \
    < "$ROOT/packaging/types.txt" > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null

# KrubOffice's licence (MIT OR Apache-2.0) and the notices of the open-source parts in this build.
cp "$ROOT/LICENSE-MIT" "$APP/Contents/Resources/LICENSE-MIT.txt"
cp "$ROOT/LICENSE-APACHE" "$APP/Contents/Resources/LICENSE-APACHE.txt"
notice_args=("$APP/Contents/Resources/THIRD-PARTY-NOTICES.txt" aarch64-apple-darwin "$ROOT:kruboffice" "$KHIANKRUB_SRC:wordcraft" "$KHITKRUB_SRC:gridcraft" "$PHUTKRUB_SRC:deckcraft" "$KAEKRUB_SRC:pdfcraft" --fonts "$KAEKRUB_INPUTS/craft-fonts/fonts" --fonts "$APP/Contents/Resources/fonts")
if [ -d "$KHIANKRUB_SRC/../craft-fonts/fonts" ]; then notice_args+=(--fonts "$KHIANKRUB_SRC/../craft-fonts/fonts"); fi
python3 -I "$ROOT/packaging/notices.py" "${notice_args[@]}"

# Smaller download: drop debugging symbols (the bundle was 233 MB unstripped).
strip -x "$APP/Contents/MacOS/kruboffice" "$APP"/Contents/Helpers/*.app/Contents/MacOS/*

# Sign inside out: the helpers, then the whole app. With a Developer ID identity, as Apple's notary
# service requires: the hardened runtime and a secure timestamp. Ad-hoc ("-", the default) for
# local builds.
if [ "$SIGN" = "-" ]; then
    sign_args=(--force --sign "$SIGN" --timestamp=none)
else
    sign_args=(--force --sign "$SIGN" --options runtime --timestamp)
fi
for h in "$APP"/Contents/Helpers/*.app; do
    codesign "${sign_args[@]}" "$h"
done
codesign "${sign_args[@]}" "$APP"
codesign --verify --deep --strict "$APP"
echo "Built $APP (KrubOffice $VERSION: KhianKrub $khian_version, KhitKrub $khit_version, PhutKrub $phut_version, KaeKrub $kae_version)"
