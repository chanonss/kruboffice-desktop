//! Several sheet tabs chosen together: edits, formatting, structure and page-setup changes made on
//! the active sheet mirror to every sheet in the group in one undo step, and the tabs can also be
//! deleted or renamed together (owner, 2026-11-30, draft approved).
//!
//! ⌘/Ctrl-click a tab adds it to the group or takes it out, Shift-click takes the run of tabs from
//! the active sheet to the clicked one, and the tab menu's Select All Sheets takes them all. A plain
//! click goes back to one sheet. The group is kept by sheet name for the workbook it was made in, and
//! always holds the active sheet: moving to a sheet outside it ends it.
//!
//! Deleting and renaming a group each go through two steps: the first shows what will happen (the
//! sheets, the formulas that will show #REF!, the new names), the second asks once more, with the
//! safe button focused. Each runs as one command, so one Undo brings everything back.

use egui::{Color32, RichText, Ui, vec2};
use gridcraft_engine::model::{Visibility, Workbook};
use serde_json::{Value as Json, json};

use crate::SheetApp;
use crate::dialogs::Dialog;
use crate::theme::{self, Tokens};

/// Workbook indices of the grouped sheets, in tab order; empty unless two or more visible sheets,
/// the active one among them, are chosen.
pub fn grouped(app: &SheetApp) -> Vec<usize> {
    let Some(d) = app.session.active() else { return Vec::new() };
    let Some((uid, names)) = &app.grid.sheet_group else { return Vec::new() };
    if *uid != d.uid {
        return Vec::new();
    }
    let v: Vec<usize> =
        d.wb.sheets.iter().enumerate().filter(|(_, s)| s.visibility == Visibility::Visible && names.contains(&s.name)).map(|(i, _)| i).collect();
    if v.len() < 2 || !v.contains(&d.wb.active_sheet()) { Vec::new() } else { v }
}

/// Makes `sheets` the group (fewer than two ends it).
fn set(app: &mut SheetApp, sheets: &[usize]) {
    let Some(d) = app.session.active() else { return };
    let names: Vec<String> = sheets.iter().filter_map(|&i| d.wb.sheet(i).map(|s| s.name.clone())).collect();
    app.grid.sheet_group = if names.len() < 2 { None } else { Some((d.uid, names)) };
}

/// Back to the active sheet alone.
pub fn clear(app: &mut SheetApp) {
    app.grid.sheet_group = None;
}

fn active(app: &SheetApp) -> Option<usize> {
    app.session.active().map(|d| d.wb.active_sheet())
}

/// ⌘/Ctrl-click on tab `i`: adds it to the group, or takes it out. Taking out the active sheet
/// makes the first sheet left in the group active.
pub fn toggle(app: &mut SheetApp, i: usize) {
    let Some(a) = active(app) else { return };
    let mut g = grouped(app);
    if g.is_empty() {
        g.push(a);
    }
    if g.contains(&i) {
        g.retain(|&x| x != i);
        if i == a
            && let Some(&next) = g.first()
        {
            app.run_or_alert("sheet.activate", json!({"sheet": next}));
        }
    } else {
        g.push(i);
        g.sort_unstable();
    }
    set(app, &g);
}

/// Shift-click on tab `i`: the visible sheets from the active one to `i`.
pub fn extend(app: &mut SheetApp, i: usize) {
    let Some(d) = app.session.active() else { return };
    let a = d.wb.active_sheet();
    let (lo, hi) = (a.min(i), a.max(i));
    let g: Vec<usize> = (lo..=hi).filter(|&k| d.wb.sheet(k).is_some_and(|s| s.visibility == Visibility::Visible)).collect();
    set(app, &g);
}

/// The tab menu's Select All Sheets: every visible sheet.
pub fn select_all(app: &mut SheetApp) {
    let Some(d) = app.session.active() else { return };
    let g: Vec<usize> = d.wb.sheets.iter().enumerate().filter(|(_, s)| s.visibility == Visibility::Visible).map(|(i, _)| i).collect();
    set(app, &g);
}

