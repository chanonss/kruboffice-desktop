#!/usr/bin/env bash
# Build the macOS and Linux installers on the owner's Mac, the same way the release workflow
# (.github/workflows/release.yml) builds them on GitHub, and run the same checks.
#
#   packaging/build-local.sh                  macOS and Linux
#   packaging/build-local.sh macos            the signed, notarized disk image only
#   packaging/build-local.sh linux            the .deb, AppImage and .rpm only
#
# Options:
#   --no-notarize     sign but don't send to Apple's notary service (a quick test, not for release)
#   --skip-checks     build only; skip the install-and-run checks
#
# Writes into dist/, with the workflow's file names:
#   KrubOffice-<version>-macos-universal.dmg
#   kruboffice_<version>_amd64.deb, KrubOffice-<version>-x86_64.AppImage, kruboffice-<version>-1.x86_64.rpm
#   SHA256SUMS (of the files above that this run built)
# Windows (.msi and the portable .zip) still needs WiX, which runs only on Windows: build it on GitHub with
#   gh workflow run release.yml -f only=windows
# This script only builds. It pushes nothing, tags nothing and publishes nothing.
#
# The three programs and craft-fonts are fetched at the commits pinned in packaging/sources.json into
# .local-release/src/ (kept between runs, so later builds are incremental), with this Mac's own git
# credentials for the private repositories. KRUBOFFICE_GIT_BASE changes where they come from (default
# https://github.com/; for SSH: KRUBOFFICE_GIT_BASE=git@github.com:).
#
# macOS needs Xcode's command-line tools, rustup and python3. Signing and notarization:
#   MACOS_SIGN_IDENTITY   "Developer ID Application: Name (TEAMID)"; default: the first such identity in the
#                         keychain; none found: ad-hoc signed (not for release, and notarization is skipped)
#   NOTARY_PROFILE        a keychain profile made once with `xcrun notarytool store-credentials`
#                         (or APPLE_API_KEY_PATH, APPLE_API_KEY_ID and APPLE_API_ISSUER_ID, see macos/notarize.sh)
#
# Linux needs Docker (OrbStack or Docker Desktop). It builds in an Ubuntu 22.04 amd64 container
# (packaging/linux/Dockerfile, the workflow's runner), under emulation on Apple silicon, so it is slower than
# on GitHub the first time; the cargo caches and target folders live in Docker volumes named kruboffice-*,
# so later runs are faster. `docker volume rm $(docker volume ls -q -f name=kruboffice-)` clears them.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
SRC="$ROOT/.local-release/src"
GIT_BASE="${KRUBOFFICE_GIT_BASE:-https://github.com/}"
IMAGE=kruboffice-linux-build

DO_MACOS=0
DO_LINUX=0
NOTARIZE=1
CHECKS=1
while [ $# -gt 0 ]; do
    case "$1" in
        macos) DO_MACOS=1 ;;
        linux) DO_LINUX=1 ;;
        --no-notarize) NOTARIZE=0 ;;
        --skip-checks) CHECKS=0 ;;
        -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown argument: $1 (see --help)" >&2; exit 2 ;;
    esac
    shift
done
if [ "$DO_MACOS" = 0 ] && [ "$DO_LINUX" = 0 ]; then DO_MACOS=1; DO_LINUX=1; fi

step() { printf '\n==> %s\n' "$*"; }
die() { echo "build-local.sh: $*" >&2; exit 1; }

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
[ -n "$VERSION" ] || die "version not found in Cargo.toml"
command -v python3 >/dev/null || die "python3 is required"
pinned() { python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))[sys.argv[2]][sys.argv[3]])' packaging/sources.json "$1" "$2"; }

# Preflight, before anything slow: what each platform needs.
if [ "$DO_MACOS" = 1 ]; then
    [ "$(uname -s)" = Darwin ] || die "the macOS build runs on a Mac only"
    for t in rustup cargo lipo codesign hdiutil xcrun; do command -v "$t" >/dev/null || die "$t is required for the macOS build"; done
    if [ -z "${MACOS_SIGN_IDENTITY:-}" ]; then
        MACOS_SIGN_IDENTITY="$(security find-identity -v -p codesigning 2>/dev/null \
            | sed -n 's/.*"\(Developer ID Application: .*\)"$/\1/p' | head -1)"
        MACOS_SIGN_IDENTITY="${MACOS_SIGN_IDENTITY:--}"
    fi
    export MACOS_SIGN_IDENTITY
    if [ "$MACOS_SIGN_IDENTITY" = "-" ]; then
        echo "warning: no Developer ID Application identity found: the Mac app will be ad-hoc signed and not notarized (not for release)" >&2
        NOTARIZE=0
    elif [ "$NOTARIZE" = 1 ] && [ -z "${NOTARY_PROFILE:-}" ] && [ -z "${APPLE_API_KEY_PATH:-}" ]; then
        die "set NOTARY_PROFILE (made once with: xcrun notarytool store-credentials) to notarize, or pass --no-notarize"
    fi
