#!/usr/bin/env bash
# Write the desktop-only source of the programs into sources/ (or OUT_DIR): the files of the commits pinned in
# packaging/sources.json, never git history, without the web-only and private parts.
#
#   packaging/export-sources.sh [OUT_DIR]
#
# Each program is read with `git archive <pinned ref>` from a clone that has that commit (the working tree is not
# read, so local edits never leak). Clones default to siblings of this repo; KHIANKRUB_SRC, KHITKRUB_SRC,
# PHUTKRUB_SRC and KAEKRUB_SRC override, KRUB_UI_SRC for krub-ui and CRAFT_LIBS_KAE_SRC for KaeKrub's craft-libs (the release workflow passes its checkouts). Needs git, python3
# and cargo (Cargo.lock is brought in line with the smaller workspace by `cargo update --workspace`, which changes no
# dependency version).
#
# Rule (owner, 2026-11-14): desktop source public, web-only source private. What is left out:
#   all four    apps/*-web (the web app), packaging/web (site, publish scripts, Facebook and release drafts),
#               HANDOFF*.md (working notes), the owner's rules in CLAUDE.md
#   KhianKrub   apps/khiankrub-drive-server, apps/khiankrub-drive-worker (Drive backends), NEW-MAC.md,
#               loading-*.html (drafts)
#   KaeKrub     apps/pdfcraft-ocr-worker and the web scripts in packaging/kaekrub (web only)
# The user interface code the programs share is in the private repository krub-ui. A copy of the revision they use goes
# to OUT_DIR/krub-ui and the programs' Cargo.toml and Cargo.lock point there, so everything builds without access to it
# (owner, 2026-12-23: krub-ui stays private, its code is published with the programs). Its README and merge notes are
# working notes and are left out; the licences and ATTRIBUTION.md stay.
# KaeKrub is also built with its own changed copy of craft-libs (MIT OR Apache-2.0), on a branch of its private repository.
# The crates it uses go to OUT_DIR/craft-libs-kae in the same way.
# Personal details are removed from every program: personal email addresses (the public support address
# kruboffice@gmail.com stays) and the author fields of Office documents.
# The script fails if anything it should have removed is still there, or if a file looks like a secret.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SUITE_ROOT="$(cd "$ROOT/.." && pwd)"
OUT="${1:-$ROOT/sources}"
SOURCES_JSON="$ROOT/packaging/sources.json"

# Per program: clone, display name, upstream, web app crate, extra paths to drop (bash 3.2 has no associative arrays).
src_of() { case "$1" in khiankrub) echo "${KHIANKRUB_SRC:-$SUITE_ROOT/khiankrub}" ;; khitkrub) echo "${KHITKRUB_SRC:-$SUITE_ROOT/khitkrub}" ;; phutkrub) echo "${PHUTKRUB_SRC:-$SUITE_ROOT/phutkrub}" ;; kaekrub) echo "${KAEKRUB_SRC:-$SUITE_ROOT/kaekrub}" ;; esac; }
name_of() { case "$1" in khiankrub) echo "KhianKrub (เขียนครับ)" ;; khitkrub) echo "KhitKrub (คิดครับ)" ;; phutkrub) echo "PhutKrub (พูดครับ)" ;; kaekrub) echo "KaeKrub (แก้ครับ)" ;; esac; }
upstream_of() { case "$1" in khiankrub) echo storytold/wordcraft ;; khitkrub) echo storytold/gridcraft ;; phutkrub) echo storytold/deckcraft ;; kaekrub) echo storytold/pdfcraft ;; esac; }
web_of() { case "$1" in khiankrub) echo wordcraft-web ;; khitkrub) echo gridcraft-web ;; phutkrub) echo deckcraft-web ;; kaekrub) echo pdfcraft-web ;; esac; }
bin_of() { case "$1" in khiankrub) echo wordcraft ;; khitkrub) echo gridcraft ;; phutkrub) echo deckcraft ;; kaekrub) echo pdfcraft ;; esac; }
# Removed from every program: the web app, packaging/web, the handoff notes; then per program.
COMMON_DROP="packaging/web HANDOFF*.md"
extra_drop_of() { case "$1" in khiankrub) echo "apps/khiankrub-drive-server apps/khiankrub-drive-worker NEW-MAC.md loading-*.html" ;;
  kaekrub) echo "apps/pdfcraft-ocr-worker packaging/kaekrub/web.sh packaging/kaekrub/split_wasm.py packaging/kaekrub/loading.html" ;; *) echo "" ;; esac; }

