//! Keeps the side panes on the shared controls: the check behind each app's `pane_guard` test. A
//! pane that paints with a colour of its own, or uses a plain egui button, list or slider, fails
//! it. Panes not moved to [`crate::kit`] yet stand on the app's list with how many such places
//! they have, and that number can only go down.

use std::fmt::Write as _;
use std::path::Path;

/// What a pane takes from [`crate::kit`] instead. (`Color32::TRANSPARENT` and colours read from
/// the document are fine.)
const RAW: [(&str, &str); 35] = [
    ("Color32::from_", "a colour of its own (use kit::Colors)"),
    ("Color32::WHITE", "a colour of its own (use kit::Colors)"),
    ("Color32::BLACK", "a colour of its own (use kit::Colors)"),
    ("Color32::GRAY", "a colour of its own (use kit::Colors)"),
    ("Color32::DARK_", "a colour of its own (use kit::Colors)"),
    ("Color32::LIGHT_", "a colour of its own (use kit::Colors)"),
    ("Color32::RED", "a colour of its own (use kit::Colors)"),
    ("Color32::GREEN", "a colour of its own (use kit::Colors)"),
    ("Color32::BLUE", "a colour of its own (use kit::Colors)"),
    ("Color32::YELLOW", "a colour of its own (use kit::Colors)"),
    ("Color32::ORANGE", "a colour of its own (use kit::Colors)"),
    ("Color32::GOLD", "a colour of its own (use kit::Colors)"),
    ("hex_color!", "a colour of its own (use kit::Colors)"),
    (".button(", "a plain button (use kit::Pill)"),
    (".small_button(", "a plain button (use kit::Pill)"),
    (".menu_button(", "a plain menu button (use kit::Pill::menu)"),
    (".image_button(", "a plain button (use kit::Pill or kit::Tile)"),
    ("Button::new(", "a plain button (use kit::Pill)"),
    ("Button::image", "a plain button (use kit::Pill or kit::Tile)"),
    ("Button::selectable(", "a plain button (use kit::Pill::on)"),
    (".selectable_label(", "a plain button (use kit::Pill::on)"),
    (".selectable_value(", "a plain choice (use kit::strip or kit::choose)"),
    (".toggle_value(", "a plain button (use kit::Pill::on)"),
    (".radio", "a plain radio button (use kit::radio)"),
    (".checkbox(", "a plain check box (use kit::check)"),
    ("ComboBox::", "a plain list (use kit::choose)"),
    ("Slider::new(", "a plain slider (use num_field::NumField::pane)"),
    ("DragValue::new(", "a plain number box (use num_field::NumField::pane)"),
    (".link(", "a plain link (use kit::Pill)"),
    ("Link::new(", "a plain link (use kit::Pill)"),
    (".collapsing(", "a plain folding heading (use pane_ui::section)"),
    ("CollapsingHeader::", "a plain folding heading (use pane_ui::section)"),
    (".text_edit_", "a plain text box (use kit::text_box or kit::text_area)"),
    ("TextEdit::singleline(", "a plain text box (use kit::text_box or kit::text_area)"),
    ("TextEdit::multiline(", "a plain text box (use kit::text_box or kit::text_area)"),
];

/// In a comment on a line, or on the line above it: what is drawn there is not one of the pane's
/// controls (a preview, a colour of the document), and the words after it say what it is.
const EXCUSED: &str = "pane_guard:";

