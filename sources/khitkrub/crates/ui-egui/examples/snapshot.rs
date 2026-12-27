//! Renders the whole GridCraft window offscreen (wgpu, no window) to a PNG.
//!
//! `cargo run --release -p gridcraft-ui-egui --example snapshot -- [--sample sales] [--in file.xlsx]
//!  [--size 1440x900] [--scale 2] [--cmd 'id={json}']... [--tab Insert] [--dark] [--language en|es|zh|ja|ko|ru|pt|de|cs|fr|tr]
//!  [--ui 'ui.backstage={"page":"options"}'] [--pane name|side] [--scroll x,y] [--object id] [--click name]... [--dialog 'name={json}'] [--refedit key=A1:B2] [--hf-edit header|footer] out.png`
//!
//! `--refedit key=range` collapses the open dialog to its reference box `key`, then selects
//! `range` on the grid, as a person picking a range for that box does.

use gridcraft_engine::Session;
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut sample = None;
    let mut input = None;
    let mut size = (1440.0f32, 900.0f32);
    let mut scale = 2.0f32;
    let mut cmds: Vec<String> = vec![];
    // Interface commands (`ui.*`), run through the app once it is built.
    let mut ui_cmds: Vec<String> = vec![];
    let mut clicks: Vec<String> = vec![];
    let mut tab = None;
    let mut dark = false;
    let mut scroll = None;
    let mut pane: Option<String> = None;
    let mut chart: Option<u32> = None;
    let mut dialog: Option<String> = None;
    let mut language: Option<String> = None;
    let mut hf_edit: Option<String> = None;
    let mut refedit: Option<String> = None;
    let mut out = "snapshot.png".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--sample" => {
                i += 1;
                sample = args.get(i).cloned();
            }
            "--in" => {
                i += 1;
                input = args.get(i).cloned();
            }
            "--size" => {
                i += 1;
                if let Some((w, h)) = args.get(i).and_then(|s| s.split_once('x')) {
                    size = (w.parse().unwrap_or(1440.0), h.parse().unwrap_or(900.0));
                }
            }
            "--scale" => {
                i += 1;
                scale = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(2.0);
            }
            "--cmd" => {
                i += 1;
                if let Some(c) = args.get(i) {
                    cmds.push(c.clone());
                }
            }
            "--ui" => {
                i += 1;
                if let Some(c) = args.get(i) {
                    ui_cmds.push(c.clone());
                }
            }
            "--tab" => {
                i += 1;
                tab = args.get(i).cloned();
            }
            // Clicks the control with this name (a side pane's sub-panel, say) before the picture.
            "--click" => {
                i += 1;
                clicks.extend(args.get(i).cloned());
            }
            "--dark" => dark = true,
            // Scrolls the grid this many points right and down before the picture.
            "--scroll" => {
                i += 1;
                scroll = args.get(i).and_then(|s| s.split_once(',')).and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?)));
            }
            "--pane" => {
                i += 1;
                pane = args.get(i).cloned();
            }
            // Selects a floating object of any kind by id (`--chart` is the older spelling).
            "--object" | "--chart" => {
                i += 1;
                chart = args.get(i).and_then(|s| s.parse().ok());
            }
            "--dialog" => {
                i += 1;
                dialog = args.get(i).cloned();
            }
            "--refedit" => {
                i += 1;
                refedit = args.get(i).cloned();
            }
            "--hf-edit" => {
                i += 1;
                hf_edit = args.get(i).cloned();
            }
            "--language" => {
                i += 1;
                language = args.get(i).cloned();
            }
            other => out = other.to_string(),
        }
        i += 1;
    }
    // Catalog the installed fonts first (the app scans in the background from its first frame), so
    // the workbook's fonts are drawn in their own faces, not a substitute.
    let _ = gridcraft_ui_egui::fonts::catalog();
    // The web's interface faces, for a Thai snapshot: `SNAPSHOT_SARABUN=<Sarabun-Regular.ttf>`.
    if let Some(bytes) = std::env::var_os("SNAPSHOT_SARABUN").and_then(|p| std::fs::read(p).ok()) {
        gridcraft_ui_egui::theme::set_host_faces(vec![(gridcraft_ui_egui::theme::HostFace::Sarabun, bytes)]);
    }
    let mut session = Session::new();
    if let Some(p) = &input {
        session.execute("file.open", json!({"path": p})).expect("open");
    } else if let Some(s) = &sample {
        session.execute("file.new", json!({"sample": s})).expect("sample");
    } else {
        session.new_workbook();
    }
    for c in &cmds {
        let (id, p) = c.split_once('=').map(|(a, b)| (a.to_string(), serde_json::from_str(b).unwrap_or(json!({})))).unwrap_or((c.clone(), json!({})));
        if let Err(e) = session.execute(&id, p) {
            eprintln!("{id}: {e}");
        }
    }
    let pane_page = pane.clone();
    // The glass bars and panel too, which a plain offscreen window draws as a tint only.
    let card = egui_kittest::wgpu::create_render_state(egui_kittest::wgpu::default_wgpu_setup(), egui_wgpu::RendererOptions::PREDICTABLE);
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(size.0, size.1))
        .with_pixels_per_point(scale)
        .with_max_steps(12)
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(card.clone()))
        .build_ui_state(
            move |ui, app: &mut SheetApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                // Edge to edge, as the window is (the harness leaves a margin).
                let mut window = ui.new_child(egui::UiBuilder::new().max_rect(ctx.content_rect()));
                window.set_clip_rect(ctx.content_rect());
                app.ui(&mut window);
            },
            {
                let mut app = SheetApp::new(session, Default::default());
                app.glass = krub_glass::Glass::even_in_software(card);
                app.ui.dark = dark;
                if let Some(code) = &language
                    && let Some(l) = gridcraft_ui_egui::i18n::Language::parse(code)
                {
                    app.ui.language = l;
                }
                if let Some(t) = tab {
                    app.ui.ribbon_tab = t;
                }
                if pane.as_deref() == Some("side") {
                    app.open_default_pane();
                } else {
                    app.grid.pane = pane.as_deref().map(|p| p.split_once('/').map_or(p, |(id, _)| id).to_string());
                }
                app.select_object_id(chart);
                if let Some(d) = &dialog {
                    let (name, p) =
                        d.split_once('=').map(|(a, b)| (a, serde_json::from_str(b).unwrap_or(json!({})))).unwrap_or((d.as_str(), json!({})));
                    app.open_dialog(name, p);
                }
                // Page Layout view: edit the first page's centre header (or footer) section.
                let active = app.session.active().and_then(|d| d.wb.active().cloned().map(|s| (d.wb.active_sheet(), s)));
                if let (Some(part), Some((si, sh))) = (&hf_edit, active) {
                    let zone = gridcraft_engine::paper::HfZone { footer: part == "footer", section: 1 };
                    gridcraft_ui_egui::paper_view::begin(&mut app, si, &sh, (0, 0), zone);
                }
                app
            },
        );
    // The workbook's installed fonts bind once the font scan is done; frames past the first few
    // apply them, so the snapshot shows them as the app does.
    for c in &ui_cmds {
        let (id, p) = c.split_once('=').map(|(a, b)| (a.to_string(), serde_json::from_str(b).unwrap_or(json!({})))).unwrap_or((c.clone(), json!({})));
        if let Err(e) = harness.state_mut().run(&id, p) {
            eprintln!("{id}: {e}");
        }
    }
    // `--pane fmtCells/Border`: the Format Cells pane at that page.
    if let Some((_, page)) = pane_page.as_deref().and_then(|p| p.split_once('/')) {
        harness.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("format_cells_pane_page"), page.to_string()));
    }
    harness.run_steps(14);
    for c in &clicks {
        // `@x,y` clicks at a point of the window, in points; `@@x,y` with the right button.
        let secondary = c.starts_with("@@");
        let button = if secondary { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
        if let Some((x, y)) = c
            .strip_prefix(if secondary { "@@" } else { "@" })
            .and_then(|c| c.split_once(','))
            .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))
        {
            let pos = egui::pos2(x, y);
            harness.event(egui::Event::PointerMoved(pos));
            harness.run_steps(2);
            for pressed in [true, false] {
                harness.event(egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
                harness.run_steps(2);
            }
            harness.run_steps(6);
            continue;
        }
        use egui_kittest::kittest::Queryable;
        if let Some(node) = harness.query_all_by_label(c).last() {
            node.click();
        } else {
            eprintln!("no control named {c}");
        }
        harness.run_steps(8);
    }
    if let Some((key, range)) = refedit.as_deref().and_then(|r| r.split_once('=')) {
        let app = harness.state_mut();
        if let Some(mut d) = app.dialog.take() {
            d.collapse_to(app, key);
            app.dialog = Some(d);
        }
        app.session.execute("selection.set", json!({"range": range})).expect("select");
        harness.run_steps(8);
    }
    if let Some((x, y)) = scroll {
        harness.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(size.0 * 0.4, size.1 * 0.6)));
        harness.input_mut().events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(-x, -y),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Trackpad,
        });
        harness.run_steps(20);
    }
    let img = harness.render().expect("render");
    img.save(&out).expect("save png");
    eprintln!("wrote {out} ({}x{})", img.width(), img.height());
}
