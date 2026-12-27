//! The Chart pane (owner, 2026-11-19): the shared chart pane (`krub_icons::chart_pane`) for the
//! selected chart. Its Chart sub-panel holds the chart's type, its data and Arrange; Fill and
//! Line, Effects and Text format the part chosen in its list, through `chart.format`.

use deckcraft_model::ShapeKind;
use deckcraft_model::chart::{Chart, ChartType};
use egui::Ui;
use krub_chart_format::{Color, Part};
use krub_icons::chart_pane::{self, Host, TypePick, Types};
use krub_icons::shape_pane::Number;
use krub_icons::{chart_icons, kit};
use serde_json::json;

use super::run;
use crate::SlideApp;

/// The selected chart and its shape.
fn selected(app: &SlideApp) -> Option<(deckcraft_model::Shape, Chart)> {
    let st = app.session.active()?;
    st.selected_shapes().into_iter().find_map(|s| match &s.kind {
        ShapeKind::Chart(c) => Some((s.clone(), (**c).clone())),
        _ => None,
    })
}

/// The parts the chart has, named for the list: the chart area, the plot area, the title and the
/// legend when shown, the axes and gridlines of a chart that has axes, then each series by name.
pub(crate) fn parts(c: &Chart) -> Vec<(Part, String)> {
    let mut v = vec![(Part::ChartArea, tl!("Chart Area").to_string()), (Part::PlotArea, tl!("Plot Area").to_string())];
    if c.title.is_some() {
        v.push((Part::Title, tl!("Chart Title").to_string()));
    }
    if c.legend.is_some() {
        v.push((Part::Legend, tl!("Legend").to_string()));
    }
    let round = matches!(c.kind, ChartType::Pie | ChartType::Doughnut | ChartType::Funnel | ChartType::Treemap | ChartType::Sunburst);
    if !round {
        v.push((Part::CategoryAxis, tl!("Horizontal Axis").to_string()));
        v.push((Part::ValueAxis, tl!("Vertical Axis").to_string()));
        if c.gridlines {
            v.push((Part::Gridlines, tl!("Gridlines").to_string()));
        }
    }
    for (i, s) in c.series.iter().enumerate().take(krub_chart_format::MAX_SERIES) {
        let name = if s.name.trim().is_empty() { crate::i18n::fmt(tl!("Series {n}"), &[("n", &(i + 1).to_string())]) } else { s.name.clone() };
        v.push((Part::Series(i), name));
    }
    v
}

/// The types under the six tiles, in groups: the stacked and marked arrangements, the plots of
/// points, then the Office 2016 ones.
const OTHERS: [Option<ChartType>; 19] = [
    Some(ChartType::StackedColumn),
    Some(ChartType::PercentColumn),
    Some(ChartType::StackedBar),
    Some(ChartType::PercentBar),
    Some(ChartType::LineMarkers),
    Some(ChartType::StackedLine),
    Some(ChartType::StackedArea),
    None,
    Some(ChartType::Scatter),
    Some(ChartType::Bubble),
    Some(ChartType::Radar),
    None,
    Some(ChartType::Waterfall),
    Some(ChartType::Funnel),
    Some(ChartType::Histogram),
    Some(ChartType::Pareto),
    Some(ChartType::BoxWhisker),
    Some(ChartType::Treemap),
    Some(ChartType::Sunburst),
];

/// The six types with a tile, in `krub_icons::chart_pane::MAIN_TYPES`' order.
const MAIN: [ChartType; 6] = [ChartType::Column, ChartType::Bar, ChartType::Line, ChartType::Area, ChartType::Pie, ChartType::Doughnut];

struct ChartHost<'a> {
    app: &'a mut SlideApp,
    /// The chart's shape, and its type now.
    sh: deckcraft_model::Shape,
    kind: ChartType,
}

impl Host for ChartHost<'_> {
    fn color(&mut self, ui: &mut Ui, key: &'static str, name: &str, current: Option<Color>, enabled: bool) -> Option<Color> {
        let sc = super::scheme(self.app);
        let now = current.map(|c| egui::Color32::from_rgb(c[0], c[1], c[2])); // pane_guard: the chart's own colour
        ui.add_enabled_ui(enabled, |ui| ui.push_id(key, |ui| super::rows::color_field(ui, name, now, &sc, None).1).inner).inner.flatten().map(|c| {
            let rgba = c.resolve(&sc, None);
            [rgba.r, rgba.g, rgba.b]
        })
    }

    fn number(&mut self, ui: &mut Ui, n: Number) -> Option<f32> {
        super::shape_pane::number(ui, n)
    }

    fn chart(&mut self, ui: &mut Ui) {
        let id = self.sh.id;
        ui.add_enabled_ui(!self.sh.locked, |ui| {
            let others: Vec<(&str, String)> = OTHERS
                .iter()
                .map(|k| k.map_or(("", String::new()), |k| (chart_icons::id_for(&format!("{k:?}"), "").unwrap_or(""), tl!(k.label()).to_string())))
                .collect();
            let types = Types {
                main: MAIN.iter().position(|k| *k == self.kind),
                others: &others,
                other: OTHERS.iter().position(|k| *k == Some(self.kind)),
                arrangements: &[],
                arrangement: None,
            };
            let picked = match chart_pane::types(ui, &types, &|s| tl!(s).to_string()) {
                Some(TypePick::Main(i)) => MAIN.get(i).copied(),
                Some(TypePick::Other(i)) => OTHERS.get(i).copied().flatten(),
                Some(TypePick::Arrangement(_)) | None => None,
            };
            // The chart's type is replaced; its data stays.
            if let Some(k) = picked {
                run(self.app, "chart.type", json!({"id": id, "type": format!("{k:?}")}));
            }
            chart_pane::section(ui, "data", tl!("Data").to_string(), |ui| {
                let w = kit::col_w(ui, 2);
                super::rows::command(self.app, ui, "edit-data", "Edit Data", w, "app.dialog", json!({"id": "chartData"}));
            });
        });
        super::shape_pane::arrange_sections(self.app, ui, self.sh.clone());
    }
}

/// The pane's body.
pub(crate) fn chart_pane(app: &mut SlideApp, ui: &mut Ui) {
    let Some((sh, chart)) = selected(app) else { return };
    if super::shape_pane::unlocked_by_banner(app, ui, sh.locked) {
        return;
    }
    let parts = parts(&chart);
    let (id, locked) = (sh.id, sh.locked);
    let mut host = ChartHost { app, sh, kind: chart.kind };
    let edits = chart_pane::show(ui, &parts, &chart.format, locked, &|s| tl!(s).to_string(), &mut host);
    for (part, e) in edits {
        let (key, value) = e.to_pair();
        run(app, "chart.format", json!({"id": id, "part": krub_chart_format::part_id(part), "edit": key, "value": value}));
    }
}