/// Whether `id` with `params` is a sheet-scoped edit, format, structure or page-setup command that
/// should mirror to every sheet in the active tab group.
fn mirrors_to_group(id: &str, params: &Json) -> bool {
    if params.get("sheet").is_some_and(|v| !v.is_null()) {
        return false;
    }
    // Any explicit cross-sheet reference ("Sheet2!A1") targets that single sheet only.
    if ["range", "cell", "at", "rows", "cols", "source", "target", "apply", "to"]
        .iter()
        .any(|k| params.get(*k).and_then(Json::as_str).is_some_and(|s| s.contains('!')))
    {
        return false;
    }
    if id == "edit.formatPainter" {
        return params.get("apply").is_some_and(|v| !v.is_null());
    }
    matches!(
        id,
        // Cell entry & direct range edits
        "cell.set"
            | "range.fill"
            | "range.setValues"
            | "range.move"
            // Clear, Fill, Paste
            | "edit.clearAll"
            | "edit.clearFormats"
            | "edit.clearContents"
            | "edit.clearComments"
            | "edit.clearHyperlinks"
            | "edit.fillDown"
            | "edit.fillRight"
            | "edit.fillUp"
            | "edit.fillLeft"
            | "edit.autoFill"
            | "edit.fillSeries"
            | "edit.flashFill"
            | "edit.paste"
            | "edit.pasteSpecial"
            // Font, Alignment, Number, Styles, Cells › Format
            | "home.bold"
            | "home.italic"
            | "home.underline"
            | "home.doubleUnderline"
            | "home.strikethrough"
            | "home.superscript"
            | "home.subscript"
            | "home.fontName"
            | "home.fontSize"
            | "home.increaseFontSize"
            | "home.decreaseFontSize"
            | "home.fontColor"
            | "home.fillColor"
            | "home.borders"
            | "home.formatCells"
            | "home.alignLeft"
            | "home.alignCenter"
            | "home.alignRight"
            | "home.justify"
            | "home.alignTop"
            | "home.alignMiddle"
            | "home.alignBottom"
            | "home.wrapText"
            | "home.shrinkToFit"
            | "home.increaseIndent"
            | "home.decreaseIndent"
            | "home.orientation"
            | "home.mergeCenter"
            | "home.mergeAcross"
            | "home.mergeCells"
            | "home.unmergeCells"
            | "home.numberFormat"
            | "home.accounting"
            | "home.percent"
            | "home.comma"
            | "home.increaseDecimal"
            | "home.decreaseDecimal"
            | "home.cellStyle"
            | "home.conditionalFormat"
            | "home.rowHeight"
            | "home.columnWidth"
            | "home.autofitRowHeight"
            | "home.autofitColumnWidth"
            | "home.defaultWidth"
            | "home.hideRows"
            | "home.hideColumns"
            | "home.unhideRows"
            | "home.unhideColumns"
            | "home.lockCell"
            // Row / Column / Cell structure
            | "home.insertRows"
            | "home.insertColumns"
            | "home.deleteRows"
            | "home.deleteColumns"
            | "home.insertCells"
            | "home.deleteCells"
            | "home.insertCopiedCells"
            | "sheet.moveColumns"
            // Formulas, Data validation, Page Layout, Sheet view flags
            | "formulas.autoSum"
            | "data.validation"
            | "pageLayout.orientation"
            | "pageLayout.size"
            | "pageLayout.margins"
            | "pageLayout.printArea"
            | "pageLayout.printTitles"
            | "pageLayout.scaleToFit"
            | "pageLayout.printGridlines"
            | "pageLayout.printHeadings"
            | "pageLayout.breaks"
            | "pageLayout.headerFooter"
            | "pageLayout.pageSetup"
            | "view.gridlines"
            | "view.headings"
            | "view.showZeros"
            | "view.showOutlineSymbols"
            | "view.rightToLeft"
            | "view.freezePanes"
            | "view.freezeTopRow"
            | "view.freezeFirstColumn"
            | "view.unfreezePanes"
    )
}

