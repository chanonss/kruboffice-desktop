# Changes in this fork

This is Chanon Sarasuk's fork of [storytold/pdfcraft](https://github.com/storytold/pdfcraft), kept for a Thai-speaking
audience and called **แก้ครับ · KaeKrub**, the PDF editor of KrubOffice (with เขียนครับ KhianKrub, คิดครับ KhitKrub and
พูดครับ PhutKrub). KhianKrub is the design reference. This file lists what differs from the original, newest first.
The original's own notes are in `ROADMAP.md` and `docs/`; they are not edited here. Each entry matches commits on the
`my-changes` branch. Remotes: `upstream` (storytold/pdfcraft), `web-source` (private chanonss/kaekrub-web-source).

## 2026-12-31

### KAE.6 KaeKrub 0.1.1: part of KrubOffice on Windows, macOS and Linux, and out of beta on the web

- Its own folders: settings, recent files, recovery copies, digital IDs, the log, copied pictures and the
  single-instance socket are in `KaeKrub` (`kaekrub` on Linux), never PdfCraft's, so both can be installed. PdfCraft's
  and PrintCraft's settings are not imported or moved. Portable mode as the other KrubOffice programs: a file named
  `portable` beside the program, data in `data\KaeKrub`.
- Recovery copies on macOS: the folder is the settings folder's `Recovery` (upstream passed none there, so unsaved
  work was not kept after a crash).
- No upstream updates: Help > Check for updates opens KrubOffice's releases, nothing asks PdfCraft's update server at
  start (the preference is gone), and the Windows update helper is not called. Installing a PdfCraft release would have
  replaced KaeKrub. The updater tests check that nothing is asked.
- The window title and the Windows file details say KaeKrub.
- `packaging/kaekrub/inputs.sh` takes craft-fonts at a fixed revision and works on Windows and Linux too, for the
  KrubOffice release builds. The unused `[patch]` lines are gone: Cargo wrote them in a changing order, so `--locked`
  builds failed at random.
- The README is KaeKrub's own; `assets/app-icon/kaekrub-192.png` is the Start Center's icon.
- krub-ui e4d5910, the revision the other KrubOffice programs use. Security updates of libraries: zbus 5.19.2,
  zvariant 5.15.2, serde_json 1.0.157; accesskit_macos 0.27.3 (Touch Bar crash in full screen).

## 2026-12-09

### KAE.5 Thai written into PDFs as a real font (Sarabun embedded), bold Thai in Sarabun Bold

Step 1 of the Thai plan Chanon approved on 2026-12-09 (ideas only from other Thai PdfCraft forks; none of their code).
Before, KaeKrub drew Thai as Type 3 pictures of Sarabun's outlines. Now the saved PDF carries Sarabun itself.
- `edit/src/added/draw.rs` `ThaiProgram`: Add Text writes its Thai with the bundled Thai face's program embedded
  once as a Type 0 / CIDFontType2 font (`embedding::embed_mapping`: `/FontFile2`, `/CIDToGIDMap`, `/ToUnicode`),
  each glyph placed where the shaper put it; Arabic and Hebrew keep their Type 3 fonts. Named by the face's
  PostScript name (`Sarabun-Bold`) under an item-owned `PCArThai` resource, so deleting the item drops it.
- `fonts/src/shaping.rs` `shape_thai_styled`, `thai_face_styled`: a bold item is shaped, measured and wrapped in
  Sarabun Bold (upstream: always Regular outlines).
- `edit/src/text_regions/styled.rs`: Thai the source font lacks (KAE.2) is embedded the same way, in Sarabun Bold
  for a bold source (Helvetica-Bold), instead of Type 3 Regular outlines. `matching_thai_outline` no longer treats
  the bundled face's own embedded program as a separate complete font, so text KaeKrub wrote edits again in one face.
- Removed `added::thai_glyph_resources` (the Type 3 writer for existing Thai) with its two tests (`thai_tests.rs`),
  as nothing draws existing Thai as Type 3 any more.
- Not changed yet: Thai in headers/footers/watermarks (`marks.rs`) and form-field appearances still use Type 3.
- Automation test `explicit_bundled_thai_font_choice…` expects the bundled face's own name (Sarabun since KAE.1).
- `edit/src/text_regions/styled.rs` `separable_thai_row`: a Thai row whose weight changes partway (a bold word in a
  regular heading, Chanon's project_template_v4.pdf) edits, each run shaped in its own face, when the row is left to
  right and no run starts with a mark of the letter before it (upstream refused "mixed contextual runs").
  Test `a_thai_row_in_two_weights_of_one_face_edits`.
- `marks_follow_their_letter`: a Thai vowel or tone mark that the source PDF set in another run than its letter
  takes its letter's face and style, so the row shapes. This was the real cause on project_template_v4.pdf: all 16
  edits tried (new row above, prefix, suffix, middle, on each of the 4 paragraphs of page 1) failed before, pass now.
  Test `a_thai_mark_in_another_weight_than_its_letter_edits`.
- Thai paragraphs flow on when edited (Chanon: "Add one word, and all the paragraphs break", page 6 of
  project_template_v4.pdf). `styled.rs` `reflow_edited_draft`: the editor gives one line per visual row, so every
  wrap came back as a line break; now each wrap after the first changed letter is joined (no space between two
  Thai letters) and the rest of the paragraph wraps again, rows before the change keep their words. The first row
  wraps inside its first-line indent; a justified source paragraph (`source_justified`) stays justified
  (`justify_row`: extra space at spaces, or between letters when a row has too few); every row is rewritten so the
  paragraph stays one paragraph in tagged files (a kept row sat outside the paragraph marker, which the file's own
  marked spans closed early). Only paragraphs with Thai; others edit as upstream. `grouping.rs` `break_gap`: a wrap
  between two Thai letters rejoins with no space (also for width drags). Test
  `a_word_added_to_a_wrapped_thai_paragraph_flows_on`; real file page 6: add at start/middle, delete, add at end all
  stay one justified paragraph; page 1's 16 edits still pass.
- The editor opens a wrapped Thai paragraph flowing (`TextBlock::editing_text` = `reflow_text`), so it rewraps
  while typing instead of keeping one line per row (Chanon's video of preview 0dec439: the editor box still broke
  the rows, and colouring the new words skipped the reflow). `reflow_edited_draft` takes a draft from either text:
  from the flowing one, the wraps before the change are put back. Style ranges and run sources are moved with the
  text (`Flow::restyle`), so a coloured or bold edit flows too. `ui-egui` `place_on_source_words` maps the source
  runs onto the flowing text (`flowed_bytes`) and places them only when the editor wraps where the page does.
- A paragraph KaeKrub already edited edits again (Chanon: the second edit of the same paragraph broke it):
  a re-embedded subset kept its tag without `+` (`AKDODNTHSarabunNew`), matched no bundled face, and new Thai fell
  back to the much larger Sarabun; it is now named by its family (`strip_subset_tag`), and `matching_faces` also
  reads such a name. `grouping.rs`: runs of one row that touch, each in its own text object, join when they share
  the paragraph's marker. A wrap kept before the change is written as a wrap (`/PCSoft` with its separators), not a
  line break, so the next edit can rejoin it. A justified paragraph that flows again drops the word spacing an
  earlier justification set before measuring, and justifies only at spaces (letter spacing parted Thai marks
  from their letters in runs drawn in the source font). `text_paragraphs` reports `editing_text`. Real file page
  6: eight edits in a row (start, middle, end, delete) stay one justified 12-row paragraph with every space kept.
- A reflowed Thai paragraph edits again and stays one paragraph. The rewrite draws a Thai row as one text object
  per run, and Thai writes no space between words, so two runs of one sentence touch; the grouping read those as
  two labels pushed together (#594) and the second edit split the paragraph into a block per run (real file page 6:
  12 blocks after the 2nd edit, 23 after the 3rd). Touching Thai runs on one baseline now join their row
  (`grouping::thai_join`). Test `a_reflowed_thai_paragraph_edits_again_and_stays_one_paragraph`.
- Typing in a paragraph edited before showed many runs big and bold (Chanon's video): every rewrite embedded one
  Type0 font per shaped run (`styled.rs` `embed_shaped_resources`), page 6 had 59 fonts after one edit and 796
  after eight, past the editor's 128-font budget, so later runs were drawn in the interface face. Now one font
  per program and rewrite (its CIDs the distinct glyphs of all runs): 4 fonts after one edit, 11 after eight.
  `fallback.rs` `drop_unused_fallback_fonts` also drops unused generated `PCFull…` Type0 fonts.
- `grouping.rs`: rows inside one tagged paragraph marker join it even when neither edge lines up (a justified
  Thai row with no space to stretch ends short, and the indented first row above it then matched neither edge;
  the 4th edit in a row on page 6 split the first row off).
- The text editor while typing: Thai in a Word subset shows in the family's approved full face (`layout.rs`
  `source_faces`), since the cmap rebuilt from the subset's ToUnicode is ambiguous (two U+0E48 glyphs, no ำ) and
  drew "ที่" as "ที", "สำ" as "สา". Interface rows wrap at Thai word ends as well as spaces: `fonts.rs`
  `install_line_breaker` puts the rewrite's dictionary breaks (`pdfcraft_edit::word_breaks`) in egui's line breaker.
- Tests: `added_thai_text_embeds_sarabun_as_a_real_font_of_its_weight`,
  `thai_in_a_bold_paragraph_is_embedded_in_sarabun_bold_and_edits_again`.
- A paragraph that gains rows on Apply pushes the paragraphs under it down (Chanon's เอกสาร1.pdf: typing a sentence
  into the first paragraph drew its new row over "1. …"). `text/make_room.rs` `rewrite_block_making_room`, used for
  every paragraph edit (`engine` `Edit::EditTextBlock`): when the draft reaches the next paragraph in its column, that
  paragraph and the ones running on under it (gaps of at most 3 × size; a footer further off stays) move down by the
  growth, keeping their spacing, before the rewrite. They are moved as drawn (`translate_blocks`), never rewritten.
  `translate_blocks` no longer refuses lines whose operators include their `/ActualText` span (`BDC`/`EMC`), as
  Word's Thai and KaeKrub's own rewritten rows have. Upstream's `a_longer_replacement_adds_rows_and_moves_nothing_else`
  asserted the overlap; it now asserts the push (`…_pushes_the_next_paragraph_down`). Test
  `a_paragraph_that_grows_pushes_the_next_one_down`.
- The edit box of a Thai paragraph opened as one row running off the page (เอกสาร1.pdf paragraph 1, page 6): an
  unchanged draft is laid out unwrapped to keep the PDF's own row breaks, but a Thai paragraph opens with its rows
  rejoined. `layout.rs` `editor_job` wraps it at its width unless the draft has the paragraph's rows. The frame of a
  paragraph also keeps its width (`draft.rs`). An indented first row wraps in the width left after its indent
  (`editor_job` gives the first section the indent as leading space): it wrapped at the full width and then ran
  ~15 pt past the paragraph's right edge on page 6.
- While typing, the paragraphs under a growing paragraph move down live, as Apply moves them: the editor's background
  is the page from `clear_block_making_room` (`make_room.rs`, the same rule), drawn again when the draft's bottom
  moves; their outlines where they were are not drawn meanwhile. Test
  `the_page_under_a_growing_draft_has_the_next_paragraph_moved_down`.

## 2026-12-08

### KAE.4 KhianKrub look: cinnabar top bar, 8 numbered tabs, one-line ribbon, tools on the right

Chanon approved the drafts (`~/dev/KrubOffice/ui-experiments/kaekrub-ui-2026-12-07/`): 8 tabs, labels on mode
buttons, All tools on the right by default.
- `ui-egui/src/chrome/ribbon.rs` (new): the title bar is the Brand surface (cinnabar `accent.strong`, white ink)
  with the menus and tabs 1–8 (หน้าแรก แก้ไข หน้า ความเห็น ฟอร์มและลงนาม ป้องกัน เครื่องมือ มุมมอง); the shown tab
  is a white tab joined to the ribbon. The ribbon takes the mode strip's place (`chrome/mode_bar.rs` keeps only
  the command palette). Every button fires a registered command or opens a tool group (`tool.group`); Edit and
  Forms & sign also enter their workspaces. `--ribbon N` (set_option) picks a tab.
