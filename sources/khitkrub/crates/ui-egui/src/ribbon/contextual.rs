use super::controls::{act, anchor_keytip, control_keytip};
use super::galleries::{paint_table_swatch, table_gallery};
use super::{Color32, SheetApp, Ui, json};

/// The Table pane (owner, 2026-12-22): the styles and their options as in the other two apps'
/// ([`krub_icons::table_pane`]), then a spreadsheet table's own: name and range, tools, slicers.
pub(super) fn table_pane(app: &mut SheetApp, ui: &mut Ui) {
    use krub_icons::table_pane::{gallery, looks, section, shown_styles};
    let Some((tname, on, style)) = app.session.active().and_then(|d| {
        let t = d.wb.active()?.table_at(d.selection.active)?;
        let on = [t.header_row && t.filter_button, t.first_col, t.totals_row, t.last_col, t.banded_rows, t.banded_cols];
        Some((t.name.clone(), on, t.style.clone()))
    }) else {
        return;
    };
    let lang = crate::i18n::current(ui.ctx());
    let tr = |s: &str| lang.tr(s).to_string();
    section(ui, "styles", lang.tr("Table Styles"), |ui| {
        let mut names: Vec<String> = (1..=6).map(|i| format!("TableStyleLight{i}")).collect();
        if !style.is_empty() && !names.contains(&style) {
            names.push(style.clone());
        }
        let current = names.iter().position(|n| *n == style);
        let shown: Vec<String> = shown_styles(names.len(), current).into_iter().filter_map(|i| names.get(i).cloned()).collect();
        let now = shown.iter().position(|n| *n == style);
        // The workbook is borrowed only while painting; the session must be free for `act` after.
        let (picked, more) = {
            let Some(d) = app.session.active() else { return };
            gallery(ui, &tr, &shown, now, &mut |ui, r, i| {
                if let Some(name) = shown.get(i) {
                    paint_table_swatch(ui, r, &d.wb, name);
                }
            })
        };
        anchor_keytip(app, ui, &more, &["table.style"]);
        if let Some(name) = picked.and_then(|i| shown.get(i)) {
            act(app, "table.style", json!({"table": tname, "style": name}));
        }
        egui::Popup::menu(&more).show(|ui| table_gallery(app, ui, "table.style", false));
        if let Some((key, on)) = looks(ui, &tr, on) {
            act(app, &format!("table.{key}"), json!({"table": tname, "on": on}));
        }
    });
    section(ui, "properties", lang.tr("Properties"), |ui| {
        let label = lang.tr("Table Name:");
        krub_icons::kit::row(ui, label.trim_end_matches(':'), |ui, _, w| {
            let field = egui::Id::unique(("gridcraft.table_name", &tname));
            if let Some(name) = crate::widgets::committed_pane_text(ui, field, label, &tname, w)
                && name != tname
            {
                act(app, "table.rename", json!({"table": tname, "name": name}));
            }
        });
        let w = krub_icons::kit::col_w(ui, 2);
        if table_pill(app, ui, "table", "Resize Table", w, "dialog:tableResize") {
            app.open_dialog("tableResize", json!({}));
        }
    });
    section(ui, "tools", lang.tr("Tools"), |ui| {
        let w = krub_icons::kit::col_w(ui, 2);
        krub_icons::kit::grid(ui, |ui| {
            if table_pill(app, ui, "duplicates", "Remove Duplicates", w, "data.removeDuplicates") {
                act(app, "data.removeDuplicates", json!({}));
            }
            if table_pill(app, ui, "table", "Convert to Range", w, "table.convertToRange") {
                act(app, "table.convertToRange", json!({"table": tname}));
            }
        });
    });
    section(ui, "slicers", lang.tr("Slicers"), |ui| {
        let w = krub_icons::kit::col_w(ui, 2);
        if table_pill(app, ui, "filter", "Insert Slicer", w, "table.insertSlicer") {
            act(app, "table.insertSlicer", json!({"table": tname}));
        }
    });
}

/// A pill of the Table pane with the key tip of control `id`; whether it was clicked.
fn table_pill(app: &SheetApp, ui: &mut Ui, icon: &str, label: &str, width: f32, id: &str) -> bool {
    let r = krub_icons::kit::Pill::new(crate::i18n::current(ui.ctx()).tr(label)).icon(icon).width(width).show(ui);
    control_keytip(app, ui, &r, id);
    r.clicked()
}

/// Sheet units are 96-dpi pixels; an inch is this many.
const PX_PER_INCH: f64 = 96.0;

