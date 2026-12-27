use super::{Json, Notice, NoticeKind, OpenWindow, SheetApp, clean_error, json};

/// A `file.open` warning in the interface language. The ones about a text file's dates are
/// translated; a guessed order also says where to choose it. Others stay as the engine wrote them.
pub(super) fn open_warning(lang: crate::i18n::Language, warning: &str) -> String {
    use gridcraft_engine::{DATES_KEPT_AS_TEXT, DATES_READ_DAY_FIRST, DATES_READ_MONTH_FIRST};
    for (template, guessed) in [(DATES_READ_DAY_FIRST, true), (DATES_READ_MONTH_FIRST, true), (DATES_KEPT_AS_TEXT, false)] {
        if let Some(values) = crate::i18n::unfill(template, warning) {
            let text = lang.tr_fill(template, &values);
            return if guessed { format!("{text}  {}", lang.tr("Choose the order in File › Options › General.")) } else { text };
        }
    }
    warning.to_string()
}

impl SheetApp {
    /// Open a workbook, or show its window when it is open already, here (`file.open` switches to
    /// it) or in another running copy of the app (SAMEFILE.1): two copies of one file mixed
    /// people's edits up, and the last one saved replaced the other's.
    pub fn open_path(&mut self, path: &str) {
        let here = self.session.documents().iter().any(|d| d.path.as_deref() == Some(path));
        if !here && self.services.show_open_file.as_ref().is_some_and(|show| show(path)) {
            self.backstage = None;
            return;
        }
        match self.run("file.open", json!({"path": path})) {
            Ok(r) => {
                self.after_open(Some(path), &r);
                self.note_text_encoding(json!({"path": path}), &r);
            }
            // A password-protected workbook: ask for the password; the dialog opens it.
            Err(e) if e.contains(gridcraft_engine::io::PASSWORD_REQUIRED) => self.open_dialog("openPassword", json!({"path": path})),
            Err(e) => self.message = Some(("KhitKrub".into(), clean_error(&e))),
        }
        self.after_engine();
    }

    /// Another copy of the app was asked to open `path`, which this one has: bring its window forward.
    pub fn show_requested(&mut self, path: &str) {
        self.open_path(path);
        self.bring_forward = true;
    }

    /// File › Home and Open: take one workbook off the Recent list (its ✕ or right-click › Remove
    /// from list). The file itself is untouched.
    pub fn forget_recent(&mut self, path: &str) {
        self.ui.recent.retain(|p| p != path);
    }

    /// File › Home and Open › Clear all: empty the Recent list; no file is touched.
    pub fn clear_recent(&mut self) {
        self.ui.recent.clear();
    }

    /// What follows a successful `file.open`: the workbook shows (not the Backstage), the Recent
    /// list (for a file on disk) and the open warnings notice. Shared by File › Open, the
    /// password dialog and the control channel.
    pub fn after_open(&mut self, path: Option<&str>, r: &Json) {
        self.backstage = None;
        if let Some(path) = path {
            self.ui.recent.retain(|p| p != path);
            self.ui.recent.insert(0, path.to_string());
            self.ui.recent.truncate(20);
        }
        self.show_open_warnings(r);
        #[cfg(not(target_arch = "wasm32"))]
        if self.session.recovery_dir.is_some() && self.session.active().is_some_and(|d| !d.recovery_allowed) {
            let text = self.ui.language.tr("Password-protected workbooks are not saved for recovery.");
            if let Some(notice) = self.notice.as_mut() {
                notice.text.push_str("  ");
                notice.text.push_str(text);
            } else {
                self.notice = Some(Notice { text: text.to_string(), kind: NoticeKind::Warning, action: None });
            }
        }
    }

    /// Turns the `warnings` a `file.open` result carries into an info-bar notice, choosing the
    /// most important one (a preserved VBA project outranks, say, a skipped optional part).
    /// Kept deliberately generic: any open-time warning can reach the user this way.
    pub fn show_open_warnings(&mut self, r: &Json) {
        // The opened workbook's window shows them, however it was opened (a script may have run
        // `file.open` on the session directly).
        self.follow_active_window();
        let Some(list) = r.get("warnings").and_then(Json::as_array) else {
            self.notice = None;
            return;
        };
        let msgs: Vec<&str> = list.iter().filter_map(Json::as_str).collect();
        if msgs.is_empty() {
            // A clean open clears any notice left over from the previous document.
            self.notice = None;
            return;
        }
        let vba: Vec<&str> = msgs.iter().copied().filter(|m| m.to_lowercase().contains("macro") || m.contains("VBA")).collect();
        if !vba.is_empty() {
            // The reader says "dropped" when the VBA project was missing or unreadable; never promise to keep it then.
            let dropped = vba.iter().any(|m| m.contains("dropped"));
            let text = if dropped {
                "This workbook's VBA macros could not be loaded and were dropped, so they will not be in the saved file. Keep the original file."
            } else {
                "This workbook contains VBA macros. KhitKrub keeps them when you save as .xlsm, but does not run them."
            };
            self.notice = Some(Notice { text: text.into(), kind: NoticeKind::Warning, action: Some(("What this means".into(), "macros".into())) });
        } else {
            let first = open_warning(self.ui.language, msgs[0]);
            let text = if msgs.len() == 1 {
                first
            } else {
                self.ui.language.tr_fill(
                    "{count} items in this file were handled differently. First: {first}",
                    &[("count", &msgs.len().to_string()), ("first", &first)],
                )
            };
            self.notice = Some(Notice { text, kind: NoticeKind::Info, action: None });
        }
    }

