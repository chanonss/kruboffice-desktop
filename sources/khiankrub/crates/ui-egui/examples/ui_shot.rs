//! Headless UI screenshots: renders the whole WordCraft window offscreen (wgpu), so it works
//! with a locked screen or a hidden window.
//!
//! `cargo run -p wordcraft-ui-egui --example ui_shot -- script.jsonl`
//!
//! The script is JSON lines: control-channel requests (`{"method": …, "params": …}`, see
//! `docs/control-protocol.md`), `{"shot": "/abs/out.png"}` to save the window as PNG, or
//! `{"steps": n}` to run extra frames, or `{"wait": ms}` to keep running frames for a while (for
//! background work such as a Zotero session). The window is 1440×900 pt at 2× and opens the sample
//! document unless the first line is `{"empty": true}` (`{"empty": true, "thai": true}`: a blank
//! document with KhianKrub's Thai defaults); `{"empty": true, "startScreen": true}`
//! starts the way the desktop app does with nothing to open (File › Home, #766).
//! `"drafts": true` on the first line gives Home two sample browser drafts (the web's list), and
//! `"lang": "th"` sets the interface language; `"openDraft": true` with it makes the open
//! document a saved browser draft (the file card's draft lines). A later `{"clearDrafts": "first" | "last"}` line
//! opens that step of the "Delete all drafts" confirmation. `{"click": "label"}` clicks the widget
//! whose accessible label contains `label`; `{"drag": [[x0, y0], [x1, y1]]}` drags the primary
//! button between two window points (logical, 1440×900 frame); with `"hold": true` the button
//! stays down (a shot mid-drag) until `{"release": [x, y]}`. `{"rightClick": [x, y]}` right-clicks
//! there (the context menu); `{"clickAt": [x, y]}` clicks there; `{"type": "text"}` types into the focused field. `"printHook": true` on the first
//! line gives the host a print hook, so File › Print shows its Print button. `"startupPanels":
//! "both"` (or `sidePanelOnly`, `navigationOnly`, `none`) starts the side panels as File › Options
//! › Show at start says, as the apps do. `"pickFile": "/abs/path"` on the first line answers every
//! Open dialog with that file.

use wordcraft_engine::Session;
use wordcraft_ui_egui::{ControlRequest, Services, WordApp};