json() { python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))[sys.argv[2]][sys.argv[3]])' "$SOURCES_JSON" "$1" "$2"; }

mkdir -p "$OUT"

# krub-ui first: the programs' Cargo files point at it. Programs from before it existed carry the code themselves.
KRUB_UI="${KRUB_UI_SRC:-$SUITE_ROOT/krub-ui}"
locks="$(mktemp -d)"
trap 'rm -rf "$locks"' EXIT
for app in khiankrub khitkrub phutkrub kaekrub; do
  mkdir -p "$locks/$app"
  git -C "$(src_of "$app")" show "$(json "$app" ref):Cargo.lock" >"$locks/$app/Cargo.lock"
done
krub_ui_rev="$("$ROOT/packaging/krub-ui.sh" revision "$locks/khiankrub" "$locks/khitkrub" "$locks/phutkrub" "$locks/kaekrub")"
rm -rf "$OUT/krub-ui"
if [ -n "$krub_ui_rev" ]; then
  echo "== krub-ui ($krub_ui_rev) from $KRUB_UI"
  git -C "$KRUB_UI" cat-file -e "$krub_ui_rev^{commit}" || { echo "error: $KRUB_UI does not have commit $krub_ui_rev" >&2; exit 1; }
  mkdir -p "$OUT/krub-ui"
  git -C "$KRUB_UI" archive --format=tar "$krub_ui_rev" | tar -x -C "$OUT/krub-ui"
  rm -f "$OUT/krub-ui/README.md" "$OUT"/krub-ui/MERGE-*.md "$OUT"/krub-ui/HANDOFF*.md
  for f in LICENSE-MIT LICENSE-APACHE ATTRIBUTION.md crates/krub-icons/LICENSE-tabler.txt crates/krub-icons/OFL-Sarabun.txt; do
    [ -f "$OUT/krub-ui/$f" ] || { echo "error: krub-ui has no $f" >&2; exit 1; }
  done
  # What it holds today. Something new at the top needs a look before it becomes public.
  extra="$(cd "$OUT/krub-ui" && find . -mindepth 1 -maxdepth 1 | sed 's|^\./||' | grep -v -x -E '\.gitignore|ATTRIBUTION\.md|Cargo\.(lock|toml)|LICENSE-(APACHE|MIT)|check\.sh|clippy\.toml|crates|egui-036\.lock|rustfmt\.toml' || true)"
  extra="$extra$(cd "$OUT/krub-ui/crates" && find . -mindepth 1 -maxdepth 1 | sed 's|^\./|crates/|' | grep -v -x -E 'crates/krub-(chart-format|glass|icons|mac-menu|open-files|qr)' || true)"
  [ -z "$extra" ] || { echo "error: new in krub-ui; check that it may be public, then add it to this script: $extra" >&2; exit 1; }
  cat >"$OUT/krub-ui/README.md" <<'MD'
# krub-ui

The user interface code that KhianKrub, KhitKrub, PhutKrub and KaeKrub share. The program folders beside this one use it by path.

| Crate | What |
|---|---|
| `krub-icons` | Icons, the shared File menu and floating panels, side panel parts (tabs, headings, pills, fields) and theme kit |
| `krub-glass` | Floating glass windows, frosted chrome, transparency settings and animations |
| `krub-mac-menu` | Native macOS menu bar in the app's interface language |
| `krub-open-files` | One-window-per-file coordination across running copies of an app |
| `krub-chart-format` | How a chart's parts look; no user interface |
| `krub-qr` | QR code pictures; no user interface |