/// A corner radius of `v` (the anchor's size unit) as the Shape pane's Corner radius box shows it:
/// two decimals in centimetres or inches ("0.85 cm").
pub(crate) fn corner_number(app: &SheetApp, v: f64) -> String {
    let (per, suffix) = if metric_sizes(app) { (PX_PER_INCH / 2.54, " cm") } else { (PX_PER_INCH, " in") };
    format!("{:.2}{suffix}", if v.is_finite() { v / per } else { 0.0 })
}

/// Whether sizes show in centimetres: always, as on the rulers (UNITS.1; English used to get
/// inches). The inch path stays for a possible File › Options choice later.
fn metric_sizes(_app: &SheetApp) -> bool {
    true
}

/// The shadows the shape pane's Shadow menu offers (the first removes it).
const SHADOWS: [(&str, &str, Option<gridcraft_engine::model::ShapeShadow>); 4] = [
    ("No Shadow", "pm_shadow_none", None),
    ("Outer shadow", "pm_shadow_bottom_right", Some(gridcraft_engine::model::ShapeShadow { dist: 3.0, dir: 45.0, blur: 4.0, transparency: 60.0 })),
    ("Bottom shadow", "pm_shadow_bottom", Some(gridcraft_engine::model::ShapeShadow { dist: 4.0, dir: 90.0, blur: 4.0, transparency: 60.0 })),
    ("Centered shadow", "pm_shadow_center", Some(gridcraft_engine::model::ShapeShadow { dist: 0.0, dir: 0.0, blur: 8.0, transparency: 60.0 })),
];

/// KhitKrub's colour fields, shadows and own sections for the shared object panes.
struct KhitKrub<'a> {
    app: &'a mut SheetApp,
    /// The shape the colour boxes format; `None` for a picture.
    shape: Option<u32>,
    /// The object: its kind in commands, its id and how it moves and sizes with the cells.
    kind: &'static str,
    id: u32,
    mode: gridcraft_engine::model::AnchorMode,
}

impl KhitKrub<'_> {
    fn shape(&self) -> Option<&gridcraft_engine::model::Shape> {
        let id = self.shape?;
        self.app.session.active()?.wb.active()?.shapes.iter().find(|x| x.id == id)
    }

    /// The colour in `slot` now; `None` is no fill or no outline.
    fn current(&self, slot: krub_icons::shape_pane::Slot) -> Option<Color32> {
        use gridcraft_engine::model::Color;
        use krub_icons::shape_pane::Slot;
        let sp = self.shape()?;
        let theme = &self.app.session.active()?.wb.theme;
        let color = match slot {
            Slot::Fill if sp.format.no_fill => return None,
            Slot::Line if sp.format.no_line => return None,
            Slot::Fill => sp.fill,
            Slot::Line => match sp.line {
                Color::Auto => return Some(Color32::DARK_GRAY), // pane_guard: the automatic line as the sheet draws it
                c => c,
            },
            Slot::Glow => match sp.format.glow_color {
                Color::Auto => Color::Theme(4, 0),
                c => c,
            },
        };
        color.resolve(theme).map(crate::theme::color32)
    }
}

