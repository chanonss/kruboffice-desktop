#!/usr/bin/env bash
# The user interface code the programs share is in a private repository, chanonss/krub-ui. Each program's
# Cargo.lock names the revision it is built with. This reads it for the release workflow and for export-sources.sh.
#
#   packaging/krub-ui.sh revision APP_DIR…     print that revision (nothing when no program uses krub-ui);
#                                              fails when the programs name different ones
#   packaging/krub-ui.sh fetch APP_DIR…        download the programs' Rust dependencies, krub-ui included, so the
#                                              build that follows needs no access of its own
#   packaging/krub-ui.sh clone DEST APP_DIR…   put a git checkout of that revision in DEST
#   packaging/krub-ui.sh clone-craft-libs DEST KAEKRUB_DIR   the same for the craft-libs copy KaeKrub is built with
#
# KaeKrub also takes its changed copy of craft-libs from a branch of its own private repository.
#
# On GitHub, SOURCES_TOKEN gives the access; it needs read-only Contents access to krub-ui and kaekrub-web-source. Git asks for it through the
# environment of this one process, for these addresses only: it is never written to a file, a URL, git's configuration or
# cargo's cache, and the build steps, which run code from other packages, never see it. Elsewhere (the variable not
# set) git uses the sign-in the computer already has.
set -euo pipefail

URL="https://github.com/chanonss/krub-ui"
KAE_URL="https://github.com/chanonss/kaekrub-web-source"

die() {
  if [ "${GITHUB_ACTIONS:-}" = true ]; then echo "::error::$*" >&2; else echo "error: $*" >&2; fi
  exit 1
}

revision() {
  local app revs all="" n
  for app in "$@"; do
    [ -f "$app/Cargo.lock" ] || die "$app has no Cargo.lock"
    revs="$(sed -n "s|^source = \"git+$URL?[^#]*#\([0-9a-f]\{40\}\)\".*|\1|p" "$app/Cargo.lock" | sort -u)"
    # A lock file that names krub-ui in a form this doesn't know must not pass as "doesn't use it".
    if [ -z "$revs" ] && grep -q "chanonss/krub-ui" "$app/Cargo.lock"; then die "can't read krub-ui's revision in $app/Cargo.lock"; fi
    [ -z "$revs" ] || all="$all$(printf '%s\n' "$revs" | sed "s|\$| $(basename "$app")|")"$'\n'
  done
  n="$(printf '%s' "$all" | cut -d' ' -f1 | sort -u | wc -l | tr -d ' ')"
  if [ "$n" -gt 1 ]; then
    printf '%s' "$all" >&2
    die "the programs use different krub-ui revisions (above); pin commits that use the same one in packaging/sources.json"
  fi
  printf '%s' "$all" | cut -d' ' -f1 | sort -u
}

# The revision of the craft-libs copy that a program's Cargo.lock names (KaeKrub's; nothing for the others).
craft_libs_revision() {
  sed -n "s|^source = \"git+$KAE_URL?[^#]*#\([0-9a-f]\{40\}\)\".*|\1|p" "$1/Cargo.lock" | sort -u
}

access() {
  export GIT_TERMINAL_PROMPT=0
  if [ -n "${SOURCES_TOKEN:-}" ]; then
    # The empty first helper turns off the computer's own ones (the Mac keychain would store the token).
    export GIT_CONFIG_COUNT=3
    export GIT_CONFIG_KEY_0=credential.helper GIT_CONFIG_VALUE_0=
    export GIT_CONFIG_KEY_1="credential.$URL.helper"
    # shellcheck disable=SC2016 # git's shell reads the variable, not this one
    export GIT_CONFIG_VALUE_1='!f() { test "$1" = get && echo username=x-access-token && echo "password=$SOURCES_TOKEN"; }; f'
    export GIT_CONFIG_KEY_2="credential.$KAE_URL.helper" GIT_CONFIG_VALUE_2="$GIT_CONFIG_VALUE_1"
  elif [ "${GITHUB_ACTIONS:-}" = true ]; then
    die "the SOURCES_TOKEN secret isn't set: it must have read-only Contents access to chanonss/krub-ui"
  fi
  # Outside any checkout, whose own git settings could answer instead.
  (cd "${RUNNER_TEMP:-${TMPDIR:-/tmp}}" && git ls-remote --quiet "$URL" HEAD >/dev/null) \
    || die "can't read chanonss/krub-ui: give the token in the SOURCES_TOKEN secret read-only Contents access to that repository (the programs' shared user interface code)"
  for app in "$@"; do
    if grep -q "$KAE_URL" "$app/Cargo.lock"; then
      (cd "${RUNNER_TEMP:-${TMPDIR:-/tmp}}" && git ls-remote --quiet "$KAE_URL" HEAD >/dev/null) \
        || die "can't read chanonss/kaekrub-web-source: give the token in the SOURCES_TOKEN secret read-only Contents access to that repository"
    fi
  done
}

cmd="${1:-}"
[ $# -gt 1 ] || die "usage: packaging/krub-ui.sh revision|fetch APP_DIR… | clone DEST APP_DIR… | clone-craft-libs DEST KAEKRUB_DIR"
shift
case "$cmd" in
  revision) revision "$@" ;;
  fetch)
    rev="$(revision "$@")"
    if [ -z "$rev" ]; then echo "These programs don't use krub-ui: nothing to fetch."; exit 0; fi
    access "$@"
    # cargo's built-in git doesn't read the settings above; the git command does.
    export CARGO_NET_GIT_FETCH_WITH_CLI=true
    for app in "$@"; do
      (cd "$app" && cargo fetch --locked) || die "cargo couldn't download the dependencies of $(basename "$app") (krub-ui $rev)"
    done
    echo "krub-ui $rev is ready for the build."
    ;;
  clone)
    dest="$1"; shift
    rev="$(revision "$@")"
    if [ -z "$rev" ]; then echo "These programs don't use krub-ui: nothing to clone."; exit 0; fi
    access
    git init -q "$dest"
    git -C "$dest" fetch -q --depth 1 "$URL" "$rev" || die "chanonss/krub-ui has no commit $rev"
    git -C "$dest" checkout -q --detach FETCH_HEAD
    echo "krub-ui $rev is in $dest."
    ;;
  clone-craft-libs)
    dest="$1"; app="$2"
    rev="$(craft_libs_revision "$app")"
    [ "$(printf '%s\n' "$rev" | grep -c .)" = 1 ] || die "can't read one craft-libs revision in $app/Cargo.lock"
    access "$app"
    git init -q "$dest"
    git -C "$dest" fetch -q --depth 1 "$KAE_URL" "$rev" || die "chanonss/kaekrub-web-source has no commit $rev"
    git -C "$dest" checkout -q --detach FETCH_HEAD
    echo "craft-libs for KaeKrub $rev is in $dest."
    ;;
  *) die "unknown command: $cmd" ;;
esac
