//! The Chart pane (owner, 2026-11-19): the shared chart pane (`krub_icons::chart_pane`) for the
//! selected chart. Its Chart sub-panel holds everything the Chart Design tab and the Format Chart Area
//! pane had (owner, 2026-12-22): the type, the elements, colours and layouts, the data, Size and
//! Arrange. Fill and Line, Effects and Text format the part chosen in the list, through
//! `chart.format`.

use egui::Ui;
use gridcraft_engine::cmd::insert::chart_kind;
use gridcraft_engine::model::{Chart, ChartKind, LegendPos};
use krub_chart_format::{Color, Part};
use krub_icons::chart_pane::section;
use krub_icons::kit;
use serde_json::{Value as Json, json};

use crate::SheetApp;
use crate::i18n::Language;

/// The selected chart on the active sheet.
fn selected(app: &SheetApp) -> Option<Chart> {
    let id = app.selected_chart()?;
    app.session.active().and_then(|d| d.wb.active().and_then(|s| s.charts.iter().find(|c| c.id == id).cloned()))
}

/// The parts of `c` for the pane's list: the chart and plot areas, the title and legend when
/// shown, the axes and gridlines of a chart with axes, then each series.
pub(crate) fn parts(c: &Chart, tr: &dyn Fn(&str) -> String) -> Vec<(Part, String)> {
    let mut v = vec![(Part::ChartArea, tr("Chart Area")), (Part::PlotArea, tr("Plot Area"))];
    if c.title.as_deref().is_some_and(|t| !t.is_empty()) {
        v.push((Part::Title, tr("Chart Title")));
    }
    if c.legend != LegendPos::None {
        v.push((Part::Legend, tr("Legend")));
    }
    let round = matches!(c.kind, ChartKind::Pie | ChartKind::Doughnut | ChartKind::Sunburst | ChartKind::Treemap | ChartKind::Funnel);
    if !round {
        v.push((Part::CategoryAxis, tr("Horizontal Axis")));
        v.push((Part::ValueAxis, tr("Vertical Axis")));
        if c.gridlines {
            v.push((Part::Gridlines, tr("Gridlines")));
        }
    }
    for (i, s) in c.series.iter().enumerate().take(krub_chart_format::MAX_SERIES) {
        // A series named by a cell reference shows its number; a literal name shows itself.
        let name = s.name.as_deref().map(str::trim).filter(|n| !n.is_empty() && !n.contains('!')).map(|n| n.trim_matches('"').to_string());
        v.push((Part::Series(i), name.unwrap_or_else(|| tr("Series {n}").replace("{n}", &(i + 1).to_string()))));
    }
    v
}

/// The six types with a tile, in `krub_icons::chart_pane::MAIN_TYPES`' order: the `chart.set` type,
/// then its arrangements as `(subtype, name)`, the one a tile picks first.
const MAIN: [(&str, &[(&str, &str)]); 6] = [
    ("column", BARS),
    ("bar", BARS),
    ("line", &[("markers", "With Markers"), ("", "No Markers"), ("stacked", "Stacked")]),
    ("area", &[("", "Not Stacked"), ("stacked", "Stacked"), ("stacked100", "100% Stacked")]),
    ("pie", &[("", "")]),
    ("doughnut", &[("", "")]),
];
const BARS: &[(&str, &str)] = &[("", "Clustered"), ("stacked", "Stacked"), ("stacked100", "100% Stacked")];

/// Every other type the app draws, as `(type, subtype, name)`; an empty name is a line between groups.
const OTHERS: [(&str, &str, &str); 15] = [
    ("scatter", "", "Scatter"),
    ("scatter", "lines", "Scatter with Lines"),
    ("bubble", "", "Bubble"),
    ("radar", "", "Radar"),
    ("", "", ""),
    ("histogram", "", "Histogram"),
    ("boxWhisker", "", "Box & Whisker"),
    ("waterfall", "", "Waterfall"),
    ("funnel", "", "Funnel"),
    ("", "", ""),
    ("treemap", "", "Treemap"),
    ("sunburst", "", "Sunburst"),
    ("", "", ""),
    ("stock", "", "Stock"),
    ("combo", "", "Combo"),
];

/// The names of the colour sets, in `gridcraft_engine::cmd::extra::PALETTES`' order.
const PALETTE_NAMES: [&str; 8] = ["Colorful", "Monochrome", "Accent 1", "Accent 2", "Accent 3", "Accent 4", "Accent 5", "Accent 6"];

struct Host<'a> {
    app: &'a mut SheetApp,
    chart: &'a Chart,
    locked: bool,
    lang: Language,
}

