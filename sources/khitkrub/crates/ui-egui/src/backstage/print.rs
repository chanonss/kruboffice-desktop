use super::{
    Align2, Backstage, Color32, Icon, Json, Outcome, PrintWhat, Rect, Sense, SheetApp, Stroke, StrokeKind, Tokens, Ui, dim, json, pos2,
    square_button, theme, vec2,
};

/// Builds the print scope and fit-to-page parameters, caches `file.printPreview` per document revision/options, and draws page thumbnails with navigation plus the print settings and Print action.
pub(super) fn print(app: &mut SheetApp, ui: &mut Ui, bs: &mut Backstage, out: &mut Outcome) {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language;
    let Some((uid, revision)) = app.session.active().map(|d| (d.uid, d.revision)) else {
        dim(ui, lang.tr("No workbook is open."));
        return;
    };
    let mut params = json!({"sheets": if bs.print_what == PrintWhat::EntireWorkbook { "all" } else { "active" }});
    let selection = if bs.print_what == PrintWhat::Selection { super::selected_print_range(app).unwrap_or_default() } else { String::new() };
    if !selection.is_empty() {
        params["range"] = json!(selection);
    }
    if bs.fit_to_page {
        params["fitToPage"] = json!(true);
    }
    let key = (uid, revision, bs.print_what, bs.fit_to_page, selection);
    if bs.preview.as_ref().is_none_or(|(k, _)| *k != key) {
        let preview = app.session.run("file.printPreview", params.clone()).unwrap_or(Json::Null);
        bs.preview = Some((key, preview));
        // Previewed: Normal view shows where the pages break.
        app.grid.page_breaks_on.insert(uid);
    }
    let pages: Vec<Json> = bs.preview.as_ref().and_then(|(_, p)| p.get("pageList")).and_then(Json::as_array).cloned().unwrap_or_default();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(250.0);
            if let Some(discover) = &app.services.printers {
                crate::printing::show(&mut app.printing, ui, discover, |label| lang.tr(label).to_owned());
            }
            let can_print = app.services.print_native.is_none() || app.printing.ready();
            if ui.add_enabled_ui(can_print, |ui| square_button(ui, Icon::Print, lang.tr("Print"))).inner.clicked()
                && app.commit_edit(0, 0, false, false)
            {
                app.print_now(params.clone());
                out.close = app.services.print_native.is_none();
            }
            ui.add_space(16.0);
            craft_ui::ComboBox::from_id_salt("backstage_print_scope")
                .width(230.0)
                .selected_text(lang.tr(bs.print_what.label()))
                .show_ui(ui, |ui| {
                    for what in PrintWhat::ALL {
                        if ui.selectable_label(bs.print_what == what, lang.tr(what.label())).clicked() {
                            bs.print_what = what;
                            bs.preview_page = 0;
                        }
                    }
                })
                .response
                .accessible_name(lang.tr("Print What"));
            ui.add_space(8.0);
            if ui.checkbox(&mut bs.fit_to_page, lang.tr("Fit Sheet on One Page")).changed() {
                bs.preview_page = 0;
            }
            ui.add_space(8.0);
            if ui.link(lang.tr("Page Setup…")).clicked() {
                app.open_dialog("pageSetup", json!({}));
            }
        });
        ui.add_space(24.0);
        ui.vertical(|ui| {
            if pages.is_empty() {
                dim(ui, lang.tr("Nothing to print."));
                return;
            }
            let last = pages.len().saturating_sub(1);
            bs.preview_page = bs.preview_page.min(last);
            let Some(page) = pages.get(bs.preview_page) else { return };
            // Paper proportions from the preview (points); hostile sizes fall back to Letter.
            let w = page.get("width").and_then(Json::as_f64).filter(|w| w.is_finite() && *w > 1.0).unwrap_or(612.0) as f32;
            let h = page.get("height").and_then(Json::as_f64).filter(|h| h.is_finite() && *h > 1.0).unwrap_or(792.0) as f32;
            let scale = (520.0 / h).min(440.0 / w);
            let (rect, _) = ui.allocate_exact_size(vec2(w * scale, h * scale), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect.translate(vec2(2.0, 3.0)), 2.0, t.shadow);
            p.rect_filled(rect, 2.0, t.grid_bg);
            p.rect_stroke(rect, 2.0, Stroke::new(1.0, t.ribbon_border), StrokeKind::Inside);
            if let Some(d) = app.session.active() {
                paint_page(p, rect, w, page, &d.wb, d.uid, &t);
            }
            let sheet = page.get("sheet").and_then(Json::as_str).unwrap_or("");
            let range = page.get("range").and_then(Json::as_str).unwrap_or("");
            ui.add_space(4.0);
            dim(ui, &format!("{sheet} · {range}"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(bs.preview_page > 0, egui::Button::new("◀")).on_hover_text(lang.tr("Previous page")).clicked() {
                    bs.preview_page = bs.preview_page.saturating_sub(1);
                }
                let text = lang
                    .tr("Page {page} of {pages}")
                    .replace("{page}", &(bs.preview_page + 1).to_string())
                    .replace("{pages}", &pages.len().to_string());
                ui.label(text);
                if ui.add_enabled(bs.preview_page < last, egui::Button::new("▶")).on_hover_text(lang.tr("Next page")).clicked() {
                    bs.preview_page = (bs.preview_page + 1).min(last);
                }
            });
        });
    });
}