- Tabler icons (MIT, `assets/icons/tabler/`, `LICENSE-tabler.txt`) coloured as KhianKrub colours them: parts in
  accent colours are `class="fixed"`, which craft keeps. `packaging/kaekrub/tabler_icons.py` writes them from the
  npm package, `tabler-accents.json` and the `"tb-…"` names in the UI source, plus `icons_tabler.rs` and the
  ATTRIBUTION entries. `redact` is our own drawing.
- All tools panel: KhianKrub's sections (gold bar headings) of two-column tiles with short Thai names.
- Dock: Tools at the end (right) edge, the side-panel rail at the start; no floating quick toolbar by default.
- Sizes: 34-point controls, 20-point icons, 42-point title bar, 14-point labels.
- Thai words: `packaging/kaekrub/th-kaekrub.tsv` under context `KaeKrub ribbon`.
- Tests: `every_ribbon_button_reaches_a_command_or_a_tool_group`, ribbon icons in
  `every_icon_the_app_names_resolves`; four dock tests now expect KaeKrub's arrangement. ui-egui: 492 pass;
  `file_open_converts_an_office_document_on_the_worker` fails as before (no LibreOffice). clippy, fmt clean.

## 2026-12-07

### KAE.1 First cut: name, mark, cinnabar, Thai first, Thai fonts
- Forked PdfCraft `main` at `1c13cd68` (0.23.1). Preview only (preview.kaekrub.pages.dev); not on kruboffice.app or
  in the desktop launcher yet.
- **Name and mark**: KaeKrub / แก้ครับ in the window and page title, About, and as the PDF Producer. The mark is the
  cinnabar ก tile in KrubOffice's Quiet Glass style (`assets/app-icon/kaekrub.svg`), on the start page, About and as the
  web page icon. App ids, settings keys and the catalog name stay `pdfcraft` so upstream merges stay simple.
- **ArtCraft marks removed** (`docs/brand/`, their ATTRIBUTION entries, the About wordmark and community links), as
  their licence requires of forks. About says KaeKrub is based on PdfCraft by the ArtCraft team.
- **No ArtCraft community links** (`COMMUNITY_LINKS = false`): no Discord button in the title bar, no community card
  on the start page; Help keeps only Shortcuts, PdfCraft on GitHub (the credit) and About. No update check at start
  (it would check PdfCraft's releases).
- **Cinnabar theme** (`crates/ui-egui/themes/kaekrub-cinnabar.json`, id `krub.cinnabar`): Graphite with the accent in
  cinnabar (#C0321F light, #F0705E dark), set through `RootEnv::library_theme`; Graphite stands in if the file is bad.
- **Thai first**: the interface starts in Thai on every system when the Thai catalog is embedded
  (`i18n::system_lang`); Options › Language still picks another.
- **Thai catalog**: upstream's (craft-i18n at `craft-i18n.rev`) with PdfCraft → แก้ครับ, plus
  `packaging/kaekrub/th-kaekrub.tsv`, applied by `packaging/kaekrub/inputs.sh`.
- **Thai fonts** (`packaging/kaekrub/inputs.sh` builds the craft-fonts input): Lomaputta is the interface's Thai face
  (role ui, as in KhianKrub on Windows, Linux and the web), Sarabun Regular/Bold is the face Thai text is written into
  PDFs with (`pdfcraft_fonts::document_thai_font`, new `document_thai_font_styled(bold)`), Noto Sans Thai after them.
  No font file is committed.

### KAE.3 TH Sarabun New, TH SarabunPSK and Sarabun bundled; PDFs in them edit in the same face

Chanon: the Thai edit worked but in the wrong face; the document is TH Sarabun New.
- `packaging/kaekrub/inputs.sh` (now also needs `SIPA_FONTS_DIR` = KhianKrub `target/web-fonts`): TH Sarabun New
  (SIPA, GPL-2+ with font exception) and TH SarabunPSK (DIP & SIPA licence), Regular/Bold/Italic/Bold Italic,
  in the craft-fonts manifest after Sarabun (all Thai faces go into the web build).
- `edit/src/text_regions/styled.rs`: a subset of a bundled family is completed by the bundled face of its own weight
  and slant (name or descriptor), embedded under its PostScript name (`THSarabunNew-Bold`) so it reads back bold;
  complex Thai shapes with the bundled face (`shape_source`), including legacy PSK subsets that lack a glyph
  (`legacy_thai_span` defers to it). `missing_thai_outline` (KAE.2's Sarabun) only when no bundled family face fits.
- `fonts/src/source_shaping.rs` `shape_bundled_thai`: these faces place marks by substitution (ccmp/morx), not GPOS.
- About credits both. Tests: `a_th_sarabun_new_subset_is_completed_in_th_sarabun_new_of_its_weight`; four upstream
  "refused" THSarabunPSK tests now expect completion when the face is bundled. Visual check: marks placed right.

### KAE.2 Thai letters the PDF's font lacks are drawn with Sarabun

Editing Thai in a real PDF failed when the text used letters its embedded font subset lacks
(ป พ ศ ฟ ผ…): they fell back to the Japanese Type 3 faces (BIZ UDPGothic), which have no Thai,
and the edit box showed them in a different interface face.
- `edit/src/text/fallback.rs`: Type 3 fallback puts Sarabun (Bold for a bold source) first for Thai.
- `edit/src/text_regions/styled.rs` `missing_thai_outline`: Thai that no program of the source family
  has is shaped with the bundled Sarabun outlines without an explicit font choice (upstream refused).
  Bold Latin sources get Regular Thai outlines for now (bold Thai outlines: later).
- `fonts/src/script.rs`: Thai marks (zero advance) count as present glyphs.
- `edit/src/text_regions/styled.rs`: a bold source picks the bold bundled face first.
- `ui-egui/src/tools/edit_text_ui/layout.rs`: the edit box draws missing Thai in Sarabun of the same weight.
- Tests: `thai_the_paragraph_font_lacks_is_drawn_with_sarabun`, `thai_a_bold_paragraph_font_lacks_is_drawn`;
  two upstream refusal tests now expect Sarabun. Checks: pdfcraft-edit 728, pdfcraft-fonts 156, menus tests,
  clippy -D warnings, fmt. `file_open_converts_an_office_document_on_the_worker` fails in the cloud (no LibreOffice) before this change too.

### Build
    LOMAPUTTA_DIR=<folder with Lomaputta.ttf, Lomaputta-Bold.ttf> packaging/kaekrub/inputs.sh /tmp/kae-inputs
    export CRAFT_FONTS_DIR=/tmp/kae-inputs/craft-fonts CRAFT_I18N_DIR=/tmp/kae-inputs/craft-i18n
    (cd apps/pdfcraft-web && trunk build --release)      # site in dist/web
    python3 -I packaging/kaekrub/split_wasm.py dist/web  # the ~120 MB app .wasm into 20 MiB parts for Cloudflare Pages
    wrangler pages deploy dist/web --project-name kaekrub --branch preview   # preview.kaekrub.pages.dev only

### Faster typing, page-weight text, Thai distributed justification (KAE.6)
- Typing in a paragraph laid the draft out again on every keystroke, and each layout re-inflated the same embedded
  font programs and font metrics once per row and per candidate font, then compressed the whole Thai program again
  to embed it. While one rewrite runs, `pdfcraft_fonts::pdf::FontMemo` keeps each font dictionary's program and
  metrics, and `embedding::program_stream` keeps the compressed program for the process. A typed character took about
  330 ms in the web build; see the deploy note for the time after.
- The open paragraph's text drew visibly bolder than the page around it: egui's dark style raises glyph coverage
  (`2c − c²`) for light-on-dark text, and the glyph atlas is shared. `fonts::install_text_coverage` draws coverage as
  it is in both themes.
- A justified Thai row with one space opened that space up to 0.6 em to reach the right edge. A row now gives each
  space at most a tenth of an em more and spreads the rest over its clusters: a shaped run spaces whole clusters, and a
  run in its source font takes a `TJ` move after each whole cluster (`Tc` would part a mark from its letter); a reflow
  resets that letter spacing with the word spacing. Test:
  `a_justified_thai_row_with_one_space_spreads_its_room_over_its_letters`.

### Thai regression suite; a moving paragraph takes its row (KAE.7)
- `packaging/kaekrub/thai-suite.sh [PDF_DIR]` runs every test with "thai" in its name in edit, fonts, render and
  engine, built with the KaeKrub fonts (without them most Thai tests skip and pass, so a skip fails the suite), and,
  given a folder of real PDFs (kept out of the repository), adds a word to every Thai paragraph in turn
  (`thai_edits.py`) and fails when a page loses a paragraph or two paragraphs come to overlap. Run it on every change
  to text, fonts or the editor.
- Its first run (204 edits in the owner's two test files) found the push-down splitting rows: in a form, a value that
  grew pushed only its own column, so every label below sat a row out of step (project_template_v4 page 4), and a
  contents page's numbers moved without their entries (page 9). A paragraph that moves now takes the paragraphs that
  start on its line, and any it would run into, with it. Test: `a_growing_value_in_a_form_moves_its_rows_whole`.

### UI phase 1: KrubOffice's one bar and a status bar (KAE.8)
- The title bar is KhianKrub's: the navigation panel's button, ไฟล์ (File), Save / Undo / Redo, the numbered tabs
  centred over the window, the document's name in a gold-outlined pill, then the tools panel's button, shortcuts,
  theme and Preferences (`chrome/bar.rs`). A window too narrow for every tab name and the pill shows the other tabs
  by their numbers (names in tooltips and for assistive technology).
- The old menu bar (ไฟล์(F) แก้ไข(E) …), the Home button and the document tab strip are gone from the window. ไฟล์
  holds the File menu with Edit, View, Sign, Window and Help as its submenus, so no command lost its place. The pill
  lists the start page and the open documents (and Open…); a secondary click on it, or on a document in its list,
  gives the tab menu (Rename, Close others…). macOS keeps its native menu bar.
- A status bar under the document holds the paper size ("A4 · 210 × 297 มม.") and the view controls the rail had
  (page box, history, page stepping, zoom, full screen, fit, rotate, page display), in place of the rail's column.
- Integration tests reach menus through ไฟล์ (`support::open_menu`), the tab menu through the pill, and the
  panels' own Undo where the bar's comes first.

### UI phase 2a: the navigation panel's tiles (KAE.9)
- The page thumbnails, bookmarks, attachments and search results open under a row of tiles (หน้า, บุ๊กมาร์ก,
  ไฟล์แนบ, ผลลัพธ์), the shown one selected, as the KrubOffice drafts' navigation panel has them; each tile fires the
  panel's own command. The navigation panel button first opens the page thumbnails.
- The rows of ไฟล์ and its submenus carry no "(O)" access letters after their Thai labels.
- The status bar's page box holds a four-digit page number and, like the zoom field, keeps inside the bar.

### Thai for the strings upstream leaves in English (KAE.10)
- `packaging/kaekrub/th-kaekrub.tsv` gives Thai to 1975 of the 1977 strings the Thai catalog lacked (cargo xtask
  i18n-report: "th 1977 missing" before, 3 after), so panels such as Edit PDF's "Other options" read in Thai. The two
  left out have backslashes in their English, which the catalog's escapes would need checking for.

### Initials circle and the Edit panel's font (KAE.11)
- `chrome/bar.rs::avatar`: the comment author's initials (two words' first letters; a Thai word's first consonant
  past a leading vowel) in a gold circle at the bar's end, as the KrubOffice drafts' account circle; it opens
  Preferences. `comments::pen_strokes_stay_unselected_so_writing_continues` now looks for the author popup as any
  node but that button.
- `panels/edit.rs`: with text selected, the Edit panel opens with a Font section naming the font the paragraph is
  set in (`font_shown`), as the drafts' Edit text panel.

### Tests reach documents through the file pill (KAE.12)
- `tests/it/support`: `show_documents` / `document_tab` open the file pill's list, where each document is still a
  Tab row; the tests that found or clicked a document's tab (portfolio, pickers, viewer, folders, attachments,
  split view, closing tabs) go through it, and close a document from its row's tab menu (Close Tab).
- Window title tests expect the app's name, KaeKrub.
- `chrome/doc_tabs.rs`: the list's Open… is a plain row (the bar lays out twice a pass, and a craft Button there
  claimed its id twice: a debug-build panic when the list opened); a modified document's row is named
  "name, modified", as its tab was.

### Start page from the KrubOffice drafts (KAE.13)
- `home/start.rs` (new): draft `01-start`'s greeting, a dashed box to drop or choose a PDF, nine tool cards (each
  opens a tool group: edit, combine, export, scan, fill_sign, compress, organize, protect, redact) and, after the
  recent files, a Create a new PDF row (create.blank / images / multiple / clipboard). `home.rs` shows them in place
  of the welcome text, the recommended tools and the privacy note; pinned tools and recent files stay. The draft's
  "from a photo" chip is left out: there is no such create command. Thai words under `KaeKrub ribbon`.
