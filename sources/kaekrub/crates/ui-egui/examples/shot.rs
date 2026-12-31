//! Headless screenshot of the real PdfCraft shell (egui_kittest + wgpu, no window needed).
//!
//! ```text
//! cargo run -p pdfcraft-ui-egui --example shot -- out.png [file.pdf] [--size 1440x900] [--scale 2] [--page 3 --panel pages …]
//! ```
//! `--width N` downscales the image to N pixels wide (README screenshots). Any other
//! `--key value` pair is passed to `PdfCraftApp::set_option`
//! (the same verbs as the desktop app's command-line flags and the future control channel).
//! `--ocr-verify on` ignores any file and instead builds a synthetic scanned page, recognizes
//! it with the real engines (models required: `cargo xtask models`) and opens the OCR Verify
//! screen on the result, as a reviewer sees it.

use std::time::{Duration, Instant};

use egui_kittest::Harness;
use pdfcraft_engine::ocr::{MergeStrategy, OcrSettings};
use pdfcraft_engine::{Session, export};
use pdfcraft_ui_egui::PdfCraftApp;

/// Build a one-page PDF that is only a picture of a sentence (as a scanner would produce),
/// recognize it with the engines named in `settings` and open the OCR Verify screen on the
/// result — the same path the review tests use, with a real recognition behind it. The toolbar
/// dropdowns are seeded to the ensemble the shot ran.
fn load_ocr_verify(app: &mut PdfCraftApp) -> Result<(), String> {
    let mut s = Session::new();
    let text = s
        .create_from_text(
            "t",
            "Scanned pages are pictures of words.\nThe Verify screen reads them back before anything is applied.\nReview the uncertain words, then Accept.",
        )
        .map_err(|e| e.to_string())?;
    let id = s.open("text.pdf", None, text, None).map_err(|e| e.to_string())?;
    let png = export::Exporter::new(s.get(id).ok_or("the document is gone")?).png(0, 150.0).map_err(|e| e.to_string())?;
    // Keep the text block of the rendered page, so the scan is a short note-sized picture:
    // the whole page and the confidence legend fit in the shot's source-page pane.
    let page = craft_image_codecs::decode(&png).map_err(|e| e.to_string())?;
    let crop_h = ((page.height() as f32 * 0.34) as u32).max(1);
    let bpp = page.layout().channels() as usize;
    let row_bytes = page.width() as usize * bpp;
    let cropped_data = page.as_u8().ok_or("expected 8-bit PNG")?[..crop_h as usize * row_bytes].to_vec();
    let cropped = craft_image_codecs::Image::from_u8(page.width(), crop_h, page.layout(), cropped_data).map_err(|e| e.to_string())?;
    let scan_png = craft_image_codecs::encode(&cropped, craft_image_codecs::Format::Png, &craft_image_codecs::EncodeOptions::default())
        .map_err(|e| e.to_string())?;
    let scan = s.create_from_images(&[("scan.png".into(), scan_png)]).map_err(|e| e.to_string())?.to_vec();
    let settings =
        OcrSettings { engine: pdfcraft_engine::ocr::EngineChoice::Auto, strategy: MergeStrategy::ConfidenceWeighted, ..OcrSettings::default() };
    app.ocr_draft.engine = settings.engine;
    app.ocr_draft.strategy = settings.strategy;
    app.open_bytes(&egui::Context::default(), "scan.pdf", None, scan).map_err(|e| e.to_string())?;
    if !app.execute(&egui::Context::default(), "ocr.correct") {
        return Err("ocr.correct did not run".into());
    }
    let Some((_, id)) = app.active_ids() else { return Err("no open document".into()) };
    let job = app.session.ocr_job(id, &[], settings.clone()).ok_or("the OCR job could not be captured")?;
    let recognizers = pdfcraft_engine::ocr::recognizers(&settings)?;
    let guard = job.guard.clone();
    let pages = job.run(&recognizers, |_, _| true);
    app.ocr_verify.load(id, guard, pages);
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let out = args.next().ok_or("usage: shot <out.png> [file.pdf] [--option value …]")?;
    let (mut file, mut opts) = (None, Vec::new());
    let (mut size, mut scale) = (egui::vec2(1440.0, 900.0), 2.0f32);
    let mut width: Option<u32> = None;
    let mut ocr_verify = false;
    let mut typed: Option<String> = None;
    let mut commands: Vec<String> = Vec::new();
    let mut clicks: Vec<egui::Pos2> = Vec::new();
    while let Some(a) = args.next() {
        match a.strip_prefix("--") {
            Some("size") => {
                let v = args.next().unwrap_or_default();
                let (w, h) = v.split_once('x').ok_or("--size WxH")?;
                size = egui::vec2(w.parse().map_err(|_| "bad width")?, h.parse().map_err(|_| "bad height")?);
            }
            Some("scale") => scale = args.next().and_then(|v| v.parse().ok()).ok_or("bad --scale")?,
            Some("width") => width = Some(args.next().and_then(|v| v.parse().ok()).ok_or("bad --width")?),
            // Text typed once the window has settled, as into the command palette (`--palette on --type …`).
            // A click at X,Y in points, after the commands; each one given is a click of its own.
            Some("click") => {
                let v = args.next().unwrap_or_default();
                let (x, y) = v.split_once(',').ok_or("--click X,Y")?;
                clicks.push(egui::pos2(x.parse().map_err(|_| "bad x")?, y.parse().map_err(|_| "bad y")?));
            }
            // A command run once the window has settled.
            Some("execute") => commands.extend(args.next()),
            Some("type") => typed = args.next(),
            Some("ocr-verify") => ocr_verify = args.next().is_some_and(|v| v == "on"),
            Some(k) => opts.push((k.to_string(), args.next().unwrap_or_default())),
            None => file = Some(a),
        }
    }
    let mut harness = Harness::builder().with_size(size).with_pixels_per_point(scale).build_eframe(move |cc| {
        // The framework runtime, as the app's window installs it (the tests' `install_runtime`): without it the
        // first pass panics on the canvas's view commands.
        let spec = craft::ui::InstallSpec::new(craft::host::target::ShellInfo::default(), std::sync::Arc::new(craft::window::system::NoWindows));
        if let Err(e) = craft::ui::shell::embed::install(&cc.egui_ctx, spec, &pdfcraft_ui_egui::fonts::ui_fonts(pdfcraft_ui_egui::i18n::Lang::EN)) {
            eprintln!("shot: the runtime did not install: {e:?}");
        }
        pdfcraft_ui_egui::fonts::install_line_breaker(&cc.egui_ctx);
        let mut app = PdfCraftApp::new(&cc.egui_ctx);
        // The bars' and panels' blur, which the app leaves out on a software renderer.
        if let Some(state) = cc.wgpu_render_state.clone() {
            app.use_software_glass(state);
        }
        // The panels the app shows at launch, as the desktop and web apps ask for them.
        app.show_startup_panels();
        if ocr_verify {
            if let Err(e) = load_ocr_verify(&mut app) {
                eprintln!("shot: --ocr-verify: {e}");
                // an empty Verify screen must not pass for the documentation's screenshot
                std::process::exit(1);
            }
        } else if let Some(f) = &file {
            let bytes = std::fs::read(f).unwrap_or_default();
            let name = std::path::Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Err(e) = app.open_bytes(&cc.egui_ctx, &name, Some(f.clone()), bytes) {
                eprintln!("shot: {f}: {e}");
            }
        }
        for (k, v) in &opts {
            if let Err(e) = app.set_option(&egui::Context::default(), k, v) {
                eprintln!("shot: --{k} {v}: {e}");
            }
        }
        app
    });
    // Let fonts install, layout settle and background renders arrive.
    let start = Instant::now();
    harness.run_steps(4);
    while start.elapsed() < Duration::from_secs(20) {
        harness.run_steps(2);
        if !harness.state().render_pending() {
            harness.run_steps(3);
            if !harness.state().render_pending() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    for id in commands {
        let ctx = harness.ctx.clone();
        if !harness.state_mut().execute(&ctx, &id) {
            eprintln!("shot: --execute {id} did not run");
        }
        harness.run_steps(6);
    }
    for pos in clicks {
        harness.event(egui::Event::PointerMoved(pos));
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            harness.run_steps(2);
        }
        harness.run_steps(6);
    }
    if let Some(text) = typed {
        harness.event(egui::Event::Text(text));
        harness.run_steps(4);
    }
    // Thumbnails (the start page's recent files) are drawn on queue lanes the render check doesn't see.
    for _ in 0..40 {
        harness.run_steps(2);
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut image = harness.render()?;
    if let Some(w) = width.filter(|w| *w < image.width()) {
        let h = (image.height() as f64 * w as f64 / image.width() as f64).round() as u32;
        image = image::imageops::resize(&image, w, h, image::imageops::FilterType::Lanczos3);
    }
    let (w, h) = (image.width(), image.height());
    let out_img = craft_image_codecs::Image::from_u8(w, h, craft_image_codecs::ChannelLayout::Rgba, image.into_raw()).map_err(|e| e.to_string())?;
    let encoded = craft_image_codecs::encode(&out_img, craft_image_codecs::Format::Png, &craft_image_codecs::EncodeOptions::default())
        .map_err(|e| e.to_string())?;
    std::fs::write(&out, encoded).map_err(|e| e.to_string())?;
    eprintln!("shot: wrote {out} ({w}×{h})");
    Ok(())
}
