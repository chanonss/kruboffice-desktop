#!/usr/bin/env bash
# KaeKrub's Thai regression suite. Run it on every change that touches text, fonts or the editor.
#
#   packaging/kaekrub/thai-suite.sh [PDF_DIR]
#
# 1. Every test with "thai" in its name, in the crates that set Thai text, built WITH the KaeKrub fonts. Without
#    them most Thai tests skip and pass, so a skip fails the suite here.
# 2. With PDF_DIR (real documents, kept out of the repository): in every PDF, a word is added to the start of each
#    Thai paragraph in turn, through the same rewrite the editor applies. Each edit must leave the page with no
#    paragraph overlapping another and no fewer paragraphs than it had (an edit that breaks a paragraph apart or
#    runs it over the next fails).
#
# Fonts and catalogs come from CRAFT_FONTS_DIR / CRAFT_I18N_DIR, or ../kaekrub-inputs (packaging/kaekrub/inputs.sh).
set -uo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
inputs=$(cd "$root/.." && pwd)/kaekrub-inputs
export CRAFT_FONTS_DIR=${CRAFT_FONTS_DIR:-$inputs/craft-fonts}
export CRAFT_I18N_DIR=${CRAFT_I18N_DIR:-$inputs/craft-i18n}
if [ ! -d "$CRAFT_FONTS_DIR" ]; then
  echo "thai-suite: no KaeKrub fonts at $CRAFT_FONTS_DIR (run packaging/kaekrub/inputs.sh)" >&2
  exit 2
fi
cd "$root" || exit 2
log=$(mktemp)
trap 'rm -f "$log"' EXIT

echo "== Thai tests (fonts: $CRAFT_FONTS_DIR)"
cargo test -q -p pdfcraft-edit -p pdfcraft-fonts -p pdfcraft-render -p pdfcraft-engine thai -- --nocapture >"$log" 2>&1
status=$?
grep -E "^test result|FAILED|panicked" "$log"
if grep -q "skipping" "$log"; then
  echo "thai-suite: tests skipped for want of the Thai fonts:" >&2
  grep "skipping" "$log" >&2
  status=1
fi
[ $status -eq 0 ] || { echo "thai-suite: Thai tests FAILED" >&2; exit 1; }

dir=${1:-}
[ -n "$dir" ] || { echo "thai-suite: passed (no PDF_DIR given, documents not checked)"; exit 0; }
echo "== Thai paragraph edits in $dir"
cargo build -q -p pdfcraft-cli || exit 1
python3 -I "$root/packaging/kaekrub/thai_edits.py" "$root/target/debug/pdfcraft-cli" "$dir"
