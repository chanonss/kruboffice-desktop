# KrubOffice สำหรับเดสก์ท็อป · KrubOffice for the desktop

**รุ่นทดลอง / Beta** · [ดาวน์โหลดและวิธีติดตั้ง / Download and install](https://kruboffice.app/desktop.html) · [ใช้บนเว็บ / Use on the web](https://kruboffice.app/)

KrubOffice เป็นแอปเดียวสำหรับ Windows, macOS และ Linux ที่รวมโปรแกรมสามตัวไว้ข้างใน เปิดไฟล์ใดก็ได้ แล้ว KrubOffice จะเลือกโปรแกรมให้เอง

KrubOffice is one app for Windows, macOS and Linux with three programs inside. Open any file and KrubOffice picks the program.

| โปรแกรม / Program | ใช้กับ / For | ไฟล์ / Files |
|---|---|---|
| เขียนครับ · KhianKrub | เอกสาร / documents | `.docx` `.doc` `.dotx` `.rtf` `.odt` `.txt` `.md` `.html` … |
| คิดครับ · KhitKrub | ตารางคำนวณ / spreadsheets | `.xlsx` `.xls` `.xlsb` `.ods` `.csv` `.tsv` … |
| พูดครับ · PhutKrub | งานนำเสนอ / presentations | `.pptx` `.potx` `.ppsx` |

<p align="center">
  <img src="docs/images/khiankrub-new-look.png" alt="เขียนครับ หน้าตาใหม่: แท็บเป็นปุ่มมนชิดซ้าย ปุ่มเครื่องมือทั้งหมดอยู่ในบรรทัดเดียว และแผงข้อความด้านขวา" width="100%">
</p>

## หน้าตาใหม่และแนวคิดการออกแบบ · The new look and the idea behind it (Krub UI)

KrubOffice ไม่ได้ตั้งเป้าจะเป็นตัวโคลนของ Microsoft Office แต่ต้องการแนวทางที่เป็นของตัวเอง หน้าจอคอมพิวเตอร์ทุกวันนี้กว้างแต่ไม่สูง
ริบบิ้นใหญ่ด้านบนกินพื้นที่แนวตั้งที่ใช้พิมพ์งาน ขณะที่ด้านซ้ายและขวายังว่างอีกมาก ส่วนการย้ายทุกอย่างไปไว้ด้านข้างแบบ Apple iWork
ก็หักดิบเกินไปสำหรับคนที่คุ้นกับ Word เราจึงเดินทางสายกลาง ด้วยชุด **Krub UI** ที่ใช้ร่วมกันทั้งชุด

- **แถบเครื่องมือและหน้าต่างลอยแบบ Liquid Glass** โปร่งแสงสบายตา ปรับระดับความโปร่งใสได้ละเอียด (คลิกไอคอนซ้าย/ขวาเพิ่ม-ลดทีละ 10%) แถบเลื่อนเก็บมุมโค้งเรียบร้อย และปุ่มปิดสีแดงชัดเจนทุกหน้าต่าง
- **ริบบิ้นบรรทัดเดียว** เก็บไว้เฉพาะเครื่องมือพื้นฐานที่ใช้บ่อย คนที่คุ้นกับ Word ยังหาเจอ ไม่มีเมนูซ่อนปุ่ม และเลือกเพิ่ม ซ่อน หรือจัดเรียงปุ่มเองได้
- **แผงด้านข้างแบบลอยตัว** ตาราง รูปภาพ วัตถุ แผนภูมิ ฟอนต์ ย่อหน้า ตั้งค่าที่แผงด้านขวา แทนแท็บริบบิ้นชั่วคราว
- **เมนูไฟล์แบบดรอปดาวน์ + แถบเมนู macOS ภาษาไทย** เปิดคำสั่งที่ใช้บ่อยได้ทันทีโดยไม่บังเอกสาร พร้อมรองรับ `Ctrl + คลิก` เป็นคลิกขวาบน macOS ทุกแอป
- **โลโก้แก้วสีทอง 3 มิติโฉมใหม่** และใช้ภาษาการออกแบบเดียวกันทั้ง **เขียนครับ**, **คิดครับ**, **พูดครับ** (และ **แก้ครับ Beta** บนเว็บ)

KrubOffice does not try to be a clone of Microsoft Office. Screens today are wide but not tall: a big ribbon eats the
vertical space you type in while the sides stay empty, yet moving everything to a side panel like Apple iWork is too
abrupt for people used to Word. So KrubOffice takes the middle way with the shared **Krub UI**: translucent Liquid Glass
chrome with adjustable opacity (±10% icon buttons), inset scrollbars and red close buttons on floating panels; a one-line
ribbon with only the everyday tools (add, hide or reorder buttons as you like); floating side panels for tables, pictures,
objects, charts, fonts and paragraphs instead of temporary ribbon tabs; a shared dropdown File menu and localized macOS
menu bar; and new 3D gold glass app logos across all apps.

<p align="center">
  <img src="docs/images/design-philosophy-poster.jpg" alt="โปสเตอร์ ทำไมเขียนครับลด Ribbon แล้วหันมาใช้ Side Panel: วิวัฒนาการ UI โปรแกรมเอกสารสี่ยุค (Drop-down Menu, Ribbon, Menu + Side Panel, Side Panel-based), จอสมัยนี้กว้างแต่ไม่สูง, และทางสายกลางของเขียนครับ (Ribbon แถวเดียว + Side Panel)" width="70%">
</p>

อ่านเรื่องเต็มได้ที่[โพสต์ "เบื้องหลังการปรับโฉม UI ของเขียนครับ"](https://www.facebook.com/kruboffice/posts/pfbid0JYxWJ2qMRvrrLbYC7cQuk8UEQNhVnPg2Jj4LTX7wWSUexGQCzdhYcdQm9iknfMxkl) บนเพจ Facebook ·
The full story (in Thai) is in the Facebook post above.

## มีอะไรใหม่ · What's new (0.14.0)

- **โลโก้แก้วสีทอง 3 มิติ + Krub UI โฉมใหม่ทุกโปรแกรม:** เมนูไฟล์แบบดรอปดาวน์, หน้าต่างลอยปุ่มปิดสีแดง, แถบเลื่อนไม่ทะลุมุมโค้ง, คลิกไอคอนปรับความโปร่งใสทีละ 10%, แถบเมนู macOS ภาษาไทย และรองรับ `Ctrl + คลิก` เป็นคลิกขวาบน macOS ครบทุกแอป
- **กล้องถ่ายรูปตาราง (คิดครับ 0.20.0):** คลุมช่วงเซลล์แล้วกดปุ่มกล้องบนแถบเครื่องมือด่วน (หรือคลิกขวา) เพื่อคัดลอกช่วงตารางเป็นภาพคมชัด 2× ส่งแชตได้ทันที หรือบันทึกเป็นไฟล์ `.png` พร้อมลากรูปภาพวางและคำสั่ง **พอดีเซลล์ (ขอบ 1 มม.)**
- **แก้สระ “ำ” + ระยะขอบตารางตรง Word (เขียนครับ 0.27.0):** แก้สระอาในสระ “ำ” หายและตำแหน่งเคอร์เซอร์, ตาราง `TableGrid` ใช้ระยะขอบซ้าย/ขวา 5.4 pt เหมือน Word, แปลเมนูไทยเพิ่มเกือบ 300 รายการ, ลบความคิดเห็นทั้งหมด และไฮไลต์คำค้นหาจากแผงนำทาง
- **บันทึกอัตโนมัติ + แท็บการเล่นใหม่ (พูดครับ 0.20.0):** สวิตช์ **AutoSave** สำหรับเดสก์ท็อป, แท็บการเล่น (Playback) 2 แถวพร้อมเมนูเสียงภาษาไทย, หัวข้อย่อยรูปภาพ และ PDF แม่นยำขึ้น
- **แก้ครับ (KaeKrub Beta บนเว็บ):** แก้การตัดคำสระอัวลดรูป, พัฒนา OCR ภาษาไทย (วรรณยุกต์ด้านบน + เว้นวรรคอังกฤษ) และแก้ปุ่ม End ท้ายบรรทัด

Highlights: 3D gold glass logos and the refreshed shared **Krub UI** (Liquid Glass floating panels, red close button, inset scrollbars, ±10% transparency icons, dropdown File menu, macOS menu bar & Ctrl+Click); **Camera tool** in KhitKrub (2× HiDPI range snapshot to clipboard/PNG) plus drag-drop images & Fit to Cell; **Thai Sara Am (`ำ`) fix**, Word-matching 5.4 pt table cell margins and ~300 new Thai translations in KhianKrub; **desktop AutoSave** and 2-row Playback tab in PhutKrub.
Full notes: [KrubOffice 0.14.0](packaging/release-notes/v0.14.0.md) ·
[เขียนครับ 0.27.0](release-notes/khiankrub/v0.27.0.md) · [คิดครับ 0.20.0](release-notes/khitkrub/v0.20.0.md) ·
[พูดครับ 0.20.0](release-notes/phutkrub/v0.20.0.md) · [ทุกรุ่น / all versions](release-notes/)

## kruboffice.app

[kruboffice.app](https://kruboffice.app/) คือหน้าแรกของ KrubOffice

- **"วันนี้ ...อยากทำอะไรดีครับ?"** เลือกโปรแกรมเพื่อเปิดไฟล์ หรือกดปุ่มสี + เอกสาร, + ตาราง, + งานนำเสนอ เพื่อเริ่มไฟล์ใหม่ทันที
- **ใช้ฟรีบนเว็บ ไม่ต้องติดตั้ง** เอกสารประมวลผลในเบราว์เซอร์ ไฟล์อยู่ในเครื่องของท่าน ไม่ได้ส่งไปที่ไหน
- **การ์ดของแต่ละโปรแกรม** บอกรุ่นล่าสุด และการ์ด KrubOffice for Desktop พาไปหน้าดาวน์โหลดสำหรับ Windows, macOS และ Linux
- **แจ้งปัญหา / เสนอฟีเจอร์** ได้ที่ [bugs.kruboffice.app](https://bugs.kruboffice.app/) และ [ideas.kruboffice.app](https://ideas.kruboffice.app/)

kruboffice.app is the home of KrubOffice: open a program or start a new document, spreadsheet or presentation in one
click, free in the browser with your files kept on your own device; each program's card shows its latest version, the
desktop card leads to the downloads, and the buttons at the bottom take bug reports and feature ideas.

<p align="center">
  <img src="docs/images/kruboffice-app.png" alt="หน้า kruboffice.app: ปุ่มสี + เอกสาร + ตาราง + งานนำเสนอ, หัวข้อ วันนี้ ...อยากทำอะไรดีครับ?, การ์ดเขียนครับ คิดครับ พูดครับ และ KrubOffice for Desktop, ปุ่มแจ้งปัญหาและเสนอฟีเจอร์" width="100%">
</p>

เปิด KrubOffice เดสก์ท็อปโดยไม่เลือกไฟล์ จะเห็นหน้าเริ่มต้นในแบบเดียวกัน มีสามโปรแกรมให้เลือก ปุ่มเปิดไฟล์ และไฟล์ล่าสุดของทั้งสามโปรแกรม

Opened without a file, the desktop app shows the same kind of welcome: the three programs, Open File, and the recent files of all three.

<p align="center">
  <img src="docs/images/start-light.png" alt="The KrubOffice Start Center in Thai: the KrubOffice logo, the welcome วันนี้ ...อยากทำอะไรดีครับ?, the three app icons เขียนครับ, คิดครับ and พูดครับ, the เปิดไฟล์… button and three recent files" width="49%">
  <img src="docs/images/start-dark.png" alt="The same Start Center in the dark theme" width="49%">
</p>

ติดตามข่าวและรุ่นใหม่ได้ที่ **[เพจ Facebook ของ KrubOffice](https://www.facebook.com/kruboffice/)** · Follow **[KrubOffice on Facebook](https://www.facebook.com/kruboffice/)** for news and new versions.

## Source code · ซอร์สโค้ด

KrubOffice is open source (MIT or Apache-2.0). This repository holds the launcher and the packaging, and in
[`sources/`](sources/) the source of the three programs exactly as they are built into each release: KhianKrub,
KhitKrub and PhutKrub, each a fork of an ArtCraft app ([WordCraft](https://github.com/storytold/wordcraft),
[GridCraft](https://github.com/storytold/gridcraft), [DeckCraft](https://github.com/storytold/deckcraft)).
The user interface code they share is in `sources/krub-ui`, which they build with by path.
`sources/` is updated automatically at every release; [`sources/README.md`](sources/README.md) says which version
and commit each comes from. The code of the web versions (khiankrub.app and the others) is not included.

KrubOffice เป็นโอเพนซอร์ส (MIT หรือ Apache-2.0) ที่เก็บนี้มีโค้ดของตัวเปิดโปรแกรมและการสร้างตัวติดตั้ง และในโฟลเดอร์
[`sources/`](sources/) มีซอร์สโค้ดของเขียนครับ คิดครับ และพูดครับ ตรงกับที่อยู่ใน KrubOffice แต่ละรุ่น
ซึ่งพัฒนาต่อยอดจาก WordCraft, GridCraft และ DeckCraft ของทีม ArtCraft โฟลเดอร์นี้อัปเดตอัตโนมัติทุกครั้งที่ออกรุ่นใหม่
โค้ดหน้าตาโปรแกรมที่ทั้งสามใช้ร่วมกันอยู่ใน `sources/krub-ui` ส่วนโค้ดของเวอร์ชันบนเว็บไม่ได้รวมไว้ที่นี่

## How it is put together

- **This repository** holds the launcher (`src/`: Start Center, file-type dispatch), the packaging
  (`packaging/macos`, `packaging/windows`, `packaging/linux`), the release workflow and the Releases page.
- **The programs come from the web apps' repositories** (`khiankrub-web`, `khitkrub-web`,
  `phutkrub-web`): one code line for the web and the desktop. Work lands on the web first; a
  desktop release bundles the latest web releases.
- **The file types live in one table**, `App::extensions` in `src/dispatch.rs`. The macOS
  `Info.plist` and the Windows installer are generated from it (`kruboffice --list-types`).

| | macOS | Windows |
|---|---|---|
| Layout | `KrubOffice.app` with `Contents/Helpers/{KhianKrub,KhitKrub,PhutKrub}.app` | `Program Files\KrubOffice\` with `kruboffice.exe` and the three programs' `.exe` |
| Opening a file | Finder sends it to KrubOffice, which passes it on through LaunchServices (a running program gets it in its window) | Explorer starts `kruboffice.exe "file"`, which starts the program with the file |
| File types | `CFBundleDocumentTypes`, rank Alternate | `OpenWithProgids` and Default apps capabilities; never takes over a default |

## `latest.json`: what kruboffice.app shows

kruboffice.app (the download card and `desktop.html`) reads `latest.json` from this repository's `main` branch
(`https://raw.githubusercontent.com/chanonss/kruboffice-desktop/main/latest.json`). The release workflow writes it
after each release's files are uploaded; until it exists, the site shows no download. Download URLs must start
with `https://github.com/chanonss/kruboffice-desktop/releases/download/` or the site ignores them.

```json
{"version": "0.1.0", "date": "2026-11-05",
 "notes": "https://github.com/chanonss/kruboffice-desktop/releases/tag/v0.1.0",
 "includes": {"KhianKrub": "0.16.0", "KhitKrub": "0.5.0", "PhutKrub": "0.7.0"},
 "files": {
  "macos": {"name": "KrubOffice-0.1.0-macos-universal.dmg", "url": "https://github.com/chanonss/kruboffice-desktop/releases/download/v0.1.0/KrubOffice-0.1.0-macos-universal.dmg", "size": 101711872},
  "windows": {"name": "KrubOffice-0.1.0-windows-x64.msi", "url": "https://github.com/chanonss/kruboffice-desktop/releases/download/v0.1.0/KrubOffice-0.1.0-windows-x64.msi", "size": 67108864}}}
```

## Update check

The Start Center (`src/updates.rs`) tells people when a newer KrubOffice is out. The first time it opens it asks
once whether to check automatically; with a yes it reads `latest.json` (the address above) at most once a day when
the Start Center opens, and "ดูว่ามีรุ่นใหม่ไหม" under the version checks at once. A newer final version that has a
file for this platform shows a bar: ไปหน้าดาวน์โหลด opens kruboffice.app/desktop.html, ข้ามรุ่นนี้ hides that
version, ปิด hides the bar until next time. Nothing is downloaded or installed, and the request carries nothing but
the app's name and version (User-Agent). The answer, the day of the last check and a skipped version are kept in
`KrubOffice/settings.json` in the settings folder (macOS `~/Library/Application Support`, Windows `%APPDATA%`,
Linux `~/.config/kruboffice`). The texts follow the programs' language (Thai unless they are set to English). The
three programs' own update checks stay off. To try the bar, a debug build reads `KRUBOFFICE_UPDATE_FEED`
(`https://…` or `http://127.0.0.1:…`) instead; `KRUBOFFICE_SHOT_UPDATES=1 cargo run --example shot -- OUT` draws
its states.

## Releasing

1. Each program's web release comes first; pin its source commit and version in `packaging/sources.json`.
2. Write the Thai release notes in `packaging/release-notes/vX.Y.Z.md` (drafts go to the owner first) and set
   `version` in `Cargo.toml`.
3. Push the tag `vX.Y.Z`. `.github/workflows/release.yml` builds the Mac app (Apple silicon and Intel) and the
   Windows installer, checks both (the installer is installed and removed on the runner), publishes the release
   with `SHA256SUMS`, and commits `latest.json`. It reads the private sources with the `SOURCES_TOKEN` secret (read-only
   Contents access to the three programs' repositories and `krub-ui`), then commits their desktop-only files and a
   copy of `krub-ui` to `sources/` (`packaging/export-sources.sh`, which also checks that nothing web-only or secret
   is left).

## Building (macOS)

```bash
packaging/macos/build-app.sh
```

Builds the launcher and the three programs (sibling folders by default; `KHIANKRUB_SRC`,
`KHITKRUB_SRC`, `PHUTKRUB_SRC` override) and writes `dist/KrubOffice.app`, ad-hoc signed.

## Building (Debian, Ubuntu)

```bash
packaging/linux/build-deb.sh
```

Builds the launcher and the three programs (same sibling-folder defaults and overrides as macOS) and writes
`dist/kruboffice_<version>_<arch>.deb`. Install with `sudo apt install ./dist/kruboffice_*.deb`. Everything goes in
`/usr/lib/kruboffice` (plain Rust executables, no Python), with `/usr/bin/kruboffice` and a menu entry that
registers the file types. The release workflow builds it for amd64 on Ubuntu 22.04.

`packaging/linux/build-appimage.sh` (after `build-deb.sh`) packs the same files into
`dist/KrubOffice-<version>-x86_64.AppImage`, one file that runs on most distributions without installing
(glibc 2.35 or newer).

`packaging/linux/build-rpm.sh` (after `build-deb.sh`, needs `rpmbuild`: `sudo apt install rpm`) packs the same
files into `dist/kruboffice-<version>-1.x86_64.rpm` for Fedora and other rpm-based distributions (glibc 2.35 or
newer). Install with `sudo dnf install ./dist/kruboffice-*.x86_64.rpm`. The release workflow installs it on Fedora 36
and the latest Fedora before publishing.

## Licence

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`). KhianKrub, KhitKrub and PhutKrub are adaptations, by Chanon
Sarasuk, of WordCraft, GridCraft and DeckCraft by the ArtCraft team. Every build ships `THIRD-PARTY-NOTICES.txt`
(made by `packaging/notices.py`) with the licences of the libraries and fonts it contains. Not products of ArtCraft
and not affiliated with Microsoft.
