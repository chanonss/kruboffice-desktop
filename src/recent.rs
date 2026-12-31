//! Recent files of all the programs, for the Start Center.
//!
//! Each program keeps its own list in `ui.json` (`"recent": [paths…]`, newest first) in its
//! settings folder; KaeKrub keeps it in `config.toml` (`[recent]`, whose `recent` is JSON text:
//! `[{"path": …}, …]`). KrubOffice reads the lists, keeps the files that still exist, and orders
//! them by when each was last changed. Taking a file off the Start Center (or Clear all) also takes
//! it off its program's own list, as each program's File › Home does, and KrubOffice remembers it
//! in its own `settings.json` (`"removedRecent"`), so a program that was running and writes its
//! old list back doesn't bring the file back. Opening the file from KrubOffice again lists it again.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::dispatch::{App, app_for};

/// One recent file.
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub path: PathBuf,
    pub app: App,
    pub modified: Option<SystemTime>,
}

/// The folder that holds every program's settings folder (and KrubOffice's own).
pub fn settings_root() -> Option<PathBuf> {
    if let Some(dir) = portable_root() {
        return Some(dir);
    }
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }
}

/// Portable mode (Windows, the portable zip): with a file named `portable` next to
/// `kruboffice.exe`, the programs beside it keep their settings in `data\KhianKrub`,
/// `data\KhitKrub`, `data\PhutKrub` and `data\KaeKrub`, and KrubOffice its own in `data\KrubOffice`, instead of
/// `%APPDATA%`. The installed version has no marker and is unchanged.
pub fn portable_root() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    portable_root_beside(exe.parent()?)
}

fn portable_root_beside(program_dir: &Path) -> Option<PathBuf> {
    program_dir.join("portable").is_file().then(|| program_dir.join("data"))
}

/// A program's settings folder on this platform (lower-case on Linux, as the programs do): the
/// first of its folders that holds a `ui.json`, else the first.
pub fn settings_dir(root: &Path, app: App) -> PathBuf {
    let named = |f: &str| if cfg!(any(target_os = "macos", windows)) { root.join(f) } else { root.join(f.to_ascii_lowercase()) };
    let folders = app.settings_folders();
    folders.iter().map(|f| named(f)).find(|d| d.join("ui.json").is_file()).unwrap_or_else(|| named(folders.first().copied().unwrap_or_default()))
}

/// The file that holds a program's recent list, in its settings folder.
fn list_file(root: &Path, app: App) -> PathBuf {
    settings_dir(root, app).join(match app {
        App::KaeKrub => "config.toml",
        _ => "ui.json",
    })
}

/// Whether `file` is KaeKrub's `config.toml` rather than a `ui.json`.
fn is_toml(file: &Path) -> bool {
    file.extension().is_some_and(|e| e == "toml")
}

/// KaeKrub's recent entries (`{"path": …, "name": …, …}`) in its parsed `config.toml`.
fn toml_entries(doc: &toml_edit::DocumentMut) -> Option<Vec<serde_json::Value>> {
    serde_json::from_str(doc.get("recent")?.get("recent")?.as_str()?).ok()
}

/// The largest settings file read; a bigger one is ignored rather than loaded.
const MAX_SETTINGS_BYTES: u64 = 8 * 1024 * 1024;
/// Entries taken from each program's list.
const PER_APP: usize = 50;

/// The paths in one program's recent list, newest first. Anything unreadable gives an empty list.
pub fn read_list(file: &Path) -> Vec<PathBuf> {
    let Ok(meta) = std::fs::metadata(file) else { return Vec::new() };
    if meta.len() > MAX_SETTINGS_BYTES {
        return Vec::new();
    }
    if is_toml(file) {
        let Some(doc) = std::fs::read_to_string(file).ok().and_then(|t| t.parse::<toml_edit::DocumentMut>().ok()) else { return Vec::new() };
        let entries = toml_entries(&doc).unwrap_or_default();
        let paths = entries.iter().filter_map(|e| e.get("path")?.as_str());
        return paths.filter(|p| !p.is_empty()).take(PER_APP).map(PathBuf::from).collect();
    }
    let Ok(bytes) = std::fs::read(file) else { return Vec::new() };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return Vec::new() };
    v.get("recent")
        .and_then(|r| r.as_array())
        .map(|a| a.iter().filter_map(|p| p.as_str()).filter(|p| !p.is_empty()).take(PER_APP).map(PathBuf::from).collect())
        .unwrap_or_default()
}

