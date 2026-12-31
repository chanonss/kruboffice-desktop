//! KaeKrub: the guides a picture or an added text box snaps to while it is moved or resized, and a paragraph while it is
//! moved by its frame, as KhianKrub's floating objects do: the page's edges and centre, the margins and their centre, and
//! the other pictures, text boxes and paragraphs, and View ▸ Snap to grid's lines while it is on. Alt moves freely.

use super::{DocInfo, PageXform};
use crate::canvas::PageSession;
use craft::behavior::Axis;
use craft::behavior::geometry::{SNAP_PX, SnapKind, SnapKinds, SnapLine, SnapOptions, SnapSuspend, SnapTarget, SnapTargets};
use craft::behavior::kurbo::Rect as DocRect;
use craft::pages::ui::{PageBody, PageSnap, PlacedPage};
use craft::ui::canvas_controls::{SmartGuides, SmartLine};
use craft::ui::contract::Show as _;
use craft::ui::style::DataColor;
use egui::{Color32, Pos2, Rect, Vec2, vec2};
use pdfcraft_engine::{AddedContent, Document};

/// What is selected, which is no guide for itself.
#[derive(Clone, Copy)]
enum Moving {
    Picture(usize),
    Text(usize),
}

/// The guides of the selected picture or text box on its page; `None` with neither selected, or while a picture is
/// being cropped.
pub(crate) fn page_snap(session: &mut PageSession, doc: &Document, info: &DocInfo, sizes: &[(f32, f32)], rotation: u16) -> Option<PageSnap> {
    let (page, moving) = match (&session.image_selection, session.content.selected) {
        (Some(picture), _) if picture.crop.is_some() => return None,
        (Some(picture), _) => (picture.page, Moving::Picture(picture.index)),
        (None, Some((page, index))) if session.content.draft.is_none() => (page, Moving::Text(index)),
        _ => return None,
    };
    let &(width, height) = sizes.get(page)?;
    info.pages.get(page)?;
    let shown = if rotation % 180 == 90 { vec2(height, width) } else { vec2(width, height) };
    // The page in its own points as shown, which is what the page view takes the targets in.
    let whole = Rect::from_min_size(Pos2::ZERO, shown);
    let xf = PageXform { rect: whole, rot: rotation, pw: width.max(1.0), ph: height.max(1.0) };
    let mut targets = Vec::new();
    add(&mut targets, whole, whole, SnapKind::Bounds, SnapKind::Center);
    let Margins { own, column } = session.page_margins.of(doc, info, page);
    if let Some(own) = own {
        add(&mut targets, xf.user_rect_f64(info, page, own), whole, SnapKind::Guide, SnapKind::Center);
    }
    if let Some([left, right]) = column {
        // Up and down the column is the page's, so those lines are the page's own.
        let [_, bottom, _, top] = info.pages.get(page)?.crop.map(f64::from);
        add(&mut targets, xf.user_rect_f64(info, page, [left, bottom, right, top]), whole, SnapKind::Guide, SnapKind::Center);
    }
    let pictures = doc.page_images(page).into_iter().enumerate().filter(|(i, _)| !matches!(moving, Moving::Picture(own) if own == *i));
    let texts = doc.added().iter().filter(|a| a.page == page).enumerate().filter_map(|(i, a)| match (&a.content, moving) {
        (AddedContent::Text(_), Moving::Text(own)) if own == i => None,
        (AddedContent::Text(text), _) => Some(text.rect),
        _ => None,
    });
    for rect in pictures.map(|(_, image)| image.visible_rect.unwrap_or(image.rect)).chain(texts) {
        let rect = xf.user_rect_f64(info, page, rect);
        if rect.is_finite() && rect.intersects(whole) {
            add(&mut targets, rect, whole, SnapKind::LayerEdge, SnapKind::LayerCenter);
        }
    }
    if let Some(step) = session.snap_grid {
        targets.extend(crate::canvas::grid::targets(whole, step));
    }
    let mut options = SnapOptions::default();
    options.suspend = SnapSuspend::Alt;
    Some(PageSnap::new(options).page(page, targets))
}

