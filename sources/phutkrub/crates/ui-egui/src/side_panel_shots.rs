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
        h.ctx.data_mut(|d| d.insert_temp(crate::ribbon::text_page_id(), 1usize));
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

/// File › Settings in the KhianKrub settings layout (OPTS.1), each category and a search.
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
        h.state_mut().open_settings(if pane == "search" { "" } else { pane });
        h.run_steps(2);
        if pane == "search" {
            h.ctx.memory_mut(|m| m.request_focus(krub_icons::file_panel::search_id()));
            h.run_steps(2);
            h.event(egui::Event::Text(if lang == "th" { "ฟอนต์" } else { "font" }.into()));
        }
        h.run_steps(6);
        h.render().unwrap().save(format!("/tmp/shots/options-{pane}-{lang}.png")).unwrap();
    }
}

/// Every sub-panel of the Shape and Picture panes, light and dark, in Thai (or `SHOT_LANG`), into
/// `SHOT_DIR`.
#[test]
#[ignore = "writes screenshots for review"]
fn object_pane_screenshots() {
    use krub_icons::{picture_pane as pic, shape_pane as shp};
    let _gpu = crate::gpu_lock::gpu_lock();
    let dir = std::env::var("SHOT_DIR").unwrap_or_else(|_| "/tmp/shots".into());
    std::fs::create_dir_all(&dir).unwrap();
    let lang = std::env::var("SHOT_LANG").unwrap_or_else(|_| "th".into());
    let photo = std::env::var("SHOT_PICTURE").ok().and_then(|p| std::fs::read(p).ok());
    let shape_tabs = [shp::Tab::FillLine, shp::Tab::Effects, shp::Tab::Text, shp::Tab::SizePosition];
    let picture_tabs = [pic::Tab::Picture, pic::Tab::Style, pic::Tab::SizePosition];
    for dark in [false, true] {
        for i in 0..shape_tabs.len() + picture_tabs.len() {
            let mut s = Session::new();
            deckcraft_engine::sample::open_sample(&mut s).unwrap();
            let picture = i.checked_sub(shape_tabs.len());
            let id = if picture.is_some() {
                let pixels = (0..16).flat_map(|_| [200u8, 80, 40, 255]).collect();
                let png = photo.clone().unwrap_or_else(|| deckcraft_render::Image { width: 4, height: 4, pixels }.to_png());
                let data = deckcraft_engine::cmd::base64_encode(&png);
                s.execute("insert.picture", &json!({"data": data, "name": "a.png", "rect": [100, 100, 400, 260]})).unwrap()["id"].clone()
            } else {
                s.execute("shape.insert", &json!({"preset": "roundRect", "rect": [300.0, 200.0, 220.0, 130.0]})).unwrap()["id"].clone()
            };
            s.execute("edit.select", &json!({"ids": [id]})).unwrap();
            if picture.is_none() {
                s.execute("shape.fill", &json!({"gradient": {"stops": [[0, "#F2A65A"], [1, "#8A3016"]], "angle": 90}})).unwrap();
                s.execute("shape.effects", &json!({"shadow": "outer", "glow": 5})).unwrap();
            }
            let mut app = SlideApp::new(s, Services::default());
            app.ui.language = lang.clone();
            let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1000.0)).with_pixels_per_point(2.0).build_ui_state(
                |ui, app: &mut SlideApp| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                },
                app,
            );
            h.run_steps(2);
            h.state_mut().run("view.dark", json!({"on": dark})).unwrap();
            let name = match picture {
                None => {
                    crate::panels::show_shape_tab(&h.ctx, shape_tabs[i]);
                    format!("shape{}", i + 1)
                }
                Some(k) => {
                    pic::set_tab(&h.ctx, true, picture_tabs[k]);
                    format!("picture{}", k + 1)
                }
            };
            h.run_steps(8);
            h.render().unwrap().save(format!("{dir}/{name}-{}.png", if dark { "dark" } else { "light" })).unwrap();
        }
    }
}

/// Every sub-panel of the Table pane, as [`object_pane_screenshots`].
#[test]
#[ignore = "writes screenshots for review"]
fn table_pane_screenshots() {
    use krub_icons::table_pane::{Tab, set_tab};
    for (i, tab) in Tab::ALL.into_iter().enumerate() {
        pane_shots(
            &format!("table{}", i + 1),
            None,
            &|s| {
                let id = s.execute("insert.table", &json!({"rows": 4, "cols": 3, "rect": [80, 120, 500, 200]})).unwrap()["id"].clone();
                s.execute("table.selectCells", &json!({"id": id, "from": [1, 1], "to": [1, 1]})).unwrap();
            },
            &|ctx| set_tab(ctx, tab),
        );
    }
}

