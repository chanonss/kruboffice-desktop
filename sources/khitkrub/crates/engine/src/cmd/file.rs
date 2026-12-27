//! File menu: new, open, save, close, export, properties, options.

use serde_json::{Value as Json, json};

use super::{CommandSpec, Result, Session, always, bad, bool_param, cmd, edit, has_doc, ok, str_param, target_sheet, u32_param};
use crate::DocState;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(noundo "file.new", "New Workbook", ["File"], Some("Cmd+N"), "{sample?: \"budget\"|\"sales\"|\"grades\"|\"thai\"}", always, new_workbook),
        cmd!(noundo "file.open", "Open…", ["File"], Some("Cmd+O"), "{path} | {name, base64}, plus {password} for a password-protected workbook and {csvAsText?: bool} to keep every csv/tsv/txt field as text, with no number or date conversion, and {encoding?: auto|utf-8|windows-874|windows-1252} for the text encoding of a csv/tsv/txt file (auto: UTF-8, else Thai Windows-874 when it reads as Thai, else Western), and {dateOrder?: system|dmy|mdy} for dates such a file leaves ambiguous (default: options.csvDateOrder); the result's `encoding` names the legacy code page used, if any (xlsx, xlsm, xls import, xlsb and ods data import, csv, tsv, txt, json)", always, open),
        cmd!(noundo "file.save", "Save", ["File"], Some("Cmd+S"), "{path?} (xlsx by default; .csv/.tsv/.json/.html/.pdf by extension)", has_doc, save),
        cmd!(noundo "file.saveAs", "Save As…", ["File"], Some("Cmd+Shift+S"), "{path} (.xlsx, .csv, .tsv, .json, .html, or .pdf: a PDF of the active sheet)", has_doc, save_as),
        #[cfg(not(target_arch = "wasm32"))]
        cmd!(query "file.recovery.list", "Recovery Copies", ["File", "Recover"], None, "{} → [{id, title, saved}]", always, recovery_list),
        #[cfg(not(target_arch = "wasm32"))]
        cmd!(noundo "file.recovery.checkpoint", "Save Recovery Copies", [], None, "{} → {written}", always, recovery_checkpoint),
        #[cfg(not(target_arch = "wasm32"))]
        cmd!(noundo "file.recovery.restore", "Restore Recovery Copy", ["File", "Recover"], None, "{id} → {index}", always, recovery_restore),
        #[cfg(not(target_arch = "wasm32"))]
        cmd!(noundo "file.recovery.discard", "Discard Recovery Copy", ["File", "Recover"], None, "{id}", always, recovery_discard),
        cmd!(query "file.saveBytes", "Encode Workbook", [], None, "{format?: xlsx|csv|tsv|json|html} → {base64}", has_doc, save_bytes),
        cmd!(noundo "file.close", "Close", ["File"], Some("Cmd+W"), "{force?: bool, document?: bool} (closes the active window, or with `document` the workbook and all its windows; the workbook closes with its last window)", has_doc, close),
        cmd!(noundo "file.exportCsv", "Export as CSV", ["File", "Export"], None, "{path, sheet?, values?: bool} → {path, bytes}: writes the cells as displayed, like Excel's Save As CSV; `values: true` writes raw values instead (full-precision numbers, ISO 8601 dates and times, TRUE/FALSE)", has_doc, |s, p| export(s, p, "csv")),
        cmd!(noundo "file.exportHtml", "Save as Web Page", ["File", "Export"], None, "{path}", has_doc, |s, p| export(s, p, "html")),
        cmd!(noundo "file.rename", "Rename Workbook", ["File"], None, "{name} (the workbook's name without its extension: a saved file is renamed in its folder; an unsaved workbook takes it for its title, its draft and its next save)", has_doc, rename),
        cmd!("file.properties", "Properties", ["File"], None, "{title?, subject?, author?, company?, keywords?, description?}", has_doc, properties),
        cmd!(
            query "file.options",
            "Options",
            ["File"],
            None,
            "{} → {calculation: {mode, iterative, maxIterations, maxChange, precisionAsDisplayed}} for the active workbook (the interface opens File › Options; change settings with their own commands, e.g. formulas.calculationOptions, view.theme, app.language.set)",
            always,
            options
        ),
        cmd!(
            noundo "options.defaultFont",
            "Default Font",
            ["File", "Options"],
            None,
            "{name?, size?: 1–409} → {name, size}: the font and size new workbooks start in (File › Options › General); left out keeps it, {} returns it. Open workbooks keep their fonts",
            always,
            default_font
        ),
        cmd!(
            noundo "options.defaultPaper",
            "Default Paper Size",
            ["File", "Options"],
            None,
            "{paper?} → {paper}: the paper size new workbooks, added sheets and opened CSV/text files start on (File › Options › General; A4 unless chosen). Left out keeps it, {} returns it. Open workbooks and files with their own page setup keep theirs",
            always,
            default_paper
        ),
        cmd!(
            noundo "options.csvDateOrder",
            "Date Order in CSV Files",
            ["File", "Options"],
            None,
            "{order?: system|dmy|mdy} → {order}: how the dates of opened CSV/text files are read when the file itself doesn't tell day from month (01/12/2026); a column with a date that reads one way (22/12/2026) settles it for the file. `system` follows the computer's short date (File › Options › General). Left out keeps it, {} returns it",
            always,
            csv_date_order
        ),
        cmd!(noundo "window.activate", "Switch Window", ["Window"], None, "{window} | {doc} | {index} (a window id, a workbook id, or the workbook's position in the list)", has_doc, activate_window),
        cmd!(noundo "window.close", "Close Window", ["Window"], None, "{window?, doc?, force?: bool} → {closed, document}: closes a window (the active one by default); its workbook closes with its last window, asking first when it has unsaved changes unless `force`", has_doc, close_window),
        cmd!(query "window.list", "Windows", ["Window"], None, "{} → [{window, doc, index, title, dirty, active, hidden}]", always, |s, _| Ok(s.window_list())),
    ]
}