/// Every raw colour or control in `source`, with its line. Comments, test code and lines marked
/// `pane_guard:` don't count.
pub fn raw_controls(source: &str) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    // The line that ends the test item being skipped: its closing brace, or none for the next line.
    let mut skip: Option<Option<String>> = None;
    let mut excused = false;
    for (i, line) in source.lines().enumerate() {
        let code = line.trim();
        match &skip {
            Some(Some(end)) => {
                if line == end {
                    skip = None;
                }
                continue;
            }
            // More attributes, or the item itself.
            Some(None) => {
                if code.ends_with('{') {
                    let indent = &line[..line.len() - line.trim_start().len()];
                    skip = Some(Some(format!("{indent}}}")));
                } else if !code.starts_with("#[") {
                    skip = None;
                }
                continue;
            }
            None => {}
        }
        if code == "#[cfg(test)]" {
            skip = Some(None);
            continue;
        }
        let marked = code.contains(EXCUSED);
        if code.starts_with("//") {
            excused = marked;
            continue;
        }
        if std::mem::take(&mut excused) || marked {
            continue;
        }
        for (raw, why) in RAW {
            // `kit::check(` or `my_button(` is not the plain one: the plain ones start with a dot
            // or a type's name.
            for (at, _) in line.match_indices(raw) {
                let named = raw.starts_with('.') || !line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
                if named {
                    found.push((i + 1, why));
                }
            }
        }
    }
    found
}

/// [`raw_controls`] only in the functions called `pane_…`: the helpers that draw for the panes from
/// a file that is not a pane's own.
pub fn raw_in_pane_helpers(source: &str) -> Vec<(usize, &'static str)> {
    let mut inside: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<(usize, String)> = None;
    for (i, line) in source.lines().enumerate() {
        match &open {
            Some((from, end)) => {
                if line == end {
                    inside.push((*from, i + 1));
                    open = None;
                }
            }
            None => {
                let code = line.trim_start();
                let head = code.split_once("fn ").filter(|(before, _)| before.is_empty() || before.starts_with("pub") || *before == "const ");
                let name = head.and_then(|(_, rest)| rest.split(['(', '<']).next());
                // A function on one line ends there.
                if name.is_some_and(|n| n.starts_with("pane_")) && !line.ends_with('}') {
                    let indent = &line[..line.len() - code.len()];
                    open = Some((i + 1, format!("{indent}}}")));
                }
            }
        }
    }
    raw_controls(source).into_iter().filter(|(l, _)| inside.iter().any(|(a, b)| (a..=b).contains(&l))).collect()
}

/// Checks every source file under `src` that `is_pane` picks (by its path from `src`, with `/`).
/// In the other files only the helpers of the panes count ([`raw_in_pane_helpers`]).
/// `not_yet` lists the files still to be moved, each with how many raw places it has now: more is
/// an error, and fewer asks for the number to be lowered, so the list only shrinks.
///
/// # Errors
/// What to change, one line for each problem.
pub fn check(src: &Path, is_pane: &dyn Fn(&str) -> bool, not_yet: &[(&str, usize)]) -> Result<(), String> {
    let mut files = Vec::new();
    list(src, "", &mut files).map_err(|e| format!("can't read {}: {e}", src.display()))?;
    files.retain(|f| !f.contains("test"));
    let mut out = String::new();
    if !files.iter().any(|f| is_pane(f)) {
        out.push_str("no pane was found: is the source folder right?\n");
    }
    for (name, _) in not_yet {
        if !files.iter().any(|f| f == name) {
            let _ = writeln!(out, "{name} is not there any more: take it off the list");
        }
    }
    for f in &files {
        let source = std::fs::read_to_string(src.join(f)).map_err(|e| format!("can't read {f}: {e}"))?;
        let raw = if is_pane(f) { raw_controls(&source) } else { raw_in_pane_helpers(&source) };
        let allowed = not_yet.iter().find(|(n, _)| n == f).map_or(0, |(_, n)| *n);
        if raw.len() > allowed {
            let _ = writeln!(out, "{f}: {} raw colours or controls, {allowed} allowed:", raw.len());
            for (line, why) in raw {
                let _ = writeln!(out, "    {f}:{line}: {why}");
            }
        } else if raw.len() < allowed {
            let _ = writeln!(out, "{f} has {} left, not {allowed}: lower its number, or take it off the list at 0", raw.len());
        } else if allowed == 0 && not_yet.iter().any(|(n, _)| n == f) {
            let _ = writeln!(out, "{f} is done: take it off the list");
        }
    }
    if out.is_empty() { Ok(()) } else { Err(out) }
}