/// A light and a dark picture of the window as `name`, after `setup` made the document and
/// `tab` chose the sub-panel; `pane` is a pane to open.
fn pane_shots(name: &str, pane: Option<&str>, setup: &dyn Fn(&mut Session), tab: &dyn Fn(&egui::Context)) {
    app_shots(name, pane, setup, tab, &|_| {});
}

/// [`pane_shots`], with `more` done to the app before the picture.
fn app_shots(name: &str, pane: Option<&str>, setup: &dyn Fn(&mut Session), tab: &dyn Fn(&egui::Context), more: &dyn Fn(&mut SlideApp)) {
    let _gpu = crate::gpu_lock::gpu_lock();
    let dir = std::env::var("SHOT_DIR").unwrap_or_else(|_| "/tmp/shots".into());
    std::fs::create_dir_all(&dir).unwrap();
    for dark in [false, true] {
        let mut s = Session::new();
        deckcraft_engine::sample::open_sample(&mut s).unwrap();
        setup(&mut s);
        let mut app = SlideApp::new(s, Services::default());
        app.ui.language = std::env::var("SHOT_LANG").unwrap_or_else(|_| "th".into());
        app.ui.pane = pane.map(Into::into);
        if pane == Some("comments") {
            app.ui.comment_focus = Some((0, 0));
        }
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1000.0)).with_pixels_per_point(2.0).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(2);
        h.state_mut().run("view.dark", json!({"on": dark})).unwrap();
        tab(&h.ctx);
        more(h.state_mut());
        h.run_steps(8);
        h.render().unwrap().save(format!("{dir}/{name}-{}.png", if dark { "dark" } else { "light" })).unwrap();
    }
}

/// The Slides pane's sub-panels, with a solid and a picture background, as
/// [`object_pane_screenshots`].
#[test]
#[ignore = "writes screenshots for review"]
fn slides_pane_screenshots() {
    use crate::panels::{SlidesTab, set_slides_tab};
    let plain = |s: &mut Session| {
        s.execute("design.background", &json!({"color": "#DBEAFE"})).unwrap();
    };
    pane_shots("slides1", Some("slides"), &plain, &|ctx| set_slides_tab(ctx, SlidesTab::Layout));
    pane_shots("slides2", Some("background"), &plain, &|_| {});
    let photo = std::env::var("SHOT_PICTURE").ok().and_then(|p| std::fs::read(p).ok());
    let png = photo.unwrap_or_else(|| deckcraft_render::Image { width: 2, height: 2, pixels: [200u8, 80, 40, 255].repeat(4) }.to_png());
    let picture = |s: &mut Session| {
        let data = deckcraft_engine::cmd::base64_encode(&png);
        s.execute("design.background", &json!({"picture": data, "name": "a.png", "pictureProps": {"tile": true}})).unwrap();
    };
    pane_shots("slides3", Some("background"), &picture, &|_| {});
}

/// The Diagram pane's sub-panels, as [`object_pane_screenshots`].
#[test]
#[ignore = "writes screenshots for review"]
fn diagram_pane_screenshots() {
    use krub_icons::diagram_pane::{Tab, set_tab};
    let setup = |s: &mut Session| {
        let items =
            json!([{"text": "วางแผน", "level": 0}, {"text": "สำรวจ", "level": 1}, {"text": "ออกแบบ", "level": 1}, {"text": "ลงมือทำ", "level": 0}]);
        s.execute("insert.smartArt", &json!({"kind": "process", "nodes": items})).unwrap();
    };
    pane_shots("diagram1", None, &setup, &|ctx| set_tab(ctx, Tab::Layout));
    pane_shots("diagram2", Some("smartart"), &setup, &|_| {});
}

/// The Chart pane's sub-panels, as [`object_pane_screenshots`].
#[test]
#[ignore = "writes screenshots for review"]
fn chart_pane_screenshots() {
    use krub_icons::chart_pane::{Tab, set_tab};
    let setup = |s: &mut Session| {
        s.execute("insert.chart", &json!({"kind": "column"})).unwrap();
    };
    for (i, tab) in Tab::ALL.into_iter().enumerate() {
        pane_shots(&format!("chart{}", i + 1), None, &setup, &|ctx| set_tab(ctx, tab));
    }
}

