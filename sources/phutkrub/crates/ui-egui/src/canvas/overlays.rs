use super::{Color32, CornerRadius, Point, Pos2, Rect, SlideApp, Stroke, Tokens, ToolKind, Ui, Xf, Xfrm, box_handles, pos2, theme};
use deckcraft_engine::DocState;

fn poly(p: &egui::Painter, pts: [Pos2; 4], stroke: Stroke) {
    for i in 0..4 {
        p.line_segment([pts[i], pts[(i + 1) % 4]], stroke);
    }
}

fn selection_handles(app: &SlideApp, st: &DocState, painter: &egui::Painter, xf: Xf, t: &Tokens) {
    let sel_stroke = Stroke::new(1.0, t.selection);
    let editing = st.selection.text.clone();
    let ctx = painter.ctx().clone();
    let refused = krub_icons::object_lock::take_ask();
    for id in &st.selection.shapes {
        let Some(sh) = st.shape(*id) else { continue };
        let x = deckcraft_engine::cmd::xfrm_of(&st.doc, &st.selection, sh);
        let a = x.affine();
        let corners = [Point::new(0.0, 0.0), Point::new(x.w, 0.0), Point::new(x.w, x.h), Point::new(0.0, x.h)].map(|q| xf.to_screen(a * q));
        // Locked (owner, 2026-11-23): the shared look, a grey frame and a padlock, no handles.
        if sh.locked {
            if refused {
                krub_icons::object_lock::refuse(&ctx, krub_icons::object_lock::badge_rect(corners).right_top());
            }
            krub_icons::object_lock::paint_selected(&ctx, painter, corners);
            continue;
        }
        if sh.is_line() {
            let (p0, p1) = (xf.to_screen(a * Point::new(0.0, 0.0)), xf.to_screen(a * Point::new(x.w, x.h)));
            let glued = match sh.kind {
                deckcraft_model::ShapeKind::Connector { start, end } => [start.is_some(), end.is_some()],
                _ => [false, false],
            };
            for (q, g) in [p0, p1].into_iter().zip(glued) {
                // Glued ends are filled with the accent, like attached connector ends.
                let fill = if g { t.accent } else { t.handle_fill };
                painter.circle(q, 4.5, fill, Stroke::new(1.0, if g { t.handle_fill } else { t.handle_stroke }));
            }
            continue;
        }
        let editing_this = editing.as_ref().is_some_and(|e| e.shape == *id && !e.notes);
        if app.session.tool.cropping(st) == Some(sh.id) {
            crop_overlay(st, sh, painter, xf, t);
            continue;
        }
        if app.session.tool.editing_points(st) == Some(sh.id) {
            // Edit Points: the outline's vertices are the handles.
            // No selection box: the outline and its vertices are what's edited.
            if let Some((path, index)) = app.session.tool.edit_vertex
                && let Some((hin, hout, v)) = deckcraft_engine::cmd::points::slide_handles(&st.doc, &st.selection, sh, path, index)
            {
                for h in [hin, hout].into_iter().flatten() {
                    painter.line_segment([xf.to_screen(v), xf.to_screen(h)], sel_stroke);
                    painter.rect(
                        egui::Rect::from_center_size(xf.to_screen(h), egui::vec2(6.0, 6.0)),
                        0.0,
                        Color32::WHITE,
                        Stroke::new(1.0, t.selection),
                        egui::StrokeKind::Middle,
                    );
                }
            }
            for q in deckcraft_engine::cmd::points::slide_vertices(&st.doc, &st.selection, sh).into_iter().flatten() {
                let c = xf.to_screen(q);
                painter.rect(
                    egui::Rect::from_center_size(c, egui::vec2(7.0, 7.0)),
                    0.0,
                    Color32::BLACK,
                    Stroke::new(1.0, Color32::WHITE),
                    egui::StrokeKind::Middle,
                );
            }
            continue;
        }
        if editing_this {
            // Dashed box while editing text.
            for i in 0..4 {
                let (s, e) = (corners[i], corners[(i + 1) % 4]);
                painter.add(egui::Shape::dashed_line(&[s, e], Stroke::new(1.0, t.selection), 4.0, 3.0));
            }
        } else {
            poly(painter, corners, sel_stroke);
        }
        if st.selection.shapes.len() == 1 || !editing_this {
            let (hs, rot) = box_handles(&x);
            let rot_s = xf.to_screen(rot);
            if !editing_this && sh.ph.as_ref().is_none_or(|_| true) {
                let top_mid = xf.to_screen(hs[1]);
                painter.line_segment([top_mid, rot_s], sel_stroke);
                rotate_handle(painter, rot_s, t);
            }
            for h in hs {
                painter.circle(xf.to_screen(h), 4.5, t.handle_fill, Stroke::new(1.0, t.handle_stroke));
            }
            let geo = deckcraft_render::shape_geometry(sh, x.w, x.h);
            for hd in &geo.handles {
                let q = xf.to_screen(a * hd.pos);
                painter.circle(q, 4.5, Color32::from_rgb(0xFF, 0xD2, 0x3F), Stroke::new(1.0, Color32::from_rgb(0x8A, 0x6A, 0x00)));
                // A rounded rectangle's corner handle being dragged: the radius as it changes, as
                // the Shape pane's box shows it (owner, 2026-11-24).
                if app.session.tool.adjusting() == Some((*id, hd.index))
                    && let Some(n) = crate::panels::shape_pane::corner_number(app, sh, &x)
                {
                    let tr = |s: &str| tl!(s).to_string();
                    krub_icons::shape_pane::paint_corner_readout(painter, q, krub_icons::shape_pane::corner_readout_text(&tr, &n));
                }
            }
            for hd in deckcraft_engine::tools::wordart_handles(&st.doc, &st.selection, sh, x.w, x.h) {
                let q = xf.to_screen(a * hd.pos);
                painter.circle(q, 4.5, Color32::from_rgb(0xFF, 0xD2, 0x3F), Stroke::new(1.0, Color32::from_rgb(0x8A, 0x6A, 0x00)));
            }
        }
    }
}