/// What a paragraph moved by its frame snaps to, on screen: the page's edges and centre, the margins, and the other
/// paragraphs (`boxes`, the one `moving` left out), pictures and text boxes on `page`. `xf` places the page on screen.
pub(crate) fn paragraph_targets(
    session: &mut PageSession,
    doc: &Document,
    page: usize,
    xf: &PageXform,
    boxes: &[Rect],
    moving: usize,
) -> SnapTargets {
    let info = &doc.info;
    let whole = xf.rect;
    let mut targets = Vec::new();
    add(&mut targets, whole, whole, SnapKind::Bounds, SnapKind::Center);
    let Margins { own, column } = session.page_margins.of(doc, info, page);
    if let Some(own) = own {
        add(&mut targets, xf.user_rect_f64(info, page, own), whole, SnapKind::Guide, SnapKind::Center);
    }
    if let (Some([left, right]), Some(shown)) = (column, info.pages.get(page)) {
        let [_, bottom, _, top] = shown.crop.map(f64::from);
        add(&mut targets, xf.user_rect_f64(info, page, [left, bottom, right, top]), whole, SnapKind::Guide, SnapKind::Center);
    }
    let paragraphs = boxes.iter().enumerate().filter(|(at, _)| *at != moving).map(|(_, b)| text_box(*b));
    let pictures = doc.page_images(page).into_iter().map(|image| xf.user_rect_f64(info, page, image.visible_rect.unwrap_or(image.rect)));
    let texts = doc.added().iter().filter(|a| a.page == page).filter_map(|a| match &a.content {
        AddedContent::Text(text) => Some(xf.user_rect_f64(info, page, text.rect)),
        _ => None,
    });
    for rect in paragraphs.chain(pictures).chain(texts) {
        if rect.is_finite() && rect.is_positive() && rect.intersects(whole) {
            add(&mut targets, rect, whole, SnapKind::LayerEdge, SnapKind::LayerCenter);
        }
    }
    if let Some(step) = session.snap_grid {
        targets.extend(crate::canvas::grid::screen_targets(xf, step));
    }
    let mut out = SnapTargets::new();
    for target in targets {
        out.add(target);
    }
    out
}

/// A paragraph's box on screen ([`super::paragraph_box`]) without the room it is given around its letters.
pub(crate) fn text_box(b: Rect) -> Rect {
    b.shrink(super::BOX_PAD)
}

/// Where the paragraph whose box is `b` goes when the pointer has moved it by `delta`: snapped to `targets` unless
/// `alt`, with the lines it meets.
pub(crate) fn snap_move(targets: &SnapTargets, b: Rect, delta: Vec2, alt: bool) -> (Vec2, Vec<SnapLine>) {
    if alt {
        return (delta, Vec::new());
    }
    let moved = text_box(b).translate(delta);
    let rect = DocRect::new(moved.min.x.into(), moved.min.y.into(), moved.max.x.into(), moved.max.y.into());
    let (offset, lines) = targets.snap_rect_of(rect, SNAP_PX, SnapKinds::ALL);
    (delta + vec2(offset.x as f32, offset.y as f32), lines)
}

/// Draws `lines`, which are on screen, as [`show_lines`] draws the view's.
pub(crate) fn show_screen_lines(ui: &mut egui::Ui, body: &PageBody<'_>, placed: &PlacedPage, lines: &[SnapLine]) {
    let view = &body.view;
    let doc = |x: f64, y: f64| view.to_doc(Pos2::new(x as f32, y as f32));
    let lines: Vec<SnapLine> = lines
        .iter()
        .map(|line| {
            let vertical = line.along == Axis::Y;
            let point = |along: f64| if vertical { doc(line.position, along) } else { doc(along, line.position) };
            let mut placed = *line;
            placed.position = if vertical { point(0.0).x } else { point(0.0).y };
            placed.span = line.span.map(|(a, b)| if vertical { (point(a).y, point(b).y) } else { (point(a).x, point(b).x) });
            placed
        })
        .collect();
    show_lines(ui, body, placed, &lines);
}

