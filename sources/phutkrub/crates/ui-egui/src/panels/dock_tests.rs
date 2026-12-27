//! The right-hand dock (owner, 2026-11-16): a selected table, picture, chart, SmartArt graphic or
//! shape opens its pane instead of a contextual tab, one pane at a time with a strip of buttons;
//! an open task pane stays in front; the slide keeps the keyboard.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::{Services, SlideApp};

fn harness(s: Session) -> Harness<'static, SlideApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 900.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        SlideApp::new(s, Services::default()),
    );
    h.run_steps(4);
    h
}

fn blank() -> Session {
    let mut s = Session::with_new();
    s.execute("slide.layout", &json!({"layout": "blank"})).unwrap();
    s
}

/// Each object opens its own pane; none of them adds a tab.
#[test]
fn objects_open_their_panes_instead_of_tabs() {
    for (cmd, params, pane) in [
        ("insert.table", json!({"rows": 2, "cols": 2, "rect": [100, 150, 500, 200]}), "obj:table"),
        ("insert.chart", json!({"type": "column", "rect": [80, 140, 600, 300]}), "obj:chart"),
        ("insert.smartArt", json!({"kind": "process"}), "obj:smartart"),
        ("shape.insert", json!({"preset": "rect", "rect": [80.0, 80.0, 200.0, 120.0]}), "obj:shape"),
    ] {
        let mut s = blank();
        let id = s.execute(cmd, &params).unwrap().get("id").and_then(serde_json::Value::as_u64);
        if let Some(id) = id {
            s.execute("edit.select", &json!({"ids": [id]})).unwrap();
        }
        let h = harness(s);
        assert_eq!(crate::panes::active_pane(&h.ctx), Some(pane), "{cmd}");
        for tab in ["Shape Format", "Picture Format", "Table Design", "Layout", "Chart Design", "SmartArt Design"] {
            assert!(!crate::ribbon::contextual_tabs_for_tests(h.state()).contains(&tab), "{cmd} still shows {tab}");
        }
    }
}

/// With the Selection pane open, choosing a shape doesn't cover it: the Shape pane waits in the
/// strip, and its strip button brings it forward. Closing it shows the Selection pane again.
#[test]
fn an_open_task_pane_stays_in_front() {
    let mut s = blank();
    let id = s.execute("shape.insert", &json!({"preset": "rect", "rect": [80.0, 80.0, 200.0, 120.0]})).unwrap()["id"].as_u64().unwrap();
    s.execute("edit.select", &json!({"ids": []})).unwrap();
    let mut h = harness(s);
    h.state_mut().run("view.pane", json!({"pane": "selection"})).unwrap();
    h.run_steps(3);
    h.state_mut().session.execute("edit.select", &json!({"ids": [id]})).unwrap();
    h.run_steps(3);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("selection"), "the Selection pane stays in front");
    // The panel's title is a menu of what it can show (owner, 2026-12-06, as KhianKrub's).
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Selection").click();
    h.run_steps(3);
    h.get_all_by_label("Shape").last().unwrap().click();
    h.run_steps(3);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:shape"));
    crate::panes::close_object_pane(&h.ctx, "shape");
    h.run_steps(3);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("selection"));
}

/// The pane opening when a shape is chosen doesn't take the keyboard from the slide: Delete
/// right after removes the shape.
#[test]
fn the_slide_keeps_the_keyboard_when_a_pane_opens() {
    let mut s = blank();
    s.execute("shape.insert", &json!({"preset": "rect", "rect": [300.0, 200.0, 200.0, 120.0]})).unwrap();
    s.execute("edit.select", &json!({"ids": []})).unwrap();
    let mut h = harness(s);
    let count = |h: &Harness<'static, SlideApp>| {
        let st = h.state().session.active().unwrap();
        st.doc.slides[st.selection.slide].shapes.len()
    };
    let before = count(&h);
    let (slide, k) = (h.state().slide_rect.unwrap(), h.state().canvas_scale);
    let at = slide.min + egui::vec2(400.0 * k, 260.0 * k);
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(3);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:shape"), "choosing the shape opened its pane");
    h.key_press(egui::Key::Delete);
    h.run_steps(3);
    assert_eq!(count(&h), before - 1, "Delete removed the shape");
}