fn new_workbook(s: &mut Session, p: &Json) -> Result<Json> {
    let i = match str_param(p, "sample") {
        Some(name) => {
            let wb = crate::sample::build(name).ok_or_else(|| bad("file.new", format!("unknown sample `{name}`")))?;
            let title = crate::sample::title(name);
            s.add_document(DocState::new(wb, None, title, crate::Trust::Local))
        }
        None => s.new_workbook(),
    };
    Ok(json!({"index": i, "title": s.doc()?.display_title()}))
}

fn open(s: &mut Session, p: &Json) -> Result<Json> {
    let (name, bytes) = if let Some(b) = str_param(p, "base64") {
        (str_param(p, "name").unwrap_or("Book.xlsx").to_string(), crate::io::base64_decode(b).ok_or_else(|| bad("file.open", "invalid base64"))?)
    } else if let Some(path) = str_param(p, "path") {
        // Already open? Switch to it.
        if let Some(i) = s.documents().iter().position(|d| d.path.as_deref() == Some(path)) {
            s.set_active(i);
            return Ok(json!({"index": i, "alreadyOpen": true}));
        }
        (path.to_string(), crate::io::read_file(path)?)
    } else {
        s.ui_requests.push(crate::UiRequest::Dialog("open".into(), json!({})));
        return ok();
    };
    let encrypted = gridcraft_xlsx::sniff(&bytes) == gridcraft_xlsx::Format::Encrypted;
    let encoding = match str_param(p, "encoding") {
        Some(e) => gridcraft_xlsx::TextEncoding::parse(e).ok_or_else(|| bad("file.open", format!("unknown encoding `{e}`")))?,
        None => gridcraft_xlsx::TextEncoding::Auto,
    };
    let dates = match str_param(p, "dateOrder") {
        Some(o) => crate::CsvDateOrder::parse(o).ok_or_else(|| bad("file.open", format!("unknown date order `{o}`")))?,
        None => s.prefs.csv_date_order(),
    };
    let text = crate::io::TextRead { as_text: bool_param(p, "csvAsText").unwrap_or(false), encoding, dates: s.ambiguous_dates(dates) };
    let (mut wb, warnings) = crate::io::open_bytes_with_text(&name, &bytes, str_param(p, "password"), text)?;
    let text_encoding = wb.text_encoding;
    // A text file (CSV and the like) has no page setup of its own: it starts on the default paper.
    if matches!(
        crate::io::FileKind::from_path(&name),
        Some(crate::io::FileKind::Csv | crate::io::FileKind::Tsv | crate::io::FileKind::Html | crate::io::FileKind::Sylk)
    ) {
        s.prefs.apply_default_paper(&mut wb);
    }
    wb.source_dir = str_param(p, "path").and_then(crate::io::source_dir);
    // What `CELL("filename")` reports (#1489). A workbook opened from bytes knows its name but
    // never a folder, so it reports `[name]Sheet` with none; an import reports the file it came
    // from, as Excel does, even though Save must still ask where to put the .xlsx.
    wb.source_path = match str_param(p, "path") {
        Some(path) => crate::io::source_path(path),
        None => Some(std::path::PathBuf::from(&name)),
    };
    let imported =
        matches!(crate::io::FileKind::from_path(&name), Some(crate::io::FileKind::Ods | crate::io::FileKind::Xlsb | crate::io::FileKind::Xls))
            || matches!(gridcraft_xlsx::sniff(&bytes), gridcraft_xlsx::Format::Ods | gridcraft_xlsx::Format::Xlsb | gridcraft_xlsx::Format::Xls);
    let title = if imported {
        format!("{} (imported).xlsx", std::path::Path::new(&name).file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Book"))
    } else {
        std::path::Path::new(&name).file_name().and_then(std::ffi::OsStr::to_str).unwrap_or("Book").to_string()
    };
    // An import has no save target: ordinary Save must ask for a new destination. Neither does a
    // workbook decrypted with its password, so Save never replaces the encrypted original with
    // an unprotected copy.
    let path = str_param(p, "path").filter(|_| !imported && !encrypted).map(str::to_string);
    // Replace an untouched blank Book1 like Excel does.
    if s.documents().len() == 1
        && s.active().is_some_and(|d| d.path.is_none() && !d.is_dirty() && d.undo.is_empty() && d.wb.sheets.iter().all(|sh| sh.cells.is_empty()))
    {
        s.close_document(0);
    }
    // Someone else may have made the file: its active content asks before it runs.
    let mut doc = DocState::new(wb, path, title, crate::Trust::FromFile);
    #[cfg(not(target_arch = "wasm32"))]
    {
        doc.recovery_allowed = !encrypted;
    }
    if crate::io::FileKind::from_path(&name).is_none() && gridcraft_xlsx::sniff(&bytes) == gridcraft_xlsx::Format::Xlsx {
        doc.content_kind = Some(crate::io::FileKind::Xlsx);
    }
    let i = s.add_document(doc);
    // The decrypted-workbook notice and the date order a text file was read in are for the info
    // bar, not a message box.
    let bar_only = |w: &str| w == crate::io::DECRYPTED_NOTICE || w.contains(": every date is ambiguous, ");
    let shown: Vec<&str> = warnings.iter().map(String::as_str).filter(|w| !bar_only(w)).collect();
    if !shown.is_empty() {
        let mut message = shown.iter().take(5).copied().collect::<Vec<_>>().join("\n\n");
        if shown.len() > 5 {
            message.push_str(&format!("\n\n{} additional import warnings.", shown.len() - 5));
        }
        s.ui_requests.push(crate::UiRequest::Message(message));
    }
    let d = s.doc()?;
    Ok(
        json!({"index": i, "title": d.display_title(), "sheets": d.wb.sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), "warnings": warnings, "encoding": text_encoding}),
    )
}