impl krub_icons::shape_pane::Host for KhitKrub<'_> {
    fn color(&mut self, ui: &mut Ui, slot: krub_icons::shape_pane::Slot, enabled: bool) {
        use krub_icons::shape_pane::Slot;
        let Some(id) = self.shape else { return };
        let lang = crate::i18n::current(ui.ctx());
        let (key, none, name) = match slot {
            Slot::Fill => ("fill", "No Fill", "Fill color"),
            Slot::Line => ("line", "No Outline", "Line color"),
            // No "none" for a glow: a radius of 0 removes it.
            Slot::Glow => ("glowColor", "", "Glow color"),
        };
        let current = self.current(slot);
        let text = current.map_or(lang.tr("None"), |c| krub_icons::kit::color_name(c, lang == crate::i18n::Language::Th));
        let field = krub_icons::kit::Field::new(lang.tr(name), text).swatch(current);
        let r = ui.add_enabled_ui(enabled, |ui| field.show(ui)).inner;
        let theme = super::controls::theme_colors(self.app);
        let app = &mut *self.app;
        if enabled {
            egui::Popup::menu(&r).show(|ui| {
                if let Some(c) = crate::widgets::color_palette(ui, &theme, none, current) {
                    if c == "none" && slot == Slot::Glow {
                        return;
                    }
                    let v = if c == "none" { json!(null) } else { json!(c) };
                    act(app, "shape.format", json!({"id": id, key: v}));
                    ui.close();
                }
            });
        }
    }

    fn shadow(&mut self, ui: &mut Ui) {
        use krub_icons::kit::{Pic, Tile, col_w, grid};
        let Some(id) = self.shape else { return };
        let lang = crate::i18n::current(ui.ctx());
        let current = self.shape().and_then(|sp| sp.format.shadow);
        let w = col_w(ui, 3);
        let app = &mut *self.app;
        grid(ui, |ui| {
            for (label, icon, shadow) in SHADOWS {
                let on = current.map(|c| (c.dist, c.dir, c.blur)) == shadow.map(|c| (c.dist, c.dir, c.blur));
                if Tile::new(lang.tr(label), Pic::Named(icon)).on(on).width(w).show(ui).clicked() {
                    act(app, "shape.format", json!({"id": id, "shadow": shadow.map(|c| json!({"dist": c.dist, "dir": c.dir, "blur": c.blur}))}));
                }
            }
        });
    }

    fn number(&mut self, ui: &mut Ui, n: krub_icons::shape_pane::Number) -> Option<f32> {
        // Showing a value never changes it: a file can carry an object larger than the box's limit.
        let mut v = n.value;
        let field = krub_icons::num_field::NumField::new(&mut v)
            .range(n.range)
            .clamp_existing_to_range(false)
            .speed(n.speed)
            .max_decimals(2)
            .suffix(n.suffix)
            .pane(n.width, n.steps);
        // A chart is drawn again at each size: one edit, one command.
        let field = if self.kind == "chart" { field.on_commit() } else { field };
        let r = ui.add_enabled(n.enabled, field).labelled_by(n.label);
        // Enter commits the box. The keys typed with it were the box's: none reaches the grid
        // (Enter would move the active cell, Cmd+A select the sheet, text start a cell edit).
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Ime(_))));
            crate::grid::hold_typing(ui.ctx());
        }
        r.changed().then_some(v)
    }

    fn extra(&mut self, ui: &mut Ui, place: krub_icons::shape_pane::Place) {
        use krub_icons::shape_pane::Place;
        match place {
            Place::Lock => super::lock_button(self.app, ui),
            Place::SizePosition => self.with_cells(ui),
            _ => {}
        }
    }
}

impl KhitKrub<'_> {
    /// KhitKrub's own: how the object moves and sizes with the cells (owner, 2026-11-18).
    fn with_cells(&mut self, ui: &mut Ui) {
        use gridcraft_engine::model::AnchorMode;
        let lang = crate::i18n::current(ui.ctx());
        let (kind, id, mode) = (self.kind, self.id, self.mode);
        let app = &mut *self.app;
        krub_icons::pane_ui::section(ui, krub_icons::pane_ui::id("object_pane_properties"), lang.tr("With the cells"), true, |ui| {
            for (label, m, value) in [
                ("Move and size with cells", AnchorMode::MoveAndSize, "moveAndSize"),
                ("Move but don't size with cells", AnchorMode::MoveOnly, "moveOnly"),
                ("Don't move or size with cells", AnchorMode::Absolute, "absolute"),
            ] {
                if krub_icons::kit::radio(ui, mode == m, lang.tr(label)).clicked() && mode != m {
                    act(app, "object.setAnchorMode", json!({"kind": kind, "id": id, "mode": value}));
                }
            }
        });
    }
}

impl krub_icons::picture_pane::PictureHost for KhitKrub<'_> {
    /// Compress, and Save as Picture. KhitKrub's pictures have no crop and no picture styles.
    fn picture(&mut self, ui: &mut Ui) {
        use krub_icons::picture_pane::{Compress, compress, section};
        let lang = crate::i18n::current(ui.ctx());
        let id = self.id;
        let app = &mut *self.app;
        section(ui, "compress", lang.tr("Compress"), |ui| {
            let key = egui::Id::unique("compress_pictures_opts");
            let (ppi, only_this): (u32, bool) = ui.data(|d| d.get_temp(key)).unwrap_or((220, true));
            let mut c = Compress { ppi, only_this, delete_cropped: None };
            if compress(ui, &|s| lang.tr(s).to_string(), &mut c, true) {
                crate::panes::compress(app, c.ppi, c.only_this, Some(id));
            }
            ui.data_mut(|d| d.insert_temp(key, (c.ppi, c.only_this)));
        });
        section(ui, "file", lang.tr("Picture file"), |ui| {
            if krub_icons::kit::Pill::new(lang.tr("Save as Picture…")).icon("save-as").centred().show(ui).clicked() {
                app.save_picture(id);
            }
        });
    }

    fn as_host(&mut self) -> &mut dyn krub_icons::shape_pane::Host {
        self
    }
}