/// Recent files of all the programs under `root`, newest first, at most `limit`. A file that
/// no longer exists, that was taken off the list (`removed`), or that the program listing it isn't
/// the one KrubOffice would open it with, is left out.
pub fn collect(root: &Path, limit: usize, removed: &[PathBuf]) -> Vec<Recent> {
    let mut out: Vec<Recent> = Vec::new();
    for app in App::ALL {
        for path in read_list(&list_file(root, app)) {
            if app_for(&path) != Some(app) || out.iter().any(|r| r.path == path) || removed.contains(&path) {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            if !meta.is_file() {
                continue;
            }
            out.push(Recent { path, app, modified: meta.modified().ok() });
        }
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.modified));
    out.truncate(limit);
    out
}

/// The most pinned files kept.
pub const MAX_PINS: usize = 200;

/// The files pinned on the Start Center, from KrubOffice's own `settings.json` (`"pinned":
/// [paths…]`). Anything unreadable gives none.
pub fn load_pins(settings: &Path) -> Vec<PathBuf> {
    load_paths(settings, "pinned", MAX_PINS)
}

/// The most files remembered as taken off the list.
pub const MAX_REMOVED: usize = 1000;

/// The files taken off the Start Center (`settings.json`'s `"removedRecent"`).
pub fn load_removed(settings: &Path) -> Vec<PathBuf> {
    load_paths(settings, "removedRecent", MAX_REMOVED)
}

/// Write the files taken off the Start Center into `settings.json`, keeping its other keys. Only
/// the newest [`MAX_REMOVED`] (the end of the list) are kept.
pub fn save_removed(settings: &Path, removed: &[PathBuf]) -> Result<(), String> {
    let skip = removed.len().saturating_sub(MAX_REMOVED);
    let list: Vec<serde_json::Value> = removed.iter().skip(skip).map(|p| serde_json::Value::String(p.to_string_lossy().into_owned())).collect();
    save_key(settings, "removedRecent", serde_json::Value::Array(list))
}

/// Take `paths` off the recent lists of all the programs under `root`, keeping every other
/// setting. `None` takes every file off (Clear all). A settings file that can't be
/// read as settings is left alone. The files themselves are never touched.
pub fn remove_from_lists(root: &Path, paths: Option<&[PathBuf]>) -> Result<(), String> {
    let mut first_error = None;
    for app in App::ALL {
        let file = list_file(root, app);
        if let Err(e) = remove_from_list(&file, paths) {
            first_error.get_or_insert(e);
        }
    }
    first_error.map_or(Ok(()), Err)
}

fn remove_from_list(ui_json: &Path, paths: Option<&[PathBuf]>) -> Result<(), String> {
    let Ok(meta) = std::fs::metadata(ui_json) else { return Ok(()) };
    if meta.len() > MAX_SETTINGS_BYTES {
        return Ok(());
    }
    if is_toml(ui_json) {
        return remove_from_toml(ui_json, paths);
    }
    let Ok(bytes) = std::fs::read(ui_json) else { return Ok(()) };
    let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return Ok(()) };
    let Some(list) = v.get_mut("recent").and_then(serde_json::Value::as_array_mut) else { return Ok(()) };
    let before = list.len();
    match paths {
        None => list.clear(),
        Some(paths) => list.retain(|p| !p.as_str().is_some_and(|p| paths.iter().any(|q| q.as_os_str() == p))),
    }
    if list.len() == before {
        return Ok(());
    }
    replace_file(ui_json, &serde_json::to_string(&v).map_err(|e| e.to_string())?)
}

/// [`remove_from_list`] for KaeKrub's `config.toml`.
fn remove_from_toml(file: &Path, paths: Option<&[PathBuf]>) -> Result<(), String> {
    let Some(mut doc) = std::fs::read_to_string(file).ok().and_then(|t| t.parse::<toml_edit::DocumentMut>().ok()) else { return Ok(()) };
    let Some(mut entries) = toml_entries(&doc) else { return Ok(()) };
    let before = entries.len();
    match paths {
        None => entries.clear(),
        Some(paths) => entries.retain(|e| !e.get("path").and_then(|p| p.as_str()).is_some_and(|p| paths.iter().any(|q| q.as_os_str() == p))),
    }
    if entries.len() == before {
        return Ok(());
    }
    let text = serde_json::to_string(&entries).map_err(|e| e.to_string())?;
    if let Some(list) = doc.get_mut("recent").and_then(|r| r.get_mut("recent")) {
        *list = toml_edit::value(text);
    }
    replace_file(file, &doc.to_string())
}

