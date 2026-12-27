//! File › Options (#485): the settings agents can read and change without the window — user
//! name and initials, typing (replace selection, overtype), measurement units, formatting marks
//! and proofing. The Options page in the app sets them through the same command.

use serde_json::{Value, json};

use crate::{CmdError, CmdResult, CommandSpec, Prefs, Session, p};

/// Options panes, in the order the page lists them (the `pane` param of `file.options`).
pub const PANES: [&str; 8] = ["general", "display", "proofing", "save", "language", "accessibility", "advanced", "agents"];

/// Longest initials kept, in characters.
pub const MAX_INITIALS_CHARS: usize = 9;
/// Longest dictionaries folder path taken, in characters.
const MAX_FOLDER_CHARS: usize = 4096;
/// Longest word the custom dictionary takes, in characters.
pub const MAX_WORD_CHARS: usize = 64;
/// Most words one call may add or remove.
const MAX_WORDS_PER_CALL: usize = 1000;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("file.options", "Options", "File", options)
            .params(
                r#"{"pane"?: "general|display|proofing|save|language|accessibility|advanced|agents", "author"?: string, "initials"?: string, "units"?: "inches|centimeters|millimeters|points|picas|auto" (auto: centimetres), "region"?: string (a locale tag like pl-PL, saved: the paper File › New starts on and the decimal separator; auto: the system's), "typingReplacesSelection"?: bool, "insertKeyOvertype"?: bool, "overtype"?: bool, "marks"?: {"tabs"?: bool, "spaces"?: bool, "paragraphs"?: bool, "hidden"?: bool}, "checkSpelling"?: bool, "markGrammar"?: bool, "ignoreUppercase"?: bool, "ignoreNumbers"?: bool, "ignoreInternet"?: bool, "dictionariesFolder"?: string (a folder of Hunspell .aff/.dic files searched first, saved; auto: the system locations only), "saveFolder"?: string (the folder a new document's Save As opens in, saved; auto: the folder last used), "stampUnit"?: string (the unit name Insert › Stamp writes, saved; auto: none), "stampPlace"?: "topRight|bottomRight|bottomLeft|auto" (where Insert › Stamp puts a built-in stamp, saved; auto: the stamp's own place), "stampInk"?: "blue|red|black|auto" (the built-in stamps' ink, saved; auto: blue), "addWords"?: [string], "removeWords"?: [string], "defaultFont"?: string (the font new documents are written in, saved; auto: KhianKrub's TH Sarabun New), "defaultFontSize"?: points 1–1638 | "auto" (body text size of new documents, saved; auto: 16), "defaultPaper"?: string (a paper size name from Layout › Size, e.g. A4 or Letter: the paper new documents start on, saved; auto: KhianKrub's A4), "defaultMargins"?: {"top"?, "bottom"?, "left"?, "right"?: points 0–1584} | "auto" (new documents' margins, saved; sides left out keep their current value; auto: 72 pt = 2.54 cm all round)} — with any setting it changes them and opens nothing; without, it opens File › Options (at `pane`). Returns the settings."#,
            )
            .pure(),
        CommandSpec::new("text.overtype", "Overtype", "File › Options › Advanced", |s, v| {
            s.prefs.overtype = p::bool(v, "value").unwrap_or(!s.prefs.overtype);
            Ok(json!({"value": s.prefs.overtype}))
        })
        .params(r#"{"value"?: bool (default: toggle)}"#)
        .pure(),
    ]
}

