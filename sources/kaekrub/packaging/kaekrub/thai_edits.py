"""KaeKrub: add a word to each Thai paragraph of real PDFs and check the page stays whole (thai-suite.sh).

Usage: thai_edits.py PDFCRAFT_CLI PDF_DIR

For each PDF, page and Thai paragraph: the CLI opens the file, adds "ทดสอบ " before the paragraph's text (as the
editor opens it) with text_edit, and lists the page again. The edit fails the check when the page then has fewer
paragraphs, or when two paragraphs' boxes overlap (by more than 1 pt) where they did not before.
"""
import json
import os
import subprocess
import sys
import tempfile

cli, folder = sys.argv[1], sys.argv[2]
work = tempfile.mkdtemp(prefix="thai-edits-")


def run(steps):
    script = os.path.join(work, "steps.json")
    with open(script, "w", encoding="utf-8") as f:
        json.dump(steps, f, ensure_ascii=False)
    out = subprocess.run([cli, "run", "--script", script, "--root", folder, "--report"], capture_output=True, text=True).stdout
    return json.loads(out[: out.rfind("}") + 1])


def paragraphs(report, step):
    result = report["steps"][step].get("result") or []
    return result[0]["paragraphs"] if result else []


def overlaps(ps):
    boxes = [p["rect"] for p in ps if "rect" in p]
    found = set()
    for i, a in enumerate(boxes):
        for j, b in enumerate(boxes[i + 1 :], i + 1):
            w = min(a[2], b[2]) - max(a[0], b[0])
            h = min(a[3], b[3]) - max(a[1], b[1])
            if w > 1 and h > 1:
                found.add((i, j))
    return found


def thai(text):
    return any("฀" <= c <= "๿" for c in text)


failures, edits = 0, 0
for name in sorted(os.listdir(folder)):
    if not name.lower().endswith(".pdf"):
        continue
    info = run([{"tool": "doc_open", "args": {"path": name}}])
    pages = info["steps"][0].get("result", [{}])[0].get("pages", 0)
    for page in range(1, pages + 1):
        listed = run([{"tool": "doc_open", "args": {"path": name}}, {"tool": "text_paragraphs", "args": {"doc": 1, "page": page}}])
        before = paragraphs(listed, 1)
        overlapping = overlaps(before)
        for p in before:
            if not thai(p["text"]):
                continue
            text = "ทดสอบ " + p.get("editing_text", p["editor_text"])
            report = run(
                [
                    {"tool": "doc_open", "args": {"path": name}},
                    {"tool": "text_paragraphs", "args": {"doc": 1, "page": page}},
                    {"tool": "text_edit", "args": {"doc": 1, "page": page, "paragraph": p["paragraph"], "text": text}},
                    {"tool": "text_paragraphs", "args": {"doc": 1, "page": page}},
                ]
            )
            edits += 1
            where = f"{name} page {page} paragraph {p['paragraph']}"
            if len(report.get("steps", [])) < 4 or report["steps"][2].get("status") != "ok":
                print(f"FAIL {where}: the edit was refused: {json.dumps(report.get('steps', [])[2:3], ensure_ascii=False)[:300]}")
                failures += 1
                continue
            after = paragraphs(report, 3)
            new = overlaps(after) - overlapping
            if len(after) < len(before):
                print(f"FAIL {where}: {len(before)} paragraphs became {len(after)}")
                failures += 1
            elif new:
                print(f"FAIL {where}: paragraphs now overlap: {sorted(new)}")
                failures += 1
print(f"thai_edits: {edits} edits, {failures} failed")
sys.exit(1 if failures else 0)
