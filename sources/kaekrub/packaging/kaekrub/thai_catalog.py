"""KaeKrub's Thai catalog: upstream's PdfCraft catalog with the app named แก้ครับ, plus KaeKrub's own strings.

Usage: thai_catalog.py <craft-i18n>/locales/th/pdfcraft.tsv packaging/kaekrub/th-kaekrub.tsv  (rewrites the first)
Only the translation column changes; English keys stay as upstream wrote them.
"""
import sys

catalog, ours = sys.argv[1], sys.argv[2]
rows = open(catalog, encoding="utf-8").read().split("\n")
extra = [l for l in open(ours, encoding="utf-8").read().split("\n") if l and not l.startswith("#")]
keys = {tuple(l.split("\t")[:2]) for l in extra}
out = []
for line in rows:
    if line.startswith("#") or line.count("\t") < 2:
        out.append(line)
        continue
    ctx, en, th = line.split("\t", 2)
    if (ctx, en) in keys:
        continue
    out.append("\t".join([ctx, en, th.replace("PdfCraft", "แก้ครับ")]))
while out and out[-1] == "":
    out.pop()
open(catalog, "w", encoding="utf-8", newline="\n").write("\n".join(out + extra) + "\n")