/// Most rows and columns one preview page draws (a page holds far fewer at any readable scale).
const PREVIEW_ROWS: u32 = 200;

const PREVIEW_COLS: u32 = 60;

/// Draws one printed page in miniature: the cells' displayed text and the floating pictures,
/// shapes and charts over them, at the page's print scale, inside the sheet's margins. `paper_w`
/// is the page width in points; `doc` is the workbook's id (its pictures' textures are kept
/// under it).
fn paint_page(p: &egui::Painter, rect: Rect, paper_w: f32, page: &Json, wb: &gridcraft_engine::model::Workbook, doc: u64, t: &Tokens) {
    let Some(range) = page.get("range").and_then(Json::as_str).and_then(gridcraft_engine::core::RangeRef::parse) else { return };
    let Some(si) = page.get("sheet").and_then(Json::as_str).and_then(|n| wb.sheet_index(n)) else { return };
    let Some(sh) = wb.sheets.get(si) else { return };
    // Preview pixels per point, and per sheet pixel (sheet geometry is 96 dpi: 0.75 pt per pixel).
    let per_pt = rect.width() / paper_w;
    let print_scale =
        page.get("scale").and_then(Json::as_f64).filter(|s| s.is_finite() && *s > 0.0).map_or(1.0, |s| (s / 100.0) as f32).clamp(0.1, 4.0);
    let per_px = per_pt * 0.75 * print_scale;
    let margin =
        |i: usize, default: f32| sh.print.margins.get(i).copied().filter(|m| m.is_finite()).unwrap_or(default).clamp(0.0, 3.0) * 72.0 * per_pt;
    let body = Rect::from_min_max(
        pos2(rect.left() + margin(0, 0.7), rect.top() + margin(2, 0.75)),
        pos2(rect.right() - margin(1, 0.7), rect.bottom() - margin(3, 0.75)),
    );
    if !body.is_positive() {
        return;
    }
    let font = theme::ui_font((11.0 * per_pt * print_scale).clamp(3.0, 14.0));
    let last_row = range.end.row.min(range.start.row.saturating_add(PREVIEW_ROWS));
    let last_col = range.end.col.min(range.start.col.saturating_add(PREVIEW_COLS));
    // Fills go under the gridlines and the text, borders over them, as on paper (owner,
    // 2026-12-08: the preview showed only the values, not the cells' borders).
    let mut fills: Vec<(Rect, Color32)> = Vec::new();
    let mut lines: Vec<([egui::Pos2; 2], Stroke, bool)> = Vec::new();
    let mut texts: Vec<(Rect, Align2, egui::Pos2, String, Color32)> = Vec::new();
    let mut cells = Rect::NOTHING;
    let mut cf = if sh.cond_formats.is_empty() { None } else { Some(gridcraft_engine::cf::CfCache::new()) };
    let mut y = body.top();
    for row in range.start.row..=last_row {
        let h = sh.row_height(row) * per_px;
        if h <= 0.0 {
            continue;
        }
        if y >= body.bottom() {
            break;
        }
        let mut x = body.left();
        for col in range.start.col..=last_col {
            let w = sh.col_width(col) * per_px;
            if w <= 0.0 {
                continue;
            }
            if x >= body.right() {
                break;
            }
            let cell = gridcraft_engine::core::CellRef::new(row, col);
            let cr = Rect::from_min_size(pos2(x, y), vec2(w, h));
            cells = cells.union(cr);
            let (style, fill) =
                gridcraft_engine::cmd::print::printed_look(wb, si, cell, &mut cf).unwrap_or_else(|| (wb.styles.get(sh.style_id(cell)).clone(), None));
            if let Some([r, g, b]) = fill {
                fills.push((cr, Color32::from_rgb(r, g, b)));
            }
            let b = &style.borders;
            for (line, ends) in [
                (b.top, [cr.left_top(), cr.right_top()]),
                (b.bottom, [cr.left_bottom(), cr.right_bottom()]),
                (b.left, [cr.left_top(), cr.left_bottom()]),
                (b.right, [cr.right_top(), cr.right_bottom()]),
                (b.diag_down, [cr.left_top(), cr.right_bottom()]),
                (b.diag_up, [cr.left_bottom(), cr.right_top()]),
            ] {
                if !line.is_none() {
                    let colour = colour_of(line.color, wb).unwrap_or(Color32::BLACK);
                    let width = (line.style.width() * per_pt * 0.75).clamp(0.6, 3.0);
                    lines.push((ends, Stroke::new(width, colour), is_dashed(line.style)));
                }
            }
            let text = gridcraft_engine::display::cell_text(wb, sh, cell);
            if !text.is_empty() {
                let numeric = sh.value(cell).as_f64().is_some();
                // Text runs on over empty neighbours, as on the sheet; numbers stay in their cell.
                let mut span = w;
                if !numeric {
                    let mut next = col.saturating_add(1);
                    while next <= last_col && x + span < body.right() && sh.value(gridcraft_engine::core::CellRef::new(row, next)).is_empty() {
                        span += sh.col_width(next) * per_px;
                        next = next.saturating_add(1);
                    }
                }
                let clip = Rect::from_min_size(pos2(x, y), vec2(span, h)).intersect(body);
                let (anchor, at) =
                    if numeric { (Align2::RIGHT_CENTER, pos2(x + w - 1.0, y + h / 2.0)) } else { (Align2::LEFT_CENTER, pos2(x + 1.0, y + h / 2.0)) };
                let ink = colour_of(style.font.color, wb).unwrap_or(t.cell_text);
                texts.push((clip, anchor, at, text, ink));
            }
            x += w;
        }
        y += h;
    }
    // A little past the margins, so a border on the first row or column is drawn whole.
    let paper = p.with_clip_rect(body.expand(2.0));
    for (r, c) in fills {
        paper.rect_filled(r, 0.0, c);
    }
    // Page Setup › Sheet › Gridlines: light lines between every printed cell.
    if sh.print.gridlines && cells.is_positive() {
        let grid = Stroke::new(0.5, Color32::from_gray(0xC0));
        let mut y = cells.top();
        for row in range.start.row..=last_row {
            y += (sh.row_height(row) * per_px).max(0.0);
            if y > cells.bottom() + 0.5 {
                break;
            }
            paper.line_segment([pos2(cells.left(), y), pos2(cells.right(), y)], grid);
        }
        let mut x = cells.left();
        for col in range.start.col..=last_col {
            x += (sh.col_width(col) * per_px).max(0.0);
            if x > cells.right() + 0.5 {
                break;
            }
            paper.line_segment([pos2(x, cells.top()), pos2(x, cells.bottom())], grid);
        }
        paper.rect_stroke(cells, 0.0, grid, StrokeKind::Middle);
    }
    for (clip, anchor, at, text, ink) in texts {
        p.with_clip_rect(clip).text(at, anchor, text, font.clone(), ink);
    }
    for (ends, stroke, dashed) in lines {
        if dashed {
            paper.extend(egui::Shape::dashed_line(&ends, stroke, 2.0, 1.5));
        } else {
            paper.line_segment(ends, stroke);
        }
    }
    paint_objects(&p.with_clip_rect(body), body.min, per_px, range, wb, si, sh, doc);
}

