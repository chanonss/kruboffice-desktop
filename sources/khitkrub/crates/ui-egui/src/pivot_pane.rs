//! The PivotTable pane, in the side panel while the active cell is in a pivot report (owner,
//! 2026-12-22). Fields: ticking one adds it (text → Rows, numbers → Values). Place fields: the four
//! areas, whose fields are dragged between and within them or moved with their menus. Report: the
//! layout, Refresh and Calculated Field. Everything runs `pivot.*` commands.

use egui::{CornerRadius, Popup, Rect, Sense, Stroke, Ui, pos2, vec2};
use krub_icons::kit::{self, Choice, Colors, Pill};
use serde_json::{Value as Json, json};

use crate::SheetApp;
use crate::i18n::{self, Language};

/// Σ Values (two or more value fields) sits in Rows or Columns; it moves only between them.
const VALUES_FIELD: &str = "Σ Values";

/// The areas with their names, as the grid shows them.
const AREAS: [(&str, &str); 4] = [("filters", "Filters"), ("columns", "Columns"), ("rows", "Rows"), ("values", "Values")];

/// Whether the active cell is inside a pivot report (so the pane should show).
pub fn active_pivot(app: &SheetApp) -> Option<String> {
    let d = app.session.active()?;
    let sh = d.wb.active()?;
    let a = d.selection.active;
    sh.pivots.iter().find(|p| p.last_range.is_some_and(|r| r.contains(a)) || p.anchor == a).map(|p| p.name.clone())
}

/// A field in an area.
#[derive(Clone, Default)]
struct Placed {
    name: String,
    /// Its settings in the report (`sort`, `group`, `func`, `showAs`).
    now: Json,
}

/// The field being dragged: its area and its place there.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Dragged {
    area: usize,
    index: usize,
}

/// Draws the pane's three sections.
pub(crate) fn show(app: &mut SheetApp, ui: &mut Ui) {
    let Some(name) = active_pivot(app) else { return };
    let lang = i18n::current(ui.ctx());
    let Some(key) = app.session.active().map(|d| (d.uid, d.revision, name.clone())) else { return };
    if app.grid.pivot_fields.as_ref().is_none_or(|(k, _)| *k != key) {
        let info = match app.session.run("pivot.fields", json!({"pivot": name})) {
            Ok(v) => v,
            Err(_) => return,
        };
        app.grid.pivot_fields = Some((key, info));
    }
    let Some((_, info)) = app.grid.pivot_fields.clone() else { return };
    let id = |s: &str| krub_icons::pane_ui::id(("pivot_pane", s));
    krub_icons::pane_ui::section(ui, id("fields"), lang.tr("PivotTable Fields"), true, |ui| fields(app, ui, &name, &info, lang));
    krub_icons::pane_ui::section(ui, id("areas"), lang.tr("Place fields"), true, |ui| areas(app, ui, &name, &info, lang));
    krub_icons::pane_ui::section(ui, id("report"), lang.tr("Report"), true, |ui| {
        let layouts = [("compact", "Compact"), ("outline", "Outline"), ("tabular", "Tabular")];
        let items = layouts.map(|(v, l)| Choice::new(v, lang.tr(l)));
        let now = layouts.iter().map(|l| l.0).find(|v| info["layout"].as_str() == Some(*v));
        let picked = kit::row(ui, lang.tr("Layout"), |ui, label, w| {
            let (resp, picked) = kit::choose(ui, lang.tr("Report Layout"), w, now, "", &items);
            let _ = resp.labelled_by(label);
            picked
        });
        if let Some(layout) = picked.filter(|p| Some(*p) != now) {
            app.run_or_alert("pivot.layout", json!({"pivot": name, "layout": layout}));
        }
        if Pill::new(lang.tr("Refresh")).icon("updateTable").show(ui).clicked() {
            app.run_or_alert("pivot.refresh", json!({"pivot": name}));
        }
        if Pill::new(lang.tr("Calculated Field…")).icon("formula").show(ui).clicked() {
            app.run_or_alert("pivot.calculatedField", json!({"pivot": name}));
        }
    });
}