/// The on/off settings by their `file.options` name.
fn flags() -> [(&'static str, fn(&mut Prefs) -> &mut bool); 7] {
    [
        ("typingReplacesSelection", |p| &mut p.typing_replaces_selection),
        ("insertKeyOvertype", |p| &mut p.insert_key_overtype),
        ("overtype", |p| &mut p.overtype),
        ("markGrammar", |p| &mut p.mark_grammar),
        ("ignoreUppercase", |p| &mut p.ignore_uppercase),
        ("ignoreNumbers", |p| &mut p.ignore_numbers),
        ("ignoreInternet", |p| &mut p.ignore_internet),
    ]
}

fn mark_flags() -> [(&'static str, fn(&mut wordcraft_layout::display::FormattingMarks) -> &mut bool); 4] {
    [("tabs", |m| &mut m.tabs), ("spaces", |m| &mut m.spaces), ("paragraphs", |m| &mut m.paragraphs), ("hidden", |m| &mut m.hidden)]
}

fn bool_param(v: &Value, k: &str) -> Result<Option<bool>, CmdError> {
    match v.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(CmdError::Params(format!("`{k}` must be true or false"))),
    }
}

/// Words for the custom dictionary: trimmed, single words, at most [`MAX_WORD_CHARS`] long.
fn words_param(v: &Value, k: &str) -> Result<Vec<String>, CmdError> {
    let Some(x) = v.get(k).filter(|x| !x.is_null()) else { return Ok(Vec::new()) };
    let bad = || CmdError::Params(format!("`{k}` must be a list of words"));
    let list = x.as_array().ok_or_else(bad)?;
    if list.len() > MAX_WORDS_PER_CALL {
        return Err(CmdError::Params(format!("`{k}` takes at most {MAX_WORDS_PER_CALL} words")));
    }
    let mut out = Vec::new();
    for w in list {
        let w = w.as_str().ok_or_else(bad)?.trim();
        if w.is_empty() || w.chars().count() > MAX_WORD_CHARS || w.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(CmdError::Params(format!("`{k}`: {w:?} isn't a single word of at most {MAX_WORD_CHARS} characters")));
        }
        out.push(w.to_string());
    }
    Ok(out)
}

