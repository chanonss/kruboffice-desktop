# Source code of the four programs · ซอร์สโค้ดของสี่โปรแกรม

Written by `packaging/export-sources.sh` at each KrubOffice release: the desktop source of the programs
bundled in KrubOffice 0.14.1, the files only (no history). The web-only
parts (the web app, the website and its publishing scripts) are not included.

ซอร์สโค้ดฉบับเดสก์ท็อปของสี่โปรแกรมใน KrubOffice เขียนโดยอัตโนมัติทุกครั้งที่ออกรุ่นใหม่ ไม่รวมส่วนที่ใช้เฉพาะบนเว็บ

| Folder | Program | Version | Commit | Based on |
|---|---|---|---|---|
| [`khiankrub/`](khiankrub/) | KhianKrub (เขียนครับ) | 0.27.1 | `ccfc53d28088` | [storytold/wordcraft](https://github.com/storytold/wordcraft) |
| [`khitkrub/`](khitkrub/) | KhitKrub (คิดครับ) | 0.20.1 | `7857cec04293` | [storytold/gridcraft](https://github.com/storytold/gridcraft) |
| [`phutkrub/`](phutkrub/) | PhutKrub (พูดครับ) | 0.20.1 | `4b66f56e6a2f` | [storytold/deckcraft](https://github.com/storytold/deckcraft) |
| [`kaekrub/`](kaekrub/) | KaeKrub (แก้ครับ) | 0.1.1 | `713cb8774302` | [storytold/pdfcraft](https://github.com/storytold/pdfcraft) |

[`krub-ui/`](krub-ui/) is the user interface code they share (commit `e4d59102847a`); they build with it from
there, so keep the folders side by side.

[`craft-libs-kae/`](craft-libs-kae/) holds the craft-libs crates KaeKrub is built with, with its own changes (commit
`5d839b345992`).

Each folder is a Cargo workspace (MIT OR Apache-2.0, see its `LICENSE-*`, `NOTICE` and `ATTRIBUTION.md`).
Fonts: release builds embed [storytold/craft-fonts](https://github.com/storytold/craft-fonts) at
`aced4137c022` (optional: set `CRAFT_FONTS_DIR` to an absolute path of a checkout). To build one program:

```bash
cd sources/khiankrub && cargo build --release -p wordcraft
```

(`-p gridcraft` in `khitkrub/`, `-p deckcraft` in `phutkrub/`, `-p pdfcraft` in `kaekrub/`.) To build all of KrubOffice, see the main README.