fn save(s: &mut Session, p: &Json) -> Result<Json> {
    let path = match str_param(p, "path").map(str::to_string).or_else(|| s.active().and_then(|d| d.path.clone())) {
        Some(p) => p,
        None => {
            s.ui_requests.push(crate::UiRequest::Dialog("saveAs".into(), json!({})));
            return ok();
        }
    };
    // A PDF is a print of the sheet (Page Setup applies), not a copy of the workbook: the
    // document keeps its file and its unsaved changes.
    if std::path::Path::new(&path).extension().and_then(std::ffi::OsStr::to_str).is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        return super::print::export_pdf(s, &json!({"path": path}));
    }
    let d = s.doc_mut()?;
    // The document's own file keeps the format its content had when opened; any other path
    // goes by its extension. Relative paths to linked workbooks are rewritten for the new folder.
    let kind = crate::io::FileKind::from_path(&path).or(d.content_kind.filter(|_| d.path.as_deref() == Some(path.as_str())));
    let rebased = crate::io::source_dir(&path).and_then(|f| gridcraft_xlsx::rebase_links(&d.wb, &f));
    let wb = rebased.as_ref().unwrap_or(&d.wb);
    let bytes = match kind {
        Some(kind) => crate::io::save_bytes_as(wb, &path, kind)?,
        None => crate::io::save_bytes(wb, &path)?,
    };
    crate::io::write_file(&path, &bytes)?;
    // Only a full-fidelity format clears the dirty flag and becomes the document's file.
    if matches!(kind, Some(crate::io::FileKind::Xlsx | crate::io::FileKind::Json)) {
        // The new file is the workbook's own now, so `CELL("filename")` reports it (#1489). Set
        // before the `saved` snapshot, or the workbook would read as dirty the moment it was
        // saved; and only when it changes, so an ordinary Save does not clone the workbook.
        let file = crate::io::source_path(&path);
        if d.wb.source_path != file {
            std::sync::Arc::make_mut(&mut d.wb).source_path = file;
        }
        d.saved = d.wb.clone();
        d.path = Some(path.clone());
        #[cfg(not(target_arch = "wasm32"))]
        {
            d.recovery_allowed = true;
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(doc) = s.active().filter(|d| !d.is_dirty()) {
        crate::recovery::remove(s, doc);
    }
    Ok(json!({"path": path, "bytes": bytes.len()}))
}

#[cfg(not(target_arch = "wasm32"))]
fn recovery_dir(s: &Session) -> Result<std::path::PathBuf> {
    s.recovery_dir.clone().ok_or_else(|| crate::EngineError::Other("Local recovery is unavailable".into()))
}
#[cfg(not(target_arch = "wasm32"))]
fn recovery_list(s: &mut Session, _: &Json) -> Result<Json> {
    Ok(json!(crate::recovery::list(s, &recovery_dir(s)?)?))
}
#[cfg(not(target_arch = "wasm32"))]
fn recovery_checkpoint(s: &mut Session, _: &Json) -> Result<Json> {
    Ok(json!({"written": crate::recovery::checkpoint(s, &recovery_dir(s)?)?}))
}
#[cfg(not(target_arch = "wasm32"))]
fn recovery_restore(s: &mut Session, p: &Json) -> Result<Json> {
    let id = str_param(p, "id").ok_or_else(|| bad("file.recovery.restore", "missing id"))?;
    let dir = recovery_dir(s)?;
    Ok(json!({"index": crate::recovery::restore(s, &dir, id)?}))
}

#[cfg(not(target_arch = "wasm32"))]
fn recovery_discard(s: &mut Session, p: &Json) -> Result<Json> {
    let id = str_param(p, "id").ok_or_else(|| bad("file.recovery.discard", "missing id"))?;
    crate::recovery::discard(s, &recovery_dir(s)?, id)?;
    Ok(json!({"discarded": id}))
}

fn save_as(s: &mut Session, p: &Json) -> Result<Json> {
    if str_param(p, "path").is_none() {
        s.ui_requests.push(crate::UiRequest::Dialog("saveAs".into(), json!({})));
        return ok();
    }
    save(s, p)
}

fn save_bytes(s: &mut Session, p: &Json) -> Result<Json> {
    let fmt = str_param(p, "format").unwrap_or("xlsx");
    let d = s.doc()?;
    let name = format!("{}.{fmt}", std::path::Path::new(&d.display_title()).file_stem().and_then(|x| x.to_str()).unwrap_or("Book"));
    // The file name goes into a PivotChart's link to its PivotTable.
    let bytes = crate::io::save_bytes(&d.wb, &name)?;
    Ok(json!({"name": name, "base64": crate::io::base64_encode(&bytes), "bytes": bytes.len()}))
}

/// File › Close closes the active window; the workbook closes with its last window.
fn close(s: &mut Session, p: &Json) -> Result<Json> {
    if !bool_param(p, "document").unwrap_or(false)
        && let Some(id) = s.active_window()
        && let Some(doc) = s.window(id).map(|w| w.doc_uid)
        && s.windows().iter().filter(|w| w.doc_uid == doc).count() > 1
    {
        s.close_window(id);
        return Ok(json!({"closed": true, "document": false}));
    }
    let force = bool_param(p, "force").unwrap_or(false);
    let d = s.doc()?;
    if d.is_dirty() && !force {
        s.ui_requests.push(crate::UiRequest::Dialog("saveChanges".into(), json!({"title": d.display_title()})));
        return Ok(json!({"closed": false, "dirty": true}));
    }
    let i = s.active_index();
    s.close_document(i);
    Ok(json!({"closed": true}))
}

fn export(s: &mut Session, p: &Json, ext: &str) -> Result<Json> {
    let path = str_param(p, "path").ok_or_else(|| bad("file.export", "missing `path`"))?.to_string();
    let d = s.doc()?;
    let wb = (*d.wb).clone();
    if p.get("sheet").is_some() {
        wb.set_active_sheet(target_sheet(s, p)?);
    }
    let target = if path.ends_with(&format!(".{ext}")) { path.clone() } else { format!("{path}.{ext}") };
    let bytes = if ext == "csv" && bool_param(p, "values").unwrap_or(false) {
        crate::io::csv_values_bytes(&wb)?
    } else {
        crate::io::save_bytes(&wb, &target)?
    };
    crate::io::write_file(&target, &bytes)?;
    Ok(json!({"path": target, "bytes": bytes.len()}))
}

/// The longest workbook name `file.rename` takes, in characters.
pub const MAX_NAME_CHARS: usize = 200;

/// Renames the workbook (owner, 2026-11-27, as KhianKrub's file name menu does): a saved file is
/// renamed in its folder and keeps its extension; a workbook without a file (every workbook on the
/// web) takes the name as its title, which its browser draft, the title bar and the next save use.
fn rename(s: &mut Session, p: &Json) -> Result<Json> {
    let name = str_param(p, "name").map(str::trim).unwrap_or_default();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.ends_with(['.', ' '])
        || matches!(name, "." | "..")
        || name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(bad("file.rename", "Enter a valid workbook name (up to 200 characters, without path separators)."));
    }
    let d = s.doc_mut()?;
    if let Some(path) = d.path.clone() {
        let old = std::path::Path::new(&path);
        let destination = match old.extension() {
            Some(ext) => old.with_file_name(format!("{name}.{}", ext.to_string_lossy())),
            None => old.with_file_name(name),
        };
        let destination = destination.to_string_lossy().to_string();
        if destination != path {
            crate::io::rename_file(&path, &destination)?;
            d.path = Some(destination);
        }
    } else {
        // A workbook downloaded on the web is titled with its file name ("Book1.xlsx"): the new
        // name keeps that extension.
        let ext = std::path::Path::new(&d.title)
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .filter(|_| crate::io::FileKind::from_path(&d.title).is_some())
            .map(str::to_string);
        d.title = match ext {
            Some(ext) => format!("{name}.{ext}"),
            None => name.to_string(),
        };
    }
    Ok(json!({"name": name, "title": d.display_title(), "path": d.path}))
}