fn options(s: &mut Session, v: &Value) -> CmdResult {
    let pane = match p::str(v, "pane") {
        Some(name) if PANES.contains(&name) => Some(name),
        Some(name) => return Err(CmdError::Params(format!("unknown pane `{name}`; one of {}", PANES.join(", ")))),
        // Every category.
        None => None,
    };
    // Read every setting first, so a bad one changes nothing.
    let author = match v.get("author") {
        None | Some(Value::Null) => None,
        Some(Value::String(n)) => Some(n.clone()),
        Some(_) => return Err(CmdError::Params("`author` must be a string".into())),
    };
    let initials = match v.get("initials") {
        None | Some(Value::Null) => None,
        Some(Value::String(i)) => Some(i.trim().chars().filter(|c| !c.is_control()).take(MAX_INITIALS_CHARS).collect::<String>()),
        Some(_) => return Err(CmdError::Params("`initials` must be a string".into())),
    };
    let units = match v.get("units") {
        None | Some(Value::Null) => None,
        // `auto` forgets the choice: lengths are in centimetres again (UNITS.1).
        Some(Value::String(a)) if a == "auto" => Some(None),
        Some(u) => Some(Some(
            serde_json::from_value::<wordcraft_geom::Unit>(u.clone())
                .map_err(|_| CmdError::Params("`units` is one of inches, centimeters, millimeters, points, picas, auto".into()))?,
        )),
    };
    let region = match v.get("region") {
        None | Some(Value::Null) => None,
        // `auto` (or an empty tag) forgets the choice: the system's region again.
        Some(Value::String(t)) if t.trim().is_empty() || t.trim().eq_ignore_ascii_case("auto") => Some(None),
        // Kept as the tag (normalised, short), so it is saved and read back as chosen.
        Some(Value::String(t)) => {
            let r = wordcraft_geom::Region::from_tag(t);
            Some(Some(if r.territory.is_empty() { r.language } else { format!("{}-{}", r.language, r.territory) }))
        }
        Some(_) => return Err(CmdError::Params("`region` must be a locale tag like pl-PL, or auto".into())),
    };
    let folder = match v.get("dictionariesFolder") {
        None | Some(Value::Null) => None,
        Some(Value::String(f)) => Some(dictionaries_folder(f)?),
        Some(_) => return Err(CmdError::Params("`dictionariesFolder` must be a folder path, or auto".into())),
    };
    let save_folder = match v.get("saveFolder") {
        None | Some(Value::Null) => None,
        Some(Value::String(f)) => Some(folder_param("saveFolder", f)?),
        Some(_) => return Err(CmdError::Params("`saveFolder` must be a folder path, or auto".into())),
    };
    let mut flag_values = Vec::new();
    for (k, f) in flags() {
        if let Some(b) = bool_param(v, k)? {
            flag_values.push((f, b));
        }
    }
    let mut mark_values = Vec::new();
    match v.get("marks") {
        None | Some(Value::Null) => {}
        Some(m @ Value::Object(_)) => {
            for (k, f) in mark_flags() {
                if let Some(b) = bool_param(m, k)? {
                    mark_values.push((f, b));
                }
            }
        }
        Some(_) => return Err(CmdError::Params("`marks` must be an object of true/false".into())),
    }
    let default_font = match v.get("defaultFont") {
        None | Some(Value::Null) => None,
        Some(Value::String(f)) if f.trim().eq_ignore_ascii_case("auto") => Some(None),
        Some(Value::String(f)) => Some(Some(
            crate::session::default_font_name(f).ok_or_else(|| CmdError::Params("`defaultFont` must be a font name, or auto".into()))?.to_string(),
        )),
        Some(_) => return Err(CmdError::Params("`defaultFont` must be a font name, or auto".into())),
    };
    let default_font_size = match v.get("defaultFontSize") {
        None | Some(Value::Null) => None,
        Some(Value::String(f)) if f.trim().eq_ignore_ascii_case("auto") => Some(None),
        Some(n) => Some(Some(
            n.as_f64()
                .and_then(crate::session::default_font_size)
                .ok_or_else(|| CmdError::Params("`defaultFontSize` must be 1 to 1638 points, or auto".into()))?,
        )),
    };
    let default_paper = match v.get("defaultPaper") {
        None | Some(Value::Null) => None,
        Some(Value::String(n)) if n.trim().eq_ignore_ascii_case("auto") => Some(None),
        Some(Value::String(n)) => Some(Some(
            crate::session::default_paper(n)
                .ok_or_else(|| CmdError::Params("`defaultPaper` must be a paper size name (A4, Letter…), or auto".into()))?
                .0
                .to_string(),
        )),
        Some(_) => return Err(CmdError::Params("`defaultPaper` must be a paper size name (A4, Letter…), or auto".into())),
    };
    let default_margins = match v.get("defaultMargins") {
        None | Some(Value::Null) => None,
        Some(Value::String(n)) if n.trim().eq_ignore_ascii_case("auto") => Some(None),
        Some(Value::Object(o)) => {
            let bad = || CmdError::Params("`defaultMargins` must be {top, bottom, left, right} in points (0 to 1584), or auto".into());
            let mut m = new_document_margins(s);
            for (i, k) in ["top", "bottom", "left", "right"].into_iter().enumerate() {
                if let Some(x) = o.get(k) {
                    let x = x.as_f64().filter(|x| x.is_finite()).ok_or_else(bad)?;
                    if let Some(slot) = m.get_mut(i) {
                        *slot = x as f32;
                    }
                }
            }
            Some(Some(crate::session::default_margins(m).ok_or_else(bad)?))
        }
        Some(_) => return Err(CmdError::Params("`defaultMargins` must be {top, bottom, left, right} in points (0 to 1584), or auto".into())),
    };
    // Insert › Stamp's unit name (STAMP.1): `auto` or an empty name forgets it.
    let stamp_unit = match v.get("stampUnit") {
        None | Some(Value::Null) => None,
        Some(Value::String(u)) if u.trim().eq_ignore_ascii_case("auto") => Some(None),
        Some(Value::String(u)) => Some(super::stamps::clean_unit(u)),
        Some(_) => return Err(CmdError::Params("`stampUnit` must be a unit name, or auto".into())),
    };
    // The Stamp pane's place and ink (STAMP.3): `auto` goes back to each stamp's own place / blue.
    let stamp_place = match v.get("stampPlace") {
        None | Some(Value::Null) => None,
        Some(Value::String(n)) if n.trim().eq_ignore_ascii_case("auto") => Some(None),
        Some(Value::String(n)) if super::stamps::place_named(n).is_some() => Some(Some(n.trim().to_string())),
        Some(_) => return Err(CmdError::Params("`stampPlace` must be topRight, bottomRight, bottomLeft or auto".into())),
    };
    let stamp_ink = match v.get("stampInk") {
        None | Some(Value::Null) => None,
        Some(Value::String(n)) if n.trim().eq_ignore_ascii_case("auto") => Some(None),
        Some(Value::String(n)) if super::stamps::ink_named(n).is_some() => Some(Some(n.trim().to_ascii_lowercase())),
        Some(_) => return Err(CmdError::Params("`stampInk` must be blue, red, black or auto".into())),
    };
    let check_spelling = bool_param(v, "checkSpelling")?;
    let add = words_param(v, "addWords")?;
    let remove = words_param(v, "removeWords")?;

    let setting = author.is_some()
        || initials.is_some()
        || units.is_some()
        || region.is_some()
        || folder.is_some()
        || !flag_values.is_empty()
        || !mark_values.is_empty()
        || check_spelling.is_some()
        || !add.is_empty()
        || !remove.is_empty()
        || default_font.is_some()
        || default_font_size.is_some()
        || default_paper.is_some()
        || default_margins.is_some()
        || stamp_unit.is_some()
        || stamp_place.is_some()
        || stamp_ink.is_some();
    if let Some(name) = author {
        super::file::set_author(s, &json!({"name": name}))?;
    }
    if let Some(i) = initials {
        s.initials = i;
    }
    if let Some(u) = units {
        s.prefs.units = u;
    }
    if let Some(r) = region {
        s.prefs.region = r;
    }
    if let Some(f) = folder {
        use_dictionaries_folder(f.as_deref());
        s.prefs.dictionaries_folder = f;
    }
    if let Some(f) = save_folder {
        s.prefs.save_folder = f;
    }
    if let Some(u) = stamp_unit {
        s.prefs.stamp_unit = u;
    }
    if let Some(pl) = stamp_place {
        // Stored by its canonical name.
        s.prefs.stamp_place = pl.and_then(|n| super::stamps::PLACES.iter().find(|(k, _)| k.eq_ignore_ascii_case(&n)).map(|(k, _)| k.to_string()));
    }
    if let Some(i) = stamp_ink {
        s.prefs.stamp_ink = i;
    }
    if let Some(f) = default_font {
        s.prefs.default_font = f;
    }
    if let Some(size) = default_font_size {
        s.prefs.default_font_size = size;
    }
    if let Some(p) = default_paper {
        s.prefs.default_paper = p;
    }
    if let Some(m) = default_margins {
        s.prefs.default_margins = m;
    }
    for (f, b) in flag_values {
        *f(&mut s.prefs) = b;
    }
    for (f, b) in mark_values {
        *f(&mut s.prefs.marks) = b;
    }
    if let Some(b) = check_spelling {
        s.view.proofing = b;
    }
    for w in &add {
        wordcraft_proof::add_word(w);
    }
    for w in &remove {
        wordcraft_proof::remove_word(w);
    }
    if !add.is_empty() || !remove.is_empty() {
        s.persist_user_dictionary(&remove);
    }
    if setting {
        // Marks, hidden text and proofing change what is laid out.
        s.relayout();
    } else {
        s.ui_requests.push(json!({"open": "options", "pane": pane}));
    }
    let mut r = current(s);
    if let Some(o) = r.as_object_mut() {
        o.insert("opened".into(), json!(!setting));
    }
    Ok(r)
}