/// Runs `id` on the session, mirroring it across every sheet in the active tab group (if any) in
/// one atomic undo step.
pub fn run(app: &mut SheetApp, id: &str, params: Json) -> Result<Json, String> {
    let group = grouped(app);
    if group.len() < 2 || !mirrors_to_group(id, &params) {
        return app.session.run(id, params);
    }
    let Some((active_sheet, sel_before)) = app.session.active().map(|d| (d.wb.active_sheet(), d.selection.clone())) else {
        return app.session.run(id, params);
    };
    let others: Vec<usize> = group.into_iter().filter(|&i| i != active_sheet).collect();
    if others.is_empty() {
        return app.session.run(id, params);
    }
    let label = gridcraft_engine::cmd::find_command(id).map(|c| c.label).unwrap_or(id);
    let is_fp = id == "edit.formatPainter";
    let is_paste = matches!(id, "edit.paste" | "edit.pasteSpecial" | "home.insertCopiedCells");
    let fp_before = is_fp.then(|| app.session.format_painter.clone()).flatten();
    let clip_before = is_paste.then(|| app.session.clipboard.clone()).flatten();

    let result = app.session.grouped(label, |s| {
        let reqs_before = s.ui_requests.len();
        let res = s.execute(id, params.clone())?;
        // A menu-style call that only opened a dialog or an editor draft has nothing to mirror yet.
        if s.ui_requests.len() > reqs_before {
            return Ok(res);
        }
        let sel_after = s.doc()?.selection.clone();
        let fp_after = is_fp.then(|| s.format_painter.clone());
        let clip_after = is_paste.then(|| s.clipboard.clone());

        // For toggles (Bold, Italic, Wrap Text, Gridlines, …), propagate the state chosen on the
        // active sheet so every grouped sheet ends up matching it rather than flipping independently.
        let mut mirror_params = if params.is_null() { Json::Object(Default::default()) } else { params.clone() };
        if let Some(on) = res.get("on").and_then(Json::as_bool)
            && let Json::Object(map) = &mut mirror_params
            && map.get("on").is_none_or(Json::is_null)
        {
            map.insert("on".into(), Json::Bool(on));
        }

        for other in others {
            {
                let d = s.doc_mut()?;
                d.wb.set_active_sheet(other);
                d.selection = sel_before.clone();
            }
            if is_fp {
                s.format_painter = fp_before.clone();
            }
            if is_paste
                && s.clipboard.is_none()
                && let Some(mut clip) = clip_before.clone()
            {
                clip.cut = false;
                s.clipboard = Some(clip);
            }
            s.execute(id, mirror_params.clone())?;
        }

        {
            let d = s.doc_mut()?;
            d.wb.set_active_sheet(active_sheet);
            d.selection = sel_after;
        }
        if let Some(fp) = fp_after {
            s.format_painter = fp;
        }
        if let Some(clip) = clip_after {
            s.clipboard = clip;
        }
        Ok(res)
    });

    if result.is_err() {
        // `Workbook::set_active_sheet` uses interior mutability, so ensure the active tab is back
        // on the original sheet even if rollback restored a shared `Arc<Workbook>`.
        if let Some(d) = app.session.active_mut() {
            d.wb.set_active_sheet(active_sheet);
        }
        if is_fp {
            app.session.format_painter = fp_before;
        }
        if is_paste {
            app.session.clipboard = clip_before;
        }
    }
    result.map_err(|e| e.to_string())
}

/// The names of `sheets`, in order.
fn names_of(app: &SheetApp, sheets: &[usize]) -> Vec<String> {
    app.session.active().map(|d| sheets.iter().filter_map(|&i| d.wb.sheet(i).map(|s| s.name.clone())).collect()).unwrap_or_default()
}

/// Delete for the group: the first warning, or a message when no visible sheet would be left.
pub fn open_delete(app: &mut SheetApp) {
    let g = grouped(app);
    let Some(d) = app.session.active() else { return };
    let visible = d.wb.sheets.iter().filter(|s| s.visibility == Visibility::Visible).count();
    if g.len() >= visible {
        app.message = Some((
            "Can't Delete These Sheets".into(),
            "A workbook must keep at least one visible sheet. Unselect at least one sheet, or insert a new sheet first, then try again.".into(),
        ));
        return;
    }
    let refs = app.session.run("sheet.references", json!({"sheets": g})).unwrap_or(Json::Null);
    let names = names_of(app, &g);
    let mut dlg = Dialog::custom("deleteSheets", "Delete Sheets", json!({"sheets": names, "step": 1}));
    dlg.result = Some(refs);
    app.dialog = Some(dlg);
}