/// The Picture and Shape panes: the object panes shared by the three KrubOffice apps
/// ([`krub_icons::shape_pane`], [`krub_icons::picture_pane`]; owner, 2026-12-22). A picture has
/// Picture (Compress, Save as Picture) and Size and Arrange; a shape Fill and Line, Effects and
/// Size and Arrange (without Align, which the engine lacks). A chart or slicer stacks with the
/// shapes, so it has Size and Arrange. The object's tie to the cells is KhitKrub's own section.
pub(super) fn object_pane(app: &mut SheetApp, ui: &mut Ui) {
    use krub_icons::shape_pane::{Caps, Dash, Edit, Values};
    let Some(o) = app.selected_object else { return };
    let Some(sh) = app.session.active().and_then(|d| d.wb.active()) else { return };
    let Some(a) = sh.object_anchor(o) else { return };
    let shape = (o.kind == gridcraft_engine::model::ObjKind::Shape).then(|| sh.shapes.iter().find(|x| x.id == o.id).cloned()).flatten();
    let lang = crate::i18n::current(ui.ctx());
    let kind = match o.kind {
        gridcraft_engine::model::ObjKind::Chart => "chart",
        gridcraft_engine::model::ObjKind::Image => "image",
        gridcraft_engine::model::ObjKind::Slicer => "slicer",
        _ => "shape",
    };
    let metric = metric_sizes(app);
    let per = if metric { PX_PER_INCH / 2.54 } else { PX_PER_INCH };
    let keep_id = egui::Id::unique("object_pane_keep_ratio");
    let keep: bool = ui.data(|d| d.get_temp(keep_id)).unwrap_or(false);
    let fixed = |sp: &gridcraft_engine::model::Shape| {
        !matches!(
            sp.kind,
            gridcraft_engine::model::ShapeKind::Ink | gridcraft_engine::model::ShapeKind::Equation | gridcraft_engine::model::ShapeKind::Icon
        )
    };
    let caps = match &shape {
        Some(sp) if fixed(sp) => Caps {
            area: true,
            line: true,
            line_transparency: true,
            arrows: true,
            effects: true,
            rotation: true,
            flip: true,
            arrange: true,
            ..Caps::default()
        },
        Some(_) => Caps { arrange: true, ..Caps::default() },
        // Pictures, charts and slicers stack with the shapes (owner, 2026-11-28); form controls
        // stay above every object.
        None if o.kind != gridcraft_engine::model::ObjKind::Control => Caps { arrange: true, ..Caps::default() },
        None => Caps::default(),
    };
    let mut v = Values {
        width: (f64::from(a.width) / per) as f32,
        height: (f64::from(a.height) / per) as f32,
        size_suffix: if metric { " cm" } else { " in" }.into(),
        size_max: (10000.0 / per) as f32,
        keep_ratio: keep,
        locked: a.locked,
        ..Values::default()
    };
    if let Some(sp) = &shape {
        use gridcraft_engine::model::{LineDash, ShapeKind};
        let f = &sp.format;
        v.open = matches!(sp.kind, ShapeKind::Line | ShapeKind::Arrow);
        v.has_fill = !f.no_fill;
        v.fill_transparency = f.fill_transparency;
        v.has_line = !f.no_line;
        v.dash = match f.line_dash {
            LineDash::Solid => Dash::Solid,
            LineDash::Dot | LineDash::SysDot => Dash::Dotted,
            LineDash::LgDash => Dash::LongDash,
            LineDash::DashDot | LineDash::SysDashDot | LineDash::LgDashDot | LineDash::LgDashDotDot | LineDash::SysDashDotDot => Dash::DashDot,
            _ => Dash::Dashed,
        };
        v.thickness = f.line_width.unwrap_or(0.75);
        v.line_transparency = f.line_transparency;
        v.arrow_start = f.arrow_start;
        v.arrow_end = f.arrow_end || (sp.kind == ShapeKind::Arrow && !f.arrow_start);
        v.rotation = f.rotation;
        v.has_glow = f.glow_radius > 0.0;
        v.glow_radius = f.glow_radius;
        v.glow_transparency = f.glow_transparency;
        v.soft_edge = f.soft_edge;
        if sp.kind == ShapeKind::RoundedRectangle {
            let (w, h) = (f64::from(a.width), f64::from(a.height));
            v.corner = Some((gridcraft_engine::model::corner_radius(f.corner, w, h) / per) as f32);
            v.corner_max = (w.min(h).max(0.0) / 2.0 / per) as f32;
        }
    }
    let tr = |s: &str| lang.tr(s).to_string();
    let edits = {
        let mut host = KhitKrub { app: &mut *app, shape: shape.as_ref().map(|s| s.id), kind, id: o.id, mode: a.mode };
        if o.kind == gridcraft_engine::model::ObjKind::Image {
            krub_icons::picture_pane::show(ui, &v, caps, false, &tr, &mut host)
        } else if o.kind == gridcraft_engine::model::ObjKind::Chart {
            // Inside the Chart sub-panel, so without a strip of its own.
            krub_icons::shape_pane::part(ui, &v, caps, &tr, &mut host, krub_icons::shape_pane::Tab::SizePosition)
        } else {
            krub_icons::shape_pane::sections(ui, &v, caps, &tr, &mut host)
        }
    };
    for edit in edits {
        let fmt = |p: serde_json::Value| -> serde_json::Value {
            let mut p = p;
            p["id"] = json!(o.id);
            p
        };
        let dash = |d: Dash| match d {
            Dash::Solid => "solid",
            Dash::Dotted => "sysDot",
            Dash::Dashed => "dash",
            Dash::LongDash => "lgDash",
            // The pane offers neither of the last two here (`Caps::more_dashes`).
            Dash::DashDot | Dash::LongDashDot | Dash::SquareDot => "dashDot",
        };
        match edit {
            Edit::Width(w) | Edit::Height(w) => {
                let key = if matches!(edit, Edit::Width(_)) { "width" } else { "height" };
                let mut p = json!({"kind": kind, "id": o.id, key: f64::from(w) * per});
                // Keep ratio: the other side follows, in proportion.
                if keep && a.width > 0.0 && a.height > 0.0 {
                    let ratio = f64::from(a.height) / f64::from(a.width);
                    if key == "width" {
                        p["height"] = json!(f64::from(w) * per * ratio);
                    } else {
                        p["width"] = json!(f64::from(w) * per / ratio);
                    }
                }
                act(app, "object.move", p);
            }
            Edit::KeepRatio(k) => {
                ui.data_mut(|d| d.insert_temp(keep_id, k));
            }
            Edit::FillTransparency(t) => act(app, "shape.format", fmt(json!({"fillTransparency": t}))),
            Edit::LineNone => act(app, "shape.format", fmt(json!({"line": null}))),
            Edit::LineDash(d) => act(app, "shape.format", fmt(json!({"lineDash": dash(d)}))),
            Edit::Thickness(w) => act(app, "shape.format", fmt(json!({"lineWidth": w.clamp(0.25, 72.0)}))),
            Edit::LineTransparency(t) => act(app, "shape.format", fmt(json!({"lineTransparency": t}))),
            Edit::ArrowStart(on) => act(app, "shape.format", fmt(json!({"arrowStart": on}))),
            Edit::ArrowEnd(on) => act(app, "shape.format", fmt(json!({"arrowEnd": on}))),
            Edit::Rotation(r) => act(app, "shape.format", fmt(json!({"rotation": r}))),
            Edit::CornerRadius(r) => act(app, "shape.format", fmt(json!({"cornerRadius": f64::from(r.max(0.0)) * per}))),
            Edit::FlipVertical => act(app, "shape.format", fmt(json!({"flipV": !shape.as_ref().is_some_and(|s| s.format.flip_v)}))),
            Edit::FlipHorizontal => act(app, "shape.format", fmt(json!({"flipH": !shape.as_ref().is_some_and(|s| s.format.flip_h)}))),
            Edit::Order(op) => act(app, "object.order", json!({"kind": kind, "id": o.id, "op": op})),
            Edit::GlowRadius(r) => act(app, "shape.format", fmt(json!({"glowRadius": r.clamp(0.0, 150.0)}))),
            Edit::GlowTransparency(t) => act(app, "shape.format", fmt(json!({"glowTransparency": t.clamp(0.0, 100.0)}))),
            Edit::SoftEdge(r) => act(app, "shape.format", fmt(json!({"softEdge": r.clamp(0.0, 100.0)}))),
            // Align isn't offered in KhitKrub yet.
            Edit::Align(_) => {}
        }
    }
}