- Test `start_page_cards_open_their_tools_and_chips_create_a_pdf` (the card's selectable labels took its clicks);
  home tests look for the new greeting.

### Watermark and background dialogs: Source options in a column (KAE.14)
- `dialogs/marks_ui.rs`: the Source radio rows (watermark Text / File, background From colour / File) stand their
  options in a column. craft's inline radio row reports one line's height while its options wrap to two at
  KaeKrub's control sizes, so File lay over the next row and a click on it landed in the Text box. The craft
  measuring bug itself belongs in storytold/craft-libs. 5 marks / pickers tests pass again; two still fail
  because, in a 900-point window, the dialog's preview pager runs past the dialog's bottom edge.

### File backstage (KAE.15)
Replaced by KAE.97: File is a menu and the settings float.
- `chrome/backstage.rs` (new): the bar's File button opens a backstage over the window, as draft `10-file` draws
  it: a cinnabar column (Back, Start page, New, Open, Info, Save, Save as, Export, Print, Protect, Options, About)
  beside the chosen page. New lists the create commands; Open has Choose a file and the recent files; Info shows the
  document's name, pages, size and location with Document properties; Export groups the export commands and the
  PDF/A, compress, protect and OCR tools as cards. Every row and card runs a registered command or opens a tool group;
  any command, or Escape (`app/keys.rs`), puts the backstage away. Excel export is left out: it is not built.
- The menus that were File's submenus stand in the column as one menu, All menus (`menus.rs`), so every command
  stays a click away. Tests reach them through `support::open_menu` / `open_all_menus`; two tests in `view.rs` now
  close the backstage with one more Escape, and scroll the long View menu to its middle instead of its end.

### Options in the File backstage (KAE.16)
Replaced by KAE.97: File is a menu and the settings float.
- The backstage's Options row shows the Preferences settings as a page (draft `11-options`): craft's
  `PreferencesPage` in its paged layout (search, a list of sections beside the shown section) over the same model
  the Preferences window uses (`dialogs/preferences.rs`, `show_preferences_inline`). Each change applies at once.
  The page is not modal; leaving it (Back, another row, a command, Escape) closes the settings as closing the window
  does. The bar's gear and the initials circle still open the Preferences window.
- The draft's Thai-only settings (Thai digits, PSK font repair, Thai dates in signatures) are not added: none of
  them is built yet, and rule 15 keeps unbuilt settings out.

### Search: find in the document from the palette (KAE.17)
- `chrome/mode_bar.rs`: with a document open, the command palette (⌘K) ends its list with "Find “…” in the
  document" (draft `12-search`); picking it opens the find bar on the typed words and finds them. Uses craft's
  palette fallback row; tools and commands are still found by their Thai or English names.

### Web: text layers arrive (KAE.18)
- `canvas/cache.rs` `want_text`: on wasm32 the text-layer queue has no lanes, and nothing ran its jobs, so no page's
  text ever arrived on the web: Find stayed at "Searching… 0/N" with no matches, and text selection had nothing
  to select. The pass now runs one waiting text job inline, as the measure and image-pick queues already do. No
  native test can see it (native queues have lanes); checked in the browser on doc1.pdf and project_template_v4.pdf.

### HideMenubar hides File; the pill names Combine files (KAE.19)
- `chrome/bar.rs`: a document's HideMenubar (and F8) puts the bar's File button away, as it put the menu bar
  away before: File holds the menus. With no document in front, the file pill names the page there as the window
  title does ("Combine files"), not the app.
- Tests: the editing tests pick the Pages panel menu's rows (the ribbon has buttons of the same names) and the
  Combine list's own Undo; `viewer_prefs` counts the ribbon's command-search button as the toolbar's;
  `support::show_documents` clicks the pill, not a tool tile of the same name. 7 tests pass again.

### Tests follow KaeKrub's panel places (KAE.20)
- Test-only: the Pages panel is the navigation panel at the window's left, and the Tools pane's own side is the
  right. `view.rs` opens the left Panel Menu and picks its rows by menu role (the ribbon has buttons of the same
  names); `editing.rs` rests the pointer on the panel's thumbnail; `control.rs` moves the Tools pane left and checks
  the reset brings it back right. 5 tests pass again.
- (KAE.21, test-only) `ui.rs` long German labels: the tools sidebar is the right-hand pane, so the heading is checked
  to stop before Back and the sub-tool label to stay inside the pane, not left of x = 330.

### Light and dark as the drafts and KhianKrub draw them (KAE.22)
- The theme follows the system (light Mac light, dark Mac dark; the sun button switches), as before. The cinnabar
  theme's colours are retuned: light to the drafts (ribbon #fafafa, panels #f6f6f6, canvas #e2e2e2, borders #dcdcdc,
  hover and selected in the gold tints #fdf3d2 / #fce9a8 with a #e3c24f edge), dark to KhianKrub's dark (ribbon
  #292929, panels #262626, canvas #141414, gold-brown hover and selected #403a28 / #4d421c with a #c99608 edge).
- Every icon-only ribbon button sits on a face of its own with an outline, as the labelled ones do; a selected one
  takes the gold edge. The pointer and hand buttons show which is in hand (`ui::the_ribbon_marks_the_tool_in_hand`).
- The active ribbon tab, the start page's cards and the backstage's cards take their colours from the theme instead
  of fixed values, so both themes apply.

### Tab-strip tests removed (KAE.23, test cut)
Chanon chose (2026-12-10) not to bring back the document tab strip's own features: documents are switched through the
file pill. Their tests are removed in a commit of their own (AGENTS.md rules 31–32), with the helpers only they used
(`ui.rs` `drag_named_tab`, `split_view.rs` `drag_tab`). Removed:
- `ui::a_middle_click_closes_the_tab`
- `ui::pinned_tabs_cannot_be_closed_with_middle_click`
- `ui::a_tab_dropped_where_it_was_stays_and_a_click_still_selects_it`
- `ui::dragging_a_tab_moves_it_and_keeps_the_same_document_active`
- `ui::tab_dragging_between_grouped_tabs_adopts_group`
- `ui::tab_group_collapsing_and_expanding_harness`
- `ui::tabs_shrink_to_fit_then_arrows_step_through_them_and_open_stays_in_sight`
- `ui::the_wheel_reveals_overflowing_document_tabs_without_switching_documents`
- `ui::open_lines_up_with_the_document_tab_strip`
- `ui::open_lines_up_with_the_document_tab_when_a_file_is_open`
- `ui::the_combine_tab_does_not_move_and_documents_stay_in_order`
- `ui::combine_tab_uses_tab_interaction_without_changing_close_or_document_state`
- `ui::document_tab_identity_survives_dirty_labels_and_removing_an_earlier_document`
- `split_view::a_tab_dropped_on_the_right_half_of_the_page_splits_right_with_it`

Kept and to be ported to the pill or the title bar, since what they guard is still there: the window moved and
maximized from the bar's free space, Combine files opening as its own document, and the page-number draft surviving a
switch of documents.
- (KAE.24, test-only) The kept ones are ported: Combine files and the combined result are reached through the file
  pill's list (`editing.rs`), the page-number draft test switches documents with Next tab (`viewer.rs`), and the window
  test presses the bar's free space between Redo and the first ribbon tab (`ui::unused_title_bar_space_*`, renamed from
  `unused_document_tab_space_*`). The window test still fails: no free spot of the bar moves or maximizes the window in
  the test harness, as before the redesign (it failed on KAE.5 too); to look into.

### Style controls in the right-hand panel (KAE.25)
- Chanon chose (2026-12-10) that the quick bar's controls for Fill & Sign text and comments (size, colour, border,
  fill, opacity, thickness, Keep tool selected) move to the right-hand panel. The Tools pane shows them at its top
  under "Style" (รูปแบบ) while a Fill & Sign text or comment tool is in hand or a Fill & Sign text is selected
  (`hotbar::style_controls`, `panels/tools.rs`). The ribbon has no room for them.
- They coming opens the pane once (`chrome::shell`, `style_controls_shown`); closed, it stays closed until they go
  and come back (`fill_sign::the_text_tool_opens_the_right_panel_on_its_style_once`).
- Tests: 16 quick-bar tests pass again through the pane. Four comment tests and one pointer test wait a frame (or
  open the pane first) so the page has moved before they click on it, and pick the rail's Comments button, since All
  tools has a Comments tile too.

