//! Headless pictures of the whole PhutKrub window, drawn by the graphics card, so that the glass of
//! the ribbon and the side panels shows.
//!
//! `cargo run -p deckcraft-ui-egui --example ui_shot -- script.jsonl`
//!
//! The first line sets things up: `{"lang": "th", "dark": true, "glass": 0.5, "width": 1440,
//! "height": 900}`. Then `{"shot": "/abs/out.png"}` saves the window, `{"steps": n}` runs frames,
//! `{"wheel": [x, y]}` scrolls the slide, `{"clickAt": [x, y]}` clicks, `{"rightClick": [x, y]}` right-clicks,
//! `{"click": "name"}` clicks the control of that name, `{"moveTo": [x, y]}` moves the pointer, `{"zoom": 4.0}` sets the zoom
//! (null fits), `{"view": "outline"}`, `{"left": false}` and `{"right": false}` show or hide a panel, and
//! `{"method": …, "params": …}` runs a command.

use deckcraft_engine::Session;
use deckcraft_ui_egui::{Services, SlideApp, ViewMode};
use serde_json::{Value, json};

static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

type H = egui_kittest::Harness<'static, SlideApp>;

fn picture(seed: u32) -> String {
    let img = image::RgbImage::from_fn(900, 500, |x, y| {
        let v = (x / 90 + y / 100 + seed) % 6;
        image::Rgb([[220, 40, 40], [30, 30, 30], [250, 210, 40], [40, 120, 220], [250, 250, 250], [30, 150, 90]][v as usize])
    });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).expect("png");
    deckcraft_engine::cmd::base64_encode(&out.into_inner())
}

/// Thai slides with bright pictures and shapes.
fn deck() -> Session {
    let mut s = Session::with_new();
    for i in 0..8u32 {
        s.execute("slide.new", &json!({"layout": "blank"})).expect("slide");
        s.execute("insert.picture", &json!({"data": picture(i), "name": "a.png", "rect": [0, 0, 960, 540]})).expect("picture");
        let text = "การประชุมเชิงปฏิบัติการประจำปี";
        let id = s.execute("shape.insert", &json!({"preset": "roundRect", "rect": [180, 200, 600, 140]})).expect("shape")["id"].clone();
        s.execute("text.set", &json!({"id": id, "text": text})).ok();
    }
    s.execute("edit.select", &json!({"ids": []})).ok();
    s.execute("slide.go", &json!({"index": 1})).ok();
    s
}

fn step_n(h: &mut H, n: usize) {
    for _ in 0..n {
        let mut raw = std::mem::take(h.input_mut());
        let ctx = h.ctx.clone();
        h.state_mut().raw_input_hook(&ctx, &mut raw);
        *h.input_mut() = raw;
        h.step();
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: ui_shot script.jsonl");
    let script = std::fs::read_to_string(&path).expect("read script");
    let lines: Vec<Value> = script.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).expect("json line")).collect();
    let first = lines.first().cloned().unwrap_or_default();
    let mut app = SlideApp::new(deck(), Services::default());
    app.integrated_titlebar = true;
    app.ui.language = first["lang"].as_str().unwrap_or("th").into();
    app.ui.glass_opacity = first["glass"].as_f64().unwrap_or(0.5) as f32;
    app.open_default_pane();
    if first["dark"].as_bool() == Some(true) {
        app.run("view.dark", json!({"on": true})).expect("dark");
    }
    let (w, height) = (first["width"].as_f64().unwrap_or(1440.0) as f32, first["height"].as_f64().unwrap_or(900.0) as f32);
    let card = egui_kittest::wgpu::create_render_state(egui_kittest::wgpu::default_wgpu_setup(), egui_wgpu::RendererOptions::PREDICTABLE);
    app.glass = krub_glass::Glass::even_in_software(card.clone());
    let mut h: H = egui_kittest::Harness::builder()
        .with_size(egui::vec2(w, height))
        .with_pixels_per_point(2.0)
        .with_max_steps(1_000_000)
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(card))
        .build_ui_state(
            |ui, app: &mut SlideApp| {
                if !READY.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                // To the window's edges, as in the app (the harness leaves a margin).
                let mut window = ui.new_child(egui::UiBuilder::new().max_rect(ctx.content_rect()));
                window.set_clip_rect(ctx.content_rect());
                app.ui(&mut window);
            },
            app,
        );
    h.input_mut().max_texture_side = Some(8192);
    READY.store(true, std::sync::atomic::Ordering::Relaxed);
    step_n(&mut h, 20);
    for l in lines {
        if let Some(p) = l["shot"].as_str() {
            step_n(&mut h, 4);
            h.render().expect("render").save(p).expect("save png");
            println!("{p}");
        } else if let Some(n) = l["steps"].as_u64() {
            step_n(&mut h, n as usize);
        } else if let Some(z) = l.get("zoom") {
            h.state_mut().ui.zoom = z.as_f64().map(|z| z as f32);
            step_n(&mut h, 4);
        } else if let Some(v) = l["view"].as_str() {
            h.state_mut().ui.view = match v {
                "outline" => ViewMode::Outline,
                "sorter" => ViewMode::Sorter,
                _ => ViewMode::Normal,
            };
            step_n(&mut h, 8);
        } else if let Some(on) = l["left"].as_bool() {
            if h.state().left_shown() != on {
                h.state_mut().toggle_left();
            }
            step_n(&mut h, 4);
        } else if let Some(on) = l["right"].as_bool() {
            deckcraft_ui_egui::panes::set_panel_hidden(&h.ctx, !on);
            step_n(&mut h, 4);
        } else if let Ok([x, y]) = serde_json::from_value::<[f32; 2]>(l["wheel"].clone()) {
            h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(w / 2.0, height / 2.0)));
            h.input_mut().events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(-x, -y),
                phase: egui::TouchPhase::Move,
                modifiers: Default::default(),
                source: egui::MouseWheelSource::Trackpad,
            });
            step_n(&mut h, 30);
        } else if let Some(([x, y], button)) = [("clickAt", egui::PointerButton::Primary), ("rightClick", egui::PointerButton::Secondary)]
            .into_iter()
            .find_map(|(key, button)| Some((serde_json::from_value::<[f32; 2]>(l[key].clone()).ok()?, button)))
        {
            let pos = egui::pos2(x, y);
            h.input_mut().events.push(egui::Event::PointerMoved(pos));
            step_n(&mut h, 2);
            for pressed in [true, false] {
                h.input_mut().events.push(egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() });
                step_n(&mut h, 2);
            }
        } else if let Ok([x, y]) = serde_json::from_value::<[f32; 2]>(l["moveTo"].clone()) {
            h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x, y)));
            step_n(&mut h, 4);
        } else if let Some(name) = l["click"].as_str() {
            use egui_kittest::kittest::Queryable;
            match h.query_all_by_label(name).last() {
                Some(n) => n.click(),
                None => eprintln!("no control named {name}"),
            }
            step_n(&mut h, 8);
        } else if let Some(m) = l["method"].as_str() {
            println!("{m}: {:?}", h.state_mut().run(m, l["params"].clone()).err());
            step_n(&mut h, 4);
        }
    }
}