/// The menu of the gold "{n} sheets selected" badge: the group's commands without a right-click (on a Mac a
/// Control-click is easy to mistake for a group toggle).
pub fn group_menu(app: &mut SheetApp, ui: &mut Ui) {
    ui.set_min_width(200.0);
    let lang = app.ui.language;
    let n = grouped(app).len().to_string();
    let locked = app.session.active().is_some_and(|d| d.wb.protected_structure);
    if ui.add_enabled_ui(!locked, |ui| menu_item(ui, "delete", &lang.tr_fill("Delete {n} Sheets…", &[("n", &n)]), true)).inner.clicked() {
        open_delete(app);
        ui.close();
    }
    if ui.add_enabled_ui(!locked, |ui| menu_item(ui, "pencil", &lang.tr_fill("Rename {n} Sheets…", &[("n", &n)]), false)).inner.clicked() {
        open_rename(app);
        ui.close();
    }
    ui.separator();
    if menu_item(ui, "del_cell", lang.tr("Ungroup Sheets"), false).clicked() {
        clear(app);
        ui.close();
    }
}

/// Rename for the group: the naming page, then the confirmation.
pub fn open_rename(app: &mut SheetApp) {
    let g = grouped(app);
    if g.len() < 2 {
        return;
    }
    let names = names_of(app, &g);
    app.dialog = Some(Dialog::custom(
        "renameSheets",
        "Rename Sheets",
        json!({"sheets": names, "step": 1, "mode": "affix", "prefix": "", "suffix": "", "find": "", "replace": "", "pattern": "", "start": "1"}),
    ));
}

fn val(d: &Dialog, key: &str) -> String {
    d.values.get(key).and_then(Json::as_str).unwrap_or("").to_string()
}

fn step(d: &Dialog) -> u64 {
    d.values.get("step").and_then(Json::as_u64).unwrap_or(1)
}

fn sheets(d: &Dialog) -> Vec<String> {
    d.values.get("sheets").and_then(Json::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// "A, B and C" in the interface language.
fn join_names(lang: crate::i18n::Language, names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => lang.tr_fill("{a} and {b}", &[("a", &rest.join(", ")), ("b", last)]),
    }
}

/// The icon disc beside a step's heading: `!` on the warning or danger colour.
fn heading(ui: &mut Ui, text: &str, disc: Color32, glyph: Color32) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover());
        ui.painter().circle_filled(r.center(), 13.0, disc);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "!", theme::ui_bold(16.0), glyph);
        ui.add_space(6.0);
        ui.label(RichText::new(text).font(theme::ui_bold(16.0)));
    });
    ui.add_space(6.0);
}

/// A tinted box around a warning line.
fn note(ui: &mut Ui, fill: Color32, border: Color32, text: &str) {
    egui::Frame::new().fill(fill).stroke(egui::Stroke::new(1.0, border)).corner_radius(6.0).inner_margin(egui::Margin::symmetric(10, 6)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(text).wrap());
        },
    );
}

/// What the footer's buttons did.
#[derive(Default)]
struct Footer {
    back: bool,
    go: bool,
}

/// The shared button row: "Step k of 2" on the left; Cancel (step 1) or Back (step 2), then the
/// action, on the right. On step 2 Back has the keyboard focus, so a stray Enter changes nothing.
fn footer(ui: &mut Ui, k: u64, action: &str, action_fill: Color32, enabled: bool, focus_back: bool) -> Footer {
    let lang = crate::i18n::current(ui.ctx());
    let t = Tokens::get(ui.ctx());
    krub_icons::dialog::footer(ui);
    let mut out = Footer::default();
    let row = vec2(ui.available_width(), krub_icons::dialog::FIELD_H);
    ui.allocate_ui_with_layout(row, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.label(RichText::new(lang.tr_fill("Step {k} of 2", &[("k", &k.to_string())])).font(theme::ui_font(12.5)).color(t.text_dim));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let go = ui.add_enabled(enabled, egui::Button::new(RichText::new(action).color(t.on_accent)).fill(action_fill).min_size(vec2(72.0, 0.0)));
            out.go = go.clicked();
            let back = ui.add(egui::Button::new(lang.tr(if k == 1 { "Cancel" } else { "Back" })).min_size(vec2(72.0, 0.0)));
            if focus_back {
                back.request_focus();
            }
            out.back = back.clicked();
        });
    });
    out
}

