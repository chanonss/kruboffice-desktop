//! Right-hand task panes: Comments, Watch Window, Selection Pane, Format Chart.

use krub_icons::kit;

use egui::{Color32, Ui, vec2};
use serde_json::{Value as Json, json};

use crate::SheetApp;
use crate::theme::{self, Tokens};

pub fn show(app: &mut SheetApp, ui: &mut Ui) {
    // The Comments pane is engine state (`review.showComments`, so agents can drive it); the other
    // panes are UI state. One pane shows at a time: opening another one closes Comments.
    if app.grid.pane.as_deref() == Some("comments") {
        app.grid.pane = None;
        app.run_or_alert("review.showComments", json!({"on": true}));
    } else if app.grid.pane.is_some() && app.session.comments_pane {
        app.run_or_alert("review.showComments", json!({"on": false}));
    }
    // Once the panel has been used it stays (owner, 2026-11-16): when the selection's pane goes
    // and nothing else is open, the side pane last used comes back instead of an empty panel.
    let ctx = ui.ctx().clone();
    if app.grid.pane.is_none() && !app.session.comments_pane && sticky(&ctx) && crate::ribbon::object_panes(app).is_empty() {
        app.grid.pane = Some(last_side(&ctx).to_string());
    }
    dock(app, ui);
}

/// A dock state key for the window being drawn: each window has its own dock.
fn key(ctx: &egui::Context, name: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::unique((ctx.viewport_id(), name))
}

/// A pane's title: the task panes (Comments, Watch Window…) and the object panes that follow the
/// selection (Table, Chart, Picture, Shape).
fn title(id: &str) -> &'static str {
    if let Some(title) = crate::ribbon::pane_title(id) {
        return title;
    }
    match id {
        "comments" => "Comments",
        "watch" => "Watch Window",
        "selection" => "Selection",
        "obj:table" => "Table",
        "obj:pivot" => "PivotTable",
        "obj:chart" => "Chart",
        "obj:picture" => "Picture",
        "obj:shape" => "Shape",
        "obj:idle" => "Format",
        _ => "",
    }
}

/// The strip button's icon for a pane.
fn strip_icon(id: &str) -> crate::icons::Icon {
    use crate::icons::Icon;
    if let Some(icon) = crate::ribbon::pane_icon(id) {
        return icon;
    }
    match id {
        "obj:table" => Icon::Table,
        "obj:pivot" => Icon::PivotTable,
        "obj:chart" => Icon::Chart,
        "obj:picture" => Icon::Picture,
        "obj:shape" | "obj:idle" => Icon::Shapes,
        "comments" => Icon::Comment,
        "watch" => Icon::ZoomSelection,
        _ => Icon::SheetList,
    }
}

/// Every pane's width (owner, 2026-12-06, as KhianKrub's side panel): one width for all of them,
/// so switching panes never moves the sheet; no drag handle.
pub const PANE_W: f32 = 280.0;

/// Whether an object pane shows: while the selection asks for it, unless its × closed it (until
/// the selection no longer asks). While a mouse button is held, and on the frame it is released,
/// it stays as it was, so a press doesn't move the sheet under the pointer.
fn follow(ctx: &egui::Context, id: &'static str, active: bool) -> bool {
    let (closed, shown) = (key(ctx, ("pane_closed", id)), key(ctx, ("pane_shown", id)));
    let held = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
    let before = ctx.data(|d| d.get_temp::<bool>(shown).unwrap_or(false));
    let show = if held && before != active {
        before
    } else if active {
        !ctx.data(|d| d.get_temp::<bool>(closed).unwrap_or(false))
    } else {
        ctx.data_mut(|d| d.remove::<bool>(closed));
        false
    };
    ctx.data_mut(|d| d.insert_temp(shown, show));
    show
}