/// Write a program's settings through a temporary file, so a crash never leaves half a file.
fn replace_file(file: &Path, text: &str) -> Result<(), String> {
    let tmp = file.with_extension("kruboffice-tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("{}: {e}", file.display()))
}

/// A list of paths kept in `settings.json` under `key`, without blanks or repeats, at most `max`.
fn load_paths(settings: &Path, key: &str, max: usize) -> Vec<PathBuf> {
    let Ok(meta) = std::fs::metadata(settings) else { return Vec::new() };
    if meta.len() > MAX_SETTINGS_BYTES {
        return Vec::new();
    }
    let Ok(bytes) = std::fs::read(settings) else { return Vec::new() };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return Vec::new() };
    let mut out: Vec<PathBuf> = Vec::new();
    for p in v.get(key).and_then(|r| r.as_array()).into_iter().flatten().filter_map(|p| p.as_str()) {
        let p = PathBuf::from(p);
        if !p.as_os_str().is_empty() && !out.contains(&p) && out.len() < max {
            out.push(p);
        }
    }
    out
}

/// Write the pinned files into `settings.json`, keeping its other keys (through a temporary
/// file, so a crash never leaves half a file).
pub fn save_pins(settings: &Path, pins: &[PathBuf]) -> Result<(), String> {
    let list: Vec<serde_json::Value> = pins.iter().take(MAX_PINS).map(|p| serde_json::Value::String(p.to_string_lossy().into_owned())).collect();
    save_key(settings, "pinned", serde_json::Value::Array(list))
}

/// One key of `settings.json` (`null` when the file or the key is missing or unreadable).
pub fn load_key(settings: &Path, key: &str) -> serde_json::Value {
    std::fs::metadata(settings)
        .ok()
        .filter(|m| m.len() <= MAX_SETTINGS_BYTES)
        .and_then(|_| std::fs::read(settings).ok())
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get(key).cloned())
        .unwrap_or(serde_json::Value::Null)
}

/// Write one key into `settings.json`, keeping its other keys (through a temporary file, so a
/// crash never leaves half a file).
pub fn save_key(settings: &Path, key: &str, value: serde_json::Value) -> Result<(), String> {
    let old = std::fs::metadata(settings)
        .ok()
        .filter(|m| m.len() <= MAX_SETTINGS_BYTES)
        .and_then(|_| std::fs::read(settings).ok())
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let mut v = old;
    if let Some(map) = v.as_object_mut() {
        map.insert(key.into(), value);
    }
    if let Some(dir) = settings.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tmp = settings.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, settings).map_err(|e| format!("{}: {e}", settings.display()))
}

