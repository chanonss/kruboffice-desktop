//! Camera tool (Capture Selection as Picture): renders the selected cell range at crisp 2× HiDPI
//! using the worksheet's own cell painter (`grid::paint_quadrant`), then copies the resulting image
//! to the clipboard (`ctx.copy_image`) or saves it as a PNG file. Works for ranges larger than the
//! visible viewport and across macOS, Windows, Linux and Web.

use egui::{Color32, ColorImage, Pos2, Rect, TextureId, pos2, vec2};
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::model::{LineIndex, Sheet};

use crate::SheetApp;
use crate::grid::{DISPLAY_SCALE, Geo, QuadrantPaint, paint_quadrant};
use crate::theme::Tokens;

/// Hard cap on captured bitmap dimensions (pixels) so huge selections cannot exhaust memory.
const MAX_BITMAP_DIM: u32 = 4096;
/// Hard cap on row/column counts in one capture.
const MAX_CAPTURE_ROWS: u32 = 500;
const MAX_CAPTURE_COLS: u32 = 100;

/// Draw a crisp vector camera icon inside `rect` matching the Quick Access Toolbar stroke weight.
pub(crate) fn paint_camera_icon(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.44;
    let stroke = egui::Stroke::new(1.4, color);
    let body = Rect::from_center_size(pos2(c.x, c.y + s * 0.12), vec2(s * 1.9, s * 1.3));
    p.rect_stroke(body, 2.2, stroke, egui::StrokeKind::Middle);
    // Top viewfinder bump.
    let bump = [
        pos2(c.x - s * 0.48, body.top()),
        pos2(c.x - s * 0.30, body.top() - s * 0.34),
        pos2(c.x + s * 0.30, body.top() - s * 0.34),
        pos2(c.x + s * 0.48, body.top()),
    ];
    p.line(bump.to_vec(), stroke);
    // Lens circle.
    p.circle_stroke(body.center(), s * 0.36, stroke);
    // Small flash indicator dot.
    p.circle_filled(pos2(body.right() - s * 0.32, body.top() + s * 0.28), 1.0, color);
}

/// Narrow whole-column / whole-row selections to the sheet's used range and enforce safe bounds.
pub(crate) fn clamp_capture_range(sh: &Sheet, sel: RangeRef) -> RangeRef {
    let mut r0 = sel.start.row;
    let mut r1 = sel.end.row;
    let mut c0 = sel.start.col;
    let mut c1 = sel.end.col;
    if let Some(used) = sh.used_range() {
        if r1.saturating_sub(r0) >= MAX_CAPTURE_ROWS {
            r0 = r0.max(used.start.row).min(used.end.row);
            r1 = r1.min(used.end.row).max(r0);
        }
        if c1.saturating_sub(c0) >= MAX_CAPTURE_COLS {
            c0 = c0.max(used.start.col).min(used.end.col);
            c1 = c1.min(used.end.col).max(c0);
        }
    }
    r1 = r1.min(r0.saturating_add(MAX_CAPTURE_ROWS - 1));
    c1 = c1.min(c0.saturating_add(MAX_CAPTURE_COLS - 1));
    RangeRef::new(CellRef::new(r0, c0), CellRef::new(r1, c1))
}