static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    let path = std::env::args().nth(1).expect("usage: ui_shot script.jsonl");
    let script = std::fs::read_to_string(&path).expect("read script");
    let (tx, rx) = std::sync::mpsc::channel::<ControlRequest>();
    let lines: Vec<serde_json::Value> =
        script.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).expect("json line")).collect();
    let thai = lines.first().is_some_and(|l| l.get("thai").is_some());
    let doc = if thai {
        // A blank document with KhianKrub's Thai defaults (TH Sarabun New), as the apps start one.
        let mut d = wordcraft_doc::Document::new();
        d.apply_khiankrub_blank_defaults();
        d
    } else if lines.first().is_some_and(|l| l.get("empty").is_some()) {
        wordcraft_doc::Document::new()
    } else {
        wordcraft_engine::sample::sample_document()
    };
    let mut app = WordApp::new(Session::new(doc), Services::default()).with_control(rx);
    // `"pickFile": "/abs/path"` on the first line: every Open dialog picks that file (a QR logo,
    // a picture to insert).
    if let Some(pick) = lines.first().and_then(|l| l.get("pickFile")).and_then(|v| v.as_str()).map(str::to_string) {
        app.services.pick_open = Some(Box::new(move |_| Some(pick.clone())));
    }
    // `"printHook": true` on the first line: a host that can print (the Print page's Print button).
    if lines.first().is_some_and(|l| l.get("printHook").is_some()) {
        app.services.print = Some(Box::new(|_| Ok(())));
    }
    if thai {
        app.session.set_thai_defaults(true);
    }
    // `"pictures": true` on the first line, with `thai`: Thai text and bright pictures, to look at
    // the glass of the ribbon and the panels with.
    if lines.first().is_some_and(|l| l.get("pictures").is_some()) {
        thai_page_with_pictures(&mut app.session);
    }
    app.integrated_titlebar = true;
    if let Some(lang) = lines.first().and_then(|l| l.get("lang")).and_then(|v| v.as_str()) {
        app.ui.language = lang.into();
    }
    if lines.first().is_some_and(|l| l.get("drafts").is_some()) {
        let open = lines.first().is_some_and(|l| l.get("openDraft").is_some());
        let list = vec![
            wordcraft_ui_egui::BrowserDraft {
                id: "a-1".into(), name: "รายงานประจำเดือน".into(), saved: "21/11/2569 14:32".into()
            },
            wordcraft_ui_egui::BrowserDraft {
                id: "b-2".into(), name: "จดหมายถึงคุณสมชาย".into(), saved: "20/11/2569 09:10".into()
            },
        ];
        app.services.browser_recovery = Some(wordcraft_ui_egui::BrowserRecoveryServices {
            status: Box::new(|| "Drafts are kept on this device"),
            has_drafts: Box::new(|| false),
            manage: Box::new(|| {}),
            drafts: Box::new(move |_| Some(list.clone())),
            act: Box::new(|_, _| {}),
            fragile: Box::new(|| false),
            open_draft: Box::new(move || open.then_some(true)),
        });
    }
    // `"glass": 0.0` to `1.0` on the first line: the transparency setting; `"dark": true`: the theme.
    if let Some(v) = lines.first().and_then(|l| l.get("glass")).and_then(|v| v.as_f64()) {
        app.ui.glass_opacity = v as f32;
    }
    if lines.first().is_some_and(|l| l.get("dark").is_some()) {
        app.ui.theme = serde_json::from_value(serde_json::json!("dark")).expect("theme");
    }
    if let Some(which) = lines.first().and_then(|l| l.get("startupPanels")) {
        app.ui.startup_panels = serde_json::from_value(which.clone()).expect("startupPanels");
        app.show_startup_panels();
    }
    if lines.first().is_some_and(|l| l.get("startScreen").is_some()) {
        app.start_screen();
    }
    let w = lines.iter().find_map(|l| l.get("width").and_then(|v| v.as_f64())).unwrap_or(1440.0) as f32;
    let h = lines.iter().find_map(|l| l.get("height").and_then(|v| v.as_f64())).unwrap_or(900.0) as f32;
    // The see-through ribbon and panels blur with the card the picture is drawn by.
    let card = egui_kittest::wgpu::create_render_state(egui_kittest::wgpu::default_wgpu_setup(), egui_wgpu::RendererOptions::PREDICTABLE);
    app.glass = krub_glass::Glass::even_in_software(card.clone());
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(w, h))
        .with_pixels_per_point(2.0)
        .with_max_steps(1_000_000)
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(card))
        .build_ui_state(
            |ui, app: &mut WordApp| {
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
    harness.input_mut().max_texture_side = Some(8192);
    READY.store(true, std::sync::atomic::Ordering::Relaxed);
    step_n(&mut harness, 6);
    for l in lines {
        if let Some(p) = l.get("shot").and_then(|v| v.as_str()) {
            step_n(&mut harness, 4);
            match harness.render() {
                Ok(img) => {
                    img.save(p).expect("save png");
                    println!("{p}");
                }
                Err(e) => eprintln!("render failed: {e}"),
            }
        } else if let Some(step) = l.get("clearDrafts").and_then(|v| v.as_str()) {
            let step = if step == "last" { krub_icons::clear_drafts::Step::Last } else { krub_icons::clear_drafts::Step::First };
            krub_icons::clear_drafts::open(&harness.ctx, step);
            step_n(&mut harness, 2);
        } else if let Some(text) = l.get("type").and_then(|v| v.as_str()) {
            harness.input_mut().events.push(egui::Event::Text(text.to_string()));
            step_n(&mut harness, 4);
        } else if let Some(label) = l.get("click").and_then(|v| v.as_str()) {
            use egui_kittest::kittest::Queryable;
            // The control with exactly this name first, else the one whose name contains it.
            match harness.query_all_by_label(label).last() {
                Some(n) => n.click(),
                None => harness.get_by_label_contains(label).click(),
            }
            step_n(&mut harness, 4);
        } else if let Some([a, b]) = l.get("drag").and_then(|v| serde_json::from_value::<[[f32; 2]; 2]>(v.clone()).ok()) {
            let hold = l.get("hold").and_then(|v| v.as_bool()).unwrap_or(false);
            drag(&mut harness, egui::pos2(a[0], a[1]), egui::pos2(b[0], b[1]), hold);
        } else if let Some(([x, y], secondary)) = l
            .get("rightClick")
            .map(|v| (v, true))
            .or_else(|| l.get("clickAt").map(|v| (v, false)))
            .and_then(|(v, secondary)| serde_json::from_value::<[f32; 2]>(v.clone()).ok().map(|p| (p, secondary)))
        {
            let pos = egui::pos2(x, y);
            harness.input_mut().events.push(egui::Event::PointerMoved(pos));
            step_n(&mut harness, 2);
            for pressed in [true, false] {
                harness.input_mut().events.push(egui::Event::PointerButton {
                    pos,
                    button: if secondary { egui::PointerButton::Secondary } else { egui::PointerButton::Primary },
                    pressed,
                    modifiers: Default::default(),
                });
                step_n(&mut harness, 2);
            }
            step_n(&mut harness, 4);
        } else if let Some([x, y]) = l.get("release").and_then(|v| serde_json::from_value::<[f32; 2]>(v.clone()).ok()) {
            release(&mut harness, egui::pos2(x, y));
        } else if let Some([x, y]) = l.get("wheel").and_then(|v| serde_json::from_value::<[f32; 2]>(v.clone()).ok()) {
            // Scrolls the page by so many points.
            harness.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(w / 2.0, h / 2.0)));
            harness.input_mut().events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(-x, -y),
                phase: egui::TouchPhase::Move,
                modifiers: Default::default(),
            });
            step_n(&mut harness, 12);
        } else if let Some(n) = l.get("steps").and_then(|v| v.as_u64()) {
            step_n(&mut harness, n as usize);
        } else if let Some(ms) = l.get("wait").and_then(|v| v.as_u64()) {
            let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
            while std::time::Instant::now() < end {
                step(&mut harness);
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        } else if let Some(m) = l.get("method").and_then(|v| v.as_str()) {
            let (req, reply) = ControlRequest::new(m, l.get("params").cloned().unwrap_or_default());
            tx.send(req).expect("send");
            for _ in 0..60 {
                step(&mut harness);
                if let Ok(r) = reply.try_recv() {
                    let s = r.to_string();
                    // `UI_SHOT_FULL=1` prints whole replies (e.g. `document.inspect` for scripted checks).
                    let cut = if std::env::var_os("UI_SHOT_FULL").is_some() { s.len() } else { s.len().min(300) };
                    println!("{m}: {}", s.get(..cut).unwrap_or(&s));
                    break;
                }
            }
            step_n(&mut harness, 2);
        }
    }
}