/// A colour field `width` wide with the theme's palette in its menu, and a row called `none` in it
/// unless that is empty; the colour picked (`"none"` for that row).
fn color_field(app: &SheetApp, ui: &mut Ui, name: &str, current: Option<Color>, none: &str, enabled: bool) -> Option<String> {
    let lang = crate::i18n::current(ui.ctx());
    let swatch = current.map(crate::theme::color32);
    let text = swatch.map_or(lang.tr("Automatic"), |c| kit::color_name(c, lang == Language::Th));
    let r = ui.add_enabled_ui(enabled, |ui| kit::Field::new(name, text).swatch(swatch).show(ui)).inner;
    let mut picked = None;
    if enabled && ui.is_enabled() {
        let theme = crate::ribbon::theme_colors_for(app);
        egui::Popup::menu(&r).show(|ui| {
            picked = crate::widgets::color_palette(ui, &theme, none, swatch);
            if picked.is_some() {
                ui.close();
            }
        });
    }
    picked
}

impl krub_icons::chart_pane::Host for Host<'_> {
    fn color(&mut self, ui: &mut Ui, _key: &'static str, name: &str, current: Option<Color>, enabled: bool) -> Option<Color> {
        color_field(self.app, ui, name, current, "", enabled).and_then(|c| krub_chart_format::parse_hex(&c))
    }

    fn chart(&mut self, ui: &mut Ui) {
        ui.add_enabled_ui(!self.locked, |ui| {
            self.types(ui);
            section(ui, "elements", self.tr("Chart Elements"), |ui| self.elements(ui));
            section(ui, "colors", self.tr("Colors and Layout"), |ui| self.looks(ui));
            section(ui, "data", self.tr("Data"), |ui| self.data(ui));
        });
        // Size, Arrange, Lock and With the cells, as the other objects have them.
        crate::ribbon::object_format_pane(self.app, ui);
        let id = self.chart.id;
        ui.add_space(4.0);
        ui.add_enabled_ui(!self.locked, |ui| {
            if kit::Pill::new(&self.tr("Delete Chart")).icon("delete").centred().show(ui).clicked() {
                self.app.run_or_alert("chart.delete", json!({"chart": id}));
                self.app.selected_object = None;
            }
        });
    }
}

