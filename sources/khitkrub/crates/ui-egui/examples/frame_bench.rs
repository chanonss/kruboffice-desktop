//! How long a frame of the whole window takes with the graphics card: a coloured sheet of 5,000
//! rows, the side panel open.
//!
//! `cargo run --release -p gridcraft-ui-egui --example frame_bench` (`GLASS=1` for solid bars).

use egui_kittest::wgpu::{create_render_state, default_wgpu_setup};
use egui_wgpu::{RenderState, ScreenDescriptor, wgpu};
use gridcraft_engine::Session;
use gridcraft_ui_egui::{Services, SheetApp};
use serde_json::json;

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

type H = egui_kittest::Harness<'static, SheetApp>;

fn book() -> Session {
    let mut s = Session::new();
    s.new_workbook();
    let colours = ["#D64541", "#F4B434", "#349864", "#3A7BD5", "#8E54B0", "#FFFFFF", "#202020"];
    let rows: Vec<Vec<String>> = (0..5000).map(|r| (0..26).map(|c| format!("{}", (r * 37 + c * 911) % 10_000)).collect()).collect();
    s.execute("range.setValues", json!({"range": "A1", "values": rows})).expect("values");
    for (i, c) in (0..26u8).zip(colours.iter().cycle()) {
        let col = char::from(b'A' + i);
        s.execute("home.fillColor", json!({"range": format!("{col}1:{col}5000"), "color": c})).expect("fill");
    }
    s.execute("selection.set", json!({"cell": "B2"})).ok();
    s
}

fn wheel(h: &mut H, delta: egui::Vec2, modifiers: egui::Modifiers) {
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(600.0, 500.0)));
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        phase: egui::TouchPhase::Move,
        modifiers,
        source: egui::MouseWheelSource::Trackpad,
    });
}

/// One frame, drawn by the card, in milliseconds.
#[expect(clippy::disallowed_methods, reason = "a native-only measuring tool")]
fn frame(h: &mut H) -> f64 {
    let t = std::time::Instant::now();
    h.step();
    h.render().expect("render");
    t.elapsed().as_secs_f64() * 1000.0
}

fn report(name: &str, mut ms: Vec<f64>) {
    ms.sort_by(f64::total_cmp);
    let at = |q: f64| ms[((ms.len() - 1) as f64 * q) as usize];
    let slow = ms.iter().filter(|v| **v > 16.7).count();
    println!("{name:28} median {:5.1}  95% {:5.1}  most {:5.1} ms   over 16.7 ms: {slow}/{}", at(0.5), at(0.95), at(1.0), ms.len());
}

fn main() {
    let mut app = SheetApp::new(book(), Services::default());
    app.open_default_pane();
    if let Some(v) = std::env::var("GLASS").ok().and_then(|v| v.parse::<f32>().ok()) {
        app.ui.glass_opacity = v;
    }
    let card = create_render_state(default_wgpu_setup(), egui_wgpu::RendererOptions::default());
    println!("{:?}", card.adapter.get_info().name);
    app.glass = krub_glass::Glass::new(Some(card.clone()));
    let mut h: H = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(2.0)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(1_000_000)
        .renderer(Card(card))
        .build_ui_state(
            |ui, app: &mut SheetApp| {
                if !READY.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                let mut window = ui.new_child(egui::UiBuilder::new().max_rect(ctx.content_rect()));
                window.set_clip_rect(ctx.content_rect());
                app.ui(&mut window);
            },
            app,
        );
    h.input_mut().max_texture_side = Some(8192);
    READY.store(true, std::sync::atomic::Ordering::Relaxed);
    h.ctx.all_styles_mut(|s| s.animation_time = 1.0 / 12.0);
    for zoom in [100, 50, 400] {
        h.state_mut().run("view.zoom", json!({"percent": zoom})).expect("zoom");
        for _ in 0..40 {
            frame(&mut h);
        }
        report(&format!("still, {zoom}%"), (0..40).map(|_| frame(&mut h)).collect());
        let scroll = (0..120)
            .map(|i| {
                wheel(&mut h, egui::vec2(0.0, if i % 100 < 60 { -40.0 } else { 40.0 }), egui::Modifiers::NONE);
                frame(&mut h)
            })
            .collect();
        report(&format!("scrolling, {zoom}%"), scroll);
        let mut slides = Vec::new();
        for _ in 0..4 {
            let ctx = h.ctx.clone();
            gridcraft_ui_egui::panes::toggle_panel(h.state_mut(), &ctx);
            slides.extend((0..20).map(|_| frame(&mut h)));
        }
        report(&format!("the panel sliding, {zoom}%"), slides);
    }
}
