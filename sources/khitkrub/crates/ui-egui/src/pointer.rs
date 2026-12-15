//! KrubOffice mouse pointers: the arrow drawn as one of eight original pictures instead of the
//! system's. Only the plain arrow changes; every other pointer (hand, resize arrows) stays the
//! system's, and so does the text I-beam except on Windows (see [`paint_ibeam`]). The same file is in KhianKrub, KhitKrub, PhutKrub and the KrubOffice Start
//! Center, so all four offer the same choice.
//!
//! egui can't hand the system a picture for its pointer, so while the arrow would show, the
//! system pointer is hidden and the picture is painted at the pointer on egui's topmost layer.
//! Call [`paint`] once at the very end of each frame, after everything that may set the cursor.
//!
//! The pictures (`assets/pointers/*.png`, 96 × 96, three pixels per point) are original work made
//! for KrubOffice; see ATTRIBUTION.md.

use egui::{Color32, Context, CursorIcon, Id, LayerId, Order, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The pointer the person chose. `System` (the default) leaves the system's arrow alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pointer {
    #[default]
    System,
    White,
    Black,
    Gold,
    Large,
    Cat,
    Rabbit,
    Chick,
    Elephant,
}

/// The size of a pointer picture in points: the pictures are drawn on a 32 × 32 grid.
const SIZE: f32 = 32.0;

impl Pointer {
    /// In menu order.
    pub const ALL: [Pointer; 9] = [
        Pointer::System,
        Pointer::White,
        Pointer::Black,
        Pointer::Gold,
        Pointer::Large,
        Pointer::Cat,
        Pointer::Rabbit,
        Pointer::Chick,
        Pointer::Elephant,
    ];

    /// The value saved in the settings and taken by the `pointer` command.
    pub fn code(self) -> &'static str {
        match self {
            Pointer::System => "system",
            Pointer::White => "white",
            Pointer::Black => "black",
            Pointer::Gold => "gold",
            Pointer::Large => "large",
            Pointer::Cat => "cat",
            Pointer::Rabbit => "rabbit",
            Pointer::Chick => "chick",
            Pointer::Elephant => "elephant",
        }
    }

    pub fn from_code(code: &str) -> Option<Pointer> {
        Pointer::ALL.into_iter().find(|p| p.code().eq_ignore_ascii_case(code.trim()))
    }

    /// The English label (translated where shown).
    pub fn label(self) -> &'static str {
        match self {
            Pointer::System => "System pointer",
            Pointer::White => "White arrow",
            Pointer::Black => "Black arrow",
            Pointer::Gold => "Gold arrow",
            Pointer::Large => "Large arrow",
            Pointer::Cat => "Cat",
            Pointer::Rabbit => "Rabbit",
            Pointer::Chick => "Chick",
            Pointer::Elephant => "Elephant",
        }
    }

    /// The picture (PNG), or `None` for the system pointer.
    fn png(self) -> Option<&'static [u8]> {
        Some(match self {
            Pointer::System => return None,
            Pointer::White => include_bytes!("../../../assets/pointers/classic-white.png"),
            Pointer::Black => include_bytes!("../../../assets/pointers/classic-black.png"),
            Pointer::Gold => include_bytes!("../../../assets/pointers/gold.png"),
            Pointer::Large => include_bytes!("../../../assets/pointers/big-white.png"),
            Pointer::Cat => include_bytes!("../../../assets/pointers/animal-cat.png"),
            Pointer::Rabbit => include_bytes!("../../../assets/pointers/animal-rabbit.png"),
            Pointer::Chick => include_bytes!("../../../assets/pointers/animal-chick.png"),
            Pointer::Elephant => include_bytes!("../../../assets/pointers/animal-elephant.png"),
        })
    }

    /// Where the click lands, in points from the picture's top-left corner.
    fn hotspot(self) -> Vec2 {
        match self {
            Pointer::White | Pointer::Black | Pointer::Gold => vec2(4.0, 3.0),
            Pointer::Large => vec2(3.0, 2.0),
            _ => vec2(2.0, 2.0),
        }
    }

    /// The picture as a texture, decoded once per context and kept in egui's memory. `None` for
    /// the system pointer, or if the picture can't be decoded (then the system arrow shows).
    pub fn texture(self, ctx: &Context) -> Option<TextureHandle> {
        let png = self.png()?;
        let id = Id::unique(("krub_pointer", self.code()));
        if let Some(cached) = ctx.data(|d| d.get_temp::<Option<TextureHandle>>(id)) {
            return cached;
        }
        let texture = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok().map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            ctx.load_texture(format!("krub-pointer-{}", self.code()), image, TextureOptions::LINEAR)
        });
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    }

    /// A small picture of the pointer for menus, `side` points square.
    pub fn preview(self, ui: &mut egui::Ui, side: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), egui::Sense::hover());
        if let Some(texture) = self.texture(ui.ctx()) {
            ui.painter().image(texture.id(), rect, full_uv(), Color32::WHITE);
        }
    }
}

