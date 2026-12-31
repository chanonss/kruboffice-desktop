# Thai OCR spike (KAE.OCR)

Goal: read Thai (and English) scans with iApp Technology's OpenThai OCR models in pure Rust, so
KaeKrub's Scan & OCR can handle Thai. The current engine (`ocrs`) reads Latin script only.

## Models

`iapp/OpenThai2.2-OCR-Text-20261127` on Hugging Face, tag `v2.2.1`
(commit `7205dd766e09836e55db4e8de0e975d5e3d7f80b`), Apache-2.0 (README front matter and
`NOTICE`; the repository has no separate LICENSE file). The detector is PaddlePaddle's
PP-OCRv6-tiny as shipped; the recognizer is a fine-tune of it; `judge9` is iApp's own.

| File | Bytes | SHA-256 |
|---|---|---|
| det.onnx | 1,780,590 | 193bab7a04fca699a6c82e6abb5b81bdb28177f0abd4062552b04908dafb19f8 |
| rec.onnx | 2,392,837 | 82ec89533346faadcb30df96703dad2dd7521de65709e60d83fd9745b8968124 |
| rec2.onnx | 2,392,837 | 6ec0f96f5ade665fc7eb33a9800ed055bc220870cbf963cf97c4750e64cd27ce |
| judge9.onnx | 1,689,357 | 8e421711f75ecdfa974677f0b76e0771af6cd64170bde0b299c7fe02343e242a |
| rec_dict.txt | 1,783 | 259ef2636cec0eeae225ae9fd9a63fa9305285650c22d7ec34fe8a82b24c2f1a |

About 8.3 MB in all, each file far under any hosting limit. They are not in this repository;
the spike reads them from a folder (`ThaiOcr::from_dir`) or from bytes (`ThaiOcr::from_bytes`,
for the web build), checking every SHA-256 first. Not downloaded: the OCR-Markdown model
(different licence), UVDoc and the dewarping mask.

## Runtime

rten 0.26 (already a dependency) loads the four ONNX files directly, no conversion. Every
operator they use is supported (Conv, ConvTranspose, Resize, Erf, HardSigmoid, HardSwish,
GlobalAveragePool, MatMul, Softmax, Gemm …; opsets 14 and 17). The crate still builds for
`wasm32-unknown-unknown`. No other runtime (ort, tract) is needed.

## What is ported (`crates/ocr/src/thai/`)

From the reference runtime (`runtime/line_engine.py`, `runtime/thai_norm.py`, Apache-2.0):
detector pre-processing (white border, long side 1280, ImageNet normalisation in BGR order),
DB post-processing (threshold 0.2, contours, minimum-area rectangles, box score 0.4, unclip
1.4), line cutting with perspective rectification, line splitting at wide gaps, crop
flattening (background subtracted per column), recognition at height 48 batched by width,
greedy CTC with character positions, the second recognizer for loopless fonts, tall boxes read
turned both ways, fragment detection, floating-mark attachment, the line filter, the old-style
๙ judge, deskew above 2.5°, sideways and upside-down pages, the column-aware reading order,
Thai canonical form, look-alike fixes and decimal commas.

Not yet: word boxes (`_words`), dewarping, the detector rescan for tiny UI text, paragraph
joins, wiring into `Recognizer` / the Scan & OCR panel, shipping the files in desktop and web
builds.

CLI: `cargo run --release -p pdfcraft-ocr --example thai_ocr -- MODEL_DIR page.png …`
(rasterise PDF pages with `pdfcraft-cli render file.pdf --page N --dpi 300 --out p.png`).

## Results (11 Dec 2026, Apple M4 Pro, 300 dpi, 45 pages from three Thai documents)

| Set | Pages | Rust ↔ Python agreement | Rust ms/page (all cores / 1 thread) | Python ms/page (ORT, 1 thread) |
|---|---|---|---|---|
| Scanned order (A4) | 1 | 99.9 % | 251 / 640 | 721 |
| Born-digital report | 12 | 99.7 % | 353 / 939 | 939 |
| Scanned 1990s thesis | 32 | 98.6 % | 396 / 928 | 982 |

On the born-digital report, against its own text layer (whitespace ignored): Rust 99.59 %,
Python 99.54 % character accuracy. The remaining Rust ↔ Python differences are single
characters where interpolation differs slightly (marks on low-quality scans) and a few
reading-order changes on tables. ๙/๕ came out the same in both.
