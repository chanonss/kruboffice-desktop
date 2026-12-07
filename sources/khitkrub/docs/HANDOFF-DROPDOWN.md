# Handoff: KhitKrub standalone Dropdown (DROP.1-3), 2026-12-03

Owner (Chanon) approved the draft (`dropdown/dropdown-draft.png`, "ทำเลย" 09:37Z) and said work continues on another Claude account.

**Code:** repo `chanonss/khitkrub-web-source`, branch `claude/dropdown` (from `my-changes` 30021f1d). PR #46 merged into `my-changes` 2026-12-03; on beta.
State: engine tests written and passing; fmt, clippy -D warnings, wasm check pass (see HANDOFF.md entry). Not yet looked at in the running app (no GPU in the cloud): check on preview.

## What is done (in the WIP commit)
- Model (`model/src/features.rs`): `Validation.list: ListOptions {no_repeat, unique, depends: Option<ListDepends{parent, table, match_col, show_col, header, clear_on_change}>}` (serde default).
- Engine (`engine/src/cmd/data/validation.rs`):
  - new command `data.dropdown` {range, items[] | source | depends{parent, table, matchColumn, showColumn, header, clearOnChange}, noRepeat, unique, strict, clear}; no source params → opens dialog "dropdown". Catalog row added.
  - `list_info()` (items/total/used) used by `list_items()`: dependent rows matched case-insensitively (unsorted table OK), unique dedupe, no-repeat removes values in the rule's other cells (scan cap 100k).
  - `check_validation`: no-repeat duplicate gets message "This entry is already chosen in another cell of the list."
  - `clear_stale_dependents()` called from `cell.set` (edit/cell.rs): clears child cells that no longer fit when the parent changes; chains up to 8 levels.
  - `data.validation` keeps a rule's dropdown options when re-saved as a list (drops `depends` if formula1 changed).
  - dependent `parent` moves with copy/paste/remove like f1.
  - `dropdown_settings()`, `table_columns()` helpers for the dialog.
  - Excel fallback: dependent rule's formula1 = `OFFSET(INDEX(show,MATCH(parent,match,0)),0,0,MAX(1,COUNTIF(match,parent)),1)` (works in Excel when the table is grouped); typed items → quoted literal list (no commas, ≤255 chars).
- xlsx: options saved in worksheet `extLst` ext uri `{6F1C2A57-3B0E-4D2B-9A8E-4B5A2C0D7E11}`, ns `https://kruboffice.app/ns/khitkrub/2026`, `<kk:dropdowns><kk:dropdown sqref=… noRepeat unique parent table matchCol showCol header clearOnChange/>`; reader matches by sqref to the list rule (`sheet_read.rs::read_dropdowns`).
- UI: Data tab big button "Drop-\ndown" (Icon::Dropdown, new drawings in krub-icons sheet.rs + line/sheet.rs + ui-egui icons/content.rs) with Insert/Edit/Remove; right-click "Insert Dropdown…"; dialog `dropdown` (dialogs/data.rs `dropdown_dialog/defaults/params/form`) with RefEdit boxes (range, source, parent, table), 3 source modes (typed / cells / dependent), header checkbox + column combos, options; list picker shows "เหลือ x จาก y" for no-repeat and a hint when a dependent list is empty. Thai strings in i18n/th.rs EXTRA.

## Still to do
1. Look at it on `preview.khitkrub.pages.dev`: dialog layout and size, popup with the note row, ribbon fit, keytip for `data.dropdown`. Compare with `dropdown/dropdown-draft.png`.
2. Owner tests; merge only with his go, then beta. README screenshots with the release (drafts first).