/// Render the active sheet's selected range into a high-DPI RGBA `ColorImage`.
pub(crate) fn capture_selection_image(ctx: &egui::Context, app: &mut SheetApp) -> Result<(RangeRef, String, ColorImage), String> {
    let (wb, si, sel, sheet_name) = {
        let Some(doc) = app.session.active() else {
            return Err("No workbook is open".into());
        };
        let si = doc.wb.active_sheet();
        let Some(sh) = doc.wb.sheet(si) else {
            return Err("No worksheet is active".into());
        };
        let sel = doc.selection.ranges.first().copied().unwrap_or_else(|| RangeRef::cell(doc.selection.active));
        (doc.wb.clone(), si, sel, sh.name.clone())
    };
    let Some(orig_sh) = wb.sheet(si) else {
        return Err("No worksheet is active".into());
    };
    let range = clamp_capture_range(orig_sh, sel);

    let mut cap_sh = orig_sh.clone();
    cap_sh.zoom = 100;
    cap_sh.show_headings = false;
    cap_sh.show_outline_symbols = false;
    cap_sh.freeze = None;
    cap_sh.right_to_left = false;

    let ri = LineIndex::new(&cap_sh.rows, cap_sh.default_row_height, gridcraft_engine::core::MAX_ROWS);
    let ci = LineIndex::new(&cap_sh.cols, cap_sh.default_col_width, gridcraft_engine::core::MAX_COLS);
    let x0_pt = ci.start(range.start.col) as f32;
    let x1_pt = ci.start(range.end.col + 1) as f32;
    let y0_pt = ri.start(range.start.row) as f32;
    let y1_pt = ri.start(range.end.row + 1) as f32;

    let z = DISPLAY_SCALE;
    let content_w = ((x1_pt - x0_pt) * z).ceil().max(1.0);
    let content_h = ((y1_pt - y0_pt) * z).ceil().max(1.0);
    let pad = 1.0f32;
    let total_w = content_w + pad * 2.0;
    let total_h = content_h + pad * 2.0;

    // 2× HiDPI by default; automatically step down if the range is very large.
    let scale = 2.0f32
        .min(MAX_BITMAP_DIM as f32 / total_w.max(1.0))
        .min(MAX_BITMAP_DIM as f32 / total_h.max(1.0))
        .max(0.25);
    let img_w = ((total_w * scale).ceil() as u32).clamp(1, MAX_BITMAP_DIM) as usize;
    let img_h = ((total_h * scale).ceil() as u32).clamp(1, MAX_BITMAP_DIM) as usize;

    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(total_w, total_h));
    let grid_rect = Rect::from_min_size(pos2(pad, pad), vec2(content_w, content_h));
    let geo = Geo::new(&cap_sh, grid_rect, vec2(x0_pt, y0_pt));
    let tokens = Tokens::get(ctx);

    // Paint into an isolated scratch layer and drain it immediately so nothing appears on screen.
    let layer = egui::LayerId::new(egui::Order::Background, egui::Id::unique("khitkrub.camera.scratch"));
    let painter = ctx.layer_painter(layer).with_clip_rect(bounds);
    painter.rect_filled(bounds, 0.0, tokens.grid_bg);
    let mut cf = gridcraft_engine::cf::CfCache::default();
    paint_quadrant(QuadrantPaint {
        painter: &painter,
        geo: &geo,
        workbook: &wb,
        sheet_index: si,
        sheet: &cap_sh,
        rows: (range.start.row, range.end.row),
        cols: (range.start.col, range.end.col),
        cf: &mut cf,
        tokens: &tokens,
        active_row: None,
    });
    // Subtle outer frame so borderless tables have a clean edge in chat/email apps.
    painter.rect_stroke(
        Rect::from_min_size(pos2(0.5, 0.5), vec2(total_w - 1.0, total_h - 1.0)),
        0.0,
        egui::Stroke::new(1.0, tokens.gridline),
        egui::StrokeKind::Inside,
    );

    let shapes: Vec<egui::epaint::ClippedShape> = ctx.graphics_mut(|g| {
        let list = std::mem::take(g.entry(layer));
        list.all_entries().cloned().collect()
    });

    let primitives = ctx.tessellate(shapes, scale);
    let font_image = ctx.fonts_mut(|f| f.image());

    let mut rgba = vec![255u8; img_w * img_h * 4];
    for prim in primitives {
        if let egui::epaint::Primitive::Mesh(mesh) = prim.primitive {
            rasterize_mesh(&mut rgba, img_w, img_h, scale, prim.clip_rect, &mesh, &font_image);
        }
    }

    Ok((range, sheet_name, ColorImage::from_rgba_unmultiplied([img_w, img_h], &rgba)))
}

/// Copy the selected cell range as a crisp picture onto the system clipboard.
pub fn copy_selection_as_picture(app: &mut SheetApp, ctx: &egui::Context) {
    if !app.commit_edit(0, 0, false, false) {
        return;
    }
    let lang = app.ui.language;
    match capture_selection_image(ctx, app) {
        Ok((range, _, img)) => {
            ctx.copy_image(img);
            let msg = format!("{} ({})", lang.tr("Copied selection as picture"), range.a1());
            app.toast = Some((msg, crate::clock::now_ms()));
        }
        Err(e) => {
            app.message = Some((lang.tr("Camera").to_string(), e));
        }
    }
}

/// Save the selected cell range as a crisp PNG file (save dialog on desktop, download on web).
pub fn save_selection_as_picture(app: &mut SheetApp, ctx: &egui::Context) {
    if !app.commit_edit(0, 0, false, false) {
        return;
    }
    let lang = app.ui.language;
    match capture_selection_image(ctx, app) {
        Ok((range, sheet_name, img)) => match encode_png(&img) {
            Ok(bytes) => {
                let safe_sheet: String = sheet_name
                    .chars()
                    .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                    .collect();
                let safe_range = range.a1().replace(':', "-");
                let filename = format!("{safe_sheet}_{safe_range}.png");
                save_png_bytes(app, &filename, &bytes);
            }
            Err(e) => app.message = Some((lang.tr("Camera").to_string(), e)),
        },
        Err(e) => app.message = Some((lang.tr("Camera").to_string(), e)),
    }
}