/// The source's fields with a search box; a tick puts a field in the report.
fn fields(app: &mut SheetApp, ui: &mut Ui, pivot: &str, info: &Json, lang: Language) {
    let search = krub_icons::pane_ui::id("pivot_pane_search");
    let mut text = ui.data(|d| d.get_temp::<String>(search)).unwrap_or_default();
    let w = ui.available_width();
    kit::text_box(ui, search.with("box"), lang.tr("Search fields"), lang.tr("Search fields"), &mut text, w);
    let wanted = text.trim().to_lowercase();
    ui.data_mut(|d| d.insert_temp(search, text));
    let mut any = false;
    egui::ScrollArea::vertical().max_height(220.0).auto_shrink([false, true]).id_salt("pv_fields").show(ui, |ui| {
        for f in info["fields"].as_array().into_iter().flatten() {
            let name = f["name"].as_str().unwrap_or("");
            if !name.to_lowercase().contains(&wanted) {
                continue;
            }
            any = true;
            let mut on = f["areas"].as_array().is_some_and(|a| !a.is_empty());
            let r = kit::check(ui, &mut on, name);
            if r.changed() {
                let area = if f["numeric"].as_bool().unwrap_or(false) { "values" } else { "rows" };
                if on {
                    app.run_or_alert("pivot.addField", json!({"pivot": pivot, "field": name, "area": area}));
                } else {
                    app.run_or_alert("pivot.removeField", json!({"pivot": pivot, "field": name}));
                }
            }
            let samples: Vec<&str> = f["samples"].as_array().into_iter().flatten().filter_map(Json::as_str).collect();
            if !samples.is_empty() {
                r.on_hover_text(samples.join(", "));
            }
        }
    });
    if !any {
        kit::caption(ui, lang.tr("No fields found."));
    }
}

/// The fields of area `key` in order, Σ Values among them.
fn placed(info: &Json, key: &str) -> Vec<Placed> {
    let list = |key: &str| -> Vec<Placed> {
        let name = |x: &Json| x["name"].as_str().or(x["field"].as_str()).map(str::to_string);
        info[key].as_array().into_iter().flatten().filter_map(|x| Some(Placed { name: name(x)?, now: x.clone() })).collect()
    };
    let mut v = list(key);
    let values_key = if info["valuesOnRows"].as_bool().unwrap_or(false) { "rows" } else { "columns" };
    if key == values_key && info["values"].as_array().is_some_and(|a| a.len() > 1) {
        let at = info["valuesPosition"].as_u64().and_then(|p| usize::try_from(p).ok()).unwrap_or(v.len()).min(v.len());
        v.insert(at, Placed { name: VALUES_FIELD.to_string(), now: Json::Null });
    }
    v
}

/// The place `gap` (0 is above the first field) of an area whose fields are `list` means to
/// `pivot.moveField`, which counts the area's own fields without the moved one; `None` where the
/// engine can't put the field. `from` is the moved field's place when it is in this area.
fn position(area: &str, list: &[Placed], from: Option<usize>, gap: usize, values: bool) -> Option<usize> {
    let above = list.iter().enumerate().take(gap).filter(|(i, f)| Some(*i) != from && f.name != VALUES_FIELD).count();
    if values {
        // Σ Values goes anywhere among the rows, and after the last column.
        let all = list.iter().enumerate().filter(|(i, f)| Some(*i) != from && f.name != VALUES_FIELD).count();
        return match area {
            "rows" => Some(above),
            "columns" => (above == all).then_some(above),
            _ => None,
        };
    }
    // A field dropped just under Σ Values would come out above it.
    let under_values = gap.checked_sub(1).and_then(|i| list.get(i)).is_some_and(|f| f.name == VALUES_FIELD);
    (!under_values || gap == 1).then_some(above)
}

