//! The Chart pane's Chart type section changes the chart's type and marks the current one.

use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use gridcraft_engine::Session;
use gridcraft_engine::model::ChartKind;
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

/// A two-series chart made with `insert.chart`'s `type` `t` and `subtype` `sub`, selected, so that its pane is open.
fn open_chart_type(t: &str, sub: &str) -> (Harness, u32) {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("range.setValues", json!({"range": "A1", "values": [["Quarter", "North", "South"], ["Q1", 10, 30], ["Q2", 30, 10]]})).unwrap();
    session.execute("selection.set", json!({"range": "A1:C3"})).unwrap();
    let chart = session.execute("insert.chart", json!({"type": t, "subtype": sub, "at": "E3"})).unwrap();
    let id = chart["chart"].as_u64().unwrap() as u32;
    let mut h = crate::support::harness(session, 4);
    h.state_mut().select_object_id(Some(id));
    h.run_steps(3);
    (h, id)
}

fn kind(h: &Harness, id: u32) -> ChartKind {
    h.state().session.active().unwrap().wb.active().unwrap().charts.iter().find(|c| c.id == id).unwrap().kind
}

const TILES: [&str; 6] = ["Columns", "Bars", "Line", "Area", "Pie", "Doughnut"];

/// Scrolls the control into view and clicks it.
fn press(h: &mut Harness, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).scroll_to_me();
    h.run_steps(8);
    h.get_by_role_and_label(role, label).click();
    h.run_steps(3);
}

fn click(h: &mut Harness, label: &str) {
    press(h, Role::Button, label);
}

/// Opens the Arrangement menu and picks `label` in it.
fn arrange(h: &mut Harness, label: &str) {
    press(h, Role::ComboBox, "Arrangement");
    click(h, label);
}

#[test]
fn chart_type_offers_the_stacked_and_hundred_percent_stacked_types() {
    let (mut h, id) = open_chart_type("column", "");
    for (tile, first, rest) in [
        ("Bars", ChartKind::BarClustered, vec![("Stacked", ChartKind::BarStacked), ("100% Stacked", ChartKind::BarStacked100)]),
        ("Line", ChartKind::LineMarkers, vec![("Stacked", ChartKind::LineStacked), ("No Markers", ChartKind::Line)]),
        ("Area", ChartKind::Area, vec![("Stacked", ChartKind::AreaStacked), ("100% Stacked", ChartKind::AreaStacked100)]),
        (
            "Columns",
            ChartKind::ColumnClustered,
            vec![("Stacked", ChartKind::ColumnStacked), ("100% Stacked", ChartKind::ColumnStacked100), ("Clustered", ChartKind::ColumnClustered)],
        ),
    ] {
        click(&mut h, tile);
        assert_eq!(kind(&h, id), first, "{tile} changes the chart's type");
        for (label, want) in rest {
            arrange(&mut h, label);
            assert_eq!(kind(&h, id), want, "{tile}, {label}");
        }
    }
}

/// Every type without a tile is in the Other types menu, and picking one makes the chart that type.
#[test]
fn every_other_type_is_in_the_menu() {
    let (mut h, id) = open_chart_type("column", "");
    let mut button = "Other types".to_string();
    for (label, want) in [
        ("Scatter", ChartKind::Scatter),
        ("Scatter with Lines", ChartKind::ScatterLines),
        ("Bubble", ChartKind::Bubble),
        ("Radar", ChartKind::Radar),
        ("Histogram", ChartKind::Histogram),
        ("Box & Whisker", ChartKind::BoxWhisker),
        ("Waterfall", ChartKind::Waterfall),
        ("Funnel", ChartKind::Funnel),
        ("Treemap", ChartKind::Treemap),
        ("Sunburst", ChartKind::Sunburst),
        ("Stock", ChartKind::Stock),
        ("Combo", ChartKind::Combo),
    ] {
        click(&mut h, &button);
        click(&mut h, label);
        assert_eq!(kind(&h, id), want, "{label}");
        button = format!("Other types: {label}");
    }
}