/// Delete Sheets: the list and the #REF! warning, then the last question.
pub fn delete_dialog(app: &mut SheetApp, ui: &mut Ui, d: &mut Dialog, open: &mut bool) {
    let lang = app.ui.language;
    let t = Tokens::get(ui.ctx());
    let names = sheets(d);
    let n = names.len().to_string();
    ui.set_width(440.0);
    if step(d) == 1 {
        heading(ui, &lang.tr_fill("Delete {n} Sheets", &[("n", &n)]), t.warning, t.on_warning);
        ui.add(egui::Label::new(lang.tr("These sheets will be deleted, along with all the data, charts and pictures on them:")).wrap());
        ui.add_space(4.0);
        egui::Frame::new().stroke(egui::Stroke::new(1.0, t.separator)).corner_radius(6.0).inner_margin(egui::Margin::symmetric(10, 6)).show(
            ui,
            |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                    for name in &names {
                        ui.label(format!("•  {name}"));
                    }
                });
            },
        );
        let refs = d.result.clone().unwrap_or(Json::Null);
        let count = refs.get("count").and_then(Json::as_u64).unwrap_or(0);
        let defined = refs.get("names").and_then(Json::as_u64).unwrap_or(0);
        if count > 0 {
            ui.add_space(6.0);
            let cell = refs.get("first").and_then(Json::as_str).unwrap_or("");
            let text = lang.tr_fill(
                "{count} formulas on other sheets (such as {cell}) use data from these sheets. They will show #REF! after the delete.",
                &[("count", &count.to_string()), ("cell", cell)],
            );
            note(ui, t.notice_warn_bg, t.notice_warn_border, &text);
        }
        if defined > 0 {
            ui.add_space(6.0);
            let text = lang.tr_fill("{names} defined names that refer to these sheets will show #REF! too.", &[("names", &defined.to_string())]);
            note(ui, t.notice_warn_bg, t.notice_warn_border, &text);
        }
        let f = footer(ui, 1, lang.tr("Next"), t.accent, true, false);
        if f.back {
            *open = false;
        } else if f.go {
            d.values.insert("step".into(), json!(2));
            // Step 2 opens with Back focused, once.
            d.values.insert("focusBack".into(), json!(true));
        }
    } else {
        heading(ui, &lang.tr_fill("Confirm Deleting {n} Sheets", &[("n", &n)]), t.danger, t.on_accent);
        ui.add(egui::Label::new(lang.tr_fill("Do you really want to delete {names}?", &[("names", &join_names(lang, &names))])).wrap());
        ui.add_space(6.0);
        let undo = if ui.ctx().os() == egui::os::OperatingSystem::Mac { "⌘Z" } else { "Ctrl+Z" };
        let text = lang.tr_fill(
            "If you change your mind, press {undo} to bring all {n} sheets back right away. Once the workbook is saved and closed, they can't be recovered.",
            &[("undo", undo), ("n", &n)],
        );
        note(ui, t.danger.gamma_multiply(0.12), t.danger.gamma_multiply(0.45), &text);
        let focus = d.values.remove("focusBack").is_some();
        let f = footer(ui, 2, &lang.tr_fill("Delete {n} Sheets", &[("n", &n)]), t.danger, true, focus);
        if f.back {
            d.values.insert("step".into(), json!(1));
        } else if f.go {
            *open = false;
            let targets: Vec<Json> = names.iter().map(|s| json!(s)).collect();
            match app.run("home.deleteSheet", json!({ "sheets": targets })) {
                Ok(_) => clear(app),
                // The workbook changed meanwhile (a sheet renamed or protected): say why.
                Err(e) => app.message = Some((d.title.clone(), crate::clean_error(&e))),
            }
        }
    }
}