    /// After a CSV/TSV/TXT opened in a legacy code page (`file.open`'s `encoding`): the info bar
    /// says which one and offers Change Encoding…, which opens the file again in another one
    /// (`textEncoding` dialog). `source` is what `file.open` read the file from.
    pub fn note_text_encoding(&mut self, source: Json, r: &Json) {
        let Some(encoding) = r.get("encoding").and_then(Json::as_str) else {
            self.reopen_text = None;
            return;
        };
        let Some(uid) = self.session.active().map(|d| d.uid) else { return };
        let mut source = source;
        source["encoding"] = json!(encoding);
        self.reopen_text = Some((source, uid));
        let lang = self.ui.language;
        let name = match encoding {
            "windows-874" => lang.tr("Thai (Windows-874, TIS-620)"),
            _ => lang.tr("Western (Windows-1252)"),
        };
        let text = lang.tr_fill(
            "This file isn't Unicode (UTF-8): it was read as {encoding}. If the letters look wrong, change the encoding.",
            &[("encoding", name)],
        );
        let action = Some((lang.tr("Change Encoding…").to_string(), "textEncoding".to_string()));
        match self.notice.as_mut() {
            Some(n) if n.action.is_none() => {
                n.text = format!("{text}  {}", n.text);
                n.action = action;
            }
            Some(_) => {}
            None => self.notice = Some(Notice { text, kind: NoticeKind::Info, action }),
        }
    }

    /// After Change Encoding… opened the file again (`textEncoding` dialog): the copy read in the
    /// old encoding goes, unless it was edited since, and the info bar speaks for the new one.
    pub(crate) fn after_reopen_text(&mut self, values: &serde_json::Map<String, Json>, r: &Json) {
        if let Some((_, old)) = self.reopen_text.take()
            && let Some(i) = self.session.document_index(old)
            && self.session.documents().get(i).is_some_and(|doc| !doc.is_dirty())
        {
            self.session.close_document(i);
        }
        self.show_open_warnings(r);
        let mut source = Json::Object(values.clone());
        if let Some(m) = source.as_object_mut() {
            m.remove("encoding");
        }
        self.note_text_encoding(source, r);
    }

    /// The open windows in order, for the Switch Windows lists.
    pub fn open_windows(&self) -> Vec<OpenWindow> {
        let active = self.session.active_window();
        self.session
            .windows()
            .iter()
            .filter_map(|w| {
                let d = self.session.documents().iter().find(|d| d.uid == w.doc_uid)?;
                let title = self.session.window_title(w.id)?;
                Some(OpenWindow { window: w.id, doc: d.uid, title, dirty: d.is_dirty(), active: active == Some(w.id) })
            })
            .collect()
    }

    /// Opens files that arrived asynchronously (web file picker, dropped files).
    pub(super) fn poll_async_opens(&mut self) {
        let arrived: Vec<(String, Vec<u8>)> = self
            .services
            .inbox
            .as_ref()
            .map(|i| std::mem::take(&mut *i.lock().unwrap_or_else(std::sync::PoisonError::into_inner)))
            .unwrap_or_default();
        for (name, bytes) in arrived {
            self.open_bytes(&name, &bytes);
        }
    }

    /// Opens a file read in the browser (picked, dropped, or from Google Drive) and shows it.
    /// Returns the workbook's [`gridcraft_engine::DocState::uid`] when it opened at once (not
    /// after a password prompt).
    pub fn open_bytes(&mut self, name: &str, bytes: &[u8]) -> Option<u64> {
        let b64 = gridcraft_engine::io::base64_encode(bytes);
        let opened = match self.run("file.open", json!({"name": name, "base64": &b64})) {
            // A file picked from File › Open (web) arrives here: show it, not the Backstage.
            Ok(r) => {
                self.backstage = None;
                self.leave_web_start_screen();
                self.show_open_warnings(&r);
                self.note_text_encoding(json!({"name": name, "base64": &b64}), &r);
                self.session.active().map(|d| d.uid)
            }
            Err(e) if e.contains(gridcraft_engine::io::PASSWORD_REQUIRED) => {
                self.backstage = None;
                self.open_dialog("openPassword", json!({"name": name, "base64": b64}));
                None
            }
            Err(e) => {
                self.message = Some(("KhitKrub".into(), clean_error(&e)));
                None
            }
        };
        self.after_engine();
        opened
    }

    /// AutoSave: save workbooks that have a file shortly after they change. This decision lives in
    /// `logic` so a hidden or logic-only frame still saves; the monotonic timestamp check keeps a
    /// forced hidden UI pass from saving the same change twice.
    pub(super) fn autosave(&mut self, ctx: &egui::Context) {
        let dirty_xlsx = self.session.active().is_some_and(|d| d.is_dirty() && d.path.as_deref().is_some_and(|p| p.ends_with(".xlsx")));
        let now = crate::monotonic_ms();
        let autosave_due =
            self.ui.autosave && self.editor.is_none() && self.text_box_editor.is_none() && now - self.grid.last_autosave > 2000.0 && dirty_xlsx;
        if autosave_due {
            self.grid.last_autosave = now;
            self.store_view_state();
            let _ = self.session.run("file.save", json!({}));
        } else if self.ui.autosave && dirty_xlsx {
            // Keep checking even when no input arrives while the window is hidden.
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }
    }

    /// Flip AutoSave (title-bar switch / Options ▸ Save). Persisted with the other UI
    /// preferences, so it stays as the user left it across restarts (#1901).
    pub fn toggle_autosave(&mut self) {
        self.ui.autosave = !self.ui.autosave;
    }
}