/// The panes have named, folding sections, and their buttons show their names beside the icon
/// (the ribbon's small buttons are icon-only).
#[test]
fn panes_have_named_sections_and_labelled_buttons() {
    let mut s = blank();
    s.execute("insert.table", &json!({"rows": 2, "cols": 2, "rect": [100, 150, 500, 200]})).unwrap();
    let mut h = harness(s);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:table"));
    use krub_icons::table_pane::{Tab, set_tab};
    for (tab, sections) in [
        (Tab::Styles, &["Table Styles"][..]),
        (Tab::Borders, &["Shading and Pen", "Draw Borders"]),
        (Tab::RowsColumns, &["Insert", "Delete", "Merge and Size", "Alignment", "Arrange"]),
    ] {
        set_tab(&h.ctx, tab);
        h.run_steps(3);
        for section in sections {
            assert!(h.query_all_by_label(section).next().is_some(), "the {section} section");
        }
    }
    let below = h.get_by_label("Insert Below").rect();
    assert!(below.width() > crate::ribbon_layout::SMALL_W + 20.0, "Insert Below shows its name: {below:?}");
    assert!(below.height() <= crate::ribbon_layout::SMALL_H + 1.0, "a one-line button: {below:?}");
}

/// Once a pane has been open the dock stays (owner, 2026-11-16): deselecting shows a placeholder
/// at the same width, so the slide doesn't move as the selection comes and goes; its × closes
/// the dock until something is chosen again.
#[test]
fn the_dock_stays_open_so_the_slide_keeps_still() {
    let mut s = blank();
    let id = s.execute("shape.insert", &json!({"preset": "rect", "rect": [80.0, 80.0, 200.0, 120.0]})).unwrap()["id"].as_u64().unwrap();
    let mut h = harness(s);
    // The app opens with the Text panel (owner, 2026-12-06).
    h.state_mut().open_default_pane();
    h.run_steps(3);
    h.state_mut().session.execute("edit.select", &json!({"ids": []})).unwrap();
    h.run_steps(3);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some(crate::ribbon::TEXT_PANE), "nothing selected: the side panel");
    let slide = h.state().slide_rect.unwrap();
    h.state_mut().session.execute("edit.select", &json!({"ids": [id]})).unwrap();
    h.run_steps(3);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:shape"), "a chosen shape shows its pane");
    assert_eq!(h.state().slide_rect.unwrap(), slide, "the slide stayed where it was");
    h.state_mut().session.execute("edit.select", &json!({"ids": []})).unwrap();
    h.run_steps(3);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some(crate::ribbon::TEXT_PANE), "back to the side panel");
    assert_eq!(h.state().slide_rect.unwrap(), slide);
    // The button beside the profile picture hides the panel.
    h.get_by_label("Hide Side Panel").click();
    h.run_steps(3);
    assert_eq!(crate::panes::active_pane(&h.ctx), None, "closed");
}