fn encode_png(img: &ColorImage) -> Result<Vec<u8>, String> {
    use image::ImageEncoder as _;
    let [w, h] = img.size;
    let mut raw = Vec::with_capacity(w * h * 4);
    for px in &img.pixels {
        raw.extend_from_slice(&px.to_srgba_unmultiplied());
    }
    let mut out = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut out);
    encoder.write_image(&raw, w as u32, h as u32, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    Ok(out)
}

fn save_png_bytes(app: &mut SheetApp, name: &str, bytes: &[u8]) {
    let lang = app.ui.language;
    if let Some(download) = &app.services.download {
        download(name, bytes);
        app.toast = Some((lang.tr("Saved selection as picture").to_string(), crate::clock::now_ms()));
        return;
    }
    let Some(pick) = &app.services.pick_save else { return };
    let Some(path) = pick(&app.save_suggestion(name)) else { return };
    match gridcraft_engine::io::write_file(&path, bytes) {
        Ok(()) => app.toast = Some((lang.tr("Saved selection as picture").to_string(), crate::clock::now_ms())),
        Err(e) => app.message = Some((lang.tr("Camera").to_string(), e.to_string())),
    }
}

/// Software-rasterize an `epaint::Mesh` (triangles with vertex colors and optional font atlas UVs)
/// into an sRGBA buffer at `scale` pixels per point, clipped to `clip_rect`.
fn rasterize_mesh(
    rgba: &mut [u8],
    img_w: usize,
    img_h: usize,
    scale: f32,
    clip_rect: Rect,
    mesh: &egui::epaint::Mesh,
    font_image: &ColorImage,
) {
    let use_font_tex = mesh.texture_id == TextureId::Managed(0);
    let fw = font_image.width() as f32;
    let fh = font_image.height() as f32;

    let cx0 = ((clip_rect.min.x * scale).floor() as i32).clamp(0, img_w as i32);
    let cy0 = ((clip_rect.min.y * scale).floor() as i32).clamp(0, img_h as i32);
    let cx1 = ((clip_rect.max.x * scale).ceil() as i32).clamp(0, img_w as i32);
    let cy1 = ((clip_rect.max.y * scale).ceil() as i32).clamp(0, img_h as i32);
    if cx0 >= cx1 || cy0 >= cy1 {
        return;
    }

    for tri in mesh.indices.chunks_exact(3) {
        let Some(v0) = mesh.vertices.get(tri[0] as usize) else { continue };
        let Some(v1) = mesh.vertices.get(tri[1] as usize) else { continue };
        let Some(v2) = mesh.vertices.get(tri[2] as usize) else { continue };

        let x0 = v0.pos.x * scale;
        let y0 = v0.pos.y * scale;
        let x1 = v1.pos.x * scale;
        let y1 = v1.pos.y * scale;
        let x2 = v2.pos.x * scale;
        let y2 = v2.pos.y * scale;

        let min_x = (x0.min(x1).min(x2).floor() as i32).max(cx0);
        let max_x = (x0.max(x1).max(x2).ceil() as i32).min(cx1 - 1);
        let min_y = (y0.min(y1).min(y2).floor() as i32).max(cy0);
        let max_y = (y0.max(y1).max(y2).ceil() as i32).min(cy1 - 1);
        if min_x > max_x || min_y > max_y {
            continue;
        }

        let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
        if area.abs() < 1e-6 {
            continue;
        }
        let inv_area = 1.0 / area;

        let c0 = v0.color.to_srgba_unmultiplied();
        let c1 = v1.color.to_srgba_unmultiplied();
        let c2 = v2.color.to_srgba_unmultiplied();
        let same_color = c0 == c1 && c1 == c2;

        for py in min_y..=max_y {
            let fy = py as f32 + 0.5;
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;
                let w0 = ((x1 - fx) * (y2 - fy) - (y1 - fy) * (x2 - fx)) * inv_area;
                let w1 = ((x2 - fx) * (y0 - fy) - (y2 - fy) * (x0 - fx)) * inv_area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }

                let (sr, sg, sb, sa) = if same_color {
                    (c0[0] as f32, c0[1] as f32, c0[2] as f32, c0[3] as f32 / 255.0)
                } else {
                    (
                        w0 * c0[0] as f32 + w1 * c1[0] as f32 + w2 * c2[0] as f32,
                        w0 * c0[1] as f32 + w1 * c1[1] as f32 + w2 * c2[1] as f32,
                        w0 * c0[2] as f32 + w1 * c1[2] as f32 + w2 * c2[2] as f32,
                        (w0 * c0[3] as f32 + w1 * c1[3] as f32 + w2 * c2[3] as f32) / 255.0,
                    )
                };

                let (tr, tg, tb, cov) = if use_font_tex {
                    let u = w0 * v0.uv.x + w1 * v1.uv.x + w2 * v2.uv.x;
                    let v = w0 * v0.uv.y + w1 * v1.uv.y + w2 * v2.uv.y;
                    sample_font_tex(font_image, fw, fh, u, v)
                } else {
                    (1.0, 1.0, 1.0, 1.0)
                };

                let alpha = (sa * cov).clamp(0.0, 1.0);
                if alpha <= 0.0 {
                    continue;
                }
                let fr = sr * tr;
                let fg = sg * tg;
                let fb = sb * tb;
                let idx = (py as usize * img_w + px as usize) * 4;
                if alpha >= 0.999 {
                    rgba[idx] = fr.round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 1] = fg.round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 2] = fb.round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 3] = 255;
                } else {
                    let inv = 1.0 - alpha;
                    rgba[idx] = (fr * alpha + rgba[idx] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 1] = (fg * alpha + rgba[idx + 1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 2] = (fb * alpha + rgba[idx + 2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 3] = 255;
                }
            }
        }
    }
}