The apps differ only in settings: KhianKrub turns on the `krub-icons` feature `egui-036` (it runs egui 0.36, the others
0.37), and KhitKrub uses `drawingml-khit` with the default features off (its own revision of the standard shapes).
`./check.sh` runs the checks for all of them.

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`); the icons and fonts it draws from are in `ATTRIBUTION.md`.
MD
fi

# KaeKrub's craft-libs: only the crates its Cargo.lock takes from there, each still in its place.
LIBS="${CRAFT_LIBS_KAE_SRC:-$(src_of kaekrub)}"
KAE_URL="https://github.com/chanonss/kaekrub-web-source"
libs_rev="$(sed -n "s|^source = \"git+$KAE_URL?[^#]*#\([0-9a-f]\{40\}\)\".*|\1|p" "$locks/kaekrub/Cargo.lock" | sort -u)"
[ "$(printf '%s\n' "$libs_rev" | grep -c .)" = 1 ] || { echo "error: can't read one craft-libs revision in KaeKrub's Cargo.lock" >&2; exit 1; }
echo "== craft-libs for KaeKrub ($libs_rev) from $LIBS"
git -C "$LIBS" cat-file -e "$libs_rev^{commit}" || { echo "error: $LIBS does not have commit $libs_rev" >&2; exit 1; }
rm -rf "$OUT/craft-libs-kae"
mkdir -p "$OUT/craft-libs-kae"
git -C "$LIBS" archive --format=tar "$libs_rev" | tar -x -C "$OUT/craft-libs-kae"
python3 - "$OUT/craft-libs-kae" "$locks/kaekrub/Cargo.lock" "$locks/libs.json" <<'PY'
import json, os, re, shutil, sys
libs, lock, out = sys.argv[1:4]
used = set(re.findall(r'name = "([^"]+)"\nversion = "[^"]+"\nsource = "git\+https://github\.com/chanonss/kaekrub-web-source\?', open(lock, encoding="utf-8").read()))
where = {}
for group in ("crates", "vendor"):
    for d in sorted(os.listdir(f"{libs}/{group}")):
        manifest = f"{libs}/{group}/{d}/Cargo.toml"
        if not os.path.isfile(manifest):
            continue
        name = re.search(r'(?ms)^\[package\].*?^name\s*=\s*"([^"]+)"', open(manifest, encoding="utf-8").read())
        if name and name.group(1) in used:
            where[name.group(1)] = f"{group}/{d}"
        else:
            shutil.rmtree(f"{libs}/{group}/{d}")
missing = used - set(where)
if missing or not used:
    sys.exit(f"error: not found in craft-libs: {sorted(missing)}")
keep = {"crates", "vendor", "licenses", "ATTRIBUTION.md", "Cargo.toml", "LICENSE-APACHE", "LICENSE-MIT", "NOTICE"}
for name in os.listdir(libs):
    if name not in keep:
        path = f"{libs}/{name}"
        shutil.rmtree(path) if os.path.isdir(path) else os.remove(path)
for name in ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE", "ATTRIBUTION.md"):
    if not os.path.isfile(f"{libs}/{name}"):
        sys.exit(f"error: craft-libs has no {name}")
json.dump(where, open(out, "w"))
print(f"{len(where)} crates")
PY
cat >"$OUT/craft-libs-kae/README.md" <<'MD'
# craft-libs for KaeKrub

The crates of [storytold/craft-libs](https://github.com/storytold/craft-libs) that KaeKrub is built with, with KaeKrub's
own changes (the side panel's column bars, the settings window's layout and the sheet under dialogs). KaeKrub's
`Cargo.toml` uses them by path; the crates it doesn't use are left out, so this is not a workspace to build by itself.

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`); see `NOTICE` and `ATTRIBUTION.md`.
MD

for app in khiankrub khitkrub phutkrub kaekrub; do
  src="$(src_of "$app")"; web="$(web_of "$app")"
  ref="$(json "$app" ref)"
  version="$(json "$app" version)"
  dest="$OUT/$app"
  echo "== $app $version ($ref) from $src"
  git -C "$src" cat-file -e "$ref^{commit}" || { echo "error: $src does not have commit $ref" >&2; exit 1; }
  rm -rf "$dest"
  mkdir -p "$dest"
  git -C "$src" archive --format=tar "$ref" | tar -x -C "$dest"

  # Its tool for taking another krub-ui revision has no use here: the shared code is in ../krub-ui.
  rm -f -- "$dest/packaging/krub-ui.sh"

  (
    cd "$dest"
    shopt -s nullglob
    # shellcheck disable=SC2086 # the globs are meant to expand here
    for p in apps/"$web" $COMMON_DROP $(extra_drop_of "$app"); do rm -rf -- "$p"; done
  )

  # The owner's private rules in CLAUDE.md, and the web app in the layer test's list of exempt apps.
  python3 - "$app" "$dest" "$web" "$locks/libs.json" <<'PY'