### Tools pane header (KAE.26)
- Back to all tools moved from the pane's header to the first row of its body: next to a long tool name it ran into
  Close (English Actions, Thai Redact, most German tools). The header's title is cut with an ellipsis to fit before
  Close (`side_panels::fitted_title`, from the header row's width last pass), since the dock lays the title out at
  full length (`ui::back_to_all_tools_stays_clear_of_close`, `ui::long_german_tool_labels_stay_within_the_sidebar`).

### Selected comments show their style (KAE.27)
- A comment selected with the pointer shows its tool's style controls in the right-hand pane, as a selected Fill &
  Sign text does (`hotbar::selected_comment_tool`). Only picking a tool opens the pane: opened by a click on the page,
  the pane would move the page under the pointer about to drag what it selected
  (`comments::a_comment_selected_with_the_pointer_shows_its_style_in_the_right_panel`).

### Window moved and maximized from the bar (KAE.28, test-only)
- The bar's free space does move the window and a double click maximizes it, on Windows/Linux (integrated title bar)
  and macOS: the bar acts on the double click's second press, and the test read the commands a frame later, after the
  release. `ui::unused_title_bar_space_*` now reads them in the press's pass and passes.
- (KAE.29, test-only) Three side-panel tests follow KaeKrub's sides: the navigation panel at the window's left beside
  the rail, Tools at its right (`side_panels::read_mode_shows_the_side_panel_without_tools`,
  `a_dragged_width_is_remembered_across_restarts`, `f4_toggles_the_side_panel_and_shift_f4_the_tools_panel`).
- (KAE.30, test-only) `control::format_text_size_field_keeps_room_for_its_value` measures the alignment menu against
  the Tools pane's header at the window's right, not production's left pane edge.
- (KAE.31, test-only) With the page split, the file pill names the document in front and its list marks it
  (`split_view::the_pane_last_clicked_is_the_one_menus_and_keys_act_on`); the tests' `show_documents` finds the pill by
  any open document's name.

### The old tool-picker toolbar and mode tabs are gone for good (KAE.32–)
- Chanon chose (2026-12-10) to remove PdfCraft's tool-picker toolbar (the quick bar with its "Edit toolbar" slots)
  and the mode tabs for good: the ribbon's eight tabs replace both. Tests whose behaviour still exists are ported to
  the ribbon; the rest are removed in commits of their own, each listing them.
- (KAE.32, test-only) Removed, as they test only the tool-picker toolbar or the mode-tab strip, with the helper
  `drawer_search` that only they used:
  - `comments::full_screen_closes_the_hotbar_tools_window`
  - `comments::hotbar_picker_adds_and_runs_freehand_highlight`
  - `control::a_docked_toolbar_opens_the_editor_from_its_gear`
  - `control::a_horizontal_toolbar_fits_its_controls_above_or_below_the_page`
  - `control::the_navigation_rail_and_modes_align_with_neighboring_controls`
  - `fill_sign::a_fill_tool_selected_while_the_quick_bar_is_hidden_is_remembered`
  - `ui::floating_quick_toolbar_refits_when_its_orientation_changes`
  - `ui::quick_toolbar_restored_from_pixel_width_fits_its_controls`
  - `ui::read_mode_hides_the_quick_toolbar`
  - `viewer_prefs::expanded_all_tools_does_not_cover_the_grid_with_the_quick_toolbar`
- (KAE.33) The ribbon's tabs are a tab list for assistive technology: each a Tab, the shown one selected (they were
  buttons, and egui's `selected` reads as toggled). `ui.state` reports the tab shown as `ribbon` (1 to 8). The mode-tab
  tests are ported to the ribbon's tabs: the page scrolled under them never takes their clicks
  (`content::`, `editing::`, `fill_sign::mode_tabs_keep_*`), translated tabs click in German and Japanese, and a
  button's focus keeps the document's undo keys (`control::`).
- (KAE.34) Production's mode-tab, quick-toolbar and All-tools-list tests are ported to the ribbon and the All tools
  tiles: tests click the ribbon's tabs (`support::click_ribbon_tab`, `ribbon_read_mode`), find tiles in the Tools pane,
  and check that every catalog tool has a tile that opens it. Two fixes the ports found: in a window too narrow for
  even the numbered tabs, the tabs scroll sideways in their room instead of running under the bar's buttons (the bar
  leaves out Keyboard shortcuts and the theme button under 720 points; both stay in the command search and the View
  tab); and Read mode and full screen grey out the ribbon's tools except the View tab's, while a tab of tools leaves
  Read mode (a click on Crop pages there had picked the tool while reading).
- (KAE.35) Removed 1 test whose behaviour went with production's All tools list (the tiles have no pin; Home's Pin a
  tool… and the pinned tile's own Unpin remain, and their tests stay): `pinned_tools::sidebar_pin_toggle_unpins_and_pins`.
- (KAE.36) Production's tool-picker toolbar can't come back: `ui.panel {panel: "toolbar"}` and `ui.set hotbar-tools`
  refuse and name the ribbon, and the dock never shows the toolbar panel, even from a layout saved with it open. A
  saved tool list still loads (settings keep it), but nothing shows it.
- (KAE.37) The Tools pane opens 340 points wide (production's 272 in a window under about 600 points), so the
  framework's Format text font row fits: its field is as wide as a long family name, and at 272 its Fonts button lay
  past the pane, out of reach (`control::format_text_size_field_keeps_room_for_its_value` now checks it).
- (KAE.38) `pdf_links::link_properties_sets_the_page_view_zoom` reaches 200% with the wheel: with the ribbon the
  Create Link dialog sits lower, its Zoom list opens above the box (clear of it), and the framework's scroll into view
  leaves an option of an upward list mostly past the list's edge (a craft-libs issue to report; the wheel works).
- (KAE.39) The view controls live in the status bar only (Chanon, 2026-12-10): production's option to put them in a
  bar above the document is gone (its Preferences row, its rail buttons, `view.rail.top`/`view.rail.in_rail`, and
  `ui.panel {rail_controls}`, now refused). Its test `ui::view_controls_move_to_a_bar_at_the_top_and_persist` is
  removed in its own commit.
- (KAE.40) Side panels swap as KhianKrub's (SIDE.1): navigation (the rail and its panels) and Tools change sides
  together, from View › Swap side panels, Options › General › Side panels, or `ui.panel {swapped}`; `ui.state` reports
  `panels_swapped`. The title bar's left and right panel buttons stay by side and toggle the panel on their side.
  Production's separate Tools panel side and Navigation rail side rows, and the rail's dock-side buttons, are gone.
  Show at start (SIDE.2): Tools only (default), both, navigation only or none, applied at launch; a window under
  900 points wide starts with none. The rail tests are ported to the swap.
- (KAE.41) File › Options applies each change at once: the backstage page (craft's `PreferencesPage`, which never
  commits a draft) lost every change when Options closed. Its Reset Section now leaves the update check at start off,
  as KaeKrub's own default. The update tests follow that default (off), and the links test now checks that no
  ArtCraft community card shows (KaeKrub's `COMMUNITY_LINKS` is off).
- (KAE.42) Fill & Sign's Tools pane scrolls: with KaeKrub's larger controls and the style controls above it, the second
  saved card (initials) ran past the pane's bottom, under the status bar, out of reach in a 900-point window. The
  saved-cards test scrolls to it. Prepare a form's tests follow navigation on the left (its Fields panel lists the
  fields there too) and the ribbon's "2 Edit" tab (the rows' Edit buttons are the only ones).
- (KAE.43) Show at start with navigation shown opens navigation's last panel (the page thumbnails at first) at launch,
  with a document or none; before, it only stopped the panel being held closed, so a document without comments or an
  outline opened with it closed.
- (KAE.44) Comment test ports to KaeKrub's larger type: a pop-up's thread runs past its window, whose body scrolls,
  so the last reply is found in the window's column below its visible part; the selection bar's distance from the
  head line is measured against the bar button's own height (34 points now).
- (KAE.45) Set Page Boxes minimum height raised from 640 to 720 points (`dialogs/pageboxes.rs` `DIALOG_LEAST`):
  with KaeKrub's 34-point controls, 640 left less than `PREVIEW_LEAST` (120 pt) above the footer, so the preview
  ran into the OK button at the least dialog size (`pageboxes::set_page_boxes_preview_follows_the_dialog_down_to_its_least_size`).
- (KAE.46, test-only) Editing test ports to KaeKrub's push-down and 34-pt controls:
  `editing::the_live_editor_groups_a_repeated_step_and_keeps_the_neighbour` clicks the neighbour at its new vertical
  centre after KAE.5's push-down moves it down; `editing::the_security_notice_wraps_beside_its_buttons_and_lines_up_with_them`
  checks the galley's row count (`rows > 1`) instead of `msg.height() > button.height()` (34-pt buttons can match a
  two-line wrap) and includes wider window widths for the 340-pt Tools pane.
- (KAE.47, test-only) Combine grid and Watermark/Background test window heights for KaeKrub's taller chrome and
  34-pt controls: `combine_grid::tile_actions_act_on_their_own_tile` (`row_expand_and_collapse`) uses 1000 pt height
  so row 2's Collapse tile button sits above the Combine footer; `marks.rs` `harness_with_files` uses 1100 pt height
  so the Watermark dialog's preview and pager stay inside the dialog's clip (`marks::a_mark_from_a_file_is_kept_to_the_page`,
  `marks::a_picture_behind_the_page_is_covered_where_the_page_paints`).
- (KAE.48, test-only) `prepare::escape_in_a_name_field_leaves_the_field_not_the_table` uses 1100 pt window height
  for KaeKrub's 34-pt controls so the second Escape closes the modeless field-table dialog cleanly. All 7 UI overhaul
  integration test failures from `remaining-failures-2026-12-10.txt` now pass.
- (KAE.49) Clicking a paragraph in Edit mode places the caret at the click position instead of always at the end
  (`tools/edit_text_ui.rs` `LineEditor::open_click`). Test `editing::first_click_on_a_paragraph_places_the_caret_at_the_click`.
- (KAE.50, test-only) Port all 8 remaining baseline integration tests to KaeKrub's Thai default, Thai font support,
  cinnabar theme, and taller chrome/status bar:
  - `ocr::ocr_verify_screen_controls_keyboard_and_accept`: set `language = en`.
  - `editing::a_paragraph_whose_edit_fails_stays_open_with_its_typing`: use U+10D0 (Georgian, drawn by UI font but
    unsupported by PDF text rewriter) instead of Thai `ก` which KaeKrub now writes.
  - `editing::a_paragraph_editor_opens_at_full_opacity`: resolve `overlay.line` from `themes/kaekrub-cinnabar.json`.
  - `fill_sign` (3 image-signature tests): `has_blue_near` accepts KaeKrub's cinnabar handle accent.
  - `content::a_resized_added_picture_shows_only_at_its_new_size`: use a green test picture so it does not collide
    with KaeKrub's cinnabar selection outline.
  - `content::added_picture_resizes_repeatedly_and_drags_back_from_out_of_bounds_without_smear`: use 1050 pt window
    height so the enlarged picture's lower-right corner handle stays above the bottom status bar.
- (KAE.51) Keep multi-paragraph Thai blocks as one text box and preserve existing paragraph spacing when adding a newline:
  `row_sources` in `crates/edit/src/text_regions/styled.rs` also aligns reflowed drafts (rejoining `kept_wraps`) against
  `flow_text(block, lines)` so later hard-break paragraphs keep their source baselines instead of receiving extra
  `size / 2` paragraph spacing; `group_layout` in `crates/edit/src/text_regions/grouping.rs` keeps `/PCHard` and `/PCSoft`
  rows in the same `/P` scope together instead of splitting the block at an added newline.
  Test `adding_a_newline_in_a_thai_block_keeps_one_box_and_later_paragraph_spacing`.
- (KAE.52) Align unchanged reflowed paragraphs in the editor galley to the PDF's own row breaks
  (`layout_source_rows` in `crates/ui-egui/src/tools/edit_text_ui/layout.rs`) so `place_on_source_words`
  places every glyph on its source word box instead of falling back to stand-in font widths; clicking after
  the last character of a row now places the caret at that character and Backspace deletes it.
  Test `editing::clicking_after_the_last_character_of_a_reflowed_row_places_the_caret_at_row_end`.