/// How Rename Sheets makes the new names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Text before and after the current name.
    Affix,
    /// Every match of some text replaced.
    Replace,
    /// A pattern with `{n}` for the sheet's number, counted from a start.
    Number,
}

impl Mode {
    fn of(d: &Dialog) -> Mode {
        match val(d, "mode").as_str() {
            "replace" => Mode::Replace,
            "number" => Mode::Number,
            _ => Mode::Affix,
        }
    }
}

/// The new names, in the order of `old`. `a`/`b` are prefix/suffix, find/replace, or pattern/start.
pub fn plan(old: &[String], mode: Mode, a: &str, b: &str) -> Vec<String> {
    match mode {
        Mode::Affix => old.iter().map(|n| format!("{a}{n}{b}")).collect(),
        Mode::Replace => old.iter().map(|n| if a.is_empty() { n.clone() } else { n.replace(a, b) }).collect(),
        Mode::Number => {
            let start: i64 = b.trim().parse().unwrap_or(1);
            let pattern = if a.contains("{n}") {
                a.to_string()
            } else if a.trim().is_empty() {
                "{n}".to_string()
            } else {
                format!("{a} {{n}}")
            };
            old.iter().enumerate().map(|(k, _)| pattern.replace("{n}", &start.saturating_add(k as i64).to_string())).collect()
        }
    }
}

/// Why each new name can't be used (English, for `tr`), checked as the names will be afterwards:
/// another sheet may take a name a renamed sheet gives up.
pub fn problems(wb: &Workbook, old: &[String], new: &[String]) -> Vec<Option<String>> {
    let renamed: Vec<Option<usize>> = old.iter().map(|n| wb.sheet_index(n)).collect();
    let after: Vec<String> = wb
        .sheets
        .iter()
        .enumerate()
        .map(|(i, s)| renamed.iter().position(|r| *r == Some(i)).and_then(|k| new.get(k)).map_or_else(|| s.name.clone(), |n| n.trim().to_string()))
        .collect();
    new.iter()
        .zip(&renamed)
        .map(|(name, &i)| {
            let name = name.trim();
            if let Err(e) = wb.check_sheet_name(name, i)
                && !e.contains("already taken")
            {
                return Some(e);
            }
            let same = |s: &String| s.to_lowercase() == name.to_lowercase();
            let others = after.iter().enumerate().filter(|(k, s)| Some(*k) != i && same(s)).map(|(k, _)| k).collect::<Vec<_>>();
            if others.is_empty() {
                None
            } else if others.iter().any(|k| renamed.contains(&Some(*k))) {
                Some("Two sheets in this list would get the same name.".into())
            } else {
                Some(format!("A sheet named “{name}” already exists."))
            }
        })
        .collect()
}

fn text_field(ui: &mut Ui, d: &mut Dialog, key: &str, width: f32) {
    let mut v = val(d, key);
    if ui.add(egui::TextEdit::singleline(&mut v).desired_width(width)).changed() {
        d.values.insert(key.into(), json!(v));
    }
}