/// The Shape pane has the layout shared by the three apps (owner, 2026-11-16; sub-panels
/// 2026-11-18; one design, 2026-12-22): Fill and Line (Fill, Line, Quick Styles), Effects
/// (Shadow, Glow, Soft Edges, then PhutKrub's Reflection and 3-D), Text, and Size and Arrange, each
/// in that order.
#[test]
fn the_shape_pane_has_the_shared_sections_in_order() {
    use krub_icons::shape_pane::Tab;
    let mut s = blank();
    s.execute("shape.insert", &json!({"preset": "rect", "rect": [80.0, 80.0, 200.0, 120.0]})).unwrap();
    let mut h = harness(s);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:shape"));
    for (tab, sections, rows) in [
        (
            Tab::FillLine,
            &["Fill and Line", "Fill", "Line", "Quick Styles"][..],
            &["Fill type", "Fill color", "Line style", "Thickness", "Line color", "Compound type", "Begin arrow", "End arrow"][..],
        ),
        (
            Tab::Effects,
            &["Effects", "Shadow", "Glow", "Soft Edges", "Reflection", "3-D Format", "3-D Rotation"][..],
            &["Radius", "Glow color", "Reset Effects"][..],
        ),
        (
            Tab::Text,
            &["Text", "Text color", "Text Box", "Margins"][..],
            &["Text Fill", "Text Outline", "Autofit", "Columns", "Wrap text in shape", "Left", "Bottom"][..],
        ),
        (
            Tab::SizePosition,
            &["Size and Arrange", "Size", "Arrange", "Align with", "Position"][..],
            &[
                "Width",
                "Height",
                "Rotation",
                "Keep ratio",
                "Scale Height",
                "Group",
                "Ungroup",
                "Regroup",
                "Distribute Horizontally",
                "Lock",
                "Alt Text",
                "From",
            ][..],
        ),
    ] {
        crate::panels::show_shape_tab(&h.ctx, tab);
        h.run_steps(3);
        // Only what is in the panel: the toolbar has a "Text Box" too.
        let left = krub_glass::pane_rect(&h.ctx, crate::floating::RIGHT).unwrap().left();
        let in_pane =
            |label: &str| h.query_all_by_label(label).map(|n| n.rect()).filter(|r| r.left() >= left).map(|r| r.top()).fold(f32::INFINITY, f32::min);
        let order: Vec<f32> = sections.iter().map(|l| in_pane(l)).collect();
        assert!(order.iter().all(|t| t.is_finite()) && order.windows(2).all(|w| w[0] < w[1]), "{tab:?}: sections out of order: {order:?}");
        for row in rows {
            assert!(in_pane(row).is_finite(), "{tab:?}: {row}");
        }
    }
}

/// The chart pane: Chart holds the type, the data and Arrange (owner, 2026-12-22), and a type picked
/// there keeps the chart's data; Fill and Line formats the part chosen in the list.
#[test]
fn the_chart_pane_formats_the_chosen_part() {
    use krub_chart_format::{Kind, Part};
    let mut s = blank();
    let id = s.execute("insert.chart", &json!({"type": "column", "rect": [80, 140, 600, 300]})).unwrap()["id"].as_u64().unwrap();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    let mut h = harness(s);
    let kind = |h: &Harness<'static, SlideApp>| {
        h.state().session.active().unwrap().selected_shapes().into_iter().find_map(|s| match &s.kind {
            deckcraft_model::ShapeKind::Chart(c) => Some((c.kind, c.series.clone())),
            _ => None,
        })
    };
    let before = kind(&h).unwrap();
    for section in ["Chart type", "Data", "Arrange", "Lock"] {
        assert!(h.query_by_label(section).is_some(), "the Chart sub-panel has {section}");
    }
    h.get_by_label("Pie").click();
    h.run_steps(3);
    assert_eq!(kind(&h).unwrap(), (deckcraft_model::chart::ChartType::Pie, before.1.clone()));
    h.get_by_label("Other types").click();
    h.run_steps(3);
    h.get_by_label("Stacked Column").click();
    h.run_steps(3);
    assert_eq!(kind(&h).unwrap(), (deckcraft_model::chart::ChartType::StackedColumn, before.1));
    krub_icons::chart_pane::set_tab(&h.ctx, krub_icons::chart_pane::Tab::FillLine);
    krub_icons::chart_pane::set_part(&h.ctx, Part::PlotArea);
    h.run_steps(3);
    assert!(h.query_by_label("Rounded corners").is_none(), "only the chart area has corners");
    h.get_all_by_label("No fill").next().unwrap().click();
    h.run_steps(3);
    let st = h.state().session.active().unwrap();
    let chart = st.selected_shapes().into_iter().find_map(|s| match &s.kind {
        deckcraft_model::ShapeKind::Chart(c) => Some(c.format.get(Part::PlotArea)),
        _ => None,
    });
    assert_eq!(chart.map(|f| f.fill.kind()), Some(Kind::None));
}