/// Hide the object pane `id` (`"table"`, `"chart"`…) until the selection no longer asks for it;
/// the dock doesn't stay open for it either.
pub fn close_object_pane(ctx: &egui::Context, id: &str) {
    let (closed, sticky) = (key(ctx, ("pane_closed", id)), key(ctx, "dock_sticky"));
    ctx.data_mut(|d| {
        d.insert_temp(closed, true);
        d.insert_temp(sticky, false);
    });
}

/// The panes open now: the object panes the selection asks for, the placeholder that keeps the
/// dock open once it has been used, then the task pane.
pub fn open_panes(app: &SheetApp, ctx: &egui::Context) -> Vec<&'static str> {
    let wanted = crate::ribbon::object_panes(app);
    let mut v: Vec<&'static str> = ["table", "pivot", "chart", "picture", "shape"]
        .into_iter()
        .filter(|id| follow(ctx, id, wanted.contains(id)))
        .map(|id| match id {
            "table" => "obj:table",
            "pivot" => "obj:pivot",
            "chart" => "obj:chart",
            "picture" => "obj:picture",
            _ => "obj:shape",
        })
        .collect();
    let task = app.grid.pane.as_deref().or_else(|| app.session.comments_pane.then_some("comments"));
    let task = task.and_then(|p| ["comments", "watch", "selection"].into_iter().chain(crate::ribbon::SIDE_PANES).find(|k| *k == p));
    // Once an object pane has been open the dock stays open (owner, 2026-11-16): with nothing
    // selected it shows a placeholder at the same width, so the sheet doesn't move each time the
    // selection comes and goes. Its × closes the dock until an object is chosen again.
    let sticky = key(ctx, "dock_sticky");
    if !v.is_empty() {
        ctx.data_mut(|d| d.insert_temp(sticky, true));
    }
    v.extend(task);
    v
}

/// Whether the dock has been used and not hidden since (see [`open_panes`]).
fn sticky(ctx: &egui::Context) -> bool {
    let k = key(ctx, "dock_sticky");
    ctx.data(|d| d.get_temp::<bool>(k).unwrap_or(false))
}

/// The side pane last shown, which the panel button and an emptied dock bring back.
fn last_side(ctx: &egui::Context) -> &'static str {
    let k = key(ctx, "dock_last_side");
    ctx.data(|d| d.get_temp::<&'static str>(k)).unwrap_or(crate::ribbon::FORMAT_PANE)
}

/// Whether the side panel shows (the bar's panel button is lit).
pub fn panel_shown(ctx: &egui::Context) -> bool {
    active_pane(ctx).is_some()
}

/// Show or hide the side panel, as the bar's panel button does: hiding closes every pane (the
/// selection's too, until it changes); showing brings back the side pane last used.
pub fn toggle_panel(app: &mut SheetApp, ctx: &egui::Context) {
    if panel_shown(ctx) {
        for obj in ["table", "pivot", "chart", "picture", "shape"] {
            close_object_pane(ctx, obj);
        }
        if app.session.comments_pane {
            app.run_or_alert("review.showComments", json!({"on": false}));
        }
        app.grid.pane = None;
        let k = key(ctx, "dock_active");
        ctx.data_mut(|d| d.insert_temp::<Option<&'static str>>(k, None));
    } else {
        open_side_pane(app, ctx, last_side(ctx));
    }
}

/// A menu, a double-click or `ui.openDialog` asks for a selected object's pane by putting its name
/// (`"obj:chart"`) in `grid.pane`: that brings the pane to the front once, even after its × closed it.
fn show_asked_object_pane(app: &mut SheetApp, ctx: &egui::Context) {
    let asked = app.grid.pane.as_deref().and_then(|p| ["obj:chart", "obj:picture", "obj:pivot"].into_iter().find(|id| *id == p));
    let Some(id) = asked else { return };
    app.grid.pane = None;
    let (closed, pick) = (key(ctx, ("pane_closed", id.trim_start_matches("obj:"))), key(ctx, "dock_pick"));
    ctx.data_mut(|d| {
        d.remove::<bool>(closed);
        d.insert_temp(pick, Some(id));
    });
}

/// Bring side pane `id` (`"fmtCells"`…) to the front of the panel.
pub fn open_side_pane(app: &mut SheetApp, ctx: &egui::Context, id: &'static str) {
    app.grid.pane = Some(id.to_string());
    let k = key(ctx, "dock_pick");
    ctx.data_mut(|d| d.insert_temp(k, Some(id)));
}

/// The bar's button that shows or hides the side panel (KhianKrub's, original artwork): a window
/// with its right side marked off, filled while the panel shows. Returns whether it was clicked.
pub fn panel_toggle(ui: &mut Ui, ink: Color32, hover: Color32, label_show: &str, label_hide: &str) -> bool {
    let shown = panel_shown(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 5.0, hover);
    }
    let s = 20.0 / 24.0;
    let o = r.center() - vec2(10.0, 10.0);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    let stroke = egui::Stroke::new(1.5, ink);
    if shown {
        ui.painter().rect_filled(egui::Rect::from_min_max(at(15.0, 5.0), at(21.0, 19.0)), 1.5, ink.gamma_multiply(0.55));
    }
    ui.painter().rect_stroke(egui::Rect::from_min_max(at(3.0, 5.0), at(21.0, 19.0)), 2.0, stroke, egui::StrokeKind::Middle);
    ui.painter().line_segment([at(15.0, 5.0), at(15.0, 19.0)], stroke);
    let label = if shown { label_hide } else { label_show };
    let resp = resp.on_hover_text(label);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, shown, label));
    resp.clicked()
}

