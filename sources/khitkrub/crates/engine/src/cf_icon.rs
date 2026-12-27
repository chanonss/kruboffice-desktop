//! The pictures of the conditional formatting icon sets, as plain shapes: the grid, the ribbon's
//! menu and the PDF draw the same ones, and none needs a font.

use gridcraft_model::icon_count;

type Rgb = [u8; 3];

/// A piece of an icon. Coordinates and lengths are in half icon widths from the icon's middle:
/// -1 to 1, y downwards.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Disc { center: [f32; 2], radius: f32, color: Rgb },
    Ring { center: [f32; 2], radius: f32, width: f32, color: Rgb },
    Polygon { points: Vec<[f32; 2]>, color: Rgb },
    Line { points: Vec<[f32; 2]>, width: f32, color: Rgb },
}

const RED: Rgb = [0xD1, 0x3B, 0x2F];
const AMBER: Rgb = [0xF2, 0xB8, 0x2E];
const GREEN: Rgb = [0x2E, 0x9E, 0x4F];
const WHITE: Rgb = [0xFF; 3];

/// The pieces of icon `idx` (0 = lowest) of the set called `set`, back to front.
pub fn pieces(set: &str, idx: usize) -> Vec<Piece> {
    let n = icon_count(set);
    let share = idx.min(n - 1) as f32 / (n - 1).max(1) as f32;
    let color = if n <= 3 {
        [RED, AMBER, GREEN].get(idx).copied().unwrap_or([0x80; 3])
    } else {
        [0, 1, 2].map(|i| (f32::from(RED[i]) * (1.0 - share) + f32::from(GREEN[i]) * share) as u8)
    };
    let center = [0.0, 0.0];
    let lower = set.to_ascii_lowercase();
    if lower.contains("arrow") {
        let points = if idx + 1 == n {
            vec![[0.0, -1.0], [1.0, 0.1], [-1.0, 0.1]]
        } else if idx == 0 {
            vec![[0.0, 1.0], [-1.0, -0.1], [1.0, -0.1]]
        } else {
            vec![[1.0, 0.0], [-0.1, -1.0], [-0.1, 1.0]]
        };
        vec![Piece::Polygon { points, color }]
    } else if lower.contains("rating") || lower.contains("quarter") {
        let (side, bottom) = (2.0 / 3.0, 2.0 / 3.0);
        let top = bottom - 2.0 * side * share;
        let mut out = vec![Piece::Ring { center, radius: 0.92, width: 0.17, color: [0xA0; 3] }];
        if share > 0.0 {
            let points = vec![[-side, top], [side, top], [side, bottom], [-side, bottom]];
            out.push(Piece::Polygon { points, color: [0x2B, 0x7C, 0xD3] });
        }
        out
    } else if lower.contains("symbols") {
        symbol(idx, color, !lower.ends_with('2'))
    } else {
        vec![Piece::Disc { center, radius: 0.92, color }]
    }
}

/// ×, ! or ✓: white on a disc of `color` (`3Symbols`), or larger and by itself (`3Symbols2`).
fn symbol(idx: usize, color: Rgb, disc: bool) -> Vec<Piece> {
    let (ink, k) = if disc { (WHITE, 1.0) } else { (color, 1.6) };
    let at = |points: &[[f32; 2]]| Piece::Line { points: points.iter().map(|p| p.map(|v| v * k)).collect(), width: 0.28 * k, color: ink };
    let mut out = Vec::new();
    if disc {
        out.push(Piece::Disc { center: [0.0, 0.0], radius: 0.96, color });
    }
    match idx {
        0 => out.extend([at(&[[-0.38, -0.38], [0.38, 0.38]]), at(&[[0.38, -0.38], [-0.38, 0.38]])]),
        1 => out.extend([at(&[[0.0, -0.58], [0.0, 0.14]]), Piece::Disc { center: [0.0, 0.46 * k], radius: 0.16 * k, color: ink }]),
        _ => out.push(at(&[[-0.46, 0.02], [-0.14, 0.34], [0.46, -0.34]])),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_symbols_are_marks_on_discs_and_no_traffic_lights() {
        for idx in 0..3 {
            let (symbol, light) = (pieces("3Symbols", idx), pieces("3TrafficLights1", idx));
            assert!(symbol.len() > 1 && light.len() == 1, "a mark on the disc: {symbol:?}");
            assert!(matches!(symbol[0], Piece::Disc { .. }));
            assert!(symbol[1..].iter().all(|p| matches!(p, Piece::Line { color: WHITE, .. } | Piece::Disc { color: WHITE, .. })));
        }
        assert_ne!(pieces("3Symbols", 0)[1..], pieces("3Symbols", 1)[1..]);
        assert_ne!(pieces("3Symbols", 1)[1..], pieces("3Symbols", 2)[1..]);
        assert!(pieces("3Symbols2", 2).iter().all(|p| matches!(p, Piece::Line { .. })), "the plain set has no disc");
    }

    #[test]
    fn every_icon_stays_in_its_box() {
        for set in ["3Arrows", "3TrafficLights1", "3Symbols", "3Symbols2", "4Rating", "5Arrows", "5Quarters", "", "9Unknown"] {
            for idx in [0, 1, 2, 3, 4, usize::MAX - 1] {
                for piece in pieces(set, idx) {
                    let (points, room) = match piece {
                        Piece::Disc { center, radius, .. } => (vec![center], radius),
                        Piece::Ring { center, radius, width, .. } => (vec![center], radius + width / 2.0),
                        Piece::Polygon { points, .. } => (points, 0.0),
                        Piece::Line { points, width, .. } => (points, width / 2.0),
                    };
                    assert!(points.iter().flatten().all(|v| v.abs() + room <= 1.17), "{set} {idx}: {points:?} {room}");
                }
            }
        }
    }
}