/// Format Shape and Drawing are part of the Shape and Picture panes now (owner, 2026-12-22): asking
/// for either opens the pane of what is selected at the sub-panel asked for, brings it in front of
/// a tool, and nothing is lost for a chart, which has no Shape pane of its own.
#[test]
fn the_retired_panes_open_the_pane_that_took_them_over() {
    use krub_icons::{picture_pane, shape_pane};
    let mut s = blank();
    let shape = s.execute("shape.insert", &json!({"preset": "rect", "rect": [80.0, 80.0, 200.0, 120.0]})).unwrap()["id"].clone();
    let png = deckcraft_render::Image { width: 2, height: 2, pixels: [40, 120, 200, 255].repeat(4) }.to_png();
    let data = deckcraft_engine::cmd::base64_encode(&png);
    let picture = s.execute("insert.picture", &json!({"data": data, "name": "a.png"})).unwrap()["id"].clone();
    let chart = s.execute("insert.chart", &json!({"type": "column", "rect": [80, 140, 600, 300]})).unwrap()["id"].clone();
    s.execute("edit.select", &json!({"ids": [shape]})).unwrap();
    let mut h = harness(s);
    let ask = |h: &mut Harness<'static, SlideApp>, p: serde_json::Value| {
        h.state_mut().run("view.pane", p).unwrap();
        h.run_steps(4);
        assert_eq!(h.state().ui.pane, None, "the old pane never stays open");
    };
    h.state_mut().run("view.pane", json!({"pane": "selection"})).unwrap();
    h.run_steps(3);
    for (tab, now) in [
        ("effects", shape_pane::Tab::Effects),
        ("text", shape_pane::Tab::Text),
        ("size", shape_pane::Tab::SizePosition),
        ("fill", shape_pane::Tab::FillLine),
    ] {
        ask(&mut h, json!({"pane": "format", "tab": tab}));
        assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:shape"), "{tab}");
        assert_eq!(shape_pane::current_tab(&h.ctx, crate::panels::shape_pane::CAPS), now, "{tab}");
    }
    // Closed and hidden, it comes back; with no tab named it stays at the one shown last.
    ask(&mut h, json!({"pane": "format", "tab": "size"}));
    crate::panes::close_object_pane(&h.ctx, "shape");
    crate::panes::set_panel_hidden(&h.ctx, true);
    h.run_steps(3);
    ask(&mut h, json!({"pane": "drawing"}));
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:shape"));
    assert_eq!(shape_pane::current_tab(&h.ctx, crate::panels::shape_pane::CAPS), shape_pane::Tab::SizePosition);

    h.state_mut().session.execute("edit.select", &json!({"ids": [picture]})).unwrap();
    h.run_steps(3);
    for (tab, now) in [
        ("effects", picture_pane::Tab::Style),
        ("size", picture_pane::Tab::SizePosition),
        ("picture", picture_pane::Tab::Picture),
        ("fill", picture_pane::Tab::Style),
    ] {
        ask(&mut h, json!({"pane": "format", "tab": tab}));
        assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:picture"), "{tab}");
        assert_eq!(picture_pane::current_tab(&h.ctx, true), now, "{tab}");
    }

    h.state_mut().session.execute("edit.select", &json!({"ids": [chart]})).unwrap();
    h.run_steps(3);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:chart"));
    ask(&mut h, json!({"pane": "format", "tab": "fill"}));
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:shape"), "a chart's frame has a fill and a line too");
    h.state_mut().session.execute("edit.select", &json!({"ids": []})).unwrap();
    h.run_steps(3);
    ask(&mut h, json!({"pane": "format"}));
    assert_eq!(crate::panes::active_pane(&h.ctx), None);
    assert_eq!(h.state().status.as_ref().map(|s| s.0.as_str()), Some("Select a shape to format it."));
}