fn properties(s: &mut Session, p: &Json) -> Result<Json> {
    edit(s, |cx| {
        let pr = &mut cx.wb.props;
        for (k, slot) in [
            ("title", &mut pr.title),
            ("subject", &mut pr.subject),
            ("author", &mut pr.author),
            ("company", &mut pr.company),
            ("keywords", &mut pr.keywords),
            ("description", &mut pr.description),
        ] {
            if let Some(v) = str_param(p, k) {
                *slot = v.to_string();
            }
        }
        Ok(serde_json::to_value(&cx.wb.props).unwrap_or_default())
    })
}

/// File › Options: reports the workbook-level settings and asks the interface to show its Options
/// page. Nothing changes here; every setting has its own command.
fn options(s: &mut Session, _: &Json) -> Result<Json> {
    s.ui_requests.push(crate::UiRequest::Dialog("options".into(), json!({})));
    let calculation = s.active().map(|d| {
        let c = &d.wb.calc;
        let mode = match c.mode {
            gridcraft_model::CalcMode::Automatic => "automatic",
            gridcraft_model::CalcMode::AutomaticExceptTables => "automaticExceptTables",
            gridcraft_model::CalcMode::Manual => "manual",
        };
        json!({"mode": mode, "iterative": c.iterative, "maxIterations": c.max_iterations, "maxChange": c.max_change, "precisionAsDisplayed": c.precision_as_displayed})
    });
    Ok(json!({"calculation": calculation}))
}

