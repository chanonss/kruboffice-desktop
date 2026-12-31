#!/usr/bin/env bash
# What KaeKrub's build needs besides its source, in OUT_DIR: craft-fonts with the Thai faces it embeds, and the
# craft-i18n translations with its Thai catalog. Build KaeKrub with
#   CRAFT_FONTS_DIR=OUT_DIR/craft-fonts CRAFT_I18N_DIR=OUT_DIR/craft-i18n
#
#   packaging/kaekrub-inputs.sh OUT_DIR KHIANKRUB_SRC KAEKRUB_SRC
#
# Font files are not kept in any repository. Lomaputta comes as for KhianKrub (packaging/lomaputta.py). TH Sarabun New
# and TH SarabunPSK come from khiankrub.app, which serves the publisher's files unchanged; each is checked here against
# its SHA-256. KaeKrub's own packaging/kaekrub/inputs.sh puts everything together.
set -euo pipefail
[ $# = 3 ] || { echo "usage: packaging/kaekrub-inputs.sh OUT_DIR KHIANKRUB_SRC KAEKRUB_SRC" >&2; exit 2; }
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mkdir -p "$1"
OUT="$(cd "$1" && pwd)"
KHIAN="$(cd "$2" && pwd)"
KAE="$(cd "$3" && pwd)"
# Windows runners may have Python only as `python`.
if ! python3 -c '' 2>/dev/null; then python3() { python "$@"; }; export -f python3; fi
if ! command -v sha256sum >/dev/null; then sha256sum() { shasum -a 256 "$@"; }; fi

F="$OUT/fonts"
mkdir -p "$F"
python3 -I "$ROOT/packaging/lomaputta.py" "$F" "$KHIAN"
while read -r sum file; do
  if ! [ -f "$F/$file" ] || [ "$(sha256sum "$F/$file" | cut -c1-64)" != "$sum" ]; then
    curl -fsSL --retry 3 "https://khiankrub.app/fonts/$file" -o "$F/$file"
  fi
  [ "$(sha256sum "$F/$file" | cut -c1-64)" = "$sum" ] || { echo "error: $file has the wrong checksum" >&2; exit 1; }
done <<'SUMS'
b248f824f3d7a8576bc396826a4d898070c1420564f6ce6aa716aa8ad24f824a THSarabunNew-Regular.ttf
49596f298a8fe248c5340b4589b3b4adfcf34a3e24084ebeb4f49c6600f75fa7 THSarabunNew-Bold.ttf
341b9b5d13b696f74c6318d32bbae7ff183e6bdc07ef3ca1a6f9c5dd83c6494b THSarabunNew-Italic.ttf
64a69cbeca6d34dc754a7ab2106615c14fbd359d339ed0f65d2a7b17de14cdfa THSarabunNew-BoldItalic.ttf
51a071f55fe0b21d05334bea94d6e13393edd23e4bf775fd6b1f829bece967f4 THSarabunPSK-Regular.ttf
7457675c19186491cae40957f07d2426f0fe9633379fa0198b78fc0db753702b THSarabunPSK-Bold.ttf
79ba913cdb90bac50e312875823e55322f7b80c5a5ab8a0e4d351ee215840004 THSarabunPSK-Italic.ttf
8a8731b6bed21f1a0b6788162239d4390974e1ad379462235d55a6377e8b1689 THSarabunPSK-BoldItalic.ttf
4c85e83a9cc6c416a7ad2b59e2418491ec4a2a81c5cc1f2767093b0b89c3add5 LICENSE-THSarabunNew.txt
ee1d7818eb0d9fe4eac01746c14ca922676702dc00394ada71b678ce2fd63a6e LICENSE-THSarabunPSK.txt
SUMS
LOMAPUTTA_DIR="$F" SIPA_FONTS_DIR="$F" bash "$KAE/packaging/kaekrub/inputs.sh" "$OUT"
