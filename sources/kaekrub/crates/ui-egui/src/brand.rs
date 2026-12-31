//! KaeKrub's mark: the cinnabar tile with the gold glass "ก". The ArtCraft marks upstream ships in `docs/brand/` are
//! not licensed to forks, so KaeKrub carries none of them.

use craft::ui::contract::Show as _;
use craft::ui::display::{Picture, PictureSize};
use egui::ColorImage;

/// The 128 px app icon, twice the size it is drawn at. A PNG, not `kaekrub.svg`: the glass is a 3D render, and the
/// framework's SVG pictures draw no raster images.
const MARK: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/128x128/apps/ai.storyteller.pdfcraft.png");

/// The square KaeKrub mark at `size`, named `label` for a screen reader.
pub(crate) fn mark(ui: &mut egui::Ui, label: impl Into<String>, size: PictureSize) {
    let _ = Picture::new(label.into(), 0, &image).extent(size).show(ui);
}

/// The mark's pixels; an empty picture if the PNG can't be read.
fn image() -> ColorImage {
    match craft_image_codecs::decode(MARK) {
        Ok(png) => ColorImage::from_rgba_unmultiplied([png.width() as usize, png.height() as usize], &png.to_rgba8()),
        Err(err) => {
            log::error!("the KaeKrub mark can't be read: {err}");
            ColorImage::default()
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_mark_is_a_picture_of_128_px() {
        assert_eq!(super::image().size, [128, 128]);
    }
}