- (KAE.53) Align KaeKrub chrome, ribbon, and side panels with KhianKrub / KhitKrub / PhutKrub design language:
  - Pill-shaped ribbon tabs (`TAB_PILL_H = 24.0`, radius `12.0`) aligned to the left after Save/Undo/Redo instead of centered (`chrome/bar.rs`, `chrome/ribbon.rs`).
  - Visible ribbon separators using theme `line.border` token (`chrome/ribbon.rs`).
  - Complete Tabler (`tb-*`) icons across title bar (`tb-device-floppy`, `tb-arrow-back-up`, `tb-arrow-forward-up`),
    navigation/view rail (`tb-chevron-*`, `tb-zoom-*`, `tb-presentation`, `tb-maximize`, `tb-rotate-clockwise`),
    side panel rail (`tb-message-2`, `tb-bookmark`, `tb-files`, `tb-forms`, `tb-layers-subtract`, `tb-paperclip`, `tb-signature`, `tb-accessible`, `tb-tag`, `tb-search`, `tb-git-compare`), and Edit panel (`panels/edit.rs`).
  - Edit panel (`panels/edit.rs`) uses KrubOffice gold-bar `section_heading`, framed Tabler icon buttons, and 2-column framed button tiles.
- (KAE.54) Match KhianKrub's ribbon height, 28×28 button / 20×20 icon sizing, and white title-bar controls:
  - Set `size.control.sm = 28.0` and `size.icon.sm = 20.0` (`app.rs`), and run `chrome/ribbon.rs` at `ControlSize::Sm`
    with 4-pt vertical padding and framed `tb-search` button at the end.
  - Paint title-bar icons in white on the cinnabar band (`chrome.rs`, `chrome/bar.rs`), remove the blue fixed stroke
    from `tb-layout-sidebar.svg` and `tb-layout-sidebar-right.svg`, and center the `G` avatar vertically in the title bar.
- (KAE.55) Bring KaeKrub's chrome closer to KhianKrub:
  - Theme sizes: 4-pt button corners, 12.5-pt labels and body text, 38-pt title bar (`app.rs`); the File pill and
    file-name chip follow (`chrome/bar.rs`), and the title-bar panel toggles draw KhianKrub's window-with-sidebar
    glyph, filled while their panel shows (`bar::panel_toggle_button`).
  - egui's own light/dark theme follows the resolved KaeKrub theme every frame (`app/frame.rs`), so egui widgets
    match the system theme.
  - Ribbon and backstage spacing tweaks (`chrome/ribbon.rs`, `chrome/backstage.rs`, `home/start.rs`).
  - Fonts: a THSarabun (not only THSarabunPSK) subset with a partial cmap uses the PDF's verified glyph maps
    (`crates/fonts/src/pdf.rs`).
  - The side panels keep their rail and Tools-only start; removing the rail waits for the navigation panel of the
    drafts, with its tests ported.

## KAE.56 — status bar and sizes as the drafts draw them

- The status bar reads "หน้า [n] จาก N" at its start, then the paper size; at its end the single page, continuous and two-page toggles, the page display menu, back/forward, fit, zoom out, a zoom slider (10–800%, named "Zoom slider"), zoom in, the zoom field and full screen.
- Top bar 42 points, button corners 6, labels 14, as the 2026-12-07 drafts (KAE.55 had 38 / 4 / 12.5).
- `examples/shot.rs` installs the framework runtime, as the tests do, so it no longer panics on the first pass.
- Thai strings in `packaging/kaekrub/th-kaekrub.tsv`.

## KAE.57 — the start page as the drafts draw it

- No ribbon, no Tools panel and no rail column on the start page (`01-start`); the cards and chips hold the tools, and the command palette still opens. A document brings them back (`ui::the_start_page_has_no_ribbon_or_tools_panel_until_a_document_opens`).
- The page's content is centred, at most 1100 points wide; larger greeting (32), card titles (17) and lines (14), taller cards; the drop box adds "Open Word files, pictures and other files to turn them into PDF too".
- Recent files show as cards by default (the grid view).
- Tests that drove the ribbon or the Tools panel from the start page now open a document first (`min_window` harness, `ui::backstage_options_side_panels_apply_at_once`, `ui::collapse_and_escape_close_the_expanded_all_tools`, `ui::expanded_all_tools_lists_every_tool_by_category_and_searches`); the recent-list test sets the list view; `print::print_without_a_document_does_not_blame_security` checks a Print button only where one shows, as the start page has none. `min_window::the_all_tools_heading_aligns_with_its_list_on_home` is renamed `..._with_its_list`. The side panels' unit-test harness opens `tests/data/form.pdf`.

## KAE.58 — the File backstage's column and cards as the drafts draw them

- The column (220 points) has white icons, a rule after Back and the menus and another before Options, which now sits under the places; About KaeKrub sits at the column's foot (`10-file`). Rows 42 high, labels 17.
- Export cards are 116 high (up to 300 wide), titles 17, lines 14; page titles 32.
- Thai: "Start page" reads หน้าแรก (one entry; a duplicate is gone).
- The Options page still shows the Preferences list as it was; the drafts' card layout (`11-options`) is still to do.

## KAE.59 — the navigation panel open at start, and white backstage icons

- Show at start defaults to Navigation and Tools (`02-home`): the page thumbnails show beside the document from the first launch. Tools only stays a choice (`ui::show_at_start_preference_persists_and_applies_at_launch` checks the new default and then Tools only).
- The navigation panel's four tiles (Pages, Bookmarks, Attachments, Results) are compact cards, 58 high, 13-point labels, the shown one in the accent's soft fill, so the Thai labels fit; each keeps its button role, name and selected state and fires the panel's command.
- The backstage column uses single-ink icons (home, new file, folder, info, save, copy, export, printer, lock, settings, help), drawn white.
- `examples/shot.rs` asks for the startup panels, as the desktop and web apps do.
- Thai for the Show at start choices.

## KAE.60 — the Tools panel's ▾ menu and Options as cards

- The Tools panel's header has a ▾ "Panel menu" (`12-search`): All tools, Edit text, Arrange pages, Comments, Fill and sign, Forms, Redact, Thai OCR, then Move the panel to the left/right and Close the panel; every row fires a registered command (`ui::the_tools_panel_menu_moves_and_closes_the_panel`).
- File › Options shows the settings in the card layout (`11-options`): a card per page with its groups, the search field over them. `ui::backstage_options_show_the_preferences_as_a_page` queries "Side panels" with `query_all`, as the card and its row both carry the name.

## KAE.61 — the command search in Thai, tools first

- The command palette (⌘K / Ctrl+K) lists ten tools under a "Tools" heading while nothing is typed (`12-search`), each firing `tool.group`.
- Thai for the palette's own words (`@id commandPalette.*`: search name, placeholder, list, empty, key hint) and "Settings…".

## KAE.62 — recent files as page thumbnails

- On the desktop the start page's recent cards show each file's first page (`01-start`), drawn off the UI thread from the file on disk (`home/recent_thumbs.rs`); a file that is gone shows the failure mark. The web keeps the file icon: a browser's recent list holds no file to read. Test: `home::recent_thumbs::tests::a_recent_file_shows_its_first_page_and_a_missing_one_fails`.
- Thai for the start screen's own words (`@id startScreen.*`).
- `examples/shot.rs` runs a second longer so queue-drawn thumbnails arrive before the picture is taken.

## KAE.63 — the Edit panel is the text's while a paragraph is open

- While a paragraph or a new text box is being formatted, the Edit panel shows its font and formatting alone (`03-edit`); Modify page, Add content and Other options come back when the editing ends. Test: `editing::the_edit_panel_shows_only_the_formatting_while_a_paragraph_is_open`.

## KAE.64 — Organize pages as the drafts lay it out

- The Organize panel (`04-pages`) heads its actions with the count of pages they take ("{n} pages selected"), frames its four page buttons, shows Extract, Replace and Split as buttons two to a line, and the ways to insert (Blank page, From a file…, Duplicate pages) as buttons under an "Insert pages" heading instead of a menu behind an Insert row; the other page tools follow under "More page tools".
- Tests ported: `editing.rs`'s `insert_menu` helper clicks the button by its label (Blank page, From a file…); `organize_panel_comes_with_the_grid_and_closes_it` and `leaving_organize_goes_back_to_the_workspace_panel` look for the "Insert pages" heading; `shift_click_selects_a_range_and_moves_it` queries "2 pages selected" with `query_all`, as the panel and the grid both carry the count.

## KAE.65 — tool rows without Ready chips or milestone codes

- A tool's rows (Comments, Fill and sign, Redact, Scan and the rest of the list panels) carry no "Ready" chip; a part still to come says "Planned" (Thai เร็ว ๆ นี้) instead of a milestone code such as M5, and a planned tool's caption says so in words. Test: `ui::tool_rows_say_planned_in_words_and_carry_no_milestone_code`.
- A tool row's tooltip names the tool only, without its internal command id (`comment.attach`).

## KAE.66 — the Comments tool lists the comments

- The Comments tool's panel shows the document's comments as cards over its tools, in up to half the panel (`05-comments`), with the Comments panel's own actions (`right::comments_in_tool`, the side panel body without the dock context only Attachments needs). While the Comments side panel is open it lists them instead, so they show once. Test: `comments::the_comment_tool_panel_lists_the_comments_once`.
- Thai for the comment list's own words (`@id comments.*`) and for how long ago a comment was made (`@id age.*`, `@plural … ago`).

## KAE.67 — Fill and sign: your signatures first, then a certificate

- The Fill and sign panel (`06-sign`) heads with your saved signatures and initials ("Sign yourself", with Lock into the page when saving), then the marks to fill in, then "Sign with a certificate" with a button that starts drawing the signature's area (`sign.digital`) and a line on what a digital signature shows. Test: `ui::the_fill_and_sign_panel_starts_signing_with_a_certificate`.
- Test ported: `fill_sign::saved_signature_cards_remove_and_add_without_changing_the_document` scrolls the panel back up before Add initials, which now sits at its top.

## KAE.68 — Find text and redact: Thai national ID numbers, Thai digits

- New pattern "Thai national ID numbers" (`thai-id`): 13 digits, grouped or not, with a valid check digit. Every pattern now also finds numbers written in Thai digits (๐–๙). Tests: `patterns::tests::thai_ids_are_found_in_thai_or_arabic_digits_when_the_check_digit_holds`, `patterns::tests::phone_numbers_in_thai_digits_are_found`.
- The Redact panel (`07-protect`) heads with "Find personal information": a tick box for each pattern (Thai ID, phone, email ticked to start) and Find and mark, which marks every match of the ticked ones and says how many, then what is and isn't found and that applying is for good once saved. The panel scrolls as one, as Fill and sign does. The automation `redact_mark` description names `thai-id`. Thai: US SSN says it is the US one. Test: `redact::the_redact_panel_marks_the_ticked_personal_information`.

## KAE.69 — Scan and OCR panel reads the text itself

- The Scan and OCR panel (`08-ocr`) heads with "Read the text in this file": All pages / This page, Searchable / Editable with a line on what each makes, "Clean up before reading" (turn the right way up, straighten, remove specks and shadows), a line that it reads English letters for now, and Recognize text; while it reads, "Page n of m" and Stop. On the web, where the models download first, it waits for them and then reads. The panel scrolls as one. Test: `ocr::the_scan_panel_recognizes_the_page_chosen_there` (its run part is skipped without the OCR models, as the other OCR tests).

## KAE.70 — Command search laid out as the draft