/// A theme or RGB colour as the preview paints it; `None` for Automatic.
fn colour_of(c: gridcraft_engine::model::Color, wb: &gridcraft_engine::model::Workbook) -> Option<Color32> {
    c.resolve(&wb.theme).map(|[r, g, b]| Color32::from_rgb(r, g, b))
}

/// Border styles drawn as broken lines.
fn is_dashed(style: gridcraft_engine::model::BorderStyle) -> bool {
    use gridcraft_engine::model::BorderStyle as B;
    matches!(
        style,
        B::Hair | B::Dashed | B::Dotted | B::DashDot | B::DashDotDot | B::MediumDashed | B::MediumDashDot | B::MediumDashDotDot | B::SlantDashDot
    )
}

/// Draws the floating objects that overlap the page's `range`, as the printed page has them:
/// pictures, shapes and charts at their anchors, `per_px` preview pixels per sheet pixel from
/// `origin` (the range's top-left corner), clipped to the range.
#[allow(clippy::too_many_arguments)]
fn paint_objects(
    p: &egui::Painter,
    origin: egui::Pos2,
    per_px: f32,
    range: gridcraft_engine::core::RangeRef,
    wb: &gridcraft_engine::model::Workbook,
    si: usize,
    sh: &gridcraft_engine::model::Sheet,
    doc: u64,
) {
    let (x0, y0) = (sh.col_left(range.start.col), sh.row_top(range.start.row));
    let (x1, y1) = (sh.col_left(range.end.col.saturating_add(1)), sh.row_top(range.end.row.saturating_add(1)));
    let page = Rect::from_min_max(origin, origin + vec2(((x1 - x0) as f32) * per_px, ((y1 - y0) as f32) * per_px));
    let p = p.with_clip_rect(page.intersect(p.clip_rect()));
    let place = |a: &gridcraft_engine::model::Anchor| {
        let x = (sh.col_left(a.cell.col) - x0) as f32 + a.dx;
        let y = (sh.row_top(a.cell.row) - y0) as f32 + a.dy;
        let r = Rect::from_min_size(origin + vec2(x * per_px, y * per_px), vec2(a.width.max(0.0) * per_px, a.height.max(0.0) * per_px));
        (r.is_finite() && r.is_positive() && r.intersects(page)).then_some(r)
    };
    // In the sheet's stacking order, lowest first, as on the sheet.
    for (o, at) in sh.stacking_indexed() {
        use gridcraft_engine::model::ObjKind;
        match o.kind {
            ObjKind::Shape | ObjKind::Equation => {
                if let Some(sp) = sh.shapes.get(at)
                    && let Some(r) = place(&sp.anchor)
                {
                    crate::chartview::paint_shape(&p, wb, sp, r, per_px, true);
                }
            }
            ObjKind::Image => {
                if let Some(im) = sh.images.get(at)
                    && let Some(r) = place(&im.anchor)
                    && let Some(tex) = crate::floating_pictures::texture(p.ctx(), doc, im, r)
                {
                    p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                }
            }
            ObjKind::Chart => {
                if let Some(ch) = sh.charts.get(at)
                    && let Some(r) = place(&ch.anchor)
                {
                    crate::chartview::paint_chart(&p, r, wb, si, ch);
                }
            }
            ObjKind::Slicer | ObjKind::Control => {}
        }
    }
}