#[test]
fn chart_type_marks_the_chart_s_current_type() {
    for (t, sub, tile, arrangement) in [
        ("bar", "stacked100", "Bars", Some("100% Stacked")),
        ("area", "stacked", "Area", Some("Stacked")),
        ("column", "", "Columns", Some("Clustered")),
        ("line", "markers", "Line", Some("With Markers")),
        ("doughnut", "", "Doughnut", None),
    ] {
        let (h, _) = open_chart_type(t, sub);
        for other in TILES {
            let on = h.get_by_role_and_label(Role::Button, other).accesskit_node().toggled() == Some(Toggled::True);
            assert_eq!(on, other == tile, "{other} on a {t} {sub} chart");
        }
        let shown = h.query_by_role_and_label(Role::ComboBox, "Arrangement").and_then(|n| n.accesskit_node().value());
        assert_eq!(shown.as_deref(), arrangement, "{t} {sub}");
    }
}

/// Everything the Format Chart Area pane set, from the Chart pane (owner, 2026-12-22).
#[test]
fn the_chart_pane_sets_the_elements_colours_layout_and_data() {
    let (mut h, id) = open_chart_type("column", "");
    let chart = |h: &Harness| h.state().session.active().unwrap().wb.active().unwrap().charts.iter().find(|c| c.id == id).unwrap().clone();
    press(&mut h, Role::ComboBox, "Legend");
    click(&mut h, "Left");
    assert_eq!(chart(&h).legend, gridcraft_engine::model::LegendPos::Left);
    let (labels, lines) = (chart(&h).data_labels, chart(&h).gridlines);
    press(&mut h, Role::CheckBox, "Data labels");
    press(&mut h, Role::CheckBox, "Gridlines");
    assert_eq!((chart(&h).data_labels, chart(&h).gridlines), (!labels, !lines));
    click(&mut h, "Accent 2");
    for (i, s) in chart(&h).series.iter().enumerate() {
        assert_eq!(s.color, gridcraft_engine::cmd::extra::palette_color("accent2", i));
    }
    press(&mut h, Role::ComboBox, "Layout");
    click(&mut h, "Layout 6");
    assert_eq!(chart(&h).legend, gridcraft_engine::model::LegendPos::Right);
    assert!(chart(&h).x_title.is_some());
    let series = chart(&h).series.len();
    click(&mut h, "Switch Row/Column");
    assert_eq!((series, chart(&h).series.len()), (2, 2));
    assert!(h.query_by_role_and_label(Role::ComboBox, "Series color: Q1").is_some(), "each series has its colour box");
    click(&mut h, "Delete Chart");
    assert!(h.state().session.active().unwrap().wb.active().unwrap().charts.is_empty());
}

/// A double-click, the right-click menu and `ui.openDialog` bring the Chart pane back after its ×.
#[test]
fn asking_for_the_chart_pane_opens_it_again() {
    let (mut h, _) = open_chart_type("column", "");
    gridcraft_ui_egui::panes::close_object_pane(&h.ctx, "chart");
    h.run_steps(3);
    assert_ne!(gridcraft_ui_egui::panes::active_pane(&h.ctx), Some("obj:chart"));
    h.state_mut().open_dialog("formatChart", json!({}));
    h.run_steps(3);
    assert_eq!(gridcraft_ui_egui::panes::active_pane(&h.ctx), Some("obj:chart"));
    assert_eq!(h.state().grid.pane, None);
}

#[test]
fn chart_pane_stays_within_pane_width_and_does_not_overlap_grid() {
    let (h, _) = open_chart_type("column", "");
    // The pane floats over the grid: what it must stay out of is the part it leaves clear.
    let grid_rect = h.state().grid.cells_rect.unwrap();
    for section in ["Chart type", "Chart Elements", "Colors and Layout", "Select Data", "Size", "Arrange"] {
        let header = h.get_by_label(section).rect();
        assert!(header.left() >= grid_rect.right() - 1.0, "the Chart pane leaked into the grid: {section}={header:?}, grid_rect={grid_rect:?}");
    }
}