/// The Comments pane with a thread selected, as [`object_pane_screenshots`].
#[test]
#[ignore = "writes screenshots for review"]
fn comments_pane_screenshots() {
    let setup = |s: &mut Session| {
        s.prefs.author = "สมชาย ใจดี".into();
        s.execute("comment.add", &json!({"text": "ขอเพิ่มตัวเลขปีที่แล้วในหน้านี้ด้วย"})).unwrap();
        s.execute("comment.add", &json!({"text": "แก้สีหัวเรื่องแล้ว"})).unwrap();
        s.execute("comment.resolve", &json!({"index": 1})).unwrap();
        s.prefs.author = "Ada Lovelace".into();
        s.execute("comment.reply", &json!({"index": 0, "text": "ได้เลย จะเพิ่มให้วันนี้"})).unwrap();
    };
    pane_shots("comments", Some("comments"), &setup, &|_| {});
}

/// The Selection pane with an object selected, as [`object_pane_screenshots`].
#[test]
#[ignore = "writes screenshots for review"]
fn selection_pane_screenshots() {
    let setup = |s: &mut Session| {
        s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        let mut ids = Vec::new();
        for (i, name) in ["พื้นหลัง", "โลโก้", "หัวเรื่อง", "ปุ่ม"].iter().enumerate() {
            let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [40.0 + 130.0 * i as f64, 60, 110, 80]})).unwrap();
            s.execute("shape.rename", &json!({"id": r["id"], "name": name})).unwrap();
            ids.push(r["id"].clone());
        }
        let g = s.execute("arrange.group", &json!({"ids": [ids[2], ids[3]]})).unwrap();
        s.execute("shape.rename", &json!({"id": g["id"], "name": "กลุ่มหัวเรื่อง"})).unwrap();
        s.execute("shape.lock", &json!({"id": ids[0]})).unwrap();
        s.execute("selection.select", &json!({"id": ids[1]})).unwrap();
    };
    pane_shots("selection", Some("selection"), &setup, &|_| {});
}

/// The Text pane's two pages, with text selected and with nothing, as [`object_pane_screenshots`].
#[test]
#[ignore = "writes screenshots for review"]
fn text_pane_screenshots() {
    let nothing = |s: &mut Session| {
        s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    };
    let setup = |s: &mut Session| {
        nothing(s);
        s.execute("insert.textBox", &json!({"rect": [60, 60, 500, 120], "text": "ยอดขายไตรมาสนี้"})).unwrap();
        for (id, p) in [
            ("format.font", json!({"family": "TH Sarabun New"})),
            ("format.size", json!({"size": 28})),
            ("format.bold", json!({"on": true})),
            ("format.color", json!({"color": "#C00000"})),
            ("format.highlight", json!({"color": "#FFFF00"})),
            ("format.thaiDistribute", json!({})),
            ("format.anchor", json!({"anchor": "middle"})),
            ("format.bullets", json!({"on": true})),
            ("format.lineSpacing", json!({"lines": 1.5})),
        ] {
            s.execute(id, &p).unwrap();
        }
    };
    for (i, page) in ["text1", "text2"].into_iter().enumerate() {
        let tab = move |ctx: &egui::Context| {
            ctx.data_mut(|d| d.insert_temp(crate::ribbon::text_page_id(), i));
        };
        pane_shots(page, Some("text"), &setup, &tab);
        pane_shots(&format!("{page}-none"), Some("text"), &nothing, &tab);
    }
}