/// A menu's row with a name and no picture. A tuple (`Button::new((atom, name))`) has one.
const NO_PICTURE: [&str; 7] = [".button(", ".small_button(", ".menu_button(", "Button::new(", "list_row(", ".selectable_label(", "Pic::None"];

/// A function or a named closure of the app: its name, the file it is in, and its lines.
struct Body {
    name: String,
    file: usize,
    from: usize,
    to: usize,
}

/// The line that closes the block `line` opens: `close` at the same indentation.
fn block_end(lines: &[&str], at: usize, close: &str) -> usize {
    let line = lines.get(at).copied().unwrap_or_default();
    let end = format!("{}{close}", &line[..line.len() - line.trim_start().len()]);
    lines.iter().enumerate().skip(at + 1).find(|(_, l)| l.starts_with(&end)).map_or(at, |(i, _)| i)
}

fn bodies(file: usize, lines: &[&str]) -> Vec<Body> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let code = line.trim_start();
        let function = code.split_once("fn ").filter(|(before, _)| before.is_empty() || before.starts_with("pub")).map(|(_, rest)| rest);
        let closure = code.strip_prefix("let ").filter(|rest| rest.contains("= |ui"));
        let Some(name) = function.or(closure).and_then(|rest| rest.split(|c: char| !c.is_alphanumeric() && c != '_').next()) else { continue };
        out.push(Body { name: name.to_string(), file, from: i, to: block_end(lines, i, "}") });
    }
    out
}

/// Every row without a picture in the right-click menus under `src`: `file:line: code`. The menus
/// are what `context_menu(|ui| …)` draws, the functions named in `also`, and what those call. Rows
/// with a check mark or a radio button have that for their picture. `allowed` lists the rows meant
/// to have none (names that are data, as spelling suggestions): the file and a part of its line.
///
/// # Errors
/// The rows to give a picture, and the entries of `allowed` that no row needs any more.
pub fn check_menus(src: &Path, also: &[&str], allowed: &[(&str, &str)]) -> Result<(), String> {
    let mut files = Vec::new();
    list(src, "", &mut files).map_err(|e| format!("can't read {}: {e}", src.display()))?;
    files.retain(|f| !f.contains("test"));
    let mut sources = Vec::new();
    for f in &files {
        sources.push(std::fs::read_to_string(src.join(f)).map_err(|e| format!("can't read {f}: {e}"))?);
    }
    let named: Vec<(&str, &str)> = files.iter().map(String::as_str).zip(sources.iter().map(String::as_str)).collect();
    let (found, menus) = bare_rows(&named, also);
    let mut out = String::new();
    if menus == 0 {
        out.push_str("no right-click menu was found: is the source folder right?\n");
    }
    let mut used = vec![false; allowed.len()];
    for (file, line, code) in found {
        match allowed.iter().position(|(f, part)| *f == file && code.contains(part)) {
            Some(i) => {
                if let Some(u) = used.get_mut(i) {
                    *u = true;
                }
            }
            None => {
                let _ = writeln!(out, "{file}:{line}: a menu row without a picture: {code}");
            }
        }
    }
    for ((file, part), _) in allowed.iter().zip(&used).filter(|(_, used)| !**used) {
        let _ = writeln!(out, "{file} has no row with {part} any more: take it off the list");
    }
    if out.is_empty() { Ok(()) } else { Err(out) }
}