impl Host<'_> {
    fn tr(&self, s: &str) -> String {
        self.lang.tr(s).to_string()
    }

    /// Runs `chart.set` with `key` set to `value`.
    fn set(&mut self, key: &str, value: Json) {
        let mut p = json!({"chart": self.chart.id});
        p[key] = value;
        self.app.run_or_alert("chart.set", p);
    }

    fn types(&mut self, ui: &mut Ui) {
        use krub_icons::chart_icons::id_for;
        use krub_icons::chart_pane::{TypePick, Types, types};
        let kind = self.chart.kind;
        let is = |t: &str, sub: &str| !t.is_empty() && chart_kind(t, sub) == kind;
        let main = MAIN.iter().position(|(t, subs)| subs.iter().any(|(s, _)| is(t, s)));
        let (t, subs) = main.and_then(|i| MAIN.get(i)).copied().unwrap_or(("", &[]));
        let arrangements: Vec<(&str, String)> = subs.iter().map(|(s, n)| (id_for(t, s).unwrap_or(""), self.tr(n))).collect();
        let others: Vec<(&str, String)> =
            OTHERS.iter().map(|(t, s, n)| (id_for(t, s).unwrap_or(""), if n.is_empty() { String::new() } else { self.tr(n) })).collect();
        let shown = Types {
            main,
            others: &others,
            other: OTHERS.iter().position(|(t, s, _)| is(t, s)),
            arrangements: &arrangements,
            arrangement: subs.iter().position(|(s, _)| is(t, s)),
        };
        let lang = self.lang;
        let picked = match types(ui, &shown, &|s| lang.tr(s).to_string()) {
            Some(TypePick::Main(i)) => MAIN.get(i).and_then(|(t, subs)| Some((*t, subs.first()?.0))),
            Some(TypePick::Other(i)) => OTHERS.get(i).map(|(t, s, _)| (*t, *s)),
            Some(TypePick::Arrangement(i)) => subs.get(i).map(|(s, _)| (t, *s)),
            None => None,
        };
        if let Some((t, sub)) = picked {
            self.app.run_or_alert("chart.set", json!({"chart": self.chart.id, "type": t, "subtype": sub}));
        }
    }

    /// A title typed in place: it is set when the box is left, and Escape keeps the old one.
    fn title(&mut self, ui: &mut Ui, label: &str, key: &str, now: Option<&str>) {
        let label = self.tr(label);
        let now = now.unwrap_or("");
        let field = egui::Id::unique(("gridcraft.chart_text", key, self.chart.id));
        let typed = kit::row(ui, &label, |ui, _, w| crate::widgets::committed_pane_text(ui, field, &label, now, w));
        if let Some(text) = typed.filter(|t| t != now) {
            self.set(key, if text.is_empty() { Json::Null } else { json!(text) });
        }
    }

    /// A whole number of the round charts; one edit is one `chart.set`.
    fn whole(&mut self, ui: &mut Ui, label: &str, key: &str, now: u32, range: std::ops::RangeInclusive<u32>, suffix: &str) {
        let label = self.tr(label);
        let steps = [self.tr("Increase"), self.tr("Decrease")];
        let mut v = now;
        kit::row(ui, &label, |ui, id, w| {
            let field =
                krub_icons::num_field::NumField::new(&mut v).range(range).speed(1.0).suffix(suffix).pane(w, [&steps[0], &steps[1]]).on_commit();
            let r = ui.add(field).labelled_by(id);
            // Enter commits the box and must not also move the active cell.
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                crate::grid::hold_typing(ui.ctx());
            }
        });
        if v != now {
            self.set(key, json!(v));
        }
    }

    fn elements(&mut self, ui: &mut Ui) {
        let c = self.chart;
        self.title(ui, "Chart Title", "title", c.title.as_deref());
        let round = matches!(c.kind, ChartKind::Pie | ChartKind::Doughnut | ChartKind::Sunburst | ChartKind::Treemap | ChartKind::Funnel);
        if !round {
            self.title(ui, "Horizontal axis title", "xTitle", c.x_title.as_deref());
            self.title(ui, "Vertical axis title", "yTitle", c.y_title.as_deref());
        }
        let places = [
            (LegendPos::None, "None", "none"),
            (LegendPos::Bottom, "Bottom", "bottom"),
            (LegendPos::Top, "Top", "top"),
            (LegendPos::Left, "Left", "left"),
            (LegendPos::Right, "Right", "right"),
        ];
        let lang = self.lang;
        let legend = kit::row(ui, lang.tr("Legend"), |ui, id, w| {
            let items = places.map(|(p, n, _)| kit::Choice::new(p, lang.tr(n)));
            let (r, picked) = kit::choose(ui, lang.tr("Legend"), w, Some(c.legend), "", &items);
            let _ = r.labelled_by(id);
            picked
        });
        if let Some((_, _, v)) = legend.filter(|p| *p != c.legend).and_then(|p| places.iter().find(|(q, _, _)| *q == p)) {
            self.set("legend", json!(v));
        }
        let table = c.data_table.as_ref();
        let supported = c.supports_data_table();
        let state = if table.is_some() { "Shown" } else { "None" };
        let r = kit::row(ui, lang.tr("Data table"), |ui, id, w| {
            ui.add_enabled_ui(supported, |ui| kit::Field::new(lang.tr("Data table"), lang.tr(state)).width(w).show(ui)).inner.labelled_by(id)
        });
        if supported {
            let mut change = None;
            egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(200.0);
                let mut on = table.is_some();
                if kit::check(ui, &mut on, lang.tr("Show data table")).changed() {
                    change = Some(("dataTable", on));
                }
                ui.add_enabled_ui(on, |ui| {
                    for (label, key, on) in [
                        ("Legend keys", "dataTableKeys", table.is_some_and(|t| t.show_keys)),
                        ("Horizontal borders", "dataTableHorizontalBorder", table.is_some_and(|t| t.horizontal_border)),
                        ("Vertical borders", "dataTableVerticalBorder", table.is_some_and(|t| t.vertical_border)),
                        ("Outer border", "dataTableOutline", table.is_some_and(|t| t.outline)),
                    ] {
                        let mut on = on;
                        if kit::check(ui, &mut on, lang.tr(label)).changed() {
                            change = Some((key, on));
                        }
                    }
                });
            });
            if let Some((key, on)) = change {
                self.set(key, json!(on));
            }
        } else {
            r.on_disabled_hover_text(lang.tr("Column, bar, line and area charts can show a data table."));
        }
        let marks = [(lang.tr("Data labels"), c.data_labels), (lang.tr("Gridlines"), c.gridlines)];
        // A round chart has no gridlines.
        let shown = if round { &marks[..1] } else { &marks[..] };
        if let Some((i, on)) = kit::checks(ui, shown) {
            self.set(if i == 0 { "dataLabels" } else { "gridlines" }, json!(on));
        }
        if matches!(c.kind, ChartKind::Pie | ChartKind::Doughnut) {
            self.whole(ui, "First slice angle", "firstSliceAngle", u32::from(c.first_slice_angle), 0..=359, "°");
        }
        if c.kind == ChartKind::Doughnut {
            self.whole(ui, "Doughnut hole size", "holeSize", u32::from(c.hole_size), 10..=90, "%");
        }
    }

    /// The eight colour sets and the six layouts.
    fn looks(&mut self, ui: &mut Ui) {
        use gridcraft_engine::cmd::extra::{PALETTES, palette_color};
        let (id, lang) = (self.chart.id, self.lang);
        let theme = self.app.session.active().map(|d| d.wb.theme.clone()).unwrap_or_default();
        let auto = gridcraft_chart::default_palette(&theme, 4);
        let series = &self.chart.series;
        let mut picked = None;
        let w = kit::col_w(ui, 4);
        kit::grid(ui, |ui| {
            for (palette, name) in PALETTES.into_iter().zip(PALETTE_NAMES) {
                let colors: Vec<egui::Color32> = (0..4)
                    .filter_map(|i| match palette_color(palette, i) {
                        Some(c) => c.resolve(&theme).map(crate::theme::color32),
                        None => auto.get(i).map(|c| crate::theme::color32([c[0], c[1], c[2]])),
                    })
                    .collect();
                let on = !series.is_empty() && series.iter().enumerate().all(|(i, s)| s.color == palette_color(palette, i));
                if kit::colors_pill(ui, w, lang.tr(name), &colors, on).clicked() {
                    picked = Some(palette);
                }
            }
        });
        if let Some(p) = picked {
            self.app.run_or_alert("chart.changeColors", json!({"chart": id, "palette": p}));
        }
        let names: Vec<String> = (1..=6).map(|n| lang.tr("Layout {n}").replace("{n}", &n.to_string())).collect();
        let layout = kit::row(ui, lang.tr("Layout"), |ui, label, w| {
            let items: Vec<kit::Choice<u32>> = (1..).zip(&names).map(|(n, l)| kit::Choice::new(n, l.as_str())).collect();
            let (r, picked) = kit::choose(ui, lang.tr("Layout"), w, None, lang.tr("Choose"), &items);
            let _ = r.labelled_by(label);
            picked
        });
        if let Some(n) = layout {
            self.app.run_or_alert("chart.quickLayout", json!({"chart": id, "layout": n}));
        }
    }

    /// Select Data, Switch Row/Column, and each series with its colour, name and cells.
    fn data(&mut self, ui: &mut Ui) {
        let (id, lang) = (self.chart.id, self.lang);
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            if kit::Pill::new(lang.tr("Select Data")).icon("table").width(w).show(ui).clicked() {
                self.app.open_dialog("selectData", json!({"chart": id}));
            }
            if kit::Pill::new(lang.tr("Switch Row/Column")).icon("redo").width(w).show(ui).clicked() {
                self.app.run_or_alert("chart.switchRowColumn", json!({"chart": id}));
            }
        });
        let data = self.app.session.active().map(|d| gridcraft_chart::resolve(&d.wb, d.wb.active_sheet(), self.chart));
        let mut change = None;
        // Each series is a few widgets: a chart of very many shows the first ones.
        for (i, s) in self.chart.series.iter().enumerate().take(krub_chart_format::MAX_SERIES) {
            let shown = data.as_ref().and_then(|d| d.series.get(i));
            let name =
                shown.map(|x| x.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| lang.tr("Series {n}").replace("{n}", &(i + 1).to_string()));
            let color = shown.map(|x| [x.color[0], x.color[1], x.color[2]]);
            ui.push_id(("chart_series", i), |ui| {
                kit::row(ui, &name, |ui, _, _| {
                    if let Some(c) = color_field(self.app, ui, &format!("{}: {name}", lang.tr("Series color")), color, "Automatic", true) {
                        change = Some((i, if c == "none" { Json::Null } else { json!(c) }));
                    }
                });
                kit::caption(ui, &s.values);
            });
        }
        if let Some((i, color)) = change {
            self.app.run_or_alert("chart.formatSelection", json!({"chart": id, "series": i, "color": color}));
        }
    }
}

/// The pane's body.
pub(crate) fn show(app: &mut SheetApp, ui: &mut Ui) {
    let Some(chart) = selected(app) else { return };
    let lang = crate::i18n::current(ui.ctx());
    let tr = |s: &str| lang.tr(s).to_string();
    let parts = parts(&chart, &tr);
    let locked = chart.anchor.locked;
    let edits = krub_icons::chart_pane::show(ui, &parts, &chart.format, locked, &tr, &mut Host { app, chart: &chart, locked, lang });
    for (part, e) in edits {
        let (key, value) = e.to_pair();
        app.run_or_alert("chart.format", json!({"chart": chart.id, "part": krub_chart_format::part_id(part), "edit": key, "value": value}));
    }
}