fn text_overlays(st: &DocState, ui: &Ui, painter: &egui::Painter, xf: Xf, t: &Tokens) {
    let editing = st.selection.text.clone();
    // Caret / text selection, in a shape or a table cell.
    if let Some(ts) = &editing {
        for quad in text_marks(st, ts).iter().flat_map(|m| &m.selection) {
            painter.add(egui::Shape::convex_polygon(quad.iter().map(|q| xf.to_screen(*q)).collect(), t.text_selection, Stroke::NONE));
        }
        // An input method's composition: underlined in place, thicker under the part being converted.
        for (a, b, thick) in deckcraft_engine::cmd::text::composition_underlines(st) {
            painter.line_segment([xf.to_screen(a), xf.to_screen(b)], Stroke::new(if thick { 2.0 } else { 1.0 }, t.caret));
        }
        if !ts.is_range() {
            let blink = (ui.input(|i| i.time) * 1.6).fract() < 0.6;
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
            // An empty placeholder shows the caret where typing begins too.
            if blink && let Some((top, bot)) = deckcraft_engine::cmd::text::caret_line(st, ts) {
                // In the colour of the text being typed: a black caret is lost on a dark slide.
                let color = deckcraft_engine::cmd::text::caret_color(st, ts).map_or(t.caret, theme::to_color32);
                painter.line_segment([xf.to_screen(top), xf.to_screen(bot)], Stroke::new(1.5, color));
            }
        }
    }
    // Table cell editing: outline the cell (merged cells as drawn).
    if let Some(ts) = &editing
        && let (Some((r, c)), Some(sh)) = (ts.cell, st.shape(ts.shape))
        && let Some(f) = deckcraft_engine::cmd::table::table_frame(st, sh)
        && let Some(cr) = f.cell_rect(r, c)
    {
        let pts = [Point::new(cr.x0, cr.y0), Point::new(cr.x1, cr.y0), Point::new(cr.x1, cr.y1), Point::new(cr.x0, cr.y1)]
            .map(|q| xf.to_screen(f.affine * q));
        poly(painter, pts, Stroke::new(2.0, t.accent));
    }
    // Shade the selected table cells in the text-selection color, each merged cell as it is drawn.
    if let Some((id, ..)) = st.selection.cells
        && st.selection.text.is_none()
        && let Some(sh) = st.shape(id)
        && let deckcraft_model::ShapeKind::Table(table) = &sh.kind
        && let Some(f) = deckcraft_engine::cmd::table::table_frame(st, sh)
    {
        use deckcraft_engine::cmd::table::{in_range, selected_range};
        let range = selected_range(st.selection.cells, id, table);
        for (_, _, cr) in f.cells.iter().filter(|(r, c, _)| range.is_some() && in_range(range, *r, *c)) {
            let pts = [Point::new(cr.x0, cr.y0), Point::new(cr.x1, cr.y0), Point::new(cr.x1, cr.y1), Point::new(cr.x0, cr.y1)];
            painter.add(egui::Shape::convex_polygon(pts.iter().map(|q| xf.to_screen(f.affine * *q)).collect(), t.text_selection, Stroke::NONE));
        }
    }
}