import json, re, sys
app, dest, web, libs_json = sys.argv[1:5]

def edit(path, fn):
    p = f"{dest}/{path}"
    try:
        text = open(p, encoding="utf-8").read()
    except FileNotFoundError:
        return
    new = fn(text)
    if new != text:
        open(p, "w", encoding="utf-8").write(new)

def drop_section(text, heading):
    # From `## heading` up to the next heading of the same or a higher level.
    return re.sub(r"(?ms)^## " + re.escape(heading) + r"\n.*?(?=^#{1,2} )", "", text)

def drop_owner_lines(text):
    # List items that carry an owner's rule or point at the handoff notes.
    keep = []
    skipping = False
    for line in text.splitlines(keepends=True):
        if line.startswith("- "):
            skipping = bool(re.search(r"\(owner, \d{4}-\d\d-\d\d\)|HANDOFF|the owner works with", line))
        elif not line.startswith("  "):
            skipping = False
        if not skipping:
            keep.append(line)
    text = "".join(keep)
    # The owner's checks rule written into a paragraph of upstream text (KhianKrub's Quality gates).
    text = re.sub(r"\*\*Checks before a commit \(owner, [^)]*\)[^*]*\*\*.*?Say in `HANDOFF\.md` which checks ran\. ", "", text)
    # A paragraph that is one owner's rule.
    text = re.sub(r"(?m)^\*\*[^*\n]*\(owner, \d{4}-\d\d-\d\d\)[^*\n]*\*\*.*\n\n?", "", text)
    return text

def claude_md(text):
    if app == "khiankrub":
        text = drop_section(text, "KrubOffice READMEs and handoff (owner's rules)")
    elif app == "khitkrub":
        # KhitKrub's own working notes come first, then the upstream (GridCraft) instructions.
        i = text.find("# GridCraft — instructions for agents")
        if i > 0:
            text = text[i:]
    elif app == "phutkrub":
        # The opening paragraph is about the private web fork (remotes, "web only").
        text = re.sub(r"(?ms)^PhutKrub is Chanon Sarasuk's.*?\n\n", "", text, count=1)
    return drop_owner_lines(text)

edit("CLAUDE.md", claude_md)
if app == "phutkrub":
    # Points at the owner's checks rule, which is not here.
    edit("CLAUDE.md", lambda t: t.replace("2. Don't run the full `cargo xtask ci` just to start; see the checks rule under Habits.\n", ""))
# A personal email address in a change-log note.
edit("FORK-CHANGES.md", lambda t: re.sub(r"; commits to the public site use `[^`\s]+@[^`\s]+`", "", t))
edit("xtask/src/layers.rs", lambda t: t.replace(f', "{web}", "xtask"]', ', "xtask"]'))

# krub-ui from the copy beside this folder instead of the private repository.
edit("Cargo.toml", lambda t: re.sub(r'(?m)^(krub-[a-z-]+) = \{ git = "https://github\.com/chanonss/krub-ui", rev = "[0-9a-f]{40}"', r'\1 = { path = "../krub-ui/crates/\1"', t))
edit("Cargo.toml", lambda t: t.replace("# UI code the three KrubOffice apps share (private repository). All three lines take the same\n# revision: packaging/krub-ui.sh sets it.\n", "# UI code the three KrubOffice apps share.\n"))
edit("Cargo.lock", lambda t: re.sub(r'(?m)^source = "git\+https://github\.com/chanonss/krub-ui\?[^"]*"\n', "", t))
edit("docs/icon-design.md", lambda t: t.replace("in the private repository `chanonss/krub-ui` (paths", "in the `krub-ui` folder beside this one (paths").replace("Each app pins a revision in its root `Cargo.toml` (`packaging/krub-ui.sh <revision>`) and picks its egui version", "Each app picks its egui version"))

