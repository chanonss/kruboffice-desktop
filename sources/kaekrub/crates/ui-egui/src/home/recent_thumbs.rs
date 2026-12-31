//! KaeKrub: the recent files' first pages as thumbnails on the start page (`01-start`). Each picture is drawn off the
//! UI thread from the file on disk; a file that can't be read or drawn shows the failure mark, never a made-up page.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use craft::ui::primitives::textures::{LoadFailure, LoadedPicture, Revision, ThumbRender, ThumbRequest, ThumbSource, ThumbnailOptions, Thumbnails};
use craft::ui::shell::ThumbKey;
use pdfcraft_render::{RenderConfig, RenderPool, RenderRequest};

/// The longest side of a recent file's thumbnail, in pixels.
const MAX_SIDE: u32 = 384;
/// The long side of an A4 page in points: a thumbnail is drawn at the scale that fits that side, so a page of another
/// size comes out a little larger or smaller and the card fits it.
const PAGE_LONG_SIDE: f32 = 842.0;

/// The thumbnail store of the start page.
pub(crate) fn store(ctx: &egui::Context) -> Thumbnails<ThumbKey> {
    Thumbnails::<ThumbKey>::in_context(ctx, "kaekrub-recent-thumbs", ThumbnailOptions::new().max_side(MAX_SIDE))
}

/// The recent files the start page lists, by path, with their size in bytes (a file saved again gets a new picture).
pub(crate) struct RecentThumbs {
    sizes: HashMap<PathBuf, usize>,
}

impl RecentThumbs {
    pub(crate) fn new(recent: &[crate::state::RecentFile]) -> Self {
        RecentThumbs { sizes: recent.iter().map(|r| (PathBuf::from(&r.path), r.size)).collect() }
    }
}

impl ThumbSource<ThumbKey> for RecentThumbs {
    fn revision(&self, key: &ThumbKey, _: &ThumbRequest) -> Revision {
        match key {
            ThumbKey::Recent(path) => Revision::of(&(path, self.sizes.get(path))),
            _ => Revision::of(&0u8),
        }
    }

    fn render(&self, key: &ThumbKey, request: &ThumbRequest) -> ThumbRender {
        let ThumbKey::Recent(path) = key else { return ThumbRender::Blank };
        if !self.sizes.contains_key(path) {
            return ThumbRender::Blank;
        }
        let scale = request.side.min(MAX_SIDE) as f32 / PAGE_LONG_SIDE;
        let path = path.clone();
        ThumbRender::Later(Box::new(move |cancel| first_page(&path, scale, cancel)))
    }
}

/// Draws the first page of the file at `path` at `scale` pixels per point.
fn first_page(path: &std::path::Path, scale: f32, cancel: &craft::host::queue::Cancel) -> Result<LoadedPicture, LoadFailure> {
    let bytes = std::fs::read(path).map_err(|e| LoadFailure::Message(e.to_string()))?;
    let pool = RenderPool::new(Arc::new(bytes), 1, RenderConfig::default().on_screen()).without_replacements();
    pool.set_queue(vec![RenderRequest { page: 0, scale, tag: 1, preview: true, ..Default::default() }]);
    let out = loop {
        if cancel.is_cancelled() {
            return Err(LoadFailure::Missing);
        }
        match pool.try_recv() {
            Some(out) if out.request.page == 0 => break out,
            Some(_) => {}
            None if pool.is_inline() => return Err(LoadFailure::Message("the page wasn't drawn".to_owned())),
            None => std::thread::sleep(Duration::from_millis(4)),
        }
    };
    if let Some(error) = out.error {
        return Err(LoadFailure::Message(error));
    }
    let (w, h) = (out.width as usize, out.height as usize);
    let limit = 2 * MAX_SIDE as usize;
    if w == 0 || h == 0 || w > limit || h > limit || w.checked_mul(h).and_then(|p| p.checked_mul(4)) != Some(out.rgba.len()) {
        return Err(LoadFailure::Message(format!("the thumbnail came back {w}×{h} pixels")));
    }
    Ok(LoadedPicture::Image(egui::ColorImage::from_rgba_premultiplied([w, h], &out.rgba)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> ThumbRequest {
        ThumbRequest::for_cell(256.0, 1.0)
    }

    fn recent(path: &str) -> crate::state::RecentFile {
        crate::state::RecentFile { name: "form.pdf".into(), path: path.into(), pages: 1, size: 1 }
    }

    /// A recent file's card shows its first page, drawn from the file on disk; a file that is gone fails, so the
    /// card shows the failure mark and not an empty page.
    /// A one-page document whose page has a black square on it.
    fn marked_page() -> Vec<u8> {
        let content = "0 0 0 rg 50 100 100 100 re f";
        let objs = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_owned(),
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    }

    #[test]
    fn a_recent_file_shows_its_first_page_and_a_missing_one_fails() {
        let dir = std::env::temp_dir().join(format!("kaekrub-recent-thumbs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("marked.pdf");
        std::fs::write(&file, marked_page()).unwrap();
        let here = file.to_str().unwrap();
        let gone = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/not-there.pdf");
        let source = RecentThumbs::new(&[recent(here), recent(gone)]);
        let cancel = craft::host::queue::Cancel::new();
        let ThumbRender::Later(job) = source.render(&ThumbKey::Recent(here.into()), &request()) else { panic!("no job for a recent file") };
        let Ok(LoadedPicture::Image(image)) = job(&cancel) else { panic!("the first page wasn't drawn") };
        assert!(image.size[0] > 0 && image.size[1] > 0);
        assert!(image.pixels.iter().any(|p| *p != image.pixels[0]), "the page shows something besides its paper");
        let ThumbRender::Later(job) = source.render(&ThumbKey::Recent(gone.into()), &request()) else { panic!("no job for a recent file") };
        assert!(job(&cancel).is_err(), "a missing file fails");
        assert!(
            matches!(source.render(&ThumbKey::Recent("/elsewhere.pdf".into()), &request()), ThumbRender::Blank),
            "a file not listed gets no picture"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