fi
if [ "$DO_LINUX" = 1 ]; then
    command -v docker >/dev/null || die "Docker is required for the Linux build (install OrbStack or Docker Desktop)"
    docker info >/dev/null 2>&1 || die "Docker isn't running (start OrbStack or Docker Desktop)"
fi

# The pinned sources, as the workflow's checkouts: one clean commit each, next to each other (the programs read
# fonts from ../craft-fonts).
step "Fetching the pinned sources into .local-release/src"
fetch_source() { # folder key
    local dir="$SRC/$1" repo ref
    repo="$(pinned "$2" repo)"
    ref="$(pinned "$2" ref)"
    if [ ! -d "$dir/.git" ]; then
        mkdir -p "$dir"
        git -C "$dir" init -q
        git -C "$dir" remote add origin "$GIT_BASE$repo.git"
    else
        git -C "$dir" remote set-url origin "$GIT_BASE$repo.git"
    fi
    if [ "$(git -C "$dir" rev-parse -q --verify HEAD 2>/dev/null || true)" != "$ref" ]; then
        git -C "$dir" fetch -q --depth 1 origin "$ref"
        git -C "$dir" checkout -q --force --detach FETCH_HEAD
    fi
    # Nothing left over from another commit or a local edit; the build folder stays for incremental builds.
    git -C "$dir" reset -q --hard
    git -C "$dir" clean -q -ffdx -e /target
    echo "$1 $repo@$ref"
}
fetch_source khiankrub-web khiankrub
fetch_source khitkrub-web khitkrub
fetch_source phutkrub-web phutkrub
fetch_source craft-fonts craft_fonts

BUILT=()