if app == "kaekrub":
    # craft-libs from the copy beside this folder: one patch line for each crate that is there.
    where = json.load(open(libs_json))
    git_line = r'(?m)^([\w-]+) = \{ git = "https://github\.com/chanonss/kaekrub-web-source", rev = "[0-9a-f]{40}" \}\n'
    edit("Cargo.toml", lambda t: re.sub(git_line, lambda m: f'{m[1]} = {{ path = "../craft-libs-kae/{where[m[1]]}" }}\n' if m[1] in where else "", t))
    edit("Cargo.toml", lambda t: t.replace(" (chanonss/krub-ui, private)", " (`../krub-ui`)"))
    edit("Cargo.toml", lambda t: t.replace("(branch `craft-libs-kae` of this private repository)", "(the `craft-libs-kae` folder beside this one)"))
    edit("Cargo.lock", lambda t: re.sub(r'(?m)^source = "git\+https://github\.com/chanonss/kaekrub-web-source\?[^"]*"\n', "", t))
    edit(".cargo/config.toml", lambda t: re.sub(r"(?ms)^# KaeKrub: craft-libs comes from our private repository.*?^git-fetch-with-cli = true\n", "", t))

# Personal details (owner, 2026-11-14): personal email addresses, and the author fields of Office documents.
# kruboffice@gmail.com is the apps' public support address and stays.
import os, zipfile
PUBLIC_EMAILS = {"kruboffice@gmail.com"}
personal_email = re.compile(r"\b[A-Za-z0-9._%+-]+@(?:gmail\.com|rmutk\.ac\.th|icloud\.com|mac\.com|me\.com|hotmail\.com|outlook\.com|yahoo\.com)\b")
edit("crates/ui-egui/src/report.rs", lambda t: re.sub(r" \(personal Google account [^)]*\)", "", t))
for root, _, files in os.walk(dest):
    for fn in files:
        p = os.path.join(root, fn)
        if fn.lower().endswith((".docx", ".xlsx", ".pptx", ".dotx", ".xltx", ".potx")):
            with zipfile.ZipFile(p) as z:
                items = [(i, z.read(i.filename)) for i in z.infolist()]
            changed = False
            out = []
            for info, data in items:
                if info.filename == "docProps/core.xml":
                    text = data.decode("utf-8")
                    new = re.sub(r"(<(dc:creator|cp:lastModifiedBy)>)[^<]*(</\2>)", r"\1KrubOffice\3", text)
                    if new != text:
                        data, changed = new.encode("utf-8"), True
                out.append((info, data))
            if changed:
                with zipfile.ZipFile(p, "w") as z:
                    for info, data in out:
                        z.writestr(info, data)
            continue
        try:
            text = open(p, encoding="utf-8").read()
        except (UnicodeDecodeError, OSError):
            continue
        new = personal_email.sub(lambda m: m.group(0) if m.group(0).lower() in PUBLIC_EMAILS else "(personal address removed)", text)
        if new != text:
            open(p, "w", encoding="utf-8").write(new)
PY

  # Cargo.lock without the removed packages; no other dependency changes.
  if ! cargo update --workspace --offline --manifest-path "$dest/Cargo.toml" 2>/dev/null; then
    cargo update --workspace --manifest-path "$dest/Cargo.toml"
  fi

  # Checks: nothing left that should have gone.
  left="$(cd "$dest" && { ls -d apps/*-web apps/*-drive-* packaging/web HANDOFF*.md NEW-MAC.md loading-*.html 2>/dev/null || true; })"
  [ -z "$left" ] || { echo "error: $app still has: $left" >&2; exit 1; }
  if grep -n -E "\(owner, [0-9]{4}-|owner's rules|HANDOFF" "$dest/CLAUDE.md"; then
    echo "error: $app CLAUDE.md still has the owner's notes" >&2; exit 1
  fi
  if grep -n -E "^name = \"($web|khiankrub-drive-server|khiankrub-drive-worker)\"" "$dest/Cargo.lock"; then
    echo "error: $app Cargo.lock still lists a removed package" >&2; exit 1
  fi
  if grep -n -E "chanonss/(krub-ui|kaekrub-web-source)" "$dest/Cargo.toml" "$dest/Cargo.lock"; then
    echo "error: $app still needs a private repository (above)" >&2; exit 1
  fi
done

# Checks: nothing that looks like a secret or a local environment file.
bad_files="$(cd "$OUT" && find . \( -name '.env' -o -name '.env.*' -o -name '*.pem' -o -name '*.p12' -o -name '*.p8' \
  -o -name '*.key' -o -name 'id_rsa*' -o -name 'wrangler.toml' -o -name '.dev.vars' -o -name 'render.yaml' \) -print | grep -v -E '^\./(kaekrub/crates/sign|craft-libs-kae/crates/pkcs7)/tests/data/' || true)"  # the public test certificates of PdfCraft and craft-libs