/// The pane the dock shows now (`"obj:table"`, `"comments"`…), if any.
pub fn active_pane(ctx: &egui::Context) -> Option<&'static str> {
    let active = key(ctx, "dock_active");
    ctx.data(|d| d.get_temp::<Option<&'static str>>(active)).flatten()
}

/// The right-hand dock (owner, 2026-11-16, as in KhianKrub and PhutKrub): one pane at a time at
/// one width, with a strip of buttons on its outer edge for every open pane. A pane that opens
/// comes to the front, but an object pane never covers an open task pane (it waits in the
/// strip); a strip button brings its pane back; closing the front pane shows the one before it.
fn dock(app: &mut SheetApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    show_asked_object_pane(app, &ctx);
    let (order_id, prev_id, active_id) = (key(&ctx, "dock_order"), key(&ctx, "dock_prev"), key(&ctx, "dock_active"));
    let open = open_panes(app, &ctx);
    let prev: Vec<&'static str> = ctx.data(|d| d.get_temp(prev_id)).unwrap_or_default();
    let mut order: Vec<&'static str> = ctx.data(|d| d.get_temp(order_id)).unwrap_or_default();
    let front = |order: &mut Vec<&'static str>, id: &'static str| {
        order.retain(|o| *o != id);
        order.insert(0, id);
    };
    // A tool (Comments, Watch Window…) stays in front of the selection's pane; a side pane
    // doesn't: the selection's pane comes to the front (as in KhianKrub).
    let tool_open = open.iter().any(|id| !id.starts_with("obj:") && !crate::ribbon::SIDE_PANES.contains(id));
    for id in open.iter().rev().filter(|id| id.starts_with("obj:") && !prev.contains(id)) {
        if tool_open {
            order.retain(|o| o != id);
            order.push(id);
        } else {
            front(&mut order, id);
        }
    }
    for id in open.iter().filter(|id| !id.starts_with("obj:") && !prev.contains(id)) {
        front(&mut order, id);
    }
    // A pane picked in the title's menu or with a ribbon button.
    let k = key(&ctx, "dock_pick");
    if let Some(pick) = ctx.data_mut(|d| d.remove_temp::<Option<&'static str>>(k)).flatten() {
        front(&mut order, pick);
    }
    ctx.data_mut(|d| d.insert_temp(prev_id, open.clone()));
    let active = order.iter().copied().find(|id| open.contains(id)).or_else(|| open.first().copied());
    if let Some(id) = active {
        front(&mut order, id);
        if crate::ribbon::SIDE_PANES.contains(&id) {
            let k = key(&ctx, "dock_last_side");
            ctx.data_mut(|d| d.insert_temp(k, id));
        }
    }
    ctx.data_mut(|d| {
        d.insert_temp(order_id, order);
        d.insert_temp(active_id, active);
    });
    // Closing, it slides out with what it showed last.
    let last_id = key(&ctx, "dock_last_shown");
    if let Some(id) = active {
        ctx.data_mut(|d| d.insert_temp(last_id, id));
    }
    let Some(place) = crate::floating::place(app, ui, PANE_W, active.is_some()) else { return };
    let Some(pane) = active.or_else(|| ctx.data(|d| d.get_temp::<&'static str>(last_id))) else { return };
    crate::floating::side_pane(app, ui, place, egui::Margin::same(10), |app, ui| {
        ui.set_max_width(ui.available_width());
        title_row(app, ui, pane, &open);
        ui.add_space(6.0);
        egui::ScrollArea::vertical().id_salt(("task_pane_scroll", pane)).auto_shrink([false, false]).show(ui, |ui| match pane {
            "comments" => crate::comments_pane::show(app, ui),
            "watch" => watch(app, ui),
            "selection" => crate::selection_pane::show(app, ui),
            side if crate::ribbon::SIDE_PANES.contains(&side) => crate::ribbon::show_pane(app, ui, side),
            obj => {
                if let Some(obj) = obj.strip_prefix("obj:") {
                    crate::ribbon::object_pane(app, ui, obj);
                }
            }
        });
    });
}

/// Compress Pictures options, matching Word/PowerPoint/Excel: target resolution (330/220/150/96
/// ppi) and apply to the active cell's picture or all pictures in the workbook. The ribbon's
/// menu; a floating picture's are in the Picture pane.
pub(crate) fn compress_menu(app: &mut SheetApp, ui: &mut Ui) {
    let lang = crate::i18n::current(ui.ctx());
    let has_cell_pic = app.session.active().and_then(|d| d.wb.active().map(|sh| sh.cell_pictures.contains_key(&d.selection.active))).unwrap_or(false);
    let can_single = has_cell_pic;
    let id = egui::Id::unique("compress_pictures_opts");
    let (mut ppi, mut only_selected): (u32, bool) = ui.data_mut(|d| d.get_temp(id).unwrap_or((220, true)));
    if !can_single {
        only_selected = false;
    }
    ui.set_width(360.0);
    kit::caption(ui, lang.tr("Compression options"));
    ui.add_enabled_ui(can_single, |ui| kit::check(ui, &mut only_selected, lang.tr("Apply only to this picture")));
    ui.add_space(4.0);
    kit::caption(ui, lang.tr("Resolution"));
    for (v, label) in [
        (330, lang.tr("HD (330 ppi): good quality for high-definition displays")),
        (220, lang.tr("Print (220 ppi): excellent quality on most printers and screens")),
        (150, lang.tr("Web (150 ppi): good for web pages and projectors")),
        (96, lang.tr("E-mail (96 ppi): minimise document size for sharing")),
    ] {
        if kit::radio(ui, ppi == v, label).clicked() {
            ppi = v;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, (ppi, only_selected)));
    ui.add_space(6.0);
    if kit::Pill::new(lang.tr("Compress")).centred().show(ui).clicked() {
        compress(app, ppi, only_selected && can_single, None);
        ui.close();
    }
}

/// Compresses pictures to `ppi`: with `single` only picture `target` (the active cell's without
/// one), else the workbook's; the result shows in the notice strip.
pub(crate) fn compress(app: &mut SheetApp, ppi: u32, single: bool, target: Option<u32>) {
    let lang = app.ui.language;
    let mut params = serde_json::Map::new();
    params.insert("ppi".into(), json!(ppi));
    params.insert("all".into(), json!(!single));
    if single && let Some(id) = target {
        params.insert("id".into(), json!(id));
    }
    let (text, kind) = match app.session.run("picture.compress", Json::Object(params)) {
        Ok(r) => {
            let kb = |v: &Json| v.as_u64().unwrap_or(0) / 1024;
            let text = match r["pictures"].as_u64().unwrap_or(0) {
                0 => lang.tr("Pictures are already at or below that resolution").to_string(),
                n => lang
                    .tr("Compressed {n} picture(s): {before} KB → {after} KB")
                    .replace("{n}", &n.to_string())
                    .replace("{before}", &kb(&r["before"]).to_string())
                    .replace("{after}", &kb(&r["after"]).to_string()),
            };
            (text, crate::NoticeKind::Info)
        }
        Err(e) => (e.to_string(), crate::NoticeKind::Warning),
    };
    app.notice = Some(crate::Notice { text, kind, action: None });
}

/// The panel's title row (KhianKrub's): the pane's icon and name as a menu of the panes there are
/// to show (the four side panes, then the selection's pane and an open tool), and × for a tool or
/// the selection's pane.
fn title_row(app: &mut SheetApp, ui: &mut Ui, pane: &'static str, open: &[&'static str]) {
    let t = Tokens::get(ui.ctx());
    let lang = crate::i18n::current(ui.ctx());
    let mut pick: Option<&'static str> = None;
    ui.horizontal(|ui| {
        let label = lang.tr(title(pane)).to_string();
        let font = theme::ui_bold(15.0);
        let galley = ui.painter().layout_no_wrap(label.clone(), font, t.text);
        let w = (galley.size().x + 26.0 + 22.0).min(ui.available_width() - 30.0);
        let (r, resp) = ui.allocate_exact_size(vec2(w, 28.0), egui::Sense::click());
        if resp.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) {
            ui.painter().rect_filled(r, 5.0, t.hover);
        }
        crate::widgets::paint_icon(
            ui,
            egui::Rect::from_center_size(egui::pos2(r.min.x + 13.0, r.center().y), vec2(18.0, 18.0)),
            strip_icon(pane),
            t.text,
        );
        let gs = galley.size();
        ui.painter().galley(egui::pos2(r.min.x + 26.0, r.center().y - gs.y / 2.0), galley, t.text);
        crate::widgets::paint_icon(
            ui,
            egui::Rect::from_center_size(egui::pos2(r.max.x - 10.0, r.center().y), vec2(10.0, 10.0)),
            crate::icons::Icon::Chevron,
            t.text_dim,
        );
        let resp = resp.on_hover_text(lang.tr("Choose what this panel shows"));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{label}, {}", lang.tr("panel menu"))));
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(230.0);
            let others: Vec<&'static str> = open.iter().copied().filter(|id| !crate::ribbon::SIDE_PANES.contains(id)).collect();
            for id in crate::ribbon::SIDE_PANES.into_iter().chain(others) {
                if crate::widgets::icon_menu_item(ui, strip_icon(id), lang.tr(title(id)), 220.0).clicked() {
                    pick = Some(id);
                    ui.close();
                }
            }
            // The report's pane after its × closed it.
            if !open.contains(&"obj:pivot") && crate::pivot_pane::active_pivot(app).is_some() {
                ui.separator();
                if crate::widgets::icon_menu_item(ui, strip_icon("obj:pivot"), lang.tr(title("obj:pivot")), 220.0).clicked() {
                    app.grid.pane = Some("obj:pivot".to_string());
                    ui.close();
                }
            }
            // The sheet's objects, from any pane.
            if !open.contains(&"selection") {
                ui.separator();
                if crate::widgets::icon_menu_item(ui, strip_icon("selection"), lang.tr(title("selection")), 220.0).clicked() {
                    pick = Some("selection");
                    ui.close();
                }
            }
        });
        if !crate::ribbon::SIDE_PANES.contains(&pane) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::widgets::icon_button(ui, crate::icons::Icon::Close, t.text_dim, "Close", vec2(22.0, 22.0)).clicked() {
                    match pane.strip_prefix("obj:") {
                        Some(obj) => {
                            close_object_pane(ui.ctx(), obj);
                            // The panel stays, with the side pane last used.
                            app.grid.pane = Some(last_side(ui.ctx()).to_string());
                        }
                        None => {
                            if pane == "comments" {
                                app.run_or_alert("review.showComments", json!({"on": false}));
                            }
                            app.grid.pane = Some(last_side(ui.ctx()).to_string());
                        }
                    }
                }
            });
        }
    });
    if let Some(id) = pick {
        if crate::ribbon::SIDE_PANES.contains(&id) {
            open_side_pane(app, ui.ctx(), id);
        } else {
            if id == "selection" {
                app.grid.pane = Some(id.to_string());
            }
            let k = key(ui.ctx(), "dock_pick");
            ui.ctx().data_mut(|d| d.insert_temp(k, Some(id)));
        }
    }
}