/// The rows without a picture in the menus of `files` (name and source), and how many menus.
fn bare_rows(files: &[(&str, &str)], also: &[&str]) -> (Vec<(String, usize, String)>, usize) {
    let lines: Vec<Vec<&str>> = files.iter().map(|(_, s)| s.lines().take_while(|l| !l.starts_with("mod tests {")).collect()).collect();
    let all: Vec<Body> = lines.iter().enumerate().flat_map(|(f, l)| bodies(f, l)).collect();
    // Stretches still to read: the file, the first line and the last.
    let mut todo: Vec<(usize, usize, usize)> = all.iter().filter(|b| also.contains(&b.name.as_str())).map(|b| (b.file, b.from, b.to)).collect();
    for (f, l) in lines.iter().enumerate() {
        for (i, line) in l.iter().enumerate() {
            if line.contains("context_menu(|ui|") || (line.contains("Popup::context_menu(") && line.contains(".show(|ui|")) {
                todo.push((f, i, if line.trim_end().ends_with('{') { block_end(l, i, "}") } else { i }));
            }
        }
    }
    let menus = todo.len();
    let mut seen = Vec::new();
    let mut found = std::collections::BTreeSet::new();
    while let Some(at) = todo.pop() {
        if seen.contains(&at) {
            continue;
        }
        seen.push(at);
        let (f, from, to) = at;
        let (Some(l), Some((name, _))) = (lines.get(f), files.get(f)) else { continue };
        for (i, line) in l.iter().enumerate().take(to + 1).skip(from) {
            let code = line.trim();
            if code.starts_with("//") {
                continue;
            }
            for raw in NO_PICTURE {
                for (at, _) in line.match_indices(raw) {
                    let after = line[at + raw.len()..].trim_start();
                    // A row broken over lines: what it holds is on the next one.
                    let after = if after.is_empty() { l.get(i + 1).map_or("", |n| n.trim_start()) } else { after };
                    if !after.starts_with('(') {
                        found.insert((name.to_string(), i + 1, code.to_string()));
                    }
                }
            }
            // What it calls with the menu's `ui`: in this file, or the only one of that name.
            for (at, _) in line.match_indices('(') {
                let before = &line[..at];
                let start = before.rfind(|c: char| !c.is_alphanumeric() && c != '_').map_or(0, |p| p + 1);
                let called = &before[start..];
                if called.is_empty() || before[..start].ends_with(['.', '!']) || before[..start].ends_with("fn ") {
                    continue;
                }
                if !line[at..].contains("ui") {
                    continue;
                }
                let here: Vec<&Body> = all.iter().filter(|b| b.name == called && b.file == f).collect();
                let anywhere: Vec<&Body> = all.iter().filter(|b| b.name == called).collect();
                let pick = if !here.is_empty() {
                    here
                } else if anywhere.len() == 1 {
                    anywhere
                } else {
                    Vec::new()
                };
                todo.extend(pick.iter().map(|b| (b.file, b.from, b.to)));
            }
        }
    }
    (found.into_iter().collect(), menus)
}

/// In a comment on the line of a drawn cell, or on the line above it: it is no colour to choose (a
/// preview), and the words after it say what it is.
const NOT_A_CHOICE: &str = "swatch_guard:";

/// What gives a colour of the document or of a list of colours.
const COLOR_SOURCES: [&str; 6] = ["c32(", "color32(", "Color32::from_rgb(c", "Color32::from_rgb((c", "Color32::from_rgb(rgb", "Rgba::from_hex("];

/// The first two numbers of `vec2(…, …)` in `code`.
fn literal_size(code: &str) -> Option<(f32, f32)> {
    let args = code.split_once("ec2(").or_else(|| code.split_once("ec2::new("))?.1;
    let mut numbers = args.split([',', ')']).map(|n| n.trim().parse::<f32>());
    Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
}