/// Rename Sheets: a way to make the names with a live preview, then the confirmation.
pub fn rename_dialog(app: &mut SheetApp, ui: &mut Ui, d: &mut Dialog, open: &mut bool) {
    let lang = app.ui.language;
    let t = Tokens::get(ui.ctx());
    let old = sheets(d);
    let mode = Mode::of(d);
    let (a, b) = match mode {
        Mode::Affix => (val(d, "prefix"), val(d, "suffix")),
        Mode::Replace => (val(d, "find"), val(d, "replace")),
        Mode::Number => (val(d, "pattern"), val(d, "start")),
    };
    let new = plan(&old, mode, &a, &b);
    let issues = app.session.active().map(|doc| problems(&doc.wb, &old, &new)).unwrap_or_default();
    let changed = old.iter().zip(&new).filter(|(o, n)| *o != n.trim()).count();
    ui.set_width(460.0);
    if step(d) == 1 {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 13.0, t.accent);
            krub_icons::paint_named(ui.painter(), r.shrink(7.0), "pencil", t.on_accent, false, false);
            ui.add_space(6.0);
            ui.label(RichText::new(lang.tr_fill("Rename {n} Sheets", &[("n", &old.len().to_string())])).font(theme::ui_bold(16.0)));
        });
        ui.add_space(6.0);
        let mut m = val(d, "mode");
        let before = m.clone();
        ui.radio_value(&mut m, "affix".to_string(), lang.tr("Add text before or after the current name"));
        if mode == Mode::Affix {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.label(lang.tr("Before:"));
                text_field(ui, d, "prefix", 120.0);
                ui.label(lang.tr("After:"));
                text_field(ui, d, "suffix", 100.0);
            });
        }
        ui.radio_value(&mut m, "replace".to_string(), lang.tr("Replace text in the names"));
        if mode == Mode::Replace {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.label(lang.tr("Find:"));
                text_field(ui, d, "find", 110.0);
                ui.label(lang.tr("Replace with:"));
                text_field(ui, d, "replace", 110.0);
            });
        }
        ui.radio_value(&mut m, "number".to_string(), lang.tr("Number the sheets in order"));
        if mode == Mode::Number {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.label(lang.tr("Name:"));
                text_field(ui, d, "pattern", 150.0);
                ui.label(lang.tr("Start at:"));
                text_field(ui, d, "start", 50.0);
            });
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.label(
                    RichText::new(lang.tr("{n} is the sheet's number, for example “Quarter {n}”.")).font(theme::ui_font(12.5)).color(t.text_dim),
                );
            });
        }
        if m != before {
            d.values.insert("mode".into(), json!(m));
        }
        ui.add_space(6.0);
        egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
            egui::Grid::new("rename sheets preview").num_columns(3).spacing(vec2(12.0, 4.0)).striped(true).show(ui, |ui| {
                ui.label(RichText::new(lang.tr("Current name")).font(theme::ui_font(12.5)).color(t.text_dim));
                ui.label("");
                ui.label(RichText::new(lang.tr("New name")).font(theme::ui_font(12.5)).color(t.text_dim));
                ui.end_row();
                for ((o, n), issue) in old.iter().zip(&new).zip(&issues) {
                    ui.label(o);
                    ui.label(RichText::new("→").color(t.text_dim));
                    if issue.is_some() {
                        ui.label(RichText::new(n.trim()).color(t.danger));
                    } else {
                        ui.label(n.trim());
                    }
                    ui.end_row();
                }
            });
        });
        let reasons: Vec<&String> = issues.iter().flatten().collect();
        if let Some(first) = reasons.first() {
            ui.add_space(4.0);
            let shown = if first.starts_with("A sheet named “") {
                let name = first.trim_start_matches("A sheet named “").trim_end_matches("” already exists.");
                lang.tr_fill("A sheet named “{name}” already exists.", &[("name", name)])
            } else {
                lang.tr_error(first)
            };
            ui.label(RichText::new(shown).color(t.danger));
        } else if changed == 0 {
            ui.add_space(4.0);
            ui.label(RichText::new(lang.tr("No names change yet.")).color(t.text_dim));
        }
        let ok = reasons.is_empty() && changed > 0;
        let f = footer(ui, 1, lang.tr("Next"), t.accent, ok, false);
        if f.back {
            *open = false;
        } else if f.go && ok {
            d.values.insert("step".into(), json!(2));
            // Step 2 opens with Back focused, once.
            d.values.insert("focusBack".into(), json!(true));
        }
    } else {
        heading(ui, &lang.tr_fill("Confirm Renaming {n} Sheets", &[("n", &changed.to_string())]), t.warning, t.on_warning);
        ui.add(
            egui::Label::new(lang.tr("The sheets will be renamed as in the table on the previous page. Formulas, defined names and charts in this workbook that refer to these sheets will follow the new names automatically."))
                .wrap(),
        );
        ui.add_space(6.0);
        note(ui, t.notice_warn_bg, t.notice_warn_border, lang.tr("But other files that link to these sheets by their old names won't find them."));
        let focus = d.values.remove("focusBack").is_some();
        let f =
            footer(ui, 2, &lang.tr_fill("Rename {n} Sheets", &[("n", &changed.to_string())]), t.accent, issues.iter().all(Option::is_none), focus);
        if f.back {
            d.values.insert("step".into(), json!(1));
        } else if f.go {
            *open = false;
            let renames: Vec<Json> =
                old.iter().zip(&new).filter(|(o, n)| *o != n.trim()).map(|(o, n)| json!({"sheet": o, "name": n.trim()})).collect();
            match app.run("sheet.renameMany", json!({ "renames": renames })) {
                // The group stays, under its new names.
                Ok(_) => {
                    if let Some(doc) = app.session.active() {
                        let names: Vec<String> = new.iter().map(|n| n.trim().to_string()).collect();
                        app.grid.sheet_group = Some((doc.uid, names));
                    }
                }
                Err(e) => app.message = Some((d.title.clone(), crate::clean_error(&e))),
            }
        }
    }
}