build_macos() {
    local app=dist/KrubOffice.app dmg="dist/KrubOffice-$VERSION-macos-universal.dmg"
    step "macOS: Rust targets"
    rustup target add aarch64-apple-darwin x86_64-apple-darwin

    step "macOS: building KrubOffice.app (Apple silicon and Intel), signed with: $MACOS_SIGN_IDENTITY"
    KHIANKRUB_SRC="$SRC/khiankrub-web" KHITKRUB_SRC="$SRC/khitkrub-web" PHUTKRUB_SRC="$SRC/phutkrub-web" \
        packaging/macos/build-app.sh --universal

    if [ "$CHECKS" = 1 ]; then
        step "macOS: checking the app"
        for b in "$app/Contents/MacOS/kruboffice" "$app"/Contents/Helpers/*.app/Contents/MacOS/*; do
            lipo -archs "$b" | grep -q arm64 && lipo -archs "$b" | grep -q x86_64 || die "not universal: $b"
        done
        codesign --verify --deep --strict "$app"
        "$app/Contents/MacOS/kruboffice" --version
        test "$("$app/Contents/MacOS/kruboffice" --list-types)" = "$(cat packaging/types.txt)" || die "--list-types differs from packaging/types.txt"
        plutil -lint "$app/Contents/Info.plist"
        ls "$app/Contents/Resources/fonts/Sarabun-Regular.ttf" "$app/Contents/Resources/icons/khiankrub-192.png"
    fi

    if [ "$NOTARIZE" = 1 ]; then
        step "macOS: notarizing and stapling the app"
        packaging/macos/notarize.sh "$app"
    fi
    step "macOS: disk image"
    packaging/macos/make-dmg.sh "$app" "$dmg"
    if [ "$NOTARIZE" = 1 ]; then
        step "macOS: notarizing and stapling the disk image"
        packaging/macos/notarize.sh "$dmg"
    fi
    BUILT+=("$dmg")
}

build_linux() {
    local deb="kruboffice_${VERSION}_amd64.deb" appimage="KrubOffice-${VERSION}-x86_64.AppImage" rpm="kruboffice-${VERSION}-1.x86_64.rpm"
    local w=/work/kruboffice-desktop s=/work/kruboffice-desktop/.local-release/src
    step "Linux: the build image (Ubuntu 22.04, amd64)"
    docker build --platform linux/amd64 -t "$IMAGE" packaging/linux

    # The repository and sources come from the Mac; their target folders and cargo's caches live in Docker
    # volumes, so the Mac's own builds and the Linux ones don't mix and the container doesn't write through
    # the slow shared folder.
    local run=(docker run --rm --platform linux/amd64
        -v "$ROOT:$w"
        -v kruboffice-target-desktop:$w/target
        -v kruboffice-target-khiankrub:$s/khiankrub-web/target
        -v kruboffice-target-khitkrub:$s/khitkrub-web/target
        -v kruboffice-target-phutkrub:$s/phutkrub-web/target
        -v kruboffice-cargo-registry:/opt/cargo/registry
        -v kruboffice-cargo-git:/opt/cargo/git
        -v kruboffice-rustup:/opt/rustup
        -e KHIANKRUB_SRC=$s/khiankrub-web -e KHITKRUB_SRC=$s/khitkrub-web -e PHUTKRUB_SRC=$s/phutkrub-web
        -w "$w" "$IMAGE")

    step "Linux: building the .deb, the AppImage and the .rpm (in the container)"
    "${run[@]}" bash -euc '
        rustup update stable --no-self-update >/dev/null
        rustc --version
        packaging/linux/build-deb.sh
        packaging/linux/build-appimage.sh
        packaging/linux/build-rpm.sh'

    if [ "$CHECKS" = 1 ]; then
        step "Linux: installing, checking and removing the .deb on a clean Ubuntu 22.04"
        docker run --rm --platform linux/amd64 -v "$ROOT/dist:/dist:ro" -v "$ROOT/packaging/types.txt:/types.txt:ro" \
            -e DEBIAN_FRONTEND=noninteractive ubuntu:22.04 bash -euxc "
            dpkg-deb --info /dist/$deb
            dpkg-deb --contents /dist/$deb >/dev/null
            apt-get update -qq
            apt-get install -y -qq desktop-file-utils >/dev/null
            apt-get install -y -qq /dist/$deb >/dev/null
            kruboffice --version
            test \"\$(kruboffice --list-types)\" = \"\$(cat /types.txt)\"
            for f in khiankrub khitkrub phutkrub fonts/Sarabun-Regular.ttf icons/khitkrub-192.png; do test -e /usr/lib/kruboffice/\$f; done
            for d in /usr/share/applications/kruboffice*.desktop; do desktop-file-validate \"\$d\" || echo \"warning: \$d did not validate\"; done
            apt-get remove -y -qq kruboffice >/dev/null
            test ! -e /usr/lib/kruboffice"

        step "Linux: running and checking the AppImage"
        docker run --rm --platform linux/amd64 -v "$ROOT/dist:/dist:ro" -v "$ROOT/packaging/types.txt:/types.txt:ro" \
            -w /tmp "$IMAGE" bash -euxc "
            app=/dist/$appimage
            ls -la \"\$app\"
            \"\$app\" --appimage-extract-and-run --version
            test \"\$(\"\$app\" --appimage-extract-and-run --list-types)\" = \"\$(cat /types.txt)\"
            \"\$app\" --appimage-extract >/dev/null
            for f in AppRun kruboffice.desktop kruboffice.png usr/lib/kruboffice/khiankrub usr/lib/kruboffice/khitkrub usr/lib/kruboffice/phutkrub usr/lib/kruboffice/fonts/Sarabun-Regular.ttf; do test -e squashfs-root/\$f; done"

        step "Linux: installing, checking and removing the .rpm on Fedora 36 and the latest Fedora"
        docker run --rm --platform linux/amd64 -v "$ROOT/dist:/dist:ro" "$IMAGE" bash -euxc "
            rpm -qip /dist/$rpm
            rpm -qp --requires /dist/$rpm"
        for fedora in 36 latest; do
            docker run --rm --platform linux/amd64 -v "$ROOT/dist:/dist:ro" -v "$ROOT/packaging/types.txt:/types.txt:ro" "fedora:$fedora" bash -euxc "
                dnf install -y -q --setopt=install_weak_deps=False /dist/$rpm
                kruboffice --version
                test \"\$(kruboffice --list-types)\" = \"\$(cat /types.txt)\"
                for f in khiankrub khitkrub phutkrub fonts/Sarabun-Regular.ttf icons/khitkrub-192.png; do test -e /usr/lib/kruboffice/\$f; done
                test -e /usr/share/applications/kruboffice.desktop
                dnf remove -y -q kruboffice
                test ! -e /usr/lib/kruboffice"
        done
    fi
    BUILT+=("dist/$deb" "dist/$appimage" "dist/$rpm")
}

if [ "$DO_MACOS" = 1 ]; then build_macos; fi
if [ "$DO_LINUX" = 1 ]; then build_linux; fi

step "SHA256SUMS"
(cd dist && shasum -a 256 "${BUILT[@]#dist/}" > SHA256SUMS && cat SHA256SUMS)
echo
echo "Built KrubOffice $VERSION in dist/ (Windows: gh workflow run release.yml -f only=windows)"
