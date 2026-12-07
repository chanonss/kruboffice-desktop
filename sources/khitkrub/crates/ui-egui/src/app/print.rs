use super::{Json, SheetApp, json, now_ms, printing};

impl SheetApp {
    /// Web: `file.exportPdf` without a path returns the PDF as base64; hand it to the browser as a download.
    pub(super) fn deliver_pdf(&self, result: &Json) {
        if result.get("path").is_some() {
            return;
        }
        if let Some(dl) = &self.services.download
            && let Some(b) = result.get("base64").and_then(Json::as_str).and_then(gridcraft_engine::io::base64_decode)
        {
            let title = self.session.active().map(|d| d.display_title()).unwrap_or_else(|| "Book1".into());
            dl(&std::path::Path::new(&title).with_extension("pdf").to_string_lossy(), &b);
        }
    }

    /// Asks for a `.pdf` path with the save picker, then re-runs `file.exportPdf` with it. Other
    /// params (range, sheets, fitToPage) are kept. A cancelled picker does nothing.
    pub(crate) fn export_pdf_with_picker(&mut self, mut params: Json) {
        if !self.commit_edit(0, 0, false, false) {
            return;
        }
        let title = self.session.active().map(|d| d.display_title()).unwrap_or_else(|| "Book1".into());
        let stem = std::path::Path::new(&title).file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Book1").to_string();
        let Some(pick) = &self.services.pick_save else { return };
        let Some(path) = pick(&self.save_suggestion(&format!("{stem}.pdf"))) else { return };
        // The picker may suggest a workbook extension; the export writes a PDF.
        let path = std::path::Path::new(&path).with_extension("pdf").to_string_lossy().into_owned();
        match &mut params {
            Json::Object(map) => {
                map.insert("path".into(), Json::String(path));
            }
            other => *other = json!({"path": path}),
        }
        if let Err(e) = self.run("file.exportPdf", params) {
            self.alert(e);
        }
    }

    /// The name to offer the save picker: inside the workbook's own folder once it has been saved,
    /// so the system dialog opens there instead of wherever it last saved (a user's report on
    /// macOS), or in the folder chosen for new files. A bare name otherwise; the desktop host then
    /// opens the folder last used.
    pub(crate) fn save_suggestion(&self, name: &str) -> String {
        let own = self
            .session
            .active()
            .and_then(|d| d.path.as_deref())
            .and_then(|p| std::path::Path::new(p).parent())
            .filter(|d| !d.as_os_str().is_empty());
        // Else the folder chosen for new files in File ▸ Options ▸ Save (SAVEDIR.2).
        let chosen = self.ui.save_folder.as_deref().map(std::path::Path::new).filter(|d| d.is_dir());
        let dir = own.or(chosen);
        match dir {
            Some(dir) if std::path::Path::new(name).is_relative() => dir.join(name).to_string_lossy().into_owned(),
            _ => name.to_string(),
        }
    }

    /// Save as Picture (owner, 2026-11-20): picture `id`'s own bytes, named "Picture" in the
    /// interface's language: a download on the web, the save picker's path on the desktop.
    pub(crate) fn save_picture(&mut self, id: u32) {
        let Some((name, bytes)) = gridcraft_engine::cmd::insert::objects::picture_file(&self.session, id) else { return };
        let ext = name.rsplit_once('.').map_or("png", |(_, e)| e).to_string();
        let name = format!("{}.{ext}", self.ui.language.tr("Picture"));
        if let Some(download) = &self.services.download {
            download(&name, &bytes);
            return;
        }
        let Some(pick) = &self.services.pick_save else { return };
        let Some(path) = pick(&self.save_suggestion(&name)) else { return };
        if let Err(e) = self.run("picture.save", json!({"id": id, "path": path})) {
            self.alert(e);
        }
    }

    /// Builds the selected sheets' print-ready PDF and hands it to the desktop worker or the
    /// browser. Rendering errors use the usual alert; asynchronous spooler errors stay visible
    /// on the Print page. The engine command still returns PDF bytes without submitting.
    pub fn print_now(&mut self, params: Json) {
        if let Err(error) = self.submit_print(params) {
            self.alert(error);
        }
    }

    pub(super) fn submit_print(&mut self, params: Json) -> Result<Json, String> {
        if self.services.print_native.is_some() && !self.printing.ready() {
            return Err("Select an available printer in File > Print before submitting.".into());
        }
        let pdf = self.run("file.print", params)?;
        let encoded = pdf.get("base64").and_then(Json::as_str).ok_or("The print command did not produce a PDF.")?;
        let bytes = gridcraft_engine::io::base64_decode(encoded).ok_or("Couldn't decode the generated PDF.")?;
        let len = bytes.len();
        if let Some(submit) = &self.services.print_native {
            self.printing.begin(submit(bytes, self.printing.settings.clone())).map_err(|_| "A print job is already being submitted.".to_owned())?;
            self.print_feedback_seen = None;
        } else if let Some(print) = &self.services.print {
            print(&bytes);
        } else {
            return Err("Printing is unavailable here; export a PDF instead.".into());
        }
        Ok(json!({"printing": true, "bytes": len, "pending": self.services.print_native.is_some()}))
    }

    /// Terminal feedback also reaches the normal window when printing starts through control.
    /// Polls printing feedback. Called once per frame from [`Self::logic`]; the direct calls in
    /// `tests/native_print.rs` deliberately bypass the lifecycle to test this helper alone.
    pub fn poll_printing(&mut self, ctx: &egui::Context) {
        self.printing.poll(ctx);
        if self.printing.message == self.print_feedback_seen {
            return;
        }
        self.print_feedback_seen = self.printing.message.clone();
        let Some(message @ (printing::Feedback::Submitted(_) | printing::Feedback::Failed(_) | printing::Feedback::WorkerStopped)) =
            self.printing.message.clone()
        else {
            return;
        };
        let text = printing::feedback(&message, self.ui.language, |label| self.ui.language.tr(label).to_owned());
        if matches!(message, printing::Feedback::Submitted(_)) {
            self.toast = Some((text, now_ms()));
        } else {
            self.alert(text);
        }
    }
}
