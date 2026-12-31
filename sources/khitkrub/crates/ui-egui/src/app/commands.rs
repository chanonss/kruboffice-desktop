use super::{
    INTERFACE_SCALE_MAX, INTERFACE_SCALE_MIN, Json, Notice, NoticeKind, SheetApp, UiRequest, backstage, clamp_interface_scale, clean_error, dialogs,
    formula_locale, i18n, json, now_ms, printing,
};

impl SheetApp {
    /// Runs an engine command (or a UI command) and handles UI requests it makes.
    pub fn run(&mut self, id: &str, params: Json) -> Result<Json, String> {
        let r = self.run_command(id, params);
        // Page setup, preview and printing turn on Normal view's page breaks for the workbook.
        let page_setup = id.starts_with("pageLayout.") && !id.starts_with("pageLayout.theme") && id != "pageLayout.background";
        if r.is_ok()
            && (page_setup || matches!(id, "file.print" | "file.printPreview" | "file.exportPdf"))
            && let Some(d) = self.session.active()
        {
            self.grid.page_breaks_on.insert(d.uid);
        }
        // This copy leaves the system clipboard alone: note what it holds, so Paste can tell
        // that GridCraft's copy is newer while that text is still there.
        if matches!(id, "edit.copy" | "edit.cut") && r.is_ok() {
            self.clipboard_text_at_copy = self.system_clipboard_text();
            self.cut_text = if id == "edit.cut" { self.clipboard_text_at_copy.clone() } else { None };
        }
        r
    }