/// The lines of `source` that draw a small square of a colour, which [`crate::swatch`] draws round.
/// Test code and lines marked `swatch_guard:` don't count.
pub fn square_swatches(source: &str) -> Vec<usize> {
    let lines: Vec<&str> = source.lines().take_while(|l| !l.starts_with("mod tests {")).collect();
    let marked = |i: usize| lines.get(i).is_some_and(|l| l.contains(NOT_A_CHOICE)) || (i > 0 && lines[i - 1].contains(NOT_A_CHOICE));
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let code = line.trim();
        if code.starts_with("//") {
            continue;
        }
        // swatch_guard: the names it looks for
        if (code.contains("color_edit_button") || code.contains("color_picker::")) && !marked(i) {
            found.push(i + 1);
        }
        if !code.contains("allocate_exact_size(") || !literal_size(code).is_some_and(|(w, h)| w <= 64.0 && h <= 40.0) {
            continue;
        }
        // The cell's colour is worked out just before it or as it is drawn, until the next cell.
        let end = (i + 1..lines.len().min(i + 14)).find(|k| lines[*k].contains("allocate_exact_size(")).unwrap_or(lines.len().min(i + 14));
        let source = lines[i.saturating_sub(6)..end].iter().any(|l| COLOR_SOURCES.iter().any(|s| l.contains(s)));
        let drawn = (i..end).find(|k| ["rect_filled(", ".rect("].iter().any(|d| lines[*k].contains(d)));
        if let Some(at) = drawn.filter(|at| source && !marked(*at) && !marked(i)) {
            found.push(at + 1);
        }
    }
    found
}

/// Checks that no source file under `src` draws a colour to choose as a square ([`square_swatches`]).
///
/// # Errors
/// Where, one line for each.
pub fn check_swatches(src: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    list(src, "", &mut files).map_err(|e| format!("can't read {}: {e}", src.display()))?;
    files.retain(|f| !f.contains("test"));
    let mut out = String::new();
    if files.is_empty() {
        out.push_str("no source was found: is the folder right?\n");
    }
    for f in &files {
        let source = std::fs::read_to_string(src.join(f)).map_err(|e| format!("can't read {f}: {e}"))?;
        for line in square_swatches(&source) {
            let _ = writeln!(out, "{f}:{line}: a square of a colour (use krub_icons::swatch, or say what it is after `{NOT_A_CHOICE}`)");
        }
    }
    if out.is_empty() { Ok(()) } else { Err(out) }
}