/// Home › Find: while Find and Replace is open, every match on this slide is shaded yellow and
/// the one Find Next stopped at orange (KhianKrub's colours). Matches in the notes show in the
/// notes pane's text, not here.
fn find_highlights(app: &mut SlideApp, painter: &egui::Painter, xf: Xf) {
    use crate::dialogs::find;
    app.find_hits.current = None;
    let Some(d) = app.dialog.as_ref().filter(|d| d.id == "find") else {
        app.find_hits.clear();
        return;
    };
    let Some(q) = find::query(d) else { return };
    let cur = d.fields.get("cur").cloned();
    let list = app.find_hits.matches(&mut app.session, &q).to_vec();
    let Some(st) = app.session.active() else { return };
    let slide = st.selection.slide as u64;
    let n = |m: &serde_json::Value, k: &str| m.get(k).and_then(serde_json::Value::as_u64);
    // A slide full of one letter still draws quickly.
    for m in list.iter().filter(|m| n(m, "slide") == Some(slide)).take(2000) {
        let (Some(id), Some(para), Some(start), Some(end)) = (n(m, "shape"), n(m, "para"), n(m, "start"), n(m, "end")) else { continue };
        let cell =
            m.get("cell").and_then(serde_json::Value::as_array).and_then(|c| Some((c.first()?.as_u64()? as usize, c.get(1)?.as_u64()? as usize)));
        let ts = deckcraft_engine::TextSel {
            shape: deckcraft_model::ShapeId(id as u32),
            anchor: (para as usize, start as usize),
            caret: (para as usize, end as usize),
            cell,
            ..Default::default()
        };
        let Some(marks) = text_marks(st, &ts) else { continue };
        let current = cur.as_deref().is_some_and(|c| serde_json::from_str::<serde_json::Value>(c).is_ok_and(|c| c == *m));
        let mut bounds = Rect::NOTHING;
        for quad in &marks.selection {
            let pts: Vec<Pos2> = quad.iter().map(|q| xf.to_screen(*q)).collect();
            pts.iter().for_each(|p| bounds.extend_with(*p));
            let (fill, edge) = if current { (find::CURRENT_FILL, Stroke::new(1.5, find::CURRENT_EDGE)) } else { (find::HIT_FILL, Stroke::NONE) };
            painter.add(egui::Shape::convex_polygon(pts, fill, edge));
        }
        if current && bounds.is_positive() {
            app.find_hits.current = cur.clone().map(|c| (c, bounds));
        }
    }
}