[ -z "$bad_files" ] || { echo "error: files that may hold secrets: $bad_files" >&2; exit 1; }
if grep -r -I -n -E -- '-----BEGIN [A-Z ]*PRIVATE KEY-----|AKIA[0-9A-Z]{16}|gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{22,}|xox[abpr]-[A-Za-z0-9-]{10,}|sk-[A-Za-z0-9]{32,}|AIza[0-9A-Za-z_-]{35}|GOCSPX-[A-Za-z0-9_-]{20,}' "$OUT" \
    | grep -v -F -e '-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----'; then  # a made-up key in the signature tests
  echo "error: something that looks like a key or token (above)" >&2; exit 1
fi
# Checks: no personal email address and no personal author in an Office document.
if grep -r -I -n -o -i -E '[A-Za-z0-9._%+-]+@(gmail\.com|rmutk\.ac\.th|icloud\.com|mac\.com|me\.com|hotmail\.com|outlook\.com|yahoo\.com)' "$OUT" | grep -v -i 'kruboffice@gmail\.com' \
    | grep -v -E '/craft-libs-kae/vendor/[^/]+/Cargo\.toml:'; then  # the authors those libraries name themselves
  echo "error: a personal email address is left (above)" >&2; exit 1
fi
if find "$OUT" -type f \( -iname '*.docx' -o -iname '*.xlsx' -o -iname '*.pptx' \) -exec unzip -p {} docProps/core.xml \; 2>/dev/null \
    | grep -i -E '<(dc:creator|cp:lastModifiedBy)>[^<]*(chanon|sarasuk)'; then
  echo "error: an Office document still names a person as its author (above)" >&2; exit 1
fi

# sources/README.md: where each tree comes from.
{
  echo "# Source code of the four programs · ซอร์สโค้ดของสี่โปรแกรม"
  echo
  echo "Written by \`packaging/export-sources.sh\` at each KrubOffice release: the desktop source of the programs"
  echo "bundled in KrubOffice $(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1), the files only (no history). The web-only"
  echo "parts (the web app, the website and its publishing scripts) are not included."
  echo
  echo "ซอร์สโค้ดฉบับเดสก์ท็อปของสี่โปรแกรมใน KrubOffice เขียนโดยอัตโนมัติทุกครั้งที่ออกรุ่นใหม่ ไม่รวมส่วนที่ใช้เฉพาะบนเว็บ"
  echo
  echo "| Folder | Program | Version | Commit | Based on |"
  echo "|---|---|---|---|---|"
  for app in khiankrub khitkrub phutkrub kaekrub; do
    echo "| [\`$app/\`]($app/) | $(name_of "$app") | $(json "$app" version) | \`$(json "$app" ref | cut -c1-12)\` | [$(upstream_of "$app")](https://github.com/$(upstream_of "$app")) |"
  done
  echo
  if [ -n "$krub_ui_rev" ]; then
    echo "[\`krub-ui/\`](krub-ui/) is the user interface code they share (commit \`${krub_ui_rev:0:12}\`); they build with it from"
    echo "there, so keep the folders side by side."
    echo
  fi
  echo "[\`craft-libs-kae/\`](craft-libs-kae/) holds the craft-libs crates KaeKrub is built with, with its own changes (commit"
  echo "\`${libs_rev:0:12}\`)."
  echo
  echo "Each folder is a Cargo workspace (MIT OR Apache-2.0, see its \`LICENSE-*\`, \`NOTICE\` and \`ATTRIBUTION.md\`)."
  echo "Fonts: release builds embed [storytold/craft-fonts](https://github.com/storytold/craft-fonts) at"
  echo "\`$(json craft_fonts ref | cut -c1-12)\` (optional: set \`CRAFT_FONTS_DIR\` to an absolute path of a checkout). To build one program:"
  echo
  echo '```bash'
  echo "cd sources/khiankrub && cargo build --release -p $(bin_of khiankrub)"
  echo '```'
  echo
  echo "(\`-p $(bin_of khitkrub)\` in \`khitkrub/\`, \`-p $(bin_of phutkrub)\` in \`phutkrub/\`, \`-p $(bin_of kaekrub)\` in \`kaekrub/\`.) To build all of KrubOffice, see the main README."
} > "$OUT/README.md"

du -sh "$OUT"/*/