/// The width for a combo box that lists every pointer as a `side`-point picture and its name
/// (`names`, in the interface language): the widest row, the list's scroll bar and the menu's
/// margins, so the open list is no wider than what it shows. Inside the list, call
/// `ui.set_min_width(ui.available_width())` before the rows, so the list fills the menu and the
/// mouse wheel scrolls it anywhere over the menu, not only over the rows.
pub fn picker_width(ui: &egui::Ui, side: f32, names: impl IntoIterator<Item = impl Into<egui::WidgetText>>) -> f32 {
    let spacing = ui.spacing();
    let widest = names
        .into_iter()
        .map(|name| name.into().into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button).size().x)
        .fold(0.0, f32::max);
    let row = side + spacing.item_spacing.x + 2.0 * spacing.button_padding.x + widest;
    let bar = spacing.scroll.bar_inner_margin + spacing.scroll.bar_width + spacing.scroll.bar_outer_margin;
    (row + bar + spacing.menu_margin.sum().x).ceil()
}

fn full_uv() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
}

impl Serialize for Pointer {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}

/// An unknown or damaged saved value reads as the system pointer.
impl<'de> Deserialize<'de> for Pointer {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(v.as_str().and_then(Pointer::from_code).unwrap_or_default())
    }
}

/// Paint the chosen pointer for this frame. Call after all of the frame's widgets, so the cursor
/// they asked for is known. Does nothing for the system pointer, when the pointer is outside the
/// window, or when a widget asked for any pointer other than the plain arrow.
pub fn paint(ctx: &Context, pointer: Pointer) {
    if paint_ibeam(ctx) {
        return;
    }
    if pointer == Pointer::System {
        return;
    }
    if ctx.output(|o| o.cursor_icon) != CursorIcon::Default {
        return;
    }
    let Some(pos) = ctx.input(|i| if i.any_touches() { None } else { i.pointer.hover_pos() }) else {
        return;
    };
    let Some(texture) = pointer.texture(ctx) else {
        return;
    };
    ctx.set_cursor_icon(CursorIcon::None);
    // A pointer doesn't grow with the interface size: keep it at the system's scale.
    let zoom = ctx.zoom_factor();
    let scale = if zoom.is_finite() && zoom > 0.0 { 1.0 / zoom } else { 1.0 };
    let min: Pos2 = pos - pointer.hotspot() * scale;
    let rect = Rect::from_min_size(min, Vec2::splat(SIZE * scale));
    let painter = ctx.layer_painter(LayerId::new(Order::Debug, Id::unique("krub_pointer_layer")));
    painter.image(texture.id(), rect, full_uv(), Color32::WHITE);
}

/// The text I-beam on Windows, drawn here instead of the system's.
///
/// Windows' own I-beam inverts what is under it, and over a window drawn by the graphics card
/// some drivers can't invert, so it turns white and vanishes on white paper. Ours is black with a
/// thin white edge: black on paper, still clear over dark pictures and shapes. Drawn in whole
/// screen pixels so it stays sharp, and sized by the system's display scale, not the interface
/// size. Returns whether it was drawn. Other systems keep their own I-beam.
pub fn paint_ibeam(ctx: &Context) -> bool {
    if ctx.os() != egui::os::OperatingSystem::Windows || ctx.output(|o| o.cursor_icon) != CursorIcon::Text {
        return false;
    }
    let Some(pos) = ctx.input(|i| if i.any_touches() { None } else { i.pointer.hover_pos() }) else {
        return false;
    };
    let ppp = ctx.pixels_per_point();
    let zoom = ctx.zoom_factor();
    if !(ppp.is_finite() && ppp > 0.0 && zoom.is_finite() && zoom > 0.0) {
        return false;
    }
    ctx.set_cursor_icon(CursorIcon::None);
    // One unit of the drawing is one screen pixel at 100 % display scale.
    let unit = (ppp / zoom).round().clamp(1.0, 8.0);
    let (cx, cy) = ((pos.x * ppp).round(), (pos.y * ppp).round());
    let to_points = |x0: f32, y0: f32, x1: f32, y1: f32| {
        Rect::from_min_max(pos2(cx + x0 * unit, cy + y0 * unit) / ppp, pos2(cx + x1 * unit, cy + y1 * unit) / ppp)
    };
    let painter = ctx.layer_painter(LayerId::new(Order::Debug, Id::unique("krub_pointer_layer")));
    for (pad, colour) in [(1.0, Color32::WHITE), (0.0, Color32::BLACK)] {
        for [x0, y0, x1, y1] in IBEAM {
            painter.rect_filled(to_points(x0 - pad, y0 - pad, x1 + pad, y1 + pad), 0.0, colour);
        }
    }
    true
}

