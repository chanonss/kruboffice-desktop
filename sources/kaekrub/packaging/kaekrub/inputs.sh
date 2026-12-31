#!/usr/bin/env bash
# KaeKrub (แก้ครับ) build inputs: a craft-fonts checkout with the Thai faces KaeKrub uses, and the craft-i18n catalogs
# with the Thai name. Writes $OUT/craft-fonts and $OUT/craft-i18n; then build with
#   CRAFT_FONTS_DIR=$OUT/craft-fonts CRAFT_I18N_DIR=$OUT/craft-i18n
#
# Usage: packaging/kaekrub/inputs.sh OUT_DIR
# Needs: git, curl, python3, and LOMAPUTTA_DIR=<folder with Lomaputta.ttf and Lomaputta-Bold.ttf> (thaitux.info
# blocks many hosts, so the files are passed in; KhianKrub's web build has them in target/web-fonts/).
# Font files are never committed here (they live in craft-fonts or come from their publishers).
set -euo pipefail
OUT="${1:?usage: inputs.sh OUT_DIR}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
: "${LOMAPUTTA_DIR:?set LOMAPUTTA_DIR to a folder with Lomaputta.ttf and Lomaputta-Bold.ttf}"
# SIPA_FONTS_DIR: THSarabunNew-{Regular,Bold,Italic,BoldItalic}.ttf, THSarabunPSK-{...}.ttf and
# LICENSE-THSarabunNew.txt / LICENSE-THSarabunPSK.txt, as KhianKrub's packaging/web/prepare-fonts.py
# writes them (target/web-fonts there; SIPA's packages, pinned in its sipa-fonts.json).
: "${SIPA_FONTS_DIR:?set SIPA_FONTS_DIR to KhianKrub target/web-fonts (TH Sarabun New / TH SarabunPSK)}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
if ! command -v sha256sum >/dev/null; then sha256sum() { shasum -a 256 "$@"; }; fi
# The files exactly as published, on Windows too (its git would change the line ends).
git() { command git -c core.autocrlf=false "$@"; }

# craft-i18n at the revision upstream pins.
I18N_REV="$(cat "$ROOT/craft-i18n.rev")"
if [[ ! -d "$OUT/craft-i18n/.git" ]]; then git clone -q https://github.com/storytold/craft-i18n "$OUT/craft-i18n"; fi
git -C "$OUT/craft-i18n" fetch -q origin "$I18N_REV" 2>/dev/null || true
git -C "$OUT/craft-i18n" checkout -q --force "$I18N_REV"
python3 -I "$ROOT/packaging/kaekrub/thai_catalog.py" "$OUT/craft-i18n/locales/th/pdfcraft.tsv" "$ROOT/packaging/kaekrub/th-kaekrub.tsv"

# craft-fonts at a fixed revision, so every build embeds the same faces, plus Sarabun (document Thai) and Lomaputta
# (interface Thai).
FONTS_REV=16bbfc3d451fad51971ca3f2a28c1e69e279b67c
if [[ ! -d "$OUT/craft-fonts/.git" ]]; then git init -q "$OUT/craft-fonts"; fi
if [[ "$(git -C "$OUT/craft-fonts" rev-parse -q --verify HEAD || true)" != "$FONTS_REV" ]]; then
  git -C "$OUT/craft-fonts" fetch -q --depth 1 https://github.com/storytold/craft-fonts "$FONTS_REV"
  git -C "$OUT/craft-fonts" checkout -q --force --detach FETCH_HEAD