/// The settings `file.options` reads and sets.
pub fn current(s: &Session) -> Value {
    let pr = &s.prefs;
    let region = s.region();
    json!({
        "author": s.author,
        "initials": s.user_initials(),
        "units": s.units(),
        // No choice made: centimetres. `unitsFromRegion` is the older name, kept for agents.
        "unitsAutomatic": pr.units.is_none(),
        "unitsFromRegion": pr.units.is_none(),
        "region": {"language": region.language, "territory": region.territory, "paper": region.paper().0, "decimal": region.decimal().to_string()},
        "regionFromSystem": pr.region.is_none(),
        "typingReplacesSelection": pr.typing_replaces_selection,
        "insertKeyOvertype": pr.insert_key_overtype,
        "overtype": pr.overtype,
        "marks": pr.marks,
        "checkSpelling": s.view.proofing,
        "markGrammar": pr.mark_grammar,
        "ignoreUppercase": pr.ignore_uppercase,
        "ignoreNumbers": pr.ignore_numbers,
        "ignoreInternet": pr.ignore_internet,
        "dictionary": wordcraft_proof::user_dictionary(),
        "dictionariesFolder": pr.dictionaries_folder,
        "saveFolder": pr.save_folder,
        "stampUnit": pr.stamp_unit,
        "stampPlace": pr.stamp_place,
        "stampInk": pr.stamp_ink,
        "defaultFont": new_document_font(s).0,
        "defaultFontSize": new_document_font(s).1,
        "defaultFontChosen": pr.user_default_font().0.is_some(),
        "defaultPaper": new_document_paper(s).0,
        "defaultPaperChosen": pr.user_default_paper().is_some(),
        "defaultMargins": {
            "top": new_document_margins(s)[0],
            "bottom": new_document_margins(s)[1],
            "left": new_document_margins(s)[2],
            "right": new_document_margins(s)[3],
        },
        "defaultMarginsChosen": pr.user_default_margins().is_some(),
        "dictionaries": wordcraft_proof::installed_dictionaries()
            .into_iter()
            .map(|(lang, dic)| json!({"language": lang.code(), "file": dic.map(|d| d.to_string_lossy().into_owned())}))
            .collect::<Vec<_>>(),
    })
}