/// The Rust files under `dir`, as paths from the top with `/`.
fn list(dir: &Path, prefix: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            list(&entry.path(), &format!("{name}/"), out)?;
        } else if name.ends_with(".rs") {
            out.push(name);
        }
    }
    out.sort();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_row_without_a_picture_is_found() {
        let app = "\
fn tile(ui: &mut Ui) {
    if ui.button(\"not in a menu\").clicked() {}
    resp.context_menu(|ui| {
        if ui.button(\"bare\").clicked() {}
        ui.add(egui::Button::new((atom, \"pictured\")));
        ui.checkbox(&mut on, \"marked\");
        rows(app, ui);
    });
    bar.context_menu(|ui| other::more(ui));
}
fn rows(app: &mut App, ui: &mut Ui) {
    kit::list_row(ui, \"bare too\", None, false);
}
";
        let other = "pub fn more(ui: &mut Ui) {\n    ui.menu_button(\"bare as well\", |ui| {});\n}\nfn own_menu(ui: &mut Ui) {\n    ui.button(\"named\");\n}\n";
        let files = [("app.rs", app), ("other.rs", other)];
        let at = |also: &[&str]| super::bare_rows(&files, also).0.into_iter().map(|(f, l, _)| (f, l)).collect::<Vec<_>>();
        let (a, o) = ("app.rs".to_string(), "other.rs".to_string());
        assert_eq!(at(&[]), [(a.clone(), 4), (a.clone(), 12), (o.clone(), 2)]);
        assert_eq!(at(&["own_menu"]), [(a.clone(), 4), (a, 12), (o.clone(), 2), (o, 5)]);
    }

    #[test]
    fn raw_colours_and_controls_are_found_and_the_shared_ones_are_not() {
        let source = r#"
// ui.button("in a comment")
use egui::Color32;
#[cfg(test)]
mod tests;
fn pane(ui: &mut Ui) {
    let gold = Color32::from_rgb(1, 2, 3);
    if ui.button("OK").clicked() || kit::Pill::new("OK").show(ui).clicked() {}
    egui::ComboBox::from_label("x");
    kit::check(ui, &mut on, "x");
    kit::radio(ui, true, "x");
    let none = Color32::TRANSPARENT;
    MyButton::new("x");
    // pane_guard: the shadow in the preview
    let shadow = Color32::from_gray(1);
    let ink = Color32::from_gray(1); // pane_guard: the document's
}
#[cfg(test)]
mod more {
    fn t() {
        ui.button("in a test");
    }
}
fn after(ui: &mut Ui) {
    ui.add(egui::Slider::new(&mut v, 0..=1));
}
"#;
        let lines: Vec<usize> = raw_controls(source).iter().map(|(l, _)| *l).collect();
        assert_eq!(lines, [7, 8, 9, 25]);
    }

    #[test]
    fn the_list_only_shrinks() {
        let dir = std::env::temp_dir().join(format!("krub_pane_guard_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("panels")).unwrap();
        std::fs::write(dir.join("panels/a.rs"), "ui.button(x);\nui.button(y);\n").unwrap();
        std::fs::write(dir.join("panels/b.rs"), "kit::Pill::new(x);\n").unwrap();
        std::fs::write(dir.join("other.rs"), "ui.button(x);\n").unwrap();
        let run = |not_yet: &[(&str, usize)]| check(&dir, &|f| f.starts_with("panels/"), not_yet);
        assert_eq!(run(&[("panels/a.rs", 2)]), Ok(()));
        assert!(run(&[]).unwrap_err().contains("panels/a.rs:2:"), "a pane that is not on the list");
        assert!(run(&[("panels/a.rs", 1)]).is_err(), "one more than before");
        assert!(run(&[("panels/a.rs", 3)]).unwrap_err().contains("lower its number"));
        assert!(run(&[("panels/a.rs", 2), ("panels/b.rs", 0)]).unwrap_err().contains("is done"));
        assert!(run(&[("panels/a.rs", 2), ("panels/gone.rs", 1)]).unwrap_err().contains("not there any more"));
        assert!(check(&dir.join("nowhere"), &|_| true, &[]).is_err());
        // A pane's helper elsewhere counts, its neighbours don't.
        std::fs::write(dir.join("other.rs"), "fn pane_row(ui: &mut Ui) {\n    ui.link(x);\n}\nfn row(ui: &mut Ui) {\n    ui.link(x);\n}\n").unwrap();
        let e = run(&[("panels/a.rs", 2)]).unwrap_err();
        assert!(e.contains("other.rs:2:") && !e.contains("other.rs:5:"), "{e}");
        assert_eq!(run(&[("panels/a.rs", 2), ("other.rs", 1)]), Ok(()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_square_of_a_colour_is_found_and_a_round_one_is_not() {
        let source = r#"
let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
ui.painter().rect_filled(r, 2.0, c32(c));
let fill = theme::to_color32(c);
let (r, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
ui.painter().rect(r, 2.0, fill, line, Inside);
let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
// swatch_guard: a page of the preview
ui.painter().rect_filled(r, 2.0, c32(page));
let (r, _) = ui.allocate_exact_size(vec2(300.0, 90.0), Sense::hover());
ui.painter().rect_filled(r, 2.0, c32(page));
swatch::button(ui, swatch::CELL, Some(c32(c)), name, false);
egui::color_picker::color_picker_hsva_2d(ui, &mut c, alpha);
"#;
        assert_eq!(square_swatches(source), [3, 6, 13]);
    }

    #[test]
    fn the_shared_code_has_no_square_colours() {
        check_swatches(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap();
    }

    /// The panes shared by the apps are held to it too.
    #[test]
    fn the_shared_panes_use_the_kit() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        check(&src, &|f| f.ends_with("_pane.rs") || f == "pane_ui.rs", &[]).unwrap();
    }
}