/// The panes of round 4: animation, design ideas, thesaurus, revisions, and the left panels (slides,
/// outline, slide master), as [`object_pane_screenshots`].
#[test]
#[ignore = "writes screenshots for review"]
fn round_four_screenshots() {
    let animated = |s: &mut Session| {
        s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        for (i, (name, effect, start)) in
            [("หัวเรื่องหลักของสไลด์", "fade", "onClick"), ("โลโก้", "zoom", "afterPrevious"), ("ปุ่ม", "pulse", "withPrevious")].iter().enumerate()
        {
            let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [40.0 + 200.0 * i as f64, 80, 150, 100]})).unwrap();
            s.execute("shape.rename", &json!({"id": r["id"], "name": name})).unwrap();
            s.execute("edit.select", &json!({"ids": [r["id"]]})).unwrap();
            s.execute("animation.add", &json!({"effect": effect, "start": start, "duration": 1000 + 500 * i})).unwrap();
        }
    };
    pane_shots("animation", Some("animation"), &animated, &|_| {});
    pane_shots("designer", Some("designer"), &|_| {}, &|_| {});
    app_shots("thesaurus", Some("thesaurus"), &|_| {}, &|_| {}, &|app| app.thesaurus_query = "goal".into());
    let compared = |s: &mut Session| {
        let bytes = |s: &mut Session| s.execute("file.saveBytes", &json!({})).unwrap()["data"].as_str().unwrap().to_string();
        let data = bytes(s);
        s.execute("file.openBytes", &json!({"name": "rev.deckcraft", "data": data})).unwrap();
        s.execute("slide.delete", &json!({"index": 1})).unwrap();
        s.execute("slide.go", &json!({"index": 0})).unwrap();
        let id = s.active().unwrap().doc.slides[0].shapes[0].id.0;
        s.execute("text.set", &json!({"id": id, "text": "ใหม่"})).unwrap();
        s.execute("slide.new", &json!({"layout": "titleAndContent", "title": "จากผู้ตรวจ"})).unwrap();
        let revised = bytes(s);
        s.close_document(1);
        s.set_active(0);
        s.execute("review.compare", &json!({"name": "ฉบับแก้ไข.deckcraft", "data": revised})).unwrap();
    };
    pane_shots("revisions", Some("revisions"), &compared, &|_| {});
    let sections = |s: &mut Session| {
        s.execute("section.add", &json!({"name": "บทนำ", "at": 0})).unwrap();
        s.execute("section.add", &json!({"name": "เนื้อหา", "at": 2})).unwrap();
        s.execute("slide.go", &json!({"index": 1})).unwrap();
    };
    pane_shots("thumbs", None, &sections, &|_| {});
    app_shots("outline", None, &|_| {}, &|_| {}, &|app| app.ui.view = crate::ViewMode::Outline);
    pane_shots(
        "master",
        None,
        &|s| {
            s.execute("view.slideMaster", &json!({"master": 0, "layout": 1})).unwrap();
        },
        &|_| {},
    );
}

/// The ribbon's buttons with a ∨, at rest and with the pointer on each half, light and dark, into
/// `$SHOT_DIR`.
#[test]
#[ignore = "writes screenshots for review"]
fn one_button_screenshots() {
    use egui_kittest::kittest::Queryable;
    let _gpu = crate::gpu_lock::gpu_lock();
    let dir = std::path::PathBuf::from(std::env::var("SHOT_DIR").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    for dark in [false, true] {
        let mut s = Session::new();
        deckcraft_engine::sample::open_sample(&mut s).unwrap();
        let id = s.active().unwrap().doc.slides[0].shapes[0].id.0;
        s.execute("edit.select", &json!({"ids": [id]})).unwrap();
        s.execute("format.bullets", &json!({"on": true})).unwrap();
        let mut app = SlideApp::new(s, Services::default());
        app.ui.language = "th".into();
        let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_pixels_per_point(2.0).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(2);
        h.state_mut().run("view.dark", json!({"on": dark})).unwrap();
        let mode = if dark { "dark" } else { "light" };
        for (name, tab, on) in [
            ("home", "Home", None),
            ("home-paste", "Home", Some("Paste")),
            ("home-new-slide-arrow", "Home", Some("New\nSlide options")),
            ("home-layout", "Home", Some("Layout options")),
            ("home-numbering", "Home", Some("Numbering")),
            ("home-highlight", "Home", Some("Text Highlight Color")),
            ("home-highlight-arrow", "Home", Some("Text Highlight Color options")),
            ("home-font-color", "Home", Some("Font Color")),
            ("home-font-color-arrow", "Home", Some("Font Color options")),
            ("view-zoom", "View", Some("Zoom options")),
            ("undo", "Home", Some("Undo History")),
        ] {
            h.state_mut().ui.tab = tab.into();
            h.remove_cursor();
            h.run_steps(6);
            if let Some(on) = on {
                let shown = on.strip_suffix(" options").map_or_else(
                    || crate::i18n::t(on).to_string(),
                    |b| crate::i18n::fmt(crate::i18n::t("{name} options"), &[("name", &crate::i18n::t(b).replace('\n', " "))]),
                );
                let at = h.get_all_by_label(&shown).next().map(|n| n.rect().center()).unwrap();
                h.hover_at(at);
                h.run_steps(4);
            }
            h.render().unwrap().save(dir.join(format!("{name}-{mode}.png"))).unwrap();
        }
    }
}