fi
git -C "$OUT/craft-fonts" checkout -q --force -- fonts/manifest.txt
F="$OUT/craft-fonts/fonts"
mkdir -p "$F/sarabun" "$F/lomaputta"
fetch() { # url file sha256
  [[ -f "$2" ]] && echo "$3  $2" | sha256sum -c --quiet - 2>/dev/null && return 0
  curl -sSfL -o "$2" "$1"
  echo "$3  $2" | sha256sum -c --quiet - || { echo "error: $2 checksum mismatch" >&2; exit 1; }
}
# Sarabun v1.000 (Cadson Demak, SIL OFL 1.1), as Google Fonts serves it.
SR=5c9d6412daf0096c19356366746e0e5af10efe5f93dad67e0f76b38369310ffa
SB=2dae951e530434908390d84bf661be43e8de447fa18426590a7c97b26794a002
fetch https://fonts.gstatic.com/s/sarabun/v17/DtVjJx26TKEr37c9WBI.ttf "$F/sarabun/Sarabun-Regular.ttf" $SR
fetch https://fonts.gstatic.com/s/sarabun/v17/DtVmJx26TKEr37c9YK5sulw.ttf "$F/sarabun/Sarabun-Bold.ttf" $SB
# Noto Sans Thai Regular and Bold (OFL 1.1) as static faces, as Google Fonts serves them: craft-fonts has the variable
# face, which can't be embedded in a PDF, so Format text's font list could not offer it.
NR=6c5e4ca047263ed8f07b174be2f7c396d245504ce0f77adc1d26b0978bc95426
NB=fd475b89dca5b9b2ad5f294944c6c82a1641c29b0a30bc1b771227250fb826a8
fetch https://fonts.gstatic.com/s/notosansthai/v29/iJWnBXeUZi_OHPqn4wq6hQ2_hbJ1xyN9wd43SofNWcd1MKVQt_So_9CdU5RtpzE.ttf "$F/noto-sans-thai/NotoSansThai-Regular.ttf" $NR
fetch https://fonts.gstatic.com/s/notosansthai/v29/iJWnBXeUZi_OHPqn4wq6hQ2_hbJ1xyN9wd43SofNWcd1MKVQt_So_9CdU3NqpzE.ttf "$F/noto-sans-thai/NotoSansThai-Bold.ttf" $NB
cp "$F/noto-sans-thai/OFL.txt" "$F/sarabun/OFL.txt"   # the SIL OFL 1.1 text; Sarabun's copyright is in its name table
cp "$LOMAPUTTA_DIR/Lomaputta.ttf" "$LOMAPUTTA_DIR/Lomaputta-Bold.ttf" "$F/lomaputta/"
cat > "$F/lomaputta/LICENSE.txt" <<'TXT'
Lomaputta (โลมาบุตร) by wd, https://www.thaitux.info/node/582, a hinted derivative of TLWG Loma.
GNU General Public License version 2 or later, with the font exception (see the font's name table, ID 13).
TXT
# TH Sarabun New (SIPA, GPL-2+ with font exception) and TH SarabunPSK (DIP & SIPA licence): the faces most
# Thai documents are written in, so a PDF's subset of them is completed and edited in the same face.
mkdir -p "$F/th-sarabun-new" "$F/th-sarabun-psk"
for s in Regular Bold Italic BoldItalic; do
  cp "$SIPA_FONTS_DIR/THSarabunNew-$s.ttf" "$F/th-sarabun-new/"
  cp "$SIPA_FONTS_DIR/THSarabunPSK-$s.ttf" "$F/th-sarabun-psk/"
done
cp "$SIPA_FONTS_DIR/LICENSE-THSarabunNew.txt" "$F/th-sarabun-new/LICENSE.txt"
cp "$SIPA_FONTS_DIR/LICENSE-THSarabunPSK.txt" "$F/th-sarabun-psk/LICENSE.txt"
LR=$(sha256sum "$F/lomaputta/Lomaputta.ttf" | cut -d' ' -f1); LB=$(sha256sum "$F/lomaputta/Lomaputta-Bold.ttf" | cut -d' ' -f1)
# Lomaputta first as the interface's Thai face (role ui); Sarabun is what Thai text in PDFs is written in
# (pdfcraft_fonts::document_thai_font). Both before Noto Sans Thai.
python3 -I - "$F" "$LR" "$LB" "$SR" "$SB" "$NR" "$NB" <<'PY'
import hashlib, sys
fonts, lr, lb, sr, sb, nr, nb = sys.argv[1:]
path = fonts + "/manifest.txt"
lines = open(path, encoding="utf-8").read().splitlines()
ours = [
  f"Lomaputta | Regular | fonts/lomaputta/Lomaputta.ttf | Thai | GPL-2.0-or-later WITH Font-exception-2.0 | fonts/lomaputta/LICENSE.txt | {lr} | https://www.thaitux.info/node/582 | ui",
  f"Lomaputta | Bold | fonts/lomaputta/Lomaputta-Bold.ttf | Thai | GPL-2.0-or-later WITH Font-exception-2.0 | fonts/lomaputta/LICENSE.txt | {lb} | https://www.thaitux.info/node/582",
  f"Sarabun | Regular | fonts/sarabun/Sarabun-Regular.ttf | Thai,Latn | OFL-1.1 | fonts/sarabun/OFL.txt | {sr} | https://fonts.google.com/specimen/Sarabun",
  f"Sarabun | Bold | fonts/sarabun/Sarabun-Bold.ttf | Thai,Latn | OFL-1.1 | fonts/sarabun/OFL.txt | {sb} | https://fonts.google.com/specimen/Sarabun",
]
sipa = [
  ("TH Sarabun New", "th-sarabun-new", "THSarabunNew", "GPL-2.0-or-later WITH Font-exception-2.0"),
  ("TH SarabunPSK", "th-sarabun-psk", "THSarabunPSK", "LicenseRef-DIP-SIPA-Font"),
]
for family, folder, stem, licence in sipa:
    for file_style, style in [("Regular", "Regular"), ("Bold", "Bold"), ("Italic", "Italic"), ("BoldItalic", "Bold Italic")]:
        rel = f"fonts/{folder}/{stem}-{file_style}.ttf"
        sha = hashlib.sha256(open(f"{fonts}/{folder}/{stem}-{file_style}.ttf", "rb").read()).hexdigest()
        ours.append(f"{family} | {style} | {rel} | Thai,Latn | {licence} | fonts/{folder}/LICENSE.txt | {sha} | https://www.f0nt.com/release/sipa-fonts/")
noto = "https://fonts.google.com/specimen/Noto+Sans+Thai"
noto_lines = [
  f"Noto Sans Thai | Regular | fonts/noto-sans-thai/NotoSansThai-Regular.ttf | Thai | OFL-1.1 | fonts/noto-sans-thai/OFL.txt | {nr} | {noto}",
  f"Noto Sans Thai | Bold | fonts/noto-sans-thai/NotoSansThai-Bold.ttf | Thai | OFL-1.1 | fonts/noto-sans-thai/OFL.txt | {nb} | {noto}",
]
lines = [l for l in lines if not any(f"fonts/{d}/" in l for d in ("lomaputta", "sarabun", "th-sarabun-new", "th-sarabun-psk"))]
at = next(i for i, l in enumerate(lines) if l.startswith("Noto Sans Thai |"))
# The static faces take the variable face's place.
lines = [l for l in lines if not l.startswith("Noto Sans Thai |")]
open(path, "w", encoding="utf-8", newline="\n").write("\n".join(lines[:at] + ours + noto_lines + lines[at:]) + "\n")
PY
echo "inputs ready: CRAFT_FONTS_DIR=$OUT/craft-fonts CRAFT_I18N_DIR=$OUT/craft-i18n"