    pub(super) fn run_command(&mut self, id: &str, params: Json) -> Result<Json, String> {
        // While a text draft is open, Bold and its kin format the selected characters.
        if params.get("range").is_none()
            && let Some(part) = crate::editor::CharToggle::for_command(id)
            && self.format_draft_chars(part)
        {
            return Ok(Json::Object(Default::default()));
        }
        // Font Color likewise colours the selected characters of a text draft.
        if id == "home.fontColor"
            && params.get("range").is_none()
            && let Some(color) = draft_color(&params)
            && self.color_draft_chars(color)
        {
            return Ok(Json::Object(Default::default()));
        }
        let switches_window = id.starts_with("window.")
            || matches!(id, "view.newWindow" | "view.hideWindow" | "view.unhideWindow")
            || (id == "view.switchWindows" && ["window", "doc"].iter().any(|k| params.get(*k).is_some_and(|d| !d.is_null())));
        if id.starts_with("file.") || switches_window {
            self.settle_drafts()?;
        }
        // The desktop finds the Thai faces a PDF embeds the first time one is made.
        if matches!(id, "file.exportPdf" | "file.print" | "file.printPreview") {
            crate::theme::prepare_pdf_faces();
            // And the installed fonts the workbooks use, so a cell in Tahoma prints in Tahoma.
            crate::theme::register_pdf_families(&self.used_fonts());
        }
        if matches!(id, "file.save" | "file.saveAs" | "file.saveBytes") {
            self.store_view_state();
        }
        // Web: Save (File › Save, Ctrl+S, the title bar) of a workbook opened from Google Drive
        // replaces that Drive file instead of downloading.
        if id == "file.save" && params.get("path").is_none_or(Json::is_null) && self.drive_file_name().is_some() {
            return self.save_to_drive();
        }
        if let Some(refused) = dialogs::refuse_sheet_change(self, id) {
            return Err(refused);
        }
        if matches!(
            id,
            "sheet.activate"
                | "sheet.next"
                | "sheet.previous"
                | "sheet.move"
                | "sheet.hide"
                | "sheet.unhide"
                | "home.insertSheet"
                | "home.deleteSheet"
                | "edit.undo"
                | "edit.redo"
                | "object.delete"
                | "object.move"
        ) {
            self.commit_text_box_edit()?;
        }
        if let Some(r) = self.run_shape_font_command(id, &params) {
            return r;
        }
        if let Some(r) = self.run_ui_command(id, &params) {
            return r;
        }
        // The macro editor's unsaved draft is part of its workbook: closing the workbook asks
        // about it first, and goes on once the editor has closed. A close asked while it is
        // asking waits for the answer, or is refused when it asks for a different close.
        if matches!(id, "file.close" | "window.close")
            && let Some(r) = crate::macro_editor::ask_before_closing(self, id, &params)
        {
            return r;
        }
        let before = self.session.active_window();
        let zoom_from = matches!(id, "view.zoom" | "view.zoom100" | "view.zoomToSelection").then(|| crate::grid::Trace::key(self));
        let r = crate::sheet_group::run(self, id, params);
        if let Some(from) = zoom_from {
            crate::grid::Trace::keep_through_zoom(self, from);
        }
        if id.starts_with("file.") && self.session.active_window() != before {
            // File › New or Open from a window of File: the window it was in goes back to its sheet.
            self.backstage = None;
        }
        // Requests the command made (a dialog, a draft) belong to the window it left active.
        self.follow_active_window();
        self.after_engine();
        if id == "formulas.autoSum"
            && let Some(ed) = self.editor.as_mut()
            && ed.text.starts_with('=')
            && ed.text.ends_with("()")
        {
            ed.caret = ed.text.chars().count().saturating_sub(1);
            ed.anchor = ed.caret;
            ed.sync_caret = true;
        }
        if id == "view.arrangeAll"
            && self.native_windows
            && let Ok(r) = &r
        {
            let arrange = r.get("arrange").and_then(Json::as_str).unwrap_or("tiled").to_string();
            let windows = r.get("windows").and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_u64).collect()).unwrap_or_default();
            self.arrange_windows = Some((arrange, windows));
        }
        // The new chart is selected, as after inserting any object, so Delete removes it, not its data.
        if id == "insert.chart"
            && let Ok(r) = &r
            && let Some(chart) = r.get("chart").and_then(Json::as_u64).and_then(|id| u32::try_from(id).ok())
        {
            self.selected_object = Some(gridcraft_engine::model::ObjRef::new(gridcraft_engine::model::ObjKind::Chart, chart));
        }
        if id == "file.exportPdf"
            && let Ok(r) = &r
        {
            self.deliver_pdf(r);
        }
        // The scan stopped at its cell allowance: say that some cells were not checked.
        if id == "data.circleInvalid"
            && let Ok(r) = &r
            && r.get("truncated").and_then(Json::as_bool) == Some(true)
        {
            let scan = "The scan stopped after 100,000 cell visits; some validated cells were not checked for invalid data.";
            // An open-time warning that is still shown keeps its text and action; the scan note joins it.
            match self.notice.as_mut() {
                Some(n) => {
                    n.text = format!("{} {scan}", n.text);
                    n.kind = NoticeKind::Warning;
                }
                None => self.notice = Some(Notice { text: scan.into(), kind: NoticeKind::Warning, action: None }),
            }
        }
        r
    }

    pub fn run_or_alert(&mut self, id: &str, params: Json) {
        // A menu/shortcut opens the settings first; the Print page's button submits explicitly.
        if id == "file.print" {
            if self.services.print_native.is_some() {
                self.open_backstage(backstage::Page::Print);
                return;
            }
            return self.print_now(params);
        }
        // Menu-style Export as PDF with no file named: ask where to save, like Save As does.
        // Programmatic callers use `run` and keep getting the PDF bytes back.
        if id == "file.exportPdf" && self.services.pick_save.is_some() && params.get("path").and_then(Json::as_str).is_none_or(str::is_empty) {
            return self.export_pdf_with_picker(params);
        }
        // Recommended Charts with no chart type named (ribbon button, keytip, command search) asks
        // which chart to insert; programmatic callers of `run` still get the first recommendation.
        if id == "insert.recommendedCharts" && params.get("type").is_none() {
            return self.open_dialog("recommendedCharts", json!({}));
        }
        // Switch Windows with no window named (key tip, command search) opens the View tab's
        // list to choose from; programmatic callers of `run` get the list back.
        if id == "view.switchWindows" && ["window", "doc"].iter().all(|k| params.get(*k).is_none_or(Json::is_null)) {
            self.ui.ribbon_tab = "View".into();
            self.ui.ribbon_collapsed = false;
            self.open_switch_windows = true;
            return;
        }
        // Delete Sheet (ribbon, key tip, command search) with several tabs chosen and no sheet named
        // asks first, for all of them (owner, 2026-11-30).
        if id == "home.deleteSheet" && ["sheet", "sheets"].iter().all(|k| params.get(*k).is_none()) && crate::sheet_group::grouped(self).len() >= 2 {
            return crate::sheet_group::open_delete(self);
        }
        match self.run(id, params) {
            // A refused cell draft already shows its own message (with the rule's title).
            Err(e) if self.message.as_ref().is_some_and(|(_, m)| *m == e) => {}
            Err(e) => self.alert(e),
            Ok(_) => {}
        }
    }

    /// Shows a command error: a toast for an unavailable command, else a message box.
    pub(super) fn alert(&mut self, e: String) {
        // Shown in the window the user ends up in, also after a command that switched windows.
        self.follow_active_window();
        // A change a locked object refused shows on the object (its badge and a note), not in a
        // message box (owner, 2026-11-23).
        if krub_icons::object_lock::is_lock_error(&e) {
            krub_icons::object_lock::ask();
            return;
        }
        if e.contains("is not available right now") {
            self.toast = Some((e, now_ms()));
        } else {
            self.message = Some(("KhitKrub".into(), clean_error(&e)));
        }
    }

    /// UI-only commands (dialogs, view toggles that aren't saved in the file).
    fn run_ui_command(&mut self, id: &str, p: &Json) -> Option<Result<Json, String>> {
        let r = match id {
            "ui.window.minimize" => {
                self.viewport_commands.push(egui::ViewportCommand::Minimized(true));
                Ok(Json::Null)
            }
            "ui.window.maximize" => {
                let on = p.get("on").and_then(Json::as_bool).unwrap_or(true);
                self.viewport_commands.push(egui::ViewportCommand::Maximized(on));
                Ok(Json::Null)
            }
            "ui.window.close" => {
                self.viewport_commands.push(egui::ViewportCommand::Close);
                Ok(Json::Null)
            }
            "ui.window.beginResize" => {
                let Some(direction) = p.get("direction").and_then(Json::as_str).and_then(crate::parse_resize_direction) else {
                    return Some(Err("direction must be north, south, east, west, northeast, northwest, southeast, or southwest".into()));
                };
                self.viewport_commands.push(egui::ViewportCommand::BeginResize(direction));
                Ok(Json::Null)
            }
            "app.checkForUpdates" | "help.checkForUpdates" => {
                self.check_for_updates();
                Ok(Json::Null)
            }
            "ui.printSettings" => printing::settings(&mut self.printing, p, self.services.printers.as_ref()),
            "ui.printSubmit" => self.submit_print(p.clone()),
            "ui.ribbonTab" => {
                self.ui.ribbon_tab = p.get("tab").and_then(Json::as_str).unwrap_or("Home").to_string();
                Ok(Json::Null)
            }
            "ui.ribbonStyle" => {
                if let Some(v) = p.get("value").and_then(Json::as_str) {
                    match crate::theme::RibbonStyle::from_code(v) {
                        Some(style) => self.ui.ribbon_style = style,
                        None => return Some(Err(format!("unknown ribbon style {v:?}; use navy-bubbles, full-glass or classic-glass"))),
                    }
                }
                Ok(json!({"style": self.ui.ribbon_style.code()}))
            }
            "view.collapseRibbon" => {
                self.ui.ribbon_collapsed = !self.ui.ribbon_collapsed;
                Ok(Json::Null)
            }
            "view.expandFormulaBar" => {
                // `lines` is where a drag of the bar's bottom edge left it: one line collapses it,
                // more expands it to that height, which expanding returns to afterwards.
                if let Some(lines) = p.get("lines").and_then(Json::as_u64) {
                    let lines = usize::try_from(lines).unwrap_or(usize::MAX).clamp(1, crate::formula_bar::MAX_DRAG_LINES);
                    self.ui.formula_bar_expanded = lines > 1;
                    if lines > 1 {
                        self.ui.formula_bar_lines = lines;
                    }
                    Ok(json!({"on": self.ui.formula_bar_expanded, "lines": self.ui.formula_bar_lines}))
                } else {
                    self.ui.formula_bar_expanded = p.get("on").and_then(Json::as_bool).unwrap_or(!self.ui.formula_bar_expanded);
                    Ok(json!({"on": self.ui.formula_bar_expanded}))
                }
            }
            "view.darkMode" => {
                let current = if self.ui.system_theme { self.effective_dark } else { self.ui.dark };
                self.ui.dark = p.get("on").and_then(Json::as_bool).unwrap_or(!current);
                self.ui.system_theme = false;
                Ok(json!({"on": self.ui.dark}))
            }
            "view.theme" => {
                match p.get("mode").and_then(Json::as_str) {
                    Some("system") => self.ui.system_theme = true,
                    Some(mode @ ("light" | "dark")) => {
                        self.ui.dark = mode == "dark";
                        self.ui.system_theme = false;
                    }
                    _ => return Some(Err("theme mode must be system, light, or dark".into())),
                }
                Ok(json!({"mode": self.ui.theme_mode()}))
            }
            "view.animations" => {
                self.ui.animations = p.get("on").and_then(Json::as_bool).unwrap_or(!self.ui.animations);
                Ok(json!({"on": self.ui.animations}))
            }
            "view.glassOpacity" => {
                let Some(v) = p.get("value").and_then(Json::as_f64).filter(|v| v.is_finite()) else {
                    return Some(Err("value must be a number from 0 (clear) to 1 (solid)".into()));
                };
                self.ui.glass_opacity = v.clamp(0.0, 1.0) as f32;
                Ok(json!({"value": self.ui.glass_opacity}))
            }
            "options.autoComplete" => {
                self.ui.autocomplete = p.get("on").and_then(Json::as_bool).unwrap_or(!self.ui.autocomplete);
                Ok(json!({"on": self.ui.autocomplete}))
            }
            "options.saveFolder" => {
                // `{"folder": "/path"}` or `{"folder": "auto"}` (the folder last used).
                let folder = match p.get("folder").and_then(Json::as_str).map(str::trim) {
                    None => return Some(Err("missing `folder` (a folder path, or \"auto\")".into())),
                    Some(f) if f.is_empty() || f.eq_ignore_ascii_case("auto") => None,
                    Some(f) => match check_folder(f) {
                        Ok(f) => Some(f),
                        Err(e) => return Some(Err(e)),
                    },
                };
                self.ui.save_folder = folder;
                Ok(json!({"folder": self.ui.save_folder}))
            }
            "options.highlightActiveRow" => {
                self.ui.highlight_active_row = p.get("on").and_then(Json::as_bool).unwrap_or(!self.ui.highlight_active_row);
                Ok(json!({"on": self.ui.highlight_active_row}))
            }
            "view.interfaceScale" => {
                // `{"percent": 125}` or `{"percent": "auto"}`; out-of-range values are clamped.
                let percent = match p.get("percent") {
                    Some(Json::String(s)) if s.eq_ignore_ascii_case("auto") => Some(100),
                    Some(v) => v.as_f64().and_then(clamp_interface_scale),
                    None => None,
                };
                match percent {
                    Some(v) => {
                        // `"confirm": true` (File › Options, SIZEGUARD.1): the new size is on
                        // trial until the user keeps it, and goes back after 15 seconds.
                        if p.get("confirm").and_then(Json::as_bool) == Some(true) && v != self.ui.interface_scale {
                            let now = self.frame_time;
                            self.size_trial = Some(krub_icons::ui_size::Pending::start(self.size_trial, self.ui.interface_scale, now));
                        }
                        self.ui.interface_scale = v;
                        Ok(json!({"percent": v}))
                    }
                    None => Err(format!("missing `percent` ({INTERFACE_SCALE_MIN}–{INTERFACE_SCALE_MAX}, or \"auto\")")),
                }
            }
            "app.language.set" => {
                // `{"language": "ja"}`; `code` is accepted as an alias.
                let code = p.get("language").or_else(|| p.get("code")).and_then(Json::as_str).unwrap_or("");
                match i18n::Language::parse(code) {
                    Some(l) => {
                        self.ui.language = l;
                        Ok(json!({"language": l}))
                    }
                    None => Err(format!("unknown language {code:?} (use one of {})", i18n::Language::code_list(", "))),
                }
            }
            "app.language.english" => {
                self.ui.language = i18n::Language::En;
                Ok(json!({"language": i18n::Language::En}))
            }
            "app.language.japanese" => {
                self.ui.language = i18n::Language::Ja;
                Ok(json!({"language": i18n::Language::Ja}))
            }
            "ui.backstage" => {
                // `{"page": "info"}` opens File › Info; no page or "home" drops the File menu, and
                // `{"page": "close"}` closes the window.
                match p.get("page").and_then(Json::as_str).map(str::trim) {
                    Some("close" | "none" | "") => self.backstage = None,
                    Some(id) => match backstage::Page::parse(id) {
                        Some(page) => self.open_backstage(page),
                        None => {
                            return Some(Err(format!(
                                "unknown File page {id:?} (use home, new, open, info, saveAs, print, export, options or close)"
                            )));
                        }
                    },
                    None => self.open_backstage(backstage::Page::Home),
                }
                // `{"page": "options", "pane": "formulas"}` opens an Options category.
                if let (Some(pane), Some(bs)) = (p.get("pane").and_then(Json::as_str), self.backstage.as_mut()) {
                    bs.options_pane = pane.trim().to_string();
                }
                Ok(json!({"page": self.backstage.as_ref().map(|b| b.page.id()), "menu": self.file.menu_open()}))
            }
            "ui.dialog" => {
                let name = p.get("name").and_then(Json::as_str).unwrap_or("");
                self.open_dialog(name, p.clone());
                Ok(json!({"dialog": self.dialog.as_ref().map(|d| d.name())}))
            }
            "ui.pythonMode" => {
                // `{"on": true}` starts Python mode on the active cell (or switches the edit in
                // progress to it), `{"on": false}` leaves it; without `on` it switches. A start
                // that is refused (a locked cell, a cell inside a spill, hidden code) is an error
                // with the reason, not `{"on": false}`.
                let on = self.editor.as_ref().is_some_and(|e| e.python);
                let want = p.get("on").and_then(Json::as_bool).unwrap_or(!on);
                if want != on {
                    self.toggle_python_mode();
                    if want && !self.editor.as_ref().is_some_and(|e| e.python) {
                        return Some(Err(self.python_mode_refused()));
                    }
                }
                Ok(json!({"on": self.editor.as_ref().is_some_and(|e| e.python)}))
            }
            "ui.message.dismiss" => {
                self.message = None;
                Ok(Json::Null)
            }
            "ui.notice" => Ok(match &self.notice {
                Some(n) => json!({
                    "text": n.text,
                    "kind": match n.kind { NoticeKind::Warning => "warning", NoticeKind::Info => "info" },
                    "action": n.action,
                }),
                None => Json::Null,
            }),
            "ui.notice.dismiss" => {
                self.notice = None;
                Ok(Json::Null)
            }
            _ => return None,
        };
        Some(r)
    }

    /// Picks up requests commands made (dialogs, edit mode…).
    pub fn after_engine(&mut self) {
        // The requests belong to the window the command left active.
        self.follow_active_window();
        self.prune_selected_object();
        self.prune_views();
        for req in self.session.take_ui_requests() {
            match req {
                UiRequest::Dialog(name, params) => self.open_dialog(&name, params),
                UiRequest::Message(m) => {
                    let lang = self.ui.language;
                    let text = m.split("\n\n").map(|part| super::files::open_warning(lang, part)).collect::<Vec<_>>().join("\n\n");
                    self.message = Some(("KhitKrub".into(), text));
                }
                UiRequest::EditCell(text) => {
                    let text = text.map(|text| {
                        self.session
                            .active()
                            .map(|d| formula_locale::display_template(&text, self.ui.language.formula_locale(), &d.wb, d.wb.active_sheet()))
                            .unwrap_or(text)
                    });
                    self.begin_edit(text, false);
                }
                UiRequest::InsertName(name) => dialogs::insert_name(self, &name),
                UiRequest::OpenUrl(u) => {
                    if let Some(f) = &self.services.open_url {
                        f(&u);
                    }
                }
            }
        }
        self.follow_open_draft();
    }

    /// Whether the active sheet of the active document is protected (drives the Protect/Unprotect
    /// Sheet labels and actions). While a dialog with reference boxes is open, it is the dialog's
    /// own sheet: Protect Sheet ends the pick and acts on that sheet, so the label says so too.
    pub fn active_sheet_protected(&self) -> bool {
        if let Some(protected) = self.dialog.as_ref().and_then(|d| d.home_sheet_protected(self)) {
            return protected;
        }
        self.session.active().and_then(|d| d.wb.active().map(|s| s.is_protected())).unwrap_or(false)
    }

    pub fn open_dialog(&mut self, name: &str, params: Json) {
        if let Err(e) = self.commit_text_box_edit() {
            self.message = Some(("Text Box".into(), clean_error(&e)));
            return;
        }
        // A protection action taken while a reference box picks on another sheet is for the
        // dialog's sheet: the pick ends, showing that sheet again, before the action is chosen.
        if matches!(name, "protectSheet" | "unprotectSheet")
            && let Some(mut d) = self.dialog.take()
        {
            let error =
                if d.home_sheet_deleted(self) { Some(dialogs::SHEET_DELETED.into()) } else { d.end_pick(self).err().map(|e| clean_error(&e)) };
            if let Some(error) = error {
                self.message = Some((d.title.clone(), error));
                self.dialog = Some(d);
                return;
            }
            self.dialog = Some(d);
        }
        // Every Protect Sheet entry point (ribbon menus, keytips, tab menu) becomes Unprotect Sheet
        // on a protected sheet. A sheet without a password is unprotected straight away.
        let name = if name == "protectSheet" && self.active_sheet_protected() { "unprotectSheet" } else { name };
        if name == "unprotectSheet"
            && self
                .session
                .active()
                .and_then(|d| d.wb.active())
                .and_then(|s| s.protection.as_ref())
                .is_some_and(|p| p.password.is_none() && p.legacy_password_hash.is_none())
        {
            self.run_or_alert("review.unprotectSheet", json!({}));
            return;
        }
        match name {
            "open" => {
                if let Some(start) = &self.services.open_async {
                    start();
                } else if let Some(pick) = &self.services.pick_open
                    && let Some(path) = pick()
                {
                    self.open_path(&path);
                }
            }
            "saveAs" => {
                let suggested = self.session.active().map(|d| d.display_title()).unwrap_or_else(|| "Book1".into());
                if let Some(pick) = &self.services.pick_save {
                    if let Some(path) = pick(&self.save_suggestion(&suggested)) {
                        let path = if std::path::Path::new(&path).extension().is_none() { format!("{path}.xlsx") } else { path };
                        self.run_or_alert("file.save", json!({"path": path}));
                    }
                } else if self.services.download.is_some()
                    && let Ok(r) = self.run("file.saveBytes", json!({"format": "xlsx"}))
                    && let Some(dl) = &self.services.download
                    && let Some(b) = r.get("base64").and_then(Json::as_str).and_then(gridcraft_engine::io::base64_decode)
                {
                    let name = r.get("name").and_then(Json::as_str).unwrap_or("Book.xlsx").to_string();
                    dl(&name, &b);
                }
            }
            // File › Settings… (`file.options`) and File's other pages.
            "options" => self.open_backstage(backstage::Page::Options),
            "backstage" => {
                let page = params.get("page").and_then(Json::as_str).and_then(backstage::Page::parse).unwrap_or(backstage::Page::Home);
                self.open_backstage(page);
            }
            // The macro step editor stays until it closes itself (its draft, overlays and debug
            // run go with it), so another dialog can't replace it.
            _ if self.dialog.as_ref().is_some_and(|d| d.name == "macroEditor") => {
                self.message = Some((
                    "Macro".into(),
                    "Close the macro step editor first: it keeps its window until it closes itself, so its steps and debug run are not lost.".into(),
                ));
            }
            other => {
                // A dialog replaced while one of its reference boxes picks (a ribbon command
                // opening another dialog) first puts the sheet and selection from before picking
                // back, as closing it does.
                if let Some(mut old) = self.dialog.take() {
                    // The draft was committed above, so the sheet can be shown again.
                    let _ = old.end_pick(self);
                }
                self.dialog = dialogs::Dialog::open(self, other, params);
            }
        }
    }

    /// Opens `page` of File in its window over the sheet (`Home`: the File menu), committing a cell
    /// still being edited first (File actions work on the whole workbook). A draft that can't be
    /// committed keeps the sheet.
    pub fn open_backstage(&mut self, page: backstage::Page) {
        if !self.chrome.file_tab || !self.commit_edit(0, 0, false, false) {
            return;
        }
        self.file.opens(page == backstage::Page::Home);
        match &mut self.backstage {
            _ if page == backstage::Page::Home => {}
            Some(b) => b.go(page),
            None => self.backstage = Some(backstage::Backstage::new(page)),
        }
    }
}