fn thai_page_with_pictures(s: &mut Session) {
    let para = "การประชุมเชิงปฏิบัติการครั้งนี้มีวัตถุประสงค์เพื่อทบทวนแผนงานประจำปี และกำหนดแนวทางการดำเนินงานของแต่ละฝ่ายให้สอดคล้องกัน ";
    let picture = |seed: u32| {
        let img = image::RgbImage::from_fn(900, 500, |x, y| {
            let v = (x / 90 + y / 100 + seed) % 6;
            image::Rgb([[220, 40, 40], [30, 30, 30], [250, 210, 40], [40, 120, 220], [250, 250, 250], [30, 150, 90]][v as usize])
        });
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).expect("png");
        wordcraft_engine::cmd::insert::base64_encode(&out.into_inner())
    };
    for i in 0..12u32 {
        s.run("text.insert", &serde_json::json!({"text": format!("{}. {}", i + 1, para.repeat(3))})).expect("text");
        s.run("text.newParagraph", &serde_json::json!({})).ok();
        if i % 2 == 0 {
            s.run("insert.picture", &serde_json::json!({"data": picture(i), "width": 450})).expect("picture");
            s.run("text.newParagraph", &serde_json::json!({})).ok();
        }
    }
    s.run("caret.set", &serde_json::json!({"pos": {"story": "body", "path": [0], "off": 0}})).ok();
}

fn step(harness: &mut egui_kittest::Harness<'_, WordApp>) {
    let mut raw = std::mem::take(harness.input_mut());
    harness.state_mut().raw_input_hook(&mut raw);
    *harness.input_mut() = raw;
    harness.step();
}

fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
}

/// A primary-button drag from `a` to `b` in eight moves, a frame each; `hold` leaves the button
/// down at `b`.
fn drag(harness: &mut egui_kittest::Harness<'_, WordApp>, a: egui::Pos2, b: egui::Pos2, hold: bool) {
    harness.input_mut().events.push(egui::Event::PointerMoved(a));
    step_n(harness, 2);
    harness.input_mut().events.push(button(a, true));
    step_n(harness, 2);
    for i in 1..=8 {
        harness.input_mut().events.push(egui::Event::PointerMoved(a + (b - a) * (i as f32 / 8.0)));
        step(harness);
    }
    if !hold {
        release(harness, b);
    }
}

/// Lift the primary button at `at`.
fn release(harness: &mut egui_kittest::Harness<'_, WordApp>, at: egui::Pos2) {
    harness.input_mut().events.push(button(at, false));
    step_n(harness, 4);
}

fn step_n(harness: &mut egui_kittest::Harness<'_, WordApp>, n: usize) {
    for _ in 0..n {
        step(harness);
    }
}