- Ctrl/⌘K (`12-search`) draws KaeKrub's own face of the framework palette (`chrome/palette.rs`, adapted from craft-libs' `CommandPalette`, whose width, row icons, headings and highlight an app cannot set): a box at least 620 pt wide with the field across it, each row's icon (a tool's from the All tools panel, a command's own), a Tools heading over the matches and an In this document heading over the find row, the active row in KaeKrub's gold with dark text (a theme scope over the box: the command highlight takes `state.selected`), and a line of examples under the list. Search, keys, the modal box, enabled state and firing stay the framework's. Test: `commands::the_palette_heads_its_matches_and_the_find_row`. Ported test changed: `pointer::link_tip_stays_off_while_the_palette_is_open` opens at 400 % so part of the link lies outside the wider box (at 300 % the box now covers all of it).

## KAE.71 — Status bar, ribbon and type at KhianKrub's sizes

- The status bar's buttons and fields show at the compact density's small size (20 pt, 16-pt icons), so they fit inside the bar; at the comfortable size they ran past the window's foot. Test: `ui::the_status_bar_controls_fit_inside_the_window`.
- The ribbon's row sits in the middle of its bar: the same room above and below the buttons.
- Labels at KhianKrub's 12.5 points (were 14); the All tools panel's section titles semibold 12.5 (were 15); the File column's rows 38 pt high with 14-point labels in a 200-pt column, Back after Options under a rule, and 26-point page titles, as KhianKrub's File column.

## KAE.72 — Side panels as KhianKrub's (draft 14)

- No rail of panel icons: a closed side panel shows nothing, and the title bar's panel buttons open and close the panels. The title bar's navigation panel button reopens a panel with the navigation tiles, never a tool panel such as Tags. Test: `ui::navigation_panel_button_reopens_a_panel_with_the_tiles`.
- The navigation panel is titled Navigation, with a Search in document field over its four tiles; Enter finds the words and shows Search results. Comments shows the tiles too; the tool panels (Tags, Layers, Signatures) keep their full height. Test: `ui::navigation_search_field_finds_in_the_document`.
- Panel headers carry the title and its menu only: no ✕ and no expand button (Expand all tools moved into the Tools panel menu).
- The status bar sits under the page area only, as wide as the page area, so it widens when a side panel closes.
- Tests that clicked the rail's icons or the headers' ✕ now use the title bar's panel buttons, the tiles or the panel menu; `short_window_rail_buttons_scroll_clear_of_the_status_bar` became `short_window_navigation_tiles_stay_clear_of_the_status_bar`, which checks the same thing for the tiles.

## KAE.73 — No « band over the side panels (our own craft-libs)

- craft-libs now comes from our own copy, the `craft-libs-kae` branch of this private repository (a `[patch]` in `Cargo.toml`; `.cargo/config.toml` fetches it with the git command line). It is the pinned rev plus our changes, and is not sent to storytold/craft-libs.
- Our change there: the dock's `column_bars` option. Off, an expanded docked column shows no bar, so KaeKrub's side panels start with their title at the top, as KhianKrub's. Test in craft-libs: `docking::columns::a_column_without_its_bar_starts_its_group_at_its_top`.
- `viewer::pages_panel_thumbnail_size_controls_show_more_pages_and_keep_the_selection` takes two Smaller steps: in the taller panel one step still fits the same two pages.

## KAE.74 — A line typed with Enter keeps the paragraph's spacing

- With no paragraph spacing set, a paragraph the page did not have (a line break the edit inserted) takes the space the page's own paragraphs have above them: none where they sit one row step apart, so a line typed with Enter sits one line below, as the others do. It got half the font size more, which opened a gap above it. Both layout paths (`RowSpacing` and `paragraph_gaps`) use `inherited_gap`.
- Tests whose expectation was half the size now expect the page's spacing (`paragraph_spacing_break_tests`, `tests::growing_into_a_blank_line_keeps_the_neighbour_after_save`, `tests::resizing_a_grown_paragraph_keeps_the_neighbour`, `tests::paragraph_breaks_get_their_own_spacing`), and two cases check that a page with 4 pt between its paragraphs gives the new one 4 pt.
- Checked on เอกสาร2.pdf: a line added after the first paragraph is 21.3 pt below it, the same step as every other row.

## KAE.75 — Navigation left, Tools right, equally wide

- Settings put each panel on the side Options › Side panels names (navigation on the left unless swapped), so a layout saved by an earlier build with Tools on the left starts with navigation on the left. Test: `side_panels::a_saved_layout_with_tools_on_the_left_starts_with_navigation_on_the_left`. `side_panels::tests::saved_value_round_trips` now moves Tools to the left through the swap (Options' choice), the way that is kept.
- The navigation panel is as wide as the Tools pane; resizing one resizes the other. Test: `side_panels::navigation_and_tools_panels_stay_equal_in_width`.

## KAE.76 — Options laid out as KhianKrub's

- File › Options shows one category at a time, as KhianKrub's Options: the search field over a list of categories with icons, and beside it the category's settings in titled groups, each a heading with an accent mark over a bordered box whose rows have their label and help at the start and their control at the end, a switch for an on/off setting. The layout is `PreferencesLayout::Categories` in our craft-libs copy (branch `craft-libs-kae`, commit 78938288), with `PageSpec::icon`; tests `preferences::page::a_categories_row_has_its_switch_at_the_end_after_its_label` and `the_categories_list_picks_the_page_beside_it` there. The Preferences window keeps its cards.
- Categories, in KhianKrub's order where they match: General (User: name on new comments; When KaeKrub starts; Documents), Display (theme; Interface: size, side panels, title bar; Pages; Reading colours), Language and Region (interface language, units), Documents and view, Comment, Fill & Sign (On save; Dates), Accessibility (animation effects), Advanced (JavaScript). Reset Section resets each category's own rows.
- Tests that reached a moved row now go where it is: `ui::backstage_options_*` pick Display in the list for Side panels and look for Show at start on General; the two language-switching tests in `control` find the interface language through the window's search by its key.
- `ui.set` keys `backstage` (`new`, `open`, `info`, `export`, `options[:page]`, `none`) and `preferences` (a page id) open a File page or Preferences at a page, for automation and screenshots.
- Thai for the new group names and for strings the Options page showed in English, in `packaging/kaekrub/th-kaekrub.tsv`.

## KAE.77 — Options › Display's mode and themes apply

- File › Options applied a change only when the settings draft changed, and the mode and theme picked on Display live beside it, so neither applied. Options now applies them too.
- The light and dark themes picked there are KaeKrub's: the interface takes the one for the mode in effect (KaeKrub's own cinnabar theme until one is picked), and `config.toml` keeps them (`layout.theme_light`, `layout.theme_dark`). Test: `ui::options_display_applies_the_mode_and_theme_picked`.

## KAE.78 — One light and one dark theme

