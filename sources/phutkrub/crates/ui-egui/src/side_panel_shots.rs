//! Screenshots of the one-line ribbon and the side panel, for review (`--ignored`).

use deckcraft_engine::Session;
use egui_kittest::Harness;
use serde_json::json;

use crate::{Services, SlideApp};

fn shot(name: &str, tab: &str, pane: Option<&str>, lang: &str, select: bool) {
    let _gpu = crate::gpu_lock::gpu_lock();
    let mut s = Session::new();
    deckcraft_engine::sample::open_sample(&mut s).unwrap();
    if name.starts_with("chart") {
        s.execute("insert.chart", &json!({"kind": "column"})).unwrap();
    } else if name.starts_with("diagram") {
        s.execute("insert.smartArt", &json!({"kind": "list", "items": ["Plan", "Build"]})).unwrap();
    } else if name.starts_with("table") {
        s.execute("insert.table", &json!({"rows": 3, "cols": 3})).unwrap();
    } else if name.starts_with("picture") {
        let pixels = (0..16).flat_map(|_| [200u8, 80, 40, 255]).collect();
        let png = deckcraft_render::Image { width: 4, height: 4, pixels }.to_png();
        let data = deckcraft_engine::cmd::base64_encode(&png);
        s.execute("insert.picture", &json!({"data": data, "name": "a.png", "rect": [100, 100, 400, 200]})).unwrap();
    } else if select {
        let id = s.execute("shape.insert", &json!({"preset": "rect", "rect": [300.0, 200.0, 160.0, 90.0]})).unwrap()["id"].clone();
        s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    }
    let mut app = SlideApp::new(s, Services::default());
    app.ui.language = lang.into();
    app.ui.tab = tab.into();
    app.ui.pane = pane.map(Into::into);
    if !name.starts_with("picture")
        && !name.starts_with("shape")
        && !name.starts_with("table")
        && !name.starts_with("diagram")
        && !name.starts_with("chart")
    {
        app.open_default_pane();
    }
    let w: f32 = std::env::var("SHOT_W").ok().and_then(|v| v.parse().ok()).unwrap_or(1440.0);
    let mut h = Harness::builder().with_size(egui::vec2(w, 900.0)).with_pixels_per_point(2.0).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    if name.starts_with("shapesize") {
        crate::panels::show_shape_tab(&h.ctx, krub_icons::shape_pane::Tab::SizePosition);
    }
    if name.contains("paragraph") {
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("side_pane_page", "text")), 1usize));
    }
    h.run_steps(6);
    h.render().unwrap().save(format!("/tmp/shots/{name}.png")).unwrap();
}

#[test]
#[ignore = "writes screenshots for review"]
fn side_panel_screenshots() {
    std::fs::create_dir_all("/tmp/shots").unwrap();
    let only = std::env::var("SHOT").unwrap_or_default();
    let list: &[(&str, &str, Option<&str>, &str, bool)] = &[
        ("home-th", "Home", None, "th", false),
        ("home-en", "Home", None, "en", false),
        ("insert-th", "Insert", None, "th", false),
        ("design-th", "Design", None, "th", false),
        ("transitions-th", "Transitions", None, "th", false),
        ("animations-th", "Animations", None, "th", false),
        ("slideshow-th", "Slide Show", None, "th", false),
        ("review-th", "Review", None, "th", false),
        ("view-th", "View", None, "th", false),
        ("shape-th", "Home", None, "th", true),
        ("paragraph-th", "Home", Some("text"), "th", false),
        ("slides-th", "Home", Some("slides"), "th", false),
        ("drawing-th", "Home", Some("drawing"), "th", true),
        ("drawing-en", "Home", Some("drawing"), "en", true),
        ("picture-th", "Home", None, "th", false),
        ("shapesize-th", "Home", None, "th", true),
        ("table-th", "Home", None, "th", false),
        ("diagram-en", "Home", None, "en", false),
        ("chart-en", "Home", None, "en", false),
        ("table-en", "Home", None, "en", false),
    ];
    for (name, tab, pane, lang, sel) in list {
        if only.is_empty() || only.split(',').any(|o| o == *name) {
            shot(name, tab, *pane, lang, *sel);
        }
    }
}

/// File › Options in the KhianKrub settings layout (OPTS.1), each category and a search.
#[test]
#[ignore = "writes screenshots for review"]
fn options_screenshots() {
    let _gpu = crate::gpu_lock::gpu_lock();
    std::fs::create_dir_all("/tmp/shots").unwrap();
    let lang = std::env::var("SHOT_LANG").unwrap_or_else(|_| "th".into());
    for pane in ["general", "display", "proofing", "save", "language", "advanced", "search"] {
        let mut s = Session::new();
        deckcraft_engine::sample::open_sample(&mut s).unwrap();
        let mut app = SlideApp::new(s, Services::default());
        app.ui.language = lang.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_pixels_per_point(2.0).with_step_dt(1.0 / 60.0).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(2);
        h.state_mut().run("app.backstage", json!({"page": "options"})).unwrap();
        h.run_steps(2);
        if let Some(bs) = h.state_mut().backstage.as_mut() {
            if pane == "search" {
                let q = if lang == "th" { "ฟอนต์" } else { "font" };
                bs.options.fields.insert("search".into(), q.into());
            } else {
                bs.options.fields.insert("pane".into(), pane.into());
            }
        }
        h.run_steps(6);
        h.render().unwrap().save(format!("/tmp/shots/options-{pane}-{lang}.png")).unwrap();
    }
}