/// The `dictionariesFolder` setting: `auto` (or nothing) forgets it; otherwise an existing
/// folder, given as an absolute path or one starting with `~/`.
fn dictionaries_folder(f: &str) -> Result<Option<String>, CmdError> {
    let folder = folder_param("dictionariesFolder", f)?;
    // Its files are read from now on, and on every start: only from inside the read root (#3737).
    if let Some(path) = &folder {
        crate::file_access::check_read(path).map_err(CmdError::Failed)?;
    }
    Ok(folder)
}

/// A folder setting (`key`): `auto` (or nothing) forgets it; otherwise an existing folder, given
/// as an absolute path or one starting with `~/`.
fn folder_param(key: &str, f: &str) -> Result<Option<String>, CmdError> {
    let f = f.trim();
    if f.is_empty() || f.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    if f.chars().count() > MAX_FOLDER_CHARS || f.chars().any(char::is_control) {
        return Err(CmdError::Params(format!("`{key}` isn't a folder path")));
    }
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(std::path::PathBuf::from);
    let path = match (f.strip_prefix("~/"), home) {
        (Some(rest), Some(h)) => h.join(rest),
        _ => std::path::PathBuf::from(f),
    };
    if !path.is_absolute() {
        return Err(CmdError::Params(format!("`{key}`: {f:?} isn't a full path")));
    }
    if !path.is_dir() {
        return Err(CmdError::Failed(format!("no folder at {}", path.display())));
    }
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Search `folder` for Hunspell dictionaries before the system locations, from now on (the saved
/// setting, applied when the app starts and when it changes).
pub fn use_dictionaries_folder(folder: Option<&str>) {
    wordcraft_proof::set_dictionaries_folder(folder.map(std::path::PathBuf::from));
}

/// The font and body size a new blank document starts in: the user's choice, else KhianKrub's
/// TH Sarabun New 16 pt (or WordCraft's own in a session without the Thai defaults).
pub fn new_document_font(s: &Session) -> (String, f32) {
    let (font, size) = s.prefs.user_default_font();
    let (base_font, base_size) = if s.thai_defaults { (wordcraft_doc::styles::THAI_FONT, 16.0) } else { (wordcraft_doc::styles::BODY_FONT, 12.0) };
    (font.unwrap_or(base_font).to_string(), size.unwrap_or(base_size))
}

/// The widest a default margin may be, points.
pub use crate::session::MAX_DEFAULT_MARGIN;

/// The paper a new blank document starts on (name, width, height in points): the user's choice,
/// else KhianKrub's A4 (or the region's paper in a session without the Thai defaults).
pub fn new_document_paper(s: &Session) -> (&'static str, f32, f32) {
    s.prefs.user_default_paper().unwrap_or_else(|| if s.thai_defaults { ("A4", 595.28, 841.89) } else { s.region().paper() })
}

/// The margins a new blank document starts with (top, bottom, left, right in points): the
/// user's choice, else 72 pt (2.54 cm) all round.
pub fn new_document_margins(s: &Session) -> [f32; 4] {
    s.prefs.user_default_margins().unwrap_or([72.0; 4])
}