/// The four areas in two columns, each a box with its fields as pills.
fn areas(app: &mut SheetApp, ui: &mut Ui, pivot: &str, info: &Json, lang: Language) {
    let c = Colors::of(ui);
    let drag_id = krub_icons::pane_ui::id("pivot_pane_drag");
    let mut drag: Option<Dragged> = ui.data(|d| d.get_temp(drag_id));
    let lists = AREAS.map(|(key, _)| placed(info, key));
    let w = kit::col_w(ui, 2);
    // Each area's box and its pills, for the drop.
    let mut boxes: Vec<(Rect, Vec<Rect>)> = Vec::new();
    for (r, pair) in AREAS.chunks(2).enumerate() {
        // Both boxes of a row are as high as the fuller one.
        let most = lists.iter().skip(r * 2).take(2).map(Vec::len).max().unwrap_or(0).max(2);
        let h = most as f32 * (kit::PILL_H + 4.0) + 8.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = kit::GAP;
            for (col, (key, label)) in pair.iter().enumerate() {
                let area = r * 2 + col;
                let Some(list) = lists.get(area) else { continue };
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    kit::caption(ui, lang.tr(label));
                    let (frame, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                    ui.painter().rect(frame, CornerRadius::same(12), c.track, Stroke::new(1.0, c.hairline), egui::StrokeKind::Inside);
                    let inside = egui::UiBuilder::new().max_rect(frame.shrink(4.0)).id_salt(("pivot_area", *key));
                    let mut ui = ui.new_child(inside);
                    let mut pills = Vec::new();
                    for (index, f) in list.iter().enumerate() {
                        let shown = if f.name == VALUES_FIELD { lang.tr(VALUES_FIELD) } else { &f.name };
                        // Under the pill, which takes the clicks: egui gives the drag to what is behind.
                        let place = Rect::from_min_size(ui.cursor().min, vec2(w - 8.0, kit::PILL_H));
                        let held = ui.interact(place, krub_icons::pane_ui::id(("pivot_drag", *key, index)), Sense::drag());
                        let resp = Pill::new(shown).name(&format!("{shown} ▾")).menu().width(w - 8.0).show(&mut ui);
                        pills.push(resp.rect);
                        if held.drag_started() {
                            drag = Some(Dragged { area, index });
                        }
                        if held.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        }
                        Popup::menu(&resp).show(|ui| {
                            ui.set_min_width(210.0);
                            field_menu(app, ui, pivot, key, f, lang);
                        });
                    }
                    boxes.push((frame, pills));
                });
            }
        });
    }
    let Some(d) = drag else { return };
    let (pointer, released) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.any_released() || !i.pointer.any_down()));
    let moved = lists.get(d.area).and_then(|l| l.get(d.index));
    let target = pointer.zip(moved).and_then(|(p, f)| {
        let area = boxes.iter().position(|(b, _)| b.contains(p))?;
        let ((_, pills), list, (key, _)) = (boxes.get(area)?, lists.get(area)?, AREAS.get(area)?);
        let gap = pills.iter().filter(|r| r.center().y < p.y).count();
        let at = position(key, list, (area == d.area).then_some(d.index), gap, f.name == VALUES_FIELD)?;
        Some((area, gap, *key, at))
    });
    if let Some((frame, gap, pills)) = target.and_then(|(area, gap, ..)| boxes.get(area).map(|(b, pills)| (b, gap, pills))) {
        // Where it would land.
        let y = match gap.checked_sub(1).and_then(|i| pills.get(i)) {
            Some(above) => above.bottom() + 2.0,
            None => frame.top() + 3.0,
        };
        ui.painter().rect_stroke(*frame, CornerRadius::same(12), Stroke::new(1.5, c.gold_border), egui::StrokeKind::Inside);
        ui.painter().hline((frame.left() + 6.0)..=(frame.right() - 6.0), y, Stroke::new(2.0, c.gold_border));
    }
    if let (Some(p), Some(f)) = (pointer, moved) {
        // The field follows the pointer.
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, drag_id));
        let g = painter.layout_no_wrap(f.name.clone(), egui::FontId::proportional(12.0), c.text);
        let r = Rect::from_min_size(p + vec2(10.0, 6.0), g.size() + vec2(20.0, 10.0));
        painter.rect(r, CornerRadius::same(12), c.gold, Stroke::new(1.0, c.gold_border), egui::StrokeKind::Inside);
        painter.galley(pos2(r.left() + 10.0, r.top() + 5.0), g, c.text);
    }
    if released {
        if let (Some((area, _, to, at)), Some(f), Some((from, _))) = (target, moved, AREAS.get(d.area)) {
            // Dropped where it was: nothing to do.
            let kept = lists.get(area).is_some_and(|l| l.iter().take(d.index).filter(|f| f.name != VALUES_FIELD).count() == at);
            if area != d.area || !kept {
                app.run_or_alert("pivot.moveField", json!({"pivot": pivot, "field": f.name, "from": from, "to": to, "position": at}));
            }
        }
        drag = None;
    }
    ui.data_mut(|data| match drag {
        Some(d) => {
            data.insert_temp(drag_id, d);
        }
        None => data.remove::<Dragged>(drag_id),
    });
}