/// `recent` with the pinned files that still exist and that KrubOffice opens added (pinned
/// files stay on the Start Center however old they get), newest first.
pub fn with_pins(mut recent: Vec<Recent>, pins: &[PathBuf]) -> Vec<Recent> {
    for path in pins {
        if recent.iter().any(|r| &r.path == path) {
            continue;
        }
        let Some(app) = app_for(path) else { continue };
        let Ok(meta) = std::fs::metadata(path) else { continue };
        if meta.is_file() {
            recent.push(Recent { path: path.clone(), app, modified: meta.modified().ok() });
        }
    }
    recent.sort_by_key(|r| std::cmp::Reverse(r.modified));
    recent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_round_trip_and_keep_other_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("KrubOffice").join("settings.json");
        assert!(load_pins(&settings).is_empty(), "no file, no pins");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"checkUpdates": true, "pinned": ["/a.docx", "/a.docx", 5, ""]}"#).unwrap();
        assert_eq!(load_pins(&settings), [PathBuf::from("/a.docx")], "duplicates, non-strings and blanks dropped");
        save_pins(&settings, &[PathBuf::from("/b.xlsx"), PathBuf::from("/c.pptx")]).unwrap();
        assert_eq!(load_pins(&settings), [PathBuf::from("/b.xlsx"), PathBuf::from("/c.pptx")]);
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();
        assert_eq!(v["checkUpdates"], true, "the update setting is kept");
        std::fs::write(&settings, b"not json").unwrap();
        assert!(load_pins(&settings).is_empty());
        save_pins(&settings, &[]).unwrap();
        assert!(load_pins(&settings).is_empty());
    }

    #[test]
    fn pinned_files_stay_listed_when_they_exist() {
        let tmp = tempfile::tempdir().unwrap();
        let doc = tmp.path().join("old.docx");
        std::fs::write(&doc, b"x").unwrap();
        let other = tmp.path().join("notes.zzz");
        std::fs::write(&other, b"x").unwrap();
        let pins = [doc.clone(), tmp.path().join("gone.xlsx"), other];
        let list = with_pins(Vec::new(), &pins);
        assert_eq!(list.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), std::slice::from_ref(&doc), "missing and unknown files left out");
        assert_eq!(with_pins(list.clone(), &pins).len(), 1, "a pinned file already listed isn't added twice");
    }

    fn write_list(root: &Path, app: App, paths: &[&Path]) {
        let dir = settings_dir(root, app);
        std::fs::create_dir_all(&dir).unwrap();
        let list: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        std::fs::write(dir.join("ui.json"), serde_json::json!({"recent": list, "zoom": 1.0}).to_string()).unwrap();
    }

    #[test]
    fn lists_of_all_three_are_merged_newest_first() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("settings");
        let files = tmp.path().join("files");
        std::fs::create_dir_all(&files).unwrap();
        let doc = files.join("รายงาน.docx");
        let sheet = files.join("งบ.xlsx");
        let deck = files.join("talk.pptx");
        for (i, f) in [&doc, &sheet, &deck].into_iter().enumerate() {
            std::fs::write(f, b"x").unwrap();
            let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000 + i as u64 * 60);
            std::fs::File::options().write(true).open(f).unwrap().set_modified(t).unwrap();
        }
        let gone = files.join("gone.docx");
        write_list(&root, App::KhianKrub, &[&doc, &gone]);
        write_list(&root, App::KhitKrub, &[&sheet, &doc]);
        write_list(&root, App::PhutKrub, &[&deck]);
        let r = collect(&root, 10, &[]);
        let names: Vec<_> = r.iter().map(|r| r.path.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["talk.pptx", "งบ.xlsx", "รายงาน.docx"], "newest first; missing and misplaced files dropped");
        assert_eq!(r.first().map(|r| r.app), Some(App::PhutKrub));
        assert_eq!(collect(&root, 1, &[]).len(), 1);
        let r = collect(&root, 10, std::slice::from_ref(&sheet));
        assert_eq!(r.len(), 2, "a file taken off the list stays off");
        assert!(r.iter().all(|r| r.path != sheet));
    }

    #[test]
    fn khiankrub_is_read_from_its_own_folder_before_wordcraft_s() {
        let tmp = tempfile::tempdir().unwrap();
        let named = |f: &str| if cfg!(any(target_os = "macos", windows)) { tmp.path().join(f) } else { tmp.path().join(f.to_ascii_lowercase()) };
        assert_eq!(settings_dir(tmp.path(), App::KhianKrub), named("KhianKrub"), "neither exists yet");
        std::fs::create_dir_all(named("WordCraft")).unwrap();
        std::fs::write(named("WordCraft").join("ui.json"), "{}").unwrap();
        assert_eq!(settings_dir(tmp.path(), App::KhianKrub), named("WordCraft"), "only the old folder");
        std::fs::create_dir_all(named("KhianKrub")).unwrap();
        std::fs::write(named("KhianKrub").join("ui.json"), "{}").unwrap();
        assert_eq!(settings_dir(tmp.path(), App::KhianKrub), named("KhianKrub"), "KhianKrub 0.19 and later");
    }

    #[test]
    fn portable_marker_keeps_settings_beside_the_program() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(portable_root_beside(tmp.path()), None);
        // A folder named `portable` is not the marker.
        std::fs::create_dir_all(tmp.path().join("portable")).unwrap();
        assert_eq!(portable_root_beside(tmp.path()), None);
        std::fs::remove_dir_all(tmp.path().join("portable")).unwrap();
        std::fs::write(tmp.path().join("portable"), "").unwrap();
        assert_eq!(portable_root_beside(tmp.path()), Some(tmp.path().join("data")));
        if !cfg!(windows) {
            assert_eq!(portable_root(), None);
        }
    }

    #[test]
    fn broken_settings_give_no_recent_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = settings_dir(tmp.path(), App::KhitKrub);
        std::fs::create_dir_all(&dir).unwrap();
        for junk in [&b"not json"[..], b"{\"recent\": 5}", b"{\"recent\": [1, null, \"\"]}", b"[]"] {
            std::fs::write(dir.join("ui.json"), junk).unwrap();
            assert!(read_list(&dir.join("ui.json")).is_empty());
        }
        assert!(collect(tmp.path(), 10, &[]).is_empty());
        assert!(read_list(&tmp.path().join("missing.json")).is_empty());
    }

    #[test]
    fn removing_takes_files_off_every_program_s_list_and_keeps_other_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let (a, b, c) = (Path::new("/x/a.docx"), Path::new("/x/b.docx"), Path::new("/x/c.xlsx"));
        write_list(root, App::KhianKrub, &[a, b]);
        write_list(root, App::KhitKrub, &[c, a]);
        write_list(root, App::PhutKrub, &[]);
        let khian = settings_dir(root, App::KhianKrub).join("ui.json");
        let khit = settings_dir(root, App::KhitKrub).join("ui.json");
        remove_from_lists(root, Some(&[a.to_path_buf()])).unwrap();
        assert_eq!(read_list(&khian), [b]);
        assert_eq!(read_list(&khit), [c]);
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&khian).unwrap()).unwrap();
        assert_eq!(v["zoom"], 1.0, "the program's other settings are kept");
        remove_from_lists(root, None).unwrap();
        assert!(read_list(&khian).is_empty() && read_list(&khit).is_empty(), "Clear all empties every list");
        // A settings file that isn't JSON is left as it is; a missing one is no error.
        std::fs::write(&khian, b"not json").unwrap();
        std::fs::remove_file(&khit).unwrap();
        remove_from_lists(root, None).unwrap();
        assert_eq!(std::fs::read(&khian).unwrap(), b"not json");
    }

    #[test]
    fn kaekrub_s_list_is_read_from_its_config_toml_and_edited_in_place() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("ใบเสร็จ.pdf"), tmp.path().join("b's.pdf"));
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"x").unwrap();
        let file = list_file(tmp.path(), App::KaeKrub);
        assert!(file.ends_with("config.toml"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        // As KaeKrub writes it: JSON text in a TOML string.
        let list = serde_json::json!([{"name": "a", "path": a, "pages": 2, "size": 10}, {"name": "b", "path": b, "pages": 1, "size": 5}]).to_string();
        let mut doc =
            "# kept\nschema_version = 1\n\n[layout]\ntheme = \"system\"\n\n[recent]\nrecent_limit = 12\n".parse::<toml_edit::DocumentMut>().unwrap();
        doc["recent"]["recent"] = toml_edit::value(list);
        std::fs::write(&file, doc.to_string()).unwrap();
        assert_eq!(read_list(&file), [a.clone(), b.clone()]);
        assert!(collect(tmp.path(), 10, &[]).iter().all(|r| r.app == App::KaeKrub));
        remove_from_lists(tmp.path(), Some(std::slice::from_ref(&a))).unwrap();
        assert_eq!(read_list(&file), [b]);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("# kept") && text.contains("theme = \"system\"") && text.contains("recent_limit = 12"), "{text}");
        assert!(text.contains("\"pages\":1"), "the entry keeps its other fields: {text}");
        remove_from_lists(tmp.path(), None).unwrap();
        assert!(read_list(&file).is_empty());
        std::fs::write(&file, "not = [toml").unwrap();
        assert!(read_list(&file).is_empty());
        remove_from_lists(tmp.path(), None).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not = [toml", "an unreadable file is left alone");
    }

    #[test]
    fn removed_files_round_trip_newest_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("KrubOffice").join("settings.json");
        assert!(load_removed(&settings).is_empty());
        save_pins(&settings, &[PathBuf::from("/p.docx")]).unwrap();
        let many: Vec<PathBuf> = (0..MAX_REMOVED + 5).map(|i| PathBuf::from(format!("/f{i}.docx"))).collect();
        save_removed(&settings, &many).unwrap();
        let back = load_removed(&settings);
        assert_eq!(back.len(), MAX_REMOVED);
        assert_eq!(back.first(), Some(&PathBuf::from("/f5.docx")), "the oldest are dropped");
        assert_eq!(load_pins(&settings), [PathBuf::from("/p.docx")], "pins are kept");
    }
}
