//! How long whole frames take, the graphics card's part included: the real window at 1440 × 900 pt
//! and 2×, a long document with pictures, a table and highlights, both side panels open.
//!
//! `cargo run --release -p wordcraft-ui-egui --example frame_bench`
//!
//! Each frame is timed from the start of `WordApp::logic` until the graphics card has finished
//! drawing it, with no waiting for the display. A frame has 16.7 ms at 60 frames a second.

use std::time::Instant;

use egui_kittest::wgpu::{create_render_state, default_wgpu_setup};
use egui_wgpu::{RenderState, ScreenDescriptor, wgpu};
use serde_json::json;
use wordcraft_engine::Session;
use wordcraft_ui_egui::{Services, WordApp};

static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Draws like the window does and waits for the graphics card, without reading the picture back.
struct Card(RenderState);

impl egui_kittest::TestRenderer for Card {
    fn handle_delta(&mut self, delta: &mut egui::TexturesDelta) {
        let mut r = self.0.renderer.write();
        for (id, images) in delta.set.drain() {
            for image in images {
                r.update_texture(&self.0.device, &self.0.queue, id, &image);
            }
        }
        for id in delta.free.drain() {
            r.free_texture(&id);
        }
    }

    fn render(&mut self, ctx: &egui::Context, output: &egui::FullOutput) -> Result<image::RgbaImage, String> {
        let mut r = self.0.renderer.write();
        let mut encoder = self.0.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let ppp = ctx.pixels_per_point();
        let size = ctx.content_rect().size() * ppp;
        let screen = ScreenDescriptor { pixels_per_point: ppp, size_in_pixels: [size.x.round() as u32, size.y.round() as u32] };
        let jobs = ctx.tessellate(output.shapes.clone(), ppp);
        let user = r.update_buffers(&self.0.device, &self.0.queue, &mut encoder, &jobs, &screen);
        let texture = self.0.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: screen.size_in_pixels[0], height: screen.size_in_pixels[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.0.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                        depth_slice: None,
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            r.render(&mut pass, &jobs, &screen);
        }
        self.0.queue.submit(user.into_iter().chain(std::iter::once(encoder.finish())));
        self.0.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        Ok(image::RgbaImage::new(1, 1))
    }
}

type H = egui_kittest::Harness<'static, WordApp>;

fn frame(h: &mut H) -> f64 {
    let t = Instant::now();
    let mut raw = std::mem::take(h.input_mut());
    h.state_mut().raw_input_hook(&mut raw);
    *h.input_mut() = raw;
    h.step();
    h.render().expect("render");
    t.elapsed().as_secs_f64() * 1e3
}

fn wheel(h: &mut H, dy: f32, modifiers: egui::Modifiers) {
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(700.0, 500.0)));
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        modifiers,
    });
}

fn report(name: &str, mut v: Vec<f64>) {
    v.sort_by(f64::total_cmp);
    let at = |q: f64| v.get(((v.len() as f64 - 1.0) * q).round() as usize).copied().unwrap_or(0.0);
    let over = v.iter().filter(|t| **t > 16.7).count();
    println!("{name:<28} median {:5.1}  95% {:5.1}  most {:5.1} ms   over 16.7 ms: {over}/{}", at(0.5), at(0.95), at(1.0), v.len());
}

/// Colour stripes, `w` × `h`, as a PNG.
fn picture(seed: u32) -> String {
    let img = image::RgbImage::from_fn(900, 600, |x, y| {
        let v = (x / 40 + y / 60 + seed) % 6;
        image::Rgb([[220, 40, 40], [30, 30, 30], [250, 210, 40], [40, 120, 220], [250, 250, 250], [30, 150, 90]][v as usize])
    });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).expect("png");
    wordcraft_engine::cmd::insert::base64_encode(&out.into_inner())
}

fn long_document() -> Session {
    let para = "การประชุมเชิงปฏิบัติการครั้งนี้มีวัตถุประสงค์เพื่อทบทวนแผนงานประจำปี และกำหนดแนวทางการดำเนินงานของแต่ละฝ่ายให้สอดคล้องกัน ";
    let text = (0..400).map(|i| format!("{}. {}", i + 1, para.repeat(3))).collect::<Vec<_>>().join("\n");
    let doc = wordcraft_doc::Document::from_text(&text);
    let mut s = Session::new(doc);
    for i in 0..40usize {
        let block = 400 - i * 10 - 1;
        s.run("caret.set", &json!({"pos": {"story": "body", "path": [block], "off": 0}})).ok();
        s.run("insert.picture", &json!({"data": picture(i as u32), "width": 420})).expect("picture");
    }
    s.run("caret.set", &json!({"pos": {"story": "body", "path": [0], "off": 0}})).ok();
    s
}

fn main() {
    let session = long_document();
    let mut app = WordApp::new(session, Services::default());
    app.integrated_titlebar = true;
    app.ui.language = "th".into();
    app.ui.startup_panels = serde_json::from_value(json!("both")).expect("panels");
    app.show_startup_panels();
    if let Some(v) = std::env::var("GLASS").ok().and_then(|v| v.parse::<f32>().ok()) {
        app.ui.glass_opacity = v;
    }
    // The same card and options as the app's window.
    let rs = create_render_state(default_wgpu_setup(), egui_wgpu::RendererOptions::default());
    println!("{:?}", rs.adapter.get_info().name);
    app.glass = krub_glass::Glass::new(Some(rs.clone()));
    let mut h: H = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(2.0)
        .with_max_steps(1_000_000)
        .with_step_dt(1.0 / 60.0)
        .renderer(Card(rs))
        .build_ui_state(
            |ui, app: &mut WordApp| {
                if !READY.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
    h.input_mut().max_texture_side = Some(8192);
    READY.store(true, std::sync::atomic::Ordering::Relaxed);
    for _ in 0..30 {
        frame(&mut h);
    }
    println!("{} pages", h.state_mut().session.layout().pages.len());
    for zoom in [100, 400] {
        let _ = h.state_mut().run("view.zoom", json!({"value": zoom}));
        for _ in 0..20 {
            frame(&mut h);
        }
        report(&format!("still, {zoom}%"), (0..60).map(|_| frame(&mut h)).collect());
        let scroll = (0..300)
            .map(|_| {
                wheel(&mut h, -30.0, egui::Modifiers::NONE);
                frame(&mut h)
            })
            .collect();
        report(&format!("scrolling, {zoom}%"), scroll);
        for _ in 0..20 {
            frame(&mut h);
        }
        let zooming = (0..60)
            .map(|i| {
                wheel(&mut h, if i < 30 { 6.0 } else { -6.0 }, egui::Modifiers::COMMAND | egui::Modifiers::CTRL);
                frame(&mut h)
            })
            .collect();
        report(&format!("zooming, around {zoom}%"), zooming);
    }
    let _ = h.state_mut().run("view.zoom", json!({"value": 100}));
    for _ in 0..20 {
        frame(&mut h);
    }
    let mut slides = Vec::new();
    for i in 0..6 {
        let show = i % 2 == 1;
        let _ = h.state_mut().run("view.navigationPane", json!({"value": show}));
        slides.extend((0..20).map(|_| frame(&mut h)));
    }
    report("a panel opening and closing", slides);
}