/// A field's menu: move it, how it is summed or sorted (the current choice in gold), remove it.
fn field_menu(app: &mut SheetApp, ui: &mut Ui, pivot: &str, area: &str, f: &Placed, lang: Language) {
    let is_values = f.name == VALUES_FIELD;
    let mut run = |ui: &mut Ui, label: &str, on: bool, command: &str, more: Json| {
        if kit::menu_item(ui, kit::Pic::None, lang.tr(label), on).clicked() {
            let mut params = json!({"pivot": pivot, "field": f.name});
            if let (Some(p), Json::Object(more)) = (params.as_object_mut(), more) {
                p.extend(more);
            }
            app.run_or_alert(command, params);
            ui.close();
        }
    };
    for (to, label) in
        [("rows", "Move to Row Labels"), ("columns", "Move to Column Labels"), ("filters", "Move to Report Filter"), ("values", "Move to Values")]
    {
        if to != area && (!is_values || matches!(to, "rows" | "columns")) {
            run(ui, label, false, "pivot.moveField", json!({"from": area, "to": to}));
        }
    }
    if is_values {
        return;
    }
    ui.separator();
    let is = |key: &str, v: &str| f.now[key].as_str() == Some(v);
    if area == "values" {
        for (func, label) in [
            ("sum", "Summarize by Sum"),
            ("count", "Summarize by Count"),
            ("average", "Summarize by Average"),
            ("max", "Summarize by Max"),
            ("min", "Summarize by Min"),
        ] {
            run(ui, label, is("func", func), "pivot.valueSettings", json!({"func": func}));
        }
        ui.separator();
        for (how, label) in [
            ("normal", "Show as No Calculation"),
            ("percentOfGrandTotal", "Show as % of Grand Total"),
            ("runningTotal", "Show as Running Total"),
            ("rank", "Show as Rank"),
        ] {
            run(ui, label, is("showAs", how), "pivot.valueSettings", json!({"showAs": how}));
        }
    } else {
        for (order, label) in [("asc", "Sort A to Z"), ("desc", "Sort Z to A")] {
            run(ui, label, is("sort", order), "pivot.sort", json!({"order": order}));
        }
        ui.separator();
        for (by, label) in [("years", "Group by Years"), ("quarters", "Group by Quarters"), ("months", "Group by Months"), ("none", "Ungroup")] {
            run(ui, label, by != "none" && is("group", by), "pivot.group", json!({"by": by}));
        }
    }
    ui.separator();
    run(ui, "Remove Field", false, "pivot.removeField", json!({"area": area}));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<Placed> {
        names.iter().map(|n| Placed { name: n.to_string(), now: Json::Null }).collect()
    }

    #[test]
    fn a_drop_counts_the_fields_above_it_without_the_moved_one() {
        let l = list(&["A", "B", "C"]);
        assert_eq!(position("rows", &l, None, 0, false), Some(0));
        assert_eq!(position("rows", &l, None, 3, false), Some(3));
        // A moved under B: one field is above it once it is out.
        assert_eq!(position("rows", &l, Some(0), 2, false), Some(1));
        // Σ Values: anywhere in Rows, last in Columns, never in Filters or Values.
        assert_eq!(position("rows", &l, None, 1, true), Some(1));
        assert_eq!(position("columns", &l, None, 1, true), None);
        assert_eq!(position("columns", &l, None, 3, true), Some(3));
        assert_eq!(position("filters", &l, None, 0, true), None);
    }
}