- KaeKrub has one theme for light and one for dark, as the other three KrubOffice apps. The theme picker of KAE.77, its two settings and the suite store behind it are gone; a theme saved by KAE.77 is ignored. Options › Display has one Theme row: Use system setting, Light or Dark.
- The title bar is cinnabar in both: `#c0321f` in light and `#8a2416` in dark, darker by the share KhianKrub's navy is. The File column takes the same red, and so do the tabs' numbers.
- In the dark theme the start page's secondary text uses the theme's muted text (it was egui's weak text, too faint), and the attachment and point icons take the text colour instead of a fixed near-black.
- A theme chosen from the title bar or a command reaches an open Options page, so the page's next change doesn't undo it. Appearance settings… on the theme button opens File › Options at Display (`app.preferences` with a `tab`); the Preferences window's cards always start at the top.
- Tests: `ui::options_display_switches_between_the_light_and_dark_theme` replaces KAE.77's picker test; `theme::preferences_theme_cards_and_use_system_setting_stay_in_sync` follows the Theme row, without the count of the picker's Active badges, which are gone.
- Our craft-libs copy (branch `craft-libs-kae`): a Categories page narrower than a label and its control puts the control under the label, so a narrow window cuts none off; an in-window menu bar's titles take the ink of the surface under them, so All menus reads light on the File column's red in the light theme. Tests there: `preferences::page::a_narrow_categories_page_keeps_its_controls_in_view`, `menu::bar::titles_take_the_ink_of_the_surface_under_the_bar`.

## KAE.79 — The side panels' shared width holds

- The navigation and Tools panels share one chosen width (`side_panels::PanelWidth`). A window without room for both narrows them alike, where the dock squeezed only the navigation panel, and gives the width back when it grows. A panel just opened takes the shared width instead of bringing its old one.
- Home no longer fits the Tools pane to production's tool list (about 200 points), which was saved with the layout and cut the tools' labels at the next launch. The panels go no narrower than 272 points, and a saved width under that opens at the usual 340. The list's unused width code is gone.
- Tests: `side_panels::a_launch_on_home_keeps_the_panels_width_for_the_next_one`, `side_panels::a_small_window_narrows_both_panels_alike`; both fail on KAE.78.

## KAE.80 — An empty line typed in a paragraph stays a line

- A row with no text draws nothing, so the page kept only its room and the paragraph opened again without the line. The rewrite now names such rows in an empty `/PCBlank` marker (`/B` before the next row of text, `/A` after the last), and `text_blocks` puts them back: an entry of `TextBlock::rows` with no runs and a line of `editor_text`. Other PDF readers ignore the marker and show the same page as before.
- Between rows, at the start and at the end of a paragraph; editing again moves no row, typing in the line fills it, and deleting it closes its room.
- Tests: `blank_row_tests` (edit), `editing::an_empty_line_typed_in_a_paragraph_is_there_when_it_opens_again` (ui). Checked on เอกสาร2.pdf through five saves.
- Not covered: turned and Hebrew text, which the single-style path writes.

## KAE.81 — The open paragraph: the wheel scrolls the page, and rows are set as they will be applied

- The page could not be scrolled with the pointer inside an open paragraph. The text editor binds its caret and selection, which our craft-libs copy (branch `craft-libs-kae`, 113fc3b) took for a value the wheel steps, so the focused editor held the wheel and did nothing with it. It is now marked `BINDS_VIEW`, and the wheel goes to the page.
- A changed paragraph showed left aligned, in the editor's own wraps, until it was applied. `TextEditLayout` now also returns the draft's paragraph as the page will hold it, from the rewrite Apply runs (which already ran for each change, for the extent alone). The open editor keeps it (`LineEditor::lay_out_draft`), breaks its rows there, and puts each letter on the page's own runs, Thai marks on their letters (`layout.rs` `place_runs`, `place_letters`).
- Not covered: turned paragraphs, OCR text, and a draft that can't be written or would read back as several paragraphs keep the editor's own wraps while typing, as before.
- Tests: `editing::the_wheel_over_an_open_paragraph_scrolls_the_page`, `edit_text_ui::tests::a_justified_thai_paragraph_is_set_the_same_while_typed_as_once_applied`; both fail without the change. `the_rows_of_a_file_are_set_the_same…` (ignored, `KAEKRUB_PDF=`) compares a file of one's own: on เอกสาร2.pdf, 20 changes, every row the same.

## KAE.82 — Navigation buttons, the Format text panel and the page thumbnails follow the drafts

- The navigation panel's buttons are two rows of two, the icon at the left and a short label beside it; the full names stay for screen readers.
- Text formatting is in three headed groups (Font, Paragraph, Spacing) of framed controls of one height that end at the panel's edges. The colour, list and spacing controls say what they are, the four alignments are buttons instead of a menu, and the "Format text" title is gone. Back to all tools goes across the panel, and the Edit panel scrolls where the window is short.
- Three buttons beside the thumbnails' size slider lay the pages out one under another, in facing pairs, or in facing pairs after a cover. The choice is kept (`thumbnail_pages`; `thumbnail-pages` for automation). The document view does not change with it.
- One button face (`chrome::ribbon::CARD`: white with a light edge, gold while on) for these panels, the All tools and Edit tiles and the ribbon's labelled buttons. Dropdown arrows are chevrons across the app.
- Our craft-libs copy (branch `craft-libs-kae`, 3b34e6a): `FormatText::groups`, `PageThumbnails::spread` and `size_row`, `ToggleButton::framed`, `painted` and `align`, `ThumbnailSlider::icons`. Tests there: `thumbnails::facing_pages_…`, `thumbnails::single_pages_…`, `format_text::the_grouped_panel_…`.
- Tests: `view::the_thumbnail_layout_is_picked_over_the_pages_and_survives_a_restart`, `ui::the_navigation_buttons_are_two_rows_of_two`, `editing::the_format_panels_last_row_is_not_cut`. The alignment tests press the buttons where they opened the menu.

## KAE.83 — The web page loads with KrubOffice's animation

- While the app downloads, the page shows the animation of KhianKrub, KhitKrub and PhutKrub in KaeKrub's red: two sheets fly in behind the logo and settle (`packaging/kaekrub/loading.html`, put in the page by `split_wasm.py`). The bar under the name fills with the share really downloaded, where theirs only moves. A download that fails says so in Thai. Still for those who ask for less motion.
- The alignment buttons' tooltips are in Thai.

## KAE.84 — The space at the end of a row hangs past the paragraph's edge

- A row that keeps the space it wrapped at has a box one space wider than its letters. The paragraph took its width from those boxes, so an edit set the other rows a space past the original right edge and left the last word of the rows with a space short of it. The paragraph's right edge is now its last letter's (`row_right`), and justified, right and centred rows are measured without the space they end with (`without_end_space`).
- The rows then have the room the source gave them, so fewer words move to another row when a paragraph wraps again.
- Test: `edit_text_ui::tests::the_space_at_the_end_of_a_justified_row_hangs_past_the_edge`, which fails without the change. On เอกสาร2.pdf, 20 changes: every full row ends within 0.4 points of the original edge, where two stood 3.5 and 4.3 short.

## KAE.85 — Bold and italic keep the document's own typeface

Bold or italic alone, in a selection or the whole paragraph, was sent as "Helvetica in bold", and Thai letters Helvetica lacks then fell to
Sarabun, whatever face the document used. `BlockStyle::keep_face` now says only the weight was asked for, and `own_face` gives each run its own
family's face in that style when the family is bundled (TH Sarabun New turns to TH Sarabun New Bold, and back). A font picked from the list still
replaces the text's font, and a family that is not bundled in the asked style is handled as before. Bold letters are wider, so the paragraph wraps
again from the first of them, and a justified one keeps its straight right edge.

## KAE.86 — Blank lines at the end of a paragraph push the next ones down

Enter at the end of a paragraph grew the open editor over the paragraphs under it, as an empty row draws nothing and only drawn rows were measured.
`TextBlock::blank_below` is the room of the empty rows after the last row of text, and `full_rect` the box with them. The draft's extent, the paragraphs
that make room, the boxes on screen and the reach of a press use it. The boxes of the paragraphs that make room are drawn where the text now is
(they were hidden), and empty rows deleted from the end bring the paragraph right under them back up.

## KAE.87 — Bold text beside regular keeps its face while typed

`text_editor_fonts` listed every bundled style of a family under the page's first face of it, so on a page with TH Sarabun New in Regular and Bold the
bold paragraphs had no full face and the open editor drew the letters their subset lacks (ชื่, ตั, ญ่) in Sarabun. Each source face now comes with the
bundled face of its own weight and slant.

## KAE.88 — Images can be added on the web

Add image, Replace image and an image field's Select Icon only told web users that image pickers were still to come. They now use the same file pick as
the desktop, whose answer on the web is the file's name and bytes.

## KAE.89 — Edit image panel in our design, and guides for pictures

- `crates/ui-egui/src/tools/content_ui.rs` `image_panel`: our section titles, labelled tiles (turn, flip, replace) and
  the crop's four sides as full words, two to a row. Two icons of our own (`assets/icons/tabler/own/flip-*.svg`).
- `crates/ui-egui/src/tools/edit_text_ui/guides.rs` (new): while a picture or an added text box is moved or resized it
  snaps to the page's edges and centre, the margins and their centre, and the other pictures and text boxes, with a line
  across the page, as KhianKrub does. A PDF keeps no margins: they are where the text of the page (and of the pages near
  it, for the left and right) starts and ends. Alt moves freely, so Alt no longer resizes a picture about its middle.
- Our craft-libs branch: a corner that keeps the proportions, and an edge, snap along the one line they can move on
  (`TransformBox::scale_line`), so the side nearer its guide lands on it and no line shows that was not reached; page
  snap targets lie where a pixel-aligned page is drawn.

## KAE.90 — Tools alone at start

Show at start defaults to Tools only: opening a file, also one with bookmarks or comments, leaves the navigation panel closed until it is asked for.
Settings saved as "both" under the earlier default (KAE.59) get the new one; Navigation and Tools stays a choice, saved as `navigation_and_tools`.

## KAE.91 — a set-in row starts a paragraph, and paragraphs snap while moved

- A row set in at the paragraph's own first-line indent, under a row that is not, starts a new paragraph inside the box, however full the row above it is (`break_gap` in `text_regions/grouping.rs`). It was taken for a wrap, so the editor ran it on from the row above: Backspace on its first letter worked on the wrong place, and an edit set its words past the right edge. Test: `an_indented_row_under_a_full_row_starts_a_paragraph`.
- An edited Thai paragraph that flows again sets the first row of every paragraph in it at the first-line indent, with that much less room, and the other rows at its left (`row_room` and `wrap_styled_rows` in `text_regions/styled.rs`); rows took the left of the source row with the same number before.
- A paragraph moved by its frame snaps as a picture does (KAE.89) and lands there: to the page's edges and centre, the margins, and the other paragraphs, pictures and text boxes, with KhianKrub's magenta line across the page while it is held. Alt moves freely. Test: `editing::a_moved_paragraph_snaps_to_the_picture_beside_it`.
- The older `ordinary_paragraph_drag*` tests move a paragraph by an exact offset, so their drags hold Alt; their checks are unchanged.

## KAE.92 — a grid over the pages, and snapping to it

- View ▸ Grid (`view.grid`) draws faint blue lines over each page every 10 mm from its top left corner as it is shown (`canvas/grid.rs`); when they would stand closer than 6 screen points, every second line is drawn instead. View ▸ Snap to grid (`view.snap_grid`) adds the same lines to what a picture, an added text box or a moved paragraph snaps to (KAE.89, KAE.91), shown or not; Alt still moves freely. Both are on the View ribbon tab after Rulers (Tabler `grid-3x3` and `magnet` icons), under View ▸ Show/Hide, and kept between launches.
- File ▸ Options ▸ Display ▸ Pages: Grid spacing (mm), 1 to 100, default 10 (`grid_spacing_mm`).
- The engine's command list gains the two commands. Tests: `canvas::grid::tests::the_lines_stand_every_step_inside_the_page`, `editing::a_moved_picture_snaps_to_the_grid_and_the_grid_shows`, `editing::a_moved_paragraph_snaps_to_the_grid`.

## KAE.93 — the six tests that failed pass again

- `ui::unused_title_bar_space_moves_and_*`: the ribbon's tabs follow Redo closely now (drafts 12-07), so the bar's free space the tests double-click and drag is after the last tab, up to what the bar shows next; they check it is there (more than 48 points) and still check the window maximizes and moves.
- `editing::format_panel_shows_selection_size_and_updates_after_font_applied` and `editing::selected_text_formatting_keeps_the_rest_of_the_paragraph_and_reopens` go to the row's end with End: a bare Command+Right moved the caret one step in the field the harness drives, so the selections reached into the line above. Their checks are unchanged.
- `editing::opening_a_paragraph_leaves_the_page_as_it_is` leaves out half a letter each side of the click, worked out from the font and the zoom, for the caret: at the zoom the drafts open at, a Courier letter is 37 points across, and a click on the middle of a space puts the caret on its left, 19 points away, past the 14 left out before. Nothing else on the page changed.
- `platform::open_worker::tests::file_open_converts_an_office_document_on_the_worker`: its Word file gains the package's relationships (`_rels/.rels`), without which LibreOffice can't load it at all; with LibreOffice installed the test failed on the file, not the app. It now converts and opens.

## KAE.94 (FONTLIST.1) — the Thai fonts in Format text's font list

- Format text's font list offers the Thai families KaeKrub bundles, first, on the web and desktop: TH Sarabun New, TH SarabunPSK, Sarabun, Noto Sans Thai and Lomaputta (`pdfcraft_fonts::embedding::THAI_DOCUMENT_FAMILIES`; `document_families` lists those the build has with an embeddable Regular face), then Helvetica, Times and Courier. Picking one embeds the family's whole face into the page as a Type0 font, as Load font… does with a file (`use_bundled_font`), in the text's weight and slant (`family_face`), so Thai shapes with its tone marks and edits again in it. On desktop the bundled Thai choice (`builtin:thai`) leaves the page's font group, as the Thai group has Sarabun.
- Bold and italic of added text in a bundled family's face take that family's bold or italic face (`restyled_face`), and are no longer greyed out for it. A paragraph already takes its own family's faces for them (KAE.5).
- Fonts are shown by their family ("TH Sarabun New", not `THSarabunNew`): the bundled family a PDF font matches, else the family its embedded program's name table gives, else its name without the subset tag (`friendly_name`, `display_name`). The paragraph's own font is the list's first entry, "Original font (TH Sarabun New)" (Thai: ฟอนต์เดิม (…)), which picks it back after another; the field shows the font's family when it is one of the list's, else that entry, instead of a dash. With the Thai families above them, the standard three are past the rows the desktop picker shows, so `editing::format_panel_shows_selection_size_and_updates_after_font_applied` types "Times" to bring its row up, and `edit::format_text_font_picker_applies_document_font_to_added_text` looks for "Inter", the name Inter-Regular's row now has.
- Load font… takes fonts licensed under the GPL with the font exception (TLWG's, TH Sarabun New, Lomaputta), under the DIP & SIPA font licence (TH SarabunPSK and SIPA's other fonts), and fonts that declare the OFL only by its URL (Google Fonts' static faces); the GPL without the exception is still refused, as are Adobe's and the CJK families. A bundled face needs no declaration of its own (`register_text_font`).
- `packaging/kaekrub/inputs.sh` bundles Noto Sans Thai Regular and Bold as static faces from Google Fonts in place of craft-fonts' variable face, which can't be embedded in a PDF.
- Tests: `embedding::tests::{the_font_list_offers_the_bundled_thai_families_in_order, a_font_is_shown_by_its_family_name, thai_font_licences_are_accepted}`, `a_bundled_thai_family_picked_from_the_font_list_writes_thai_and_edits_again` (edit), `format_text_ui::tests::{the_font_list_has_the_thai_families_first, fonts_are_shown_by_their_family_names, a_thai_family_picked_for_added_text_is_embedded_and_bold_takes_its_bold_face}`, `edit_text_ui::tests::a_thai_family_picked_from_the_font_list_becomes_the_paragraphs_font`.

## KAEABOUT — About like the other KrubOffice apps, with every material and licence

Chanon approved the draft on 2026-12-16 (kaekrub-checks/about-src/kaekrub-about-draft.png).
- `ui-egui/src/dialogs/about.rs`: Help ▸ About is now the dialog KhianKrub, KhitKrub and PhutKrub share
  (`krub-icons/src/about.rs`, ported to egui 0.37 on the dialog host): 640-point modal, title row with ×, the ก logo,
  "แก้ครับ · KaeKrub", version, one-line description, a segmented control with Tabler icons (About, Contributors,
  AI models, Licences) and Close in cinnabar. Replaces craft's `HostedAbout`. No ArtCraft community links or marks.
- KaeKrub's own version, 0.1.0 (`dialogs::about::VERSION`), with the short commit `ui-egui/build.rs` records
  (`KAEKRUB_BUILD`); PdfCraft's `build_info` version (0.23.1) stays the engine's and shows as "Based on PdfCraft 0.23.1".
- Licences tab (`dialogs/about/materials.rs`): fonts (11), icons and artwork (4), data and models (5), program
  libraries (third-party Rust packages the web and desktop programs link, key rows, a summary by licence and the full
  list with versions and licences), the full texts of 13 licences (`dialogs/about/licences/`), and the NOTICE line.
- `cargo xtask about-crates` writes the library list from `cargo metadata` (pdfcraft-web on wasm32, pdfcraft on
  Windows, macOS and Linux; normal dependencies only) into `dialogs/about/crates.txt`, and every other Cargo.lock
  package into `crates-other.txt`; a test fails when the two stop covering Cargo.lock exactly.
- Tabler icons `info-circle`, `user`, `robot`, `file-text` added (ATTRIBUTION.toml). NOTICE names Lomaputta,
  Sarabun, TH Sarabun New, TH SarabunPSK and Tabler as KaeKrub additions; ATTRIBUTION.toml lists the four Thai fonts
  as craft-fonts build inputs, and `xtask assets` accepts GPL-2+ with the font exception and the DIP & SIPA licence
  for build-input fonts only (`KAEKRUB_FONT_LICENCES`).
- Thai strings in `packaging/kaekrub/th-kaekrub.tsv`.
- `ui-egui/tests/it/links.rs` `about_dialog_has_contributors_and_models_tabs` checks the new dialog: Contributors shows
  the "Adapted for Thai" and "Original project" rows and the PdfCraft contributors by display name (no `@login`),
  AI models shows the model table, Licences lists the materials, and each tab puts the others' tables away. It
  still looked for craft's `HostedAbout` (`@echelon`, Table / Display name / Models buttons).

## KAE.95 (BOXWIDTH.1) — a paragraph keeps the width its box is dragged to

- Dragging a paragraph's side in Edit text rewrapped it to the new width, but nothing kept that width: the box was found again from where the text sits, so it shrank back around the text, and a short centred title only moved over (it was centred in the wider box). Now a paragraph keeps the box it was dragged to, as a text box does. The rewrite writes it in the page as an empty `/PCBox << /L … /R … >> BDC EMC` marker (user space) before the paragraph's first line, beside KaeKrub's `/PCBlank`; other readers skip empty marked content. Read back, it is the paragraph's `TextBlock::frame` when it still holds the text (a box the text has left, or one that isn't a box, is not taken), and `full_rect` is as wide as it, so the box on screen, its handles and the open editor are.
- A later rewrite that asks for no width lays the text out in that box, moved with the paragraph (`rewrite_block_from`), so typing wraps inside it, its height grows, and a centred paragraph stays centred in it; one that asks for a width (the next drag) makes that its box. Both rewrite paths write it (`push_box_marker`). The draft layout of an open paragraph is as wide as the box.
- While a side is dragged, the paragraph is shown rewrapped to the width it would take, in its own faces over a cover of its box (`rewrap_preview`), not only an empty outline. It is laid out as changed text (`rewrapped`), or an unchanged paragraph would keep the page's rows where they are and a centred title would show off centre until the release. The drag measures from the box, not the text.
- The open editor is drawn from its box's left, so the rows of a paragraph whose box reaches left of its text (a centred title dragged wider) are placed from there (`editor_galley`, `place_on_source_words` take that origin, not the text's left): its draft rows had run out of the box's left side while it was typed in. After a rewrite with the editor still open (`refresh_source`), it keeps the box.
- `a_shaped_run_is_one_text_object_with_each_glyph_where_shaping_put_it` looks past the `/PCBox` marker for the shaped run's, and `editing::a_quick_flick_on_either_edge_rewraps_the_paragraph` grabs each edge where the box is (`full_rect`), which after a drag outward is past the text.
- Tests: `a_dragged_width_is_kept_in_the_file_and_later_edits_wrap_inside_it`, `a_paragraph_dragged_narrower_or_by_its_left_side_rewraps_in_that_box`, `a_box_marker_that_does_not_hold_the_text_is_not_the_paragraphs` (edit), `edit_text_ui::tests::a_side_dragged_out_keeps_its_box_and_the_next_drag_starts_from_it`, `edit_text_ui::tests::a_paragraph_in_a_box_wider_than_its_text_is_drawn_where_its_text_is`.

## KAE.96 (GLASS.1) — the liquid glass look of KhianKrub, KhitKrub and PhutKrub

Chanon approved the draft on 2026-12-23.
- The title bar and the ribbon are one light sheet of glass (`chrome::glass`, `krub-glass`) over the document: numbered tabs with the active one solid cinnabar, the ribbon's groups as white capsules, the command search in a capsule of its own. Help, theme and settings left the bar; they are in the File menu.
- The Navigation and Tools panels float over the document (`panels/floating.rs`): 280 points wide, 8 from the window's edges, corners of 16, with the document's blur behind them. The dock's workspace still holds which are open, their side and width, but draws only the document. The page is centred in the room between them (`PageView::clear`) and runs beneath them when it is wider. Their page-side edge resizes both, by a drag or the arrow keys.
- In a window too narrow for both panels and a page, the Navigation panel closes by itself and comes back with the room; one the user opens there stays.
- Options › General › Transparency (`glass_opacity`, 0–100, also in the automation settings) says how much of the page shows through, with a snap at the middle. The web build, which has no WebGPU texture to blur, tints instead.
- Each ribbon tab brings its own tools panel: Pages opens Organize pages, Comment the comments, Protect redaction, Tools OCR; the others All tools. A panel the user closed stays closed, except under Edit and Forms & sign, whose panel is where they work.
- Inside the panels: folding sections, pills two to a line, joined strips, a solid red pill for the main action (`panels/pills.rs`). Comments has the tabs List and Tools; Organize pages ends with Close and Save pages, which the page grid's bar shows only while the panel is closed.
- Page thumbnails start two to a line.
- Tools a group only plans are named in a note under its pills.
- The craft-libs fork gains `PageView::clear`, `SurfaceKind::Clear`, `overlay::on_own_layer`, colour wells that follow the theme's `shape.wells`, check boxes that stay square under a round theme, and tile selection in `accent.border`. The wheel over a layer above a canvas stays off it, `PageBody.clear` says which part of the view no panel covers (floating task bars stand in it), and a reveal survives a zoom in the same pass.

## KAE.97 (FILEPANEL.4) — File is a menu, the settings and every dialog float

Chanon chose this for the four KrubOffice apps on 2026-12-24 (draft v2), after trying it in KhianKrub. The menu, the settings' tiles and the windows' frame are krub-ui's (`krub_icons::file_menu`, `file_windows`, `krub_glass`), the same code in every app.
- The page that covered the window (`chrome/backstage.rs`) is gone. The File button drops a menu (`chrome/file.rs`): new, open and recent, save, export, print, protect, the document's information, all menus, settings, About, close.
- Settings open in a floating window beside the document: a tile for each category, back and forward, a search. The document stays in reach, and each change applies at once. Information is a small window of its own. Escape or ✕ closes either.
- The start page with no document stays as the KrubOffice drafts draw it: a PDF editor starts from a file, so it opens no blank one.
- Every dialog lies on the same sheet of glass as the settings (`chrome::glass::begin`, craft's `set_dialog_sheet`), and the blur is taken after the dialogs are drawn.
- The craft-libs fork (branch `claude/craft-libs-file-panel`) gains a bare layout of the preferences page, settings rows that stay on one line down to 480 points, and `set_dialog_sheet`.
- Tests that used the page now go through the menu and the floating settings; new ones check that File drops a menu, that the settings float beside the document, that the wheel over them leaves the page alone, and that every category has an icon.
- All menus draws the old menu bar's rows as File's own (`file.rs`, `menu_rows`): the library's rows opened their submenus in the library's menus, which closed File's as a click outside it. While File's menu is open, Delete and typing leave the document alone.
- About lies on the same glass (`krub_icons::dialog_window::modal`), and Escape closes it: the app's keys took it before.

## KAE.OCR — Thai text recognition (OpenThai)

- New engine `openthai` (`crates/ocr/src/thai/`): iApp's OpenThai2.2-OCR-Text v2.2.1 models (Apache-2.0; PP-OCRv6-tiny detector, Thai CTC line recognisers, the ๕/๙ judge) run on rten, natively and in the browser. A Rust port of iApp's runtime, checked against it on three Thai documents (98.6–99.9% agreement, `docs/thai-ocr-spike.md`).
- Scan and OCR panel (`08-ocr`) and the OCR dialog: Language ไทย+อังกฤษ (default) / ไทย / อังกฤษ. Thai and English or Thai read with OpenThai, English with ocrs. The line "reads English letters for now" is gone. Word boxes come from the recogniser's character positions, so the searchable text layer is written as before.
- Models: `cargo xtask models` fetches `models/openthai/` (with iApp's NOTICE and the Apache-2.0 text beside each file) by SHA-256 from ATTRIBUTION.toml, so every desktop package ships them; `packaging/kaekrub/web.sh` builds the web site with `models/` (the preview had none, so web OCR answered with index.html). The web app says so clearly when a host sends a web page or a file with the wrong SHA-256.
- Automation and the CLI accept `engine=openthai` and `language=th` / `th+en`.

## KAE.98 (MACMENU.1) — Pages, Comments and Tools are menus of their own

- The macOS menu bar had them two levels down (Edit ▸ Pages, View ▸ Tools). They are now **Pages**, **Comments** (markup, drawing, stamps, the comment
  list) and **Tools** (text recognition, redaction, forms, measuring, comparing, accessibility and the other tool groups).
- Edit gains Edit text & images, and **Add content**: text, picture, link, header and footer, watermark, Bates numbering, background.
- Help reports a problem or suggests an idea to KrubOffice.
- In Thai the first menu names the app แก้ครับ, as the rest of the app does.
- macOS puts its own window commands (Fill, Center, Move & Resize) in the Window menu.
- It is the one definition in `crates/ui-egui/src/menus.rs`, so File ▸ All menus on the other platforms lists the same menus. The ribbon is unchanged.

## KAE.99 — Thai line-breaking, End key, and Thai OCR tone marks & English spacing

- Thai word-wrap (`crates/edit/src/linebreak.rs`): never split a reduced `-ัว` syllable (`<consonant> + <tone mark> + ว` followed by a coda consonant, e.g. `ก๊วยเตี๋ยว` no longer breaks as `ก๊ว|ยเตี๋ยว`).
- Text editor End key (`crates/ui-egui/src/tools/edit_text_ui.rs`): on the last row without a trailing newline, `line_edge` always reaches the true end of the paragraph text even if shaped glyph count differs from character count.
- Thai OCR (`crates/ocr/src/thai/words.rs`, `marks.rs`): split adjacent ASCII/Latin words when a clear visual space gap is present even if CTC omitted the space token, preserve a word gap above PDF text extraction's `WORD_GAP` threshold so English words don't glue together, and try a gentle upward headroom pass on Thai lines to recover clipped upper tone marks when base letters match.