/// The colour of a `home.fontColor` call: `#RRGGBB`, `auto`, or `{theme, tint}`.
fn draft_color(params: &Json) -> Option<gridcraft_engine::model::Color> {
    use gridcraft_engine::model::Color;
    match params.get("color")? {
        Json::String(s) if ["auto", "automatic", "none"].iter().any(|a| s.eq_ignore_ascii_case(a)) => Some(Color::Auto),
        Json::String(s) => Color::from_hex(s),
        Json::Object(o) => {
            let theme = u8::try_from(o.get("theme")?.as_u64()?).ok()?.min(11);
            let tint = o.get("tint").and_then(Json::as_f64).unwrap_or(0.0);
            Some(Color::Theme(theme, (tint.clamp(-1.0, 1.0) * 1000.0) as i16))
        }
        _ => None,
    }
}

/// A folder setting's path: an existing folder, given in full or starting with `~/` (SAVEDIR.2).
fn check_folder(f: &str) -> Result<String, String> {
    if f.chars().count() > 4096 || f.chars().any(char::is_control) {
        return Err("`folder` isn't a folder path".into());
    }
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(std::path::PathBuf::from);
    let path = match (f.strip_prefix("~/"), home) {
        (Some(rest), Some(h)) => h.join(rest),
        _ => std::path::PathBuf::from(f),
    };
    if !path.is_absolute() {
        return Err(format!("{f:?} isn't a full path"));
    }
    if !path.is_dir() {
        return Err(format!("no folder at {}", path.display()));
    }
    Ok(path.to_string_lossy().into_owned())
}