/// A tab-menu item with its picture from the shared set; `danger` draws it in the danger colour.
pub fn menu_item(ui: &mut Ui, pic: &str, label: &str, danger: bool) -> egui::Response {
    let t = Tokens::of(ui);
    let ink = if !ui.is_enabled() {
        t.text_disabled
    } else if danger {
        t.danger
    } else {
        t.text
    };
    let atom = egui::IdSalt::new(("tab menu picture", pic));
    let text = if danger && ui.is_enabled() { RichText::new(label).color(t.danger) } else { RichText::new(label) };
    let result =
        egui::Button::new((egui::Atom::custom(atom, vec2(20.0, 18.0)), text)).frame_when_inactive(false).min_size(vec2(210.0, 22.0)).atom_ui(ui);
    if let Some(rect) = result.rect(atom) {
        krub_icons::paint_named(ui.painter(), rect.shrink(1.0), pic, ink, false, false);
    }
    result.response
}

/// Paints a picture in the icon slot of a submenu button drawn with a leading gap (Tab Color ▸).
pub fn paint_menu_picture(ui: &Ui, resp: &egui::Response, pic: &str) {
    let t = Tokens::of(ui);
    let pad = ui.spacing().button_padding.x;
    let r = egui::Rect::from_min_size(egui::pos2(resp.rect.left() + pad, resp.rect.center().y - 9.0), vec2(20.0, 18.0));
    let ink = if ui.is_enabled() { t.text } else { t.text_disabled };
    krub_icons::paint_named(ui.painter(), r.shrink(1.0), pic, ink, false, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn plans_add_replace_and_number() {
        let old = s(&["Jan", "Feb"]);
        assert_eq!(plan(&old, Mode::Affix, "2569 - ", ""), s(&["2569 - Jan", "2569 - Feb"]));
        assert_eq!(plan(&old, Mode::Replace, "an", "AN"), s(&["JAN", "Feb"]));
        assert_eq!(plan(&old, Mode::Replace, "", "x"), old);
        assert_eq!(plan(&old, Mode::Number, "Q{n}", "3"), s(&["Q3", "Q4"]));
        assert_eq!(plan(&old, Mode::Number, "Quarter", "1"), s(&["Quarter 1", "Quarter 2"]));
        assert_eq!(plan(&old, Mode::Number, "", "x"), s(&["1", "2"]));
    }

    #[test]
    fn problems_look_at_the_names_afterwards() {
        let mut wb = Workbook::default();
        for n in ["Jan", "Feb", "Apr"] {
            wb.sheets.push(std::sync::Arc::new(gridcraft_engine::model::Sheet::new(n.to_string())));
        }
        let old = s(&["Jan", "Feb"]);
        // A swap is fine.
        assert_eq!(problems(&wb, &old, &s(&["Feb", "Jan"])), vec![None, None]);
        let p = problems(&wb, &old, &s(&["Apr", "x"]));
        assert_eq!(p[0].as_deref(), Some("A sheet named “Apr” already exists."));
        assert_eq!(p[1], None);
        let p = problems(&wb, &old, &s(&["Same", "same"]));
        assert!(p.iter().all(|x| x.as_deref() == Some("Two sheets in this list would get the same name.")));
        let p = problems(&wb, &old, &s(&["a/b", ""]));
        assert!(p.iter().all(Option::is_some));
    }
}