fn sample_font_tex(font_image: &ColorImage, fw: f32, fh: f32, u: f32, v: f32) -> (f32, f32, f32, f32) {
    if font_image.pixels.is_empty() || fw <= 0.0 || fh <= 0.0 {
        return (1.0, 1.0, 1.0, 1.0);
    }
    let tx = (u * fw - 0.5).clamp(0.0, fw - 1.0);
    let ty = (v * fh - 0.5).clamp(0.0, fh - 1.0);
    let x0 = tx.floor() as usize;
    let y0 = ty.floor() as usize;
    let x1 = (x0 + 1).min(font_image.width() - 1);
    let y1 = (y0 + 1).min(font_image.height() - 1);
    let fx = tx - x0 as f32;
    let fy = ty - y0 as f32;
    let w = font_image.width();
    let px = |x: usize, y: usize| {
        let c = font_image.pixels[y * w + x].to_srgba_unmultiplied();
        (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, c[3] as f32 / 255.0)
    };
    let (r00, g00, b00, a00) = px(x0, y0);
    let (r10, g10, b10, a10) = px(x1, y0);
    let (r01, g01, b01, a01) = px(x0, y1);
    let (r11, g11, b11, a11) = px(x1, y1);
    let lerp = |c00: f32, c10: f32, c01: f32, c11: f32| {
        let top = c00 + (c10 - c00) * fx;
        let bot = c01 + (c11 - c01) * fx;
        top + (bot - top) * fy
    };
    (lerp(r00, r10, r01, r11), lerp(g00, g10, g01, g11), lerp(b00, b10, b01, b11), lerp(a00, a10, a01, a11))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn whole_column_selection_clamps_to_used_range() {
        let mut session = gridcraft_engine::Session::new();
        session.new_workbook();
        session.run("cell.set", json!({"cell": "A1", "value": "ยอดขาย"})).unwrap();
        session.run("cell.set", json!({"cell": "B12", "value": 12345})).unwrap();
        let sh = session.active().unwrap().wb.active().unwrap();
        let full_cols = RangeRef::new(CellRef::new(0, 0), CellRef::new(1_048_575, 1));
        let clamped = clamp_capture_range(sh, full_cols);
        assert_eq!(clamped.start, CellRef::new(0, 0));
        assert_eq!(clamped.end, CellRef::new(11, 1));
    }

    #[test]
    fn captures_formatted_range_to_valid_png() {
        let mut session = gridcraft_engine::Session::new();
        session.new_workbook();
        session.run("cell.set", json!({"cell": "A1", "value": "รายงานตัวเลข"})).unwrap();
        session.run("cell.set", json!({"cell": "B1", "value": 98765})).unwrap();
        session.run("selection.set", json!({"range": "A1:B2", "active": "A1"})).unwrap();
        let mut app = SheetApp::new(session, crate::Services::default());

        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_ui| {}).textures_delta.clear();
        let mut captured = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            captured = Some(capture_selection_image(ui.ctx(), &mut app));
        })
        .textures_delta
        .clear();
        let (range, _, img) = captured.unwrap().expect("capture succeeds");
        assert_eq!(range.a1(), "A1:B2");
        assert!(img.size[0] > 50 && img.size[1] > 20);
        // Should contain non-white pixels (gridlines + text).
        assert!(img.pixels.iter().any(|p| p.r() < 250 || p.g() < 250 || p.b() < 250));
        let png = encode_png(&img).expect("png encodes");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