pub(super) fn overlays(app: &mut SlideApp, ui: &Ui, painter: &egui::Painter, xf: Xf, t: &Tokens) {
    find_highlights(app, painter, xf);
    // Spelling squiggles under misspelt words (checked in the background).
    if let Some(st) = app.session.active() {
        let lines = app.squiggles.update(st, Some(ui.ctx()));
        let scale = (xf.to_screen(Point::new(1.0, 0.0)) - xf.to_screen(Point::new(0.0, 0.0))).length();
        for (a, b) in lines {
            crate::squiggles::paint(painter, xf.to_screen(a), xf.to_screen(b), scale);
        }
    }
    let Some(st) = app.session.active() else { return };
    selection_handles(app, st, painter, xf, t);
    locked_hover(app, st, painter, xf);
    krub_icons::object_lock::show_note(ui.ctx(), tl!("Locked. Unlock it from the right-click menu."));
    text_overlays(st, ui, painter, xf, t);
    // Smart guides, marquee, previews.
    for g in &app.session.tool.guides {
        let (a, b) =
            if g.vertical { (Point::new(g.pos, g.from), Point::new(g.pos, g.to)) } else { (Point::new(g.from, g.pos), Point::new(g.to, g.pos)) };
        painter.add(egui::Shape::dashed_line(&[xf.to_screen(a), xf.to_screen(b)], Stroke::new(1.0, t.guide), 5.0, 3.0));
    }
    if let Some(m) = app.session.tool.marquee {
        let r = Rect::from_two_pos(xf.to_screen(Point::new(m.x0, m.y0)), xf.to_screen(Point::new(m.x1, m.y1)));
        painter.rect(
            r,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(80, 130, 230, 30),
            Stroke::new(1.0, Color32::from_rgb(80, 130, 230)),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(pv) = app.session.tool.preview {
        draw_preview(app, painter, xf, pv, t);
    }
    // Freeform being drawn.
    let path = &app.session.tool.path_preview;
    if path.len() > 1 {
        let pts: Vec<Point> = if app.session.tool.path_smooth && path.len() > 2 {
            let d = deckcraft_engine::cmd::shape::freeform_path(path, false, true);
            let mut v = vec![];
            let bp = deckcraft_render::parse_path(&d);
            deckcraft_geom::preset_flatten(&bp, &mut |el| match el {
                deckcraft_geom::PathEl::MoveTo(q) | deckcraft_geom::PathEl::LineTo(q) => v.push(q),
                _ => {}
            });
            v
        } else {
            path.clone()
        };
        painter.add(egui::Shape::line(pts.iter().map(|q| xf.to_screen(*q)).collect(), Stroke::new(1.5, t.accent)));
        if app.session.tool.path_closing
            && let Some(s0) = path.first()
        {
            painter.circle(xf.to_screen(*s0), 5.0, t.accent, Stroke::new(1.5, t.handle_fill));
        }
    }
    // Connection sites of the shape under a connector end, and the site it would glue to.
    for q in &app.session.tool.sites {
        let c = xf.to_screen(*q);
        painter.circle(c, 3.5, t.handle_fill, Stroke::new(1.0, t.handle_stroke));
    }
    if let Some(g) = app.session.tool.glue {
        painter.circle(xf.to_screen(g), 5.0, t.accent, Stroke::new(1.5, t.handle_fill));
    }
    if app.session.tool.ink_preview.len() > 1
        && let ToolKind::Ink { color, width, mode } = &app.session.tool.kind
    {
        let pts = &app.session.tool.ink_preview;
        let legacy = deckcraft_engine::model::ink_pressure_is_legacy(pts);
        let c = theme::to_color32(*color);
        let c = if mode == "highlighter" { c.gamma_multiply(0.45) } else { c };
        if legacy || mode == "highlighter" {
            // One line, so see-through highlighter ink doesn't darken where segments meet.
            let line: Vec<Pos2> = pts.iter().map(|(x, y, _)| xf.to_screen(Point::new(*x, *y))).collect();
            painter.add(egui::Shape::line(line, Stroke::new((*width as f32 * xf.scale).max(1.0), c)));
        } else {
            for pair in pts.windows(2) {
                let [q0, q1] = pair else { continue };
                let a = deckcraft_engine::model::ink_sample_width(*width, q0.2, legacy);
                let b = deckcraft_engine::model::ink_sample_width(*width, q1.2, legacy);
                let sw = ((a + b) * 0.5 * f64::from(xf.scale)).max(1.0) as f32;
                let p0 = xf.to_screen(Point::new(q0.0, q0.1));
                let p1 = xf.to_screen(Point::new(q1.0, q1.1));
                painter.add(egui::Shape::line(vec![p0, p1], Stroke::new(sw, c)));
            }
        }
    }
}

/// The text selection (quads) of the text being edited, in slide space: in a shape or a table
/// cell, wherever its text is drawn. The caret is `cmd::text::caret_line`.
pub(crate) struct TextMarks {
    pub selection: Vec<[Point; 4]>,
}

pub(crate) fn text_marks(st: &deckcraft_engine::DocState, ts: &deckcraft_engine::TextSel) -> Option<TextMarks> {
    let (l, m) = deckcraft_engine::cmd::text::text_frame(st, ts)?;
    let pos = |p: (usize, usize)| deckcraft_text::Pos { para: p.0, ch: p.1 };
    let (s0, s1) = ts.ordered();
    let selection = l
        .selection_rects(pos(s0), pos(s1))
        .into_iter()
        .map(|r| [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)].map(|q| m * q))
        .collect();
    Some(TextMarks { selection })
}

fn rotate_handle(p: &egui::Painter, c: Pos2, t: &Tokens) {
    p.circle_filled(c, 6.0, t.handle_fill);
    p.add(egui::Shape::Path(egui::epaint::PathShape {
        points: (0..=20)
            .map(|i| {
                let a = -0.4 + i as f32 / 20.0 * 5.2;
                pos2(c.x + 4.0 * a.cos(), c.y + 4.0 * a.sin())
            })
            .collect(),
        closed: false,
        fill: Color32::TRANSPARENT,
        stroke: Stroke::new(1.3, t.handle_stroke).into(),
    }));
}

fn draw_preview(app: &SlideApp, p: &egui::Painter, xf: Xf, x: Xfrm, t: &Tokens) {
    let preset = match &app.session.tool.kind {
        ToolKind::Shape { preset } => preset.clone(),
        _ => "rect".into(),
    };
    if preset == deckcraft_engine::tools::DRAW_TABLE {
        // A border inside a table (flat), or the outline of a new table.
        let (a, b) = (xf.to_screen(Point::new(x.x, x.y)), xf.to_screen(Point::new(x.x + x.w, x.y + x.h)));
        if x.w < 0.5 || x.h < 0.5 {
            p.line_segment([a, b], Stroke::new(1.5, t.accent));
        } else {
            p.rect_stroke(Rect::from_two_pos(a, b), 0.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
        }
        return;
    }
    if deckcraft_geom::preset::is_line_like(&preset) {
        let a = x.affine();
        p.line_segment([xf.to_screen(a * Point::new(0.0, 0.0)), xf.to_screen(a * Point::new(x.w, x.h))], Stroke::new(1.5, t.accent));
        return;
    }
    let r = Rect::from_two_pos(xf.to_screen(Point::new(x.x, x.y)), xf.to_screen(Point::new(x.x + x.w, x.y + x.h)));
    if r.width() < 1.0 || r.height() < 1.0 {
        return;
    }
    crate::ribbon::paint_preset(p, r, &preset, t.accent.gamma_multiply(0.25), t.accent);
}

/// The faint padlock on a locked object under the pointer that isn't selected (owner, 2026-11-23).
pub(super) fn locked_hover(app: &SlideApp, st: &DocState, painter: &egui::Painter, xf: Xf) {
    let id = match &app.session.tool.hover {
        Some(super::Hit::Shape { id, .. } | super::Hit::Frame { id }) => *id,
        _ => return,
    };
    if st.selection.shapes.contains(&id) {
        return;
    }
    let Some(sh) = st.shape(id).filter(|s| s.locked) else { return };
    let x = deckcraft_engine::cmd::xfrm_of(&st.doc, &st.selection, sh);
    let a = x.affine();
    let corners = [Point::new(0.0, 0.0), Point::new(x.w, 0.0), Point::new(x.w, x.h), Point::new(0.0, x.h)].map(|q| xf.to_screen(a * q));
    krub_icons::object_lock::paint_hover(painter, corners);
}

/// The whole picture, decoded small for the crop ghost and cached by its media (one at a time).
fn crop_ghost_texture(ctx: &egui::Context, doc: &deckcraft_model::Presentation, media: deckcraft_model::MediaId) -> Option<egui::TextureHandle> {
    let item = doc.media(media)?;
    let key = egui::Id::unique(("crop_ghost", std::sync::Arc::as_ptr(&item.data) as usize, item.data.len()));
    let slot = egui::Id::unique("crop_ghost_slot");
    if let Some((k, tex)) = ctx.data(|d| d.get_temp::<(egui::Id, Option<egui::TextureHandle>)>(slot))
        && k == key
    {
        return tex;
    }
    let tex = deckcraft_render::decode_image(&item.data).map(|img| {
        const MAX: u32 = 1024;
        let (w, h) = (img.width().max(1), img.height().max(1));
        let img = if w.max(h) > MAX {
            let s = f64::from(MAX) / f64::from(w.max(h));
            image::imageops::thumbnail(&img, ((f64::from(w) * s).round() as u32).max(1), ((f64::from(h) * s).round() as u32).max(1))
        } else {
            img
        };
        let size = [img.width() as usize, img.height() as usize];
        crate::textures::upload(ctx, "crop-ghost", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
    });
    ctx.data_mut(|d| d.insert_temp(slot, (key, tex.clone())));
    tex
}

/// Crop mode on picture `sh` (Picture Format ▸ Crop): the cropped-off parts of the picture shown
/// faintly around the box, the whole picture's outline, and PowerPoint-style black crop handles —
/// corner angles and side bars — that crop one side (or two, at a corner) when dragged.
fn crop_overlay(st: &DocState, sh: &deckcraft_model::Shape, painter: &egui::Painter, xf: Xf, t: &Tokens) {
    let deckcraft_model::ShapeKind::Picture { fill } = &sh.kind else { return };
    let x = deckcraft_engine::cmd::xfrm_of(&st.doc, &st.selection, sh);
    let a = x.affine();
    let to = |px: f64, py: f64| xf.to_screen(a * Point::new(px, py));
    if let Some([il, it, ir, ib]) = deckcraft_engine::tools::image_rect(&x, fill.crop) {
        let (iw, ih) = (ir - il, ib - it);
        // The parts of the picture outside the box, as up to four strips (in the box's frame).
        let mut parts = Vec::new();
        if it < 0.0 {
            parts.push([il, it, ir, ib.min(0.0)]);
        }
        if ib > x.h {
            parts.push([il, it.max(x.h), ir, ib]);
        }
        let (my0, my1) = (it.max(0.0), ib.min(x.h));
        if my1 > my0 {
            if il < 0.0 {
                parts.push([il, my0, ir.min(0.0), my1]);
            }
            if ir > x.w {
                parts.push([il.max(x.w), my0, ir, my1]);
            }
        }
        let ghost = crop_ghost_texture(painter.ctx(), &st.doc, fill.media);
        for [l, tp, r, b] in parts {
            if r - l <= 1e-6 || b - tp <= 1e-6 {
                continue;
            }
            let pts = [to(l, tp), to(r, tp), to(r, b), to(l, b)];
            let uv = |px: f64, py: f64| pos2(((px - il) / iw) as f32, ((py - it) / ih) as f32);
            let uvs = [uv(l, tp), uv(r, tp), uv(r, b), uv(l, b)];
            let mut mesh = egui::Mesh::default();
            match &ghost {
                Some(tex) => {
                    mesh.texture_id = tex.id();
                    for (p, u) in pts.iter().zip(uvs) {
                        mesh.vertices.push(egui::epaint::Vertex { pos: *p, uv: u, color: Color32::from_white_alpha(110) });
                    }
                }
                None => {
                    for p in pts {
                        mesh.colored_vertex(p, Color32::from_black_alpha(60));
                    }
                }
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(egui::Shape::mesh(mesh));
            // Dim the ghost a little more so the kept part stands out, as PowerPoint does.
            let mut dim = egui::Mesh::default();
            for p in pts {
                dim.colored_vertex(p, Color32::from_black_alpha(40));
            }
            dim.add_triangle(0, 1, 2);
            dim.add_triangle(0, 2, 3);
            painter.add(egui::Shape::mesh(dim));
        }
        poly(painter, [to(il, it), to(ir, it), to(ir, ib), to(il, ib)], Stroke::new(1.0, Color32::from_gray(140)));
    }
    // The box: a thin line and the black crop handles with a white edge.
    let c = [to(0.0, 0.0), to(x.w, 0.0), to(x.w, x.h), to(0.0, x.h)];
    poly(painter, c, Stroke::new(1.0, t.selection));
    let unit = |v: egui::Vec2| if v.length() > 1e-3 { v / v.length() } else { egui::Vec2::ZERO };
    let (u, v) = (unit(c[1] - c[0]), unit(c[3] - c[0]));
    let (wl, hl) = ((c[1] - c[0]).length(), (c[3] - c[0]).length());
    let arm = 14.0_f32.min(wl / 3.0).min(hl / 3.0).max(4.0);
    let mut strokes: Vec<[Pos2; 2]> = Vec::new();
    // Corners: an angle along the two sides, pointing into the box.
    for (p, du, dv) in [(c[0], u, v), (c[1], -u, v), (c[2], -u, -v), (c[3], u, -v)] {
        strokes.push([p, p + du * arm]);
        strokes.push([p, p + dv * arm]);
    }
    // Sides: a bar along the middle of each side.
    let half = arm * 0.75;
    for (m, d) in [(c[0] + (c[1] - c[0]) / 2.0, u), (c[1] + (c[2] - c[1]) / 2.0, v), (c[3] + (c[2] - c[3]) / 2.0, u), (c[0] + (c[3] - c[0]) / 2.0, v)]
    {
        strokes.push([m - d * half, m + d * half]);
    }
    for s in &strokes {
        painter.line_segment(*s, Stroke::new(6.0, Color32::WHITE));
    }
    for s in &strokes {
        painter.line_segment(*s, Stroke::new(4.0, Color32::BLACK));
    }
}