/// Adds the active cell, lists the watched cells with their values and formulas, goes to one when
/// it is clicked, and removes one with its ×.
fn watch(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let (sheet, active) = app
        .session
        .active()
        .and_then(|d| Some((gridcraft_engine::formula::quote_sheet(&d.wb.active()?.name).to_string(), d.selection.active.a1())))
        .unwrap_or_default();
    let here = format!("{sheet}!{active}");
    if kit::Pill::new(lang.tr("Watch the Active Cell")).icon("plus").centred().show(ui).clicked() && !sheet.is_empty() {
        app.run_or_alert("formulas.watchWindow", json!({"add": here}));
    }
    ui.add_space(6.0);
    let list = app.session.run("formulas.watchWindow", json!({})).unwrap_or(Json::Null);
    let list = list.as_array().cloned().unwrap_or_default();
    if list.is_empty() {
        kit::caption(ui, lang.tr("No cells watched yet. Select a cell and add it to keep its value in sight."));
        return;
    }
    let c = kit::Colors::of(ui);
    let (cols, gap, pad, close) = ([0.28, 0.32, 0.40], 6.0, 10.0, 22.0);
    // The three columns between the row's ends and its ×.
    let column = |r: egui::Rect, i: usize| {
        let room = r.width() - pad * 2.0 - close;
        let left = r.left() + pad + room * cols.iter().take(i).sum::<f32>();
        let width = room * cols.get(i).copied().unwrap_or(0.0) - gap;
        egui::Rect::from_min_size(egui::pos2(left, r.top()), vec2(width.max(1.0), r.height()))
    };
    let put = |ui: &Ui, r: egui::Rect, text: &str, size: f32, ink: egui::Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), theme::ui_font(size), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
        let g = ui.painter().layout_job(job);
        ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, ink);
    };
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), egui::Sense::hover());
    let heads = [lang.tr("Cell"), lang.tr("Value"), lang.tr("Formula")];
    for (i, h) in heads.into_iter().enumerate() {
        put(ui, column(head, i), h, 11.0, c.muted);
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    for w in list {
        let text = |k: &str| w[k].as_str().unwrap_or("").to_string();
        let (cell, value, formula) = (text("cell"), text("value"), text("formula"));
        let said = [cell.as_str(), &value, &formula].join(" ").trim_end().to_string();
        let row = krub_icons::parts::ListRow::new("").said(&said).on(cell == here).show(ui).response;
        // A cell of this sheet by its address alone.
        let short = cell.strip_prefix(&sheet).and_then(|s| s.strip_prefix('!')).unwrap_or(&cell);
        for (i, s) in [short, &value, &formula].into_iter().enumerate() {
            put(ui, column(row.rect, i), s, 12.0, c.text);
        }
        let at = egui::pos2(row.rect.right() - pad - 4.0, row.rect.center().y);
        let remove = krub_icons::parts::close_button(ui, at, lang.tr("Delete")).clicked();
        if remove {
            app.run_or_alert("formulas.watchWindow", json!({"remove": cell}));
        } else if row.on_hover_text(&said).clicked() {
            app.run_or_alert("edit.goTo", json!({"reference": cell}));
        }
    }
}