/// The I-beam as filled boxes in units from the click point: the stem and the two bars.
const IBEAM: [[f32; 4]; 3] = [[0.0, -8.0, 1.0, 9.0], [-3.0, -8.0, 4.0, -7.0], [-3.0, 8.0, 4.0, 9.0]];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_junk_reads_as_the_system_pointer() {
        for p in Pointer::ALL {
            assert_eq!(Pointer::from_code(p.code()), Some(p));
            let saved = serde_json::to_string(&p).unwrap_or_default();
            assert_eq!(serde_json::from_str::<Pointer>(&saved).ok(), Some(p));
        }
        assert_eq!(Pointer::from_code(" CAT "), Some(Pointer::Cat));
        for junk in [r#""wobbly""#, "3", "null", "[]"] {
            assert_eq!(serde_json::from_str::<Pointer>(junk).ok(), Some(Pointer::System), "{junk}");
        }
    }

    #[test]
    fn every_picture_decodes_at_96_pixels() {
        for p in Pointer::ALL {
            let Some(png) = p.png() else { continue };
            let img = image::load_from_memory_with_format(png, image::ImageFormat::Png);
            assert!(img.as_ref().is_ok_and(|i| i.width() == 96 && i.height() == 96), "{}", p.code());
        }
    }

    #[test]
    fn the_arrow_is_hidden_and_painted_only_where_it_would_show() {
        let ctx = Context::default();
        let frame = |pointer: Pointer, pos: Option<Pos2>, icon: CursorIcon| {
            let mut input = egui::RawInput::default();
            if let Some(pos) = pos {
                input.events.push(egui::Event::PointerMoved(pos));
            }
            let mut out = ctx.run_ui(input, |ui| {
                ui.ctx().set_cursor_icon(icon);
                paint(ui.ctx(), pointer);
            });
            out.textures_delta.clear();
            out.platform_output.cursor_icon
        };
        let at = Some(pos2(40.0, 40.0));
        ctx.set_os(egui::os::OperatingSystem::Mac);
        assert_eq!(frame(Pointer::Cat, at, CursorIcon::Default), CursorIcon::None);
        assert_eq!(frame(Pointer::Cat, at, CursorIcon::Text), CursorIcon::Text, "the I-beam stays the system's");
        assert_eq!(frame(Pointer::System, at, CursorIcon::Default), CursorIcon::Default);
    }

    #[test]
    fn on_windows_the_i_beam_is_drawn_black_for_every_pointer_choice() {
        let ctx = Context::default();
        ctx.set_os(egui::os::OperatingSystem::Windows);
        let frame = |pointer: Pointer, pos: Option<Pos2>, icon: CursorIcon| {
            let mut input = egui::RawInput::default();
            input.events.push(pos.map_or(egui::Event::PointerGone, egui::Event::PointerMoved));
            let mut out = ctx.run_ui(input, |ui| {
                ui.ctx().set_cursor_icon(icon);
                paint(ui.ctx(), pointer);
            });
            out.textures_delta.clear();
            let black = out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == Color32::BLACK));
            (out.platform_output.cursor_icon, black)
        };
        let at = Some(pos2(40.0, 40.0));
        assert_eq!(frame(Pointer::System, at, CursorIcon::Text), (CursorIcon::None, true));
        assert_eq!(frame(Pointer::Cat, at, CursorIcon::Text), (CursorIcon::None, true));
        assert_eq!(frame(Pointer::System, at, CursorIcon::Default), (CursorIcon::Default, false), "the arrow stays the system's");
        assert_eq!(frame(Pointer::System, at, CursorIcon::PointingHand), (CursorIcon::PointingHand, false));
        assert_eq!(frame(Pointer::System, None, CursorIcon::Text), (CursorIcon::Text, false), "nothing drawn outside the window");
    }
}
