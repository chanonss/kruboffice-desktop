//! Page Break Preview: dragging the blue outline of the printed pages sets the print area, as in
//! Excel (user request via the owner, 2026-12-08: "grow or shrink what prints by dragging, without
//! going through the menu"). The release runs `pageLayout.printArea`, one undo step.

use egui::{Pos2, Rect, Stroke, StrokeKind};
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::model::{Sheet, SheetViewMode};

use super::geo::Geo;
use super::{Drag, SheetApp};

/// Which side of the outline a drag moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    pub(super) fn vertical(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// How near the outline (screen points) a press grabs it.
const GRAB: f32 = 5.0;

/// The cells Page Break Preview outlines in blue: every printed page together.
pub(super) fn printed_area(app: &SheetApp, sh: &Sheet) -> Option<RangeRef> {
    if sh.view != SheetViewMode::PageBreakPreview {
        return None;
    }
    let (_, pages) = app.grid.pages.as_ref()?;
    let (first, rest) = pages.split_first()?;
    Some(rest.iter().fold(first.0, |a, (r, _)| a.union(r)))
}

/// The side of the printed outline at `p`, if any.
pub(super) fn hit(app: &SheetApp, geo: &Geo, sh: &Sheet, p: Pos2) -> Option<(Edge, RangeRef)> {
    if !geo.in_cells(p) {
        return None;
    }
    let area = printed_area(app, sh)?;
    let r = geo.range_rect(sh, area);
    let across_h = p.y >= r.top() - GRAB && p.y <= r.bottom() + GRAB;
    let across_v = p.x >= r.left() - GRAB && p.x <= r.right() + GRAB;
    let edge = if across_h && (p.x - r.right()).abs() <= GRAB {
        Edge::Right
    } else if across_v && (p.y - r.bottom()).abs() <= GRAB {
        Edge::Bottom
    } else if across_h && (p.x - r.left()).abs() <= GRAB {
        Edge::Left
    } else if across_v && (p.y - r.top()).abs() <= GRAB {
        Edge::Top
    } else {
        return None;
    };
    Some((edge, area))
}

/// The area once `edge` of `orig` is dragged to `p`: the side snaps to the nearest line between
/// cells and never crosses the opposite side.
pub(super) fn target(geo: &Geo, sh: &Sheet, orig: RangeRef, edge: Edge, p: Pos2) -> RangeRef {
    let col = geo.col_at(sh, p.x);
    let row = geo.row_at(sh, p.y);
    let past_mid_x = p.x > geo.x(sh, col) + sh.col_width(col) * geo.z / 2.0;
    let past_mid_y = p.y > geo.y(sh, row) + sh.row_height(row) * geo.z / 2.0;
    let (mut s, mut e) = (orig.start, orig.end);
    match edge {
        Edge::Right => e.col = if past_mid_x { col } else { col.saturating_sub(1) }.max(s.col),
        Edge::Left => s.col = if past_mid_x { col.saturating_add(1) } else { col }.min(e.col),
        Edge::Bottom => e.row = if past_mid_y { row } else { row.saturating_sub(1) }.max(s.row),
        Edge::Top => s.row = if past_mid_y { row.saturating_add(1) } else { row }.min(e.row),
    }
    RangeRef::new(CellRef::new(s.row, s.col), CellRef::new(e.row, e.col))
}

/// While dragging: the area the release would print, outlined over the pages.
pub(super) fn paint_target(app: &SheetApp, p: &egui::Painter, geo: &Geo, sh: &Sheet) {
    if let Drag::PrintArea { to: Some(to), .. } = &app.grid.drag {
        let r: Rect = geo.range_rect(sh, *to);
        p.rect_stroke(r, 0.0, Stroke::new(3.0, egui::Color32::from_rgb(0x1E, 0x4F, 0xA8)), StrokeKind::Middle);
    }
}