fn default_font(s: &mut Session, p: &Json) -> Result<Json> {
    let name = match p.get("name").filter(|v| !v.is_null()) {
        Some(v) => {
            let name = v.as_str().and_then(crate::default_font_name).ok_or_else(|| bad("options.defaultFont", "`name` must be a font name"))?;
            Some(name.to_string())
        }
        None => None,
    };
    let size = match p.get("size").filter(|v| !v.is_null()) {
        Some(v) => {
            Some(v.as_f64().and_then(crate::default_font_size).ok_or_else(|| bad("options.defaultFont", "The number must be between 1 and 409."))?)
        }
        None => None,
    };
    if name.is_some() || size.is_some() {
        // A size alone keeps the name in use now (an old saved default reads as today's).
        let (now_name, now_size) = s.prefs.new_workbook_font();
        s.prefs.default_font = now_name;
        s.prefs.default_font_size = now_size;
        s.prefs.default_font_chosen = true;
    }
    if let Some(name) = name {
        s.prefs.default_font = name;
    }
    if let Some(size) = size {
        s.prefs.default_font_size = size;
    }
    let (name, size) = s.prefs.new_workbook_font();
    Ok(json!({"name": name, "size": size}))
}

fn default_paper(s: &mut Session, p: &Json) -> Result<Json> {
    if let Some(v) = p.get("paper").filter(|v| !v.is_null()) {
        let name = v
            .as_str()
            .and_then(crate::default_paper_name)
            .ok_or_else(|| bad("options.defaultPaper", "`paper` must be a paper size, such as A4 or Letter"))?;
        s.prefs.default_paper = name.to_string();
    }
    Ok(json!({"paper": s.prefs.new_sheet_paper()}))
}