/// The edges and centres of `rect` as lines across the `whole` page.
fn add(targets: &mut Vec<SnapTarget>, rect: Rect, whole: Rect, edge: SnapKind, center: SnapKind) {
    let axes = [
        (Axis::Y, [rect.left(), rect.right(), rect.center().x], (whole.top(), whole.bottom())),
        (Axis::X, [rect.top(), rect.bottom(), rect.center().y], (whole.left(), whole.right())),
    ];
    for (along, [low, high, middle], (from, to)) in axes {
        for (position, kind) in [(low, edge), (high, edge), (middle, center)] {
            let mut target = SnapTarget::new(along, f64::from(position), kind);
            target.span = Some((f64::from(from), f64::from(to)));
            targets.push(target);
        }
    }
}

/// The margins found for a page, kept while the document stays as it is.
#[derive(Default)]
pub(crate) struct PageMargins(Option<(u64, usize, Margins)>);

/// A PDF keeps no margins, so they are where the text starts and ends, in user space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Margins {
    /// Around the page's own text.
    own: Option<[f64; 4]>,
    /// The left and right of the text on this page and those near it: a cover's short lines do not reach the margins.
    column: Option<[f64; 2]>,
}

impl PageMargins {
    fn of(&mut self, doc: &Document, info: &DocInfo, page: usize) -> Margins {
        let now = doc.edit_generation();
        match self.0 {
            Some((generation, at, margins)) if (generation, at) == (now, page) => margins,
            _ => {
                let margins = margins(doc, info, page);
                self.0 = Some((now, page, margins));
                margins
            }
        }
    }
}

/// The pages before and after a page whose text tells its margins too.
const NEAR: usize = 3;

fn margins(doc: &Document, info: &DocInfo, page: usize) -> Margins {
    let Some(shape) = info.pages.get(page).map(|p| (p.crop, p.rotation)) else { return Margins::default() };
    let text = |at: usize| {
        let [left, bottom, right, top] = info.pages.get(at).filter(|p| (p.crop, p.rotation) == shape)?.crop.map(f64::from);
        doc.text_blocks(at)
            .iter()
            // A slanted watermark is no part of the text's column, and text off the page is not seen.
            .filter(|block| (block.rotation / 90.0 - (block.rotation / 90.0).round()).abs() < 0.01)
            .map(|block| block.rect)
            .filter(|r| r.iter().all(|v| v.is_finite()) && r[0] < right && r[2] > left && r[1] < top && r[3] > bottom)
            .map(|r| [r[0].max(left), r[1].max(bottom), r[2].min(right), r[3].min(top)])
            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
    };
    let near = page.saturating_sub(NEAR)..=page.saturating_add(NEAR);
    let column = near.filter_map(text).map(|r| [r[0], r[2]]).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]);
    Margins { own: text(page), column }
}

/// Draws the guides the box landed on, in KhianKrub's colour.
pub(crate) fn show_lines(ui: &mut egui::Ui, body: &PageBody<'_>, placed: &PlacedPage, lines: &[SnapLine]) {
    if lines.is_empty() {
        return;
    }
    let view = &body.view;
    let page = DocRect::from_points(view.to_doc(placed.rect.min), view.to_doc(placed.rect.max));
    let lines: Vec<SmartLine> = lines.iter().map(|line| SmartLine::of(line, page)).collect();
    let color = if ui.visuals().dark_mode { Color32::from_rgb(0xe0, 0x4c, 0xb0) } else { Color32::from_rgb(0xc0, 0x28, 0x8c) };
    let _ = SmartGuides::new(&lines, &[]).color(DataColor::new(color)).show_at(ui, body.rect);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `KAEKRUB_PDF=<file> cargo test -p pdfcraft-ui-egui --lib -- --ignored --nocapture the_margins_of_a_file`.
    #[test]
    #[ignore = "needs a file"]
    fn the_margins_of_a_file() {
        let path = std::env::var_os("KAEKRUB_PDF").unwrap();
        let mut app = crate::PdfCraftApp::for_unit_tests();
        app.open_bytes(&egui::Context::default(), "file.pdf", None, std::fs::read(path).unwrap()).unwrap();
        let doc = app.session.get(app.views[0].id).unwrap();
        for page in 0..doc.info.pages.len().min(6) {
            eprintln!("page {page}: {:?}", margins(doc, &doc.info, page));
            for block in doc.text_blocks(page) {
                eprintln!("  {:?} {}", block.rect.map(f64::round), block.text.chars().take(30).collect::<String>());
            }
        }
    }
}