fn csv_date_order(s: &mut Session, p: &Json) -> Result<Json> {
    if let Some(v) = p.get("order").filter(|v| !v.is_null()) {
        let order =
            v.as_str().and_then(crate::CsvDateOrder::parse).ok_or_else(|| bad("options.csvDateOrder", "`order` must be system, dmy or mdy"))?;
        s.prefs.csv_date_order = order.id().to_string();
    }
    Ok(json!({"order": s.prefs.csv_date_order().id()}))
}

fn activate_window(s: &mut Session, p: &Json) -> Result<Json> {
    let id = match u32_param(p, "index").filter(|_| p.get("window").is_none_or(Json::is_null) && p.get("doc").is_none_or(Json::is_null)) {
        Some(i) => {
            let uid = s.documents().get(i as usize).map(|d| d.uid).ok_or_else(|| bad("window.activate", "no such window"))?;
            s.doc_window(uid).ok_or_else(|| bad("window.activate", "no such window"))?
        }
        None if p.get("window").is_none_or(Json::is_null) && p.get("doc").is_none_or(Json::is_null) => {
            return Err(bad("window.activate", "missing `window`"));
        }
        None => super::extra::window_param(s, "window.activate", p)?,
    };
    s.unhide_window(id);
    ok()
}

fn close_window(s: &mut Session, p: &Json) -> Result<Json> {
    let id = super::extra::window_param(s, "window.close", p)?;
    let doc = s.window(id).map(|w| w.doc_uid).unwrap_or_default();
    if s.windows().iter().filter(|w| w.doc_uid == doc).count() > 1 {
        s.close_window(id);
        return Ok(json!({"closed": true, "document": false}));
    }
    let force = bool_param(p, "force").unwrap_or(false);
    let d = s.documents().iter().find(|d| d.uid == doc).ok_or(crate::EngineError::NoDocument)?;
    if d.is_dirty() && !force {
        let title = d.display_title();
        s.activate_window(id);
        s.ui_requests.push(crate::UiRequest::Dialog("saveChanges".into(), json!({"title": title})));
        return Ok(json!({"closed": false, "dirty": true}));
    }
    s.close_window(id);
    Ok(json!({"closed": true, "document": true}))
}
