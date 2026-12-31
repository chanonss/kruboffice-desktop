//! Rendered slides as GPU textures: the canvas slide and thumbnails, cached by the slide's and its
//! master's `Arc` identity (an unchanged slide keeps its `Arc`, so it never re-renders).
//!
//! The canvas texture covers the slide plus whatever of the slide's drawing reaches off it and is
//! in view (PowerPoint's Normal view shows off-slide objects; thumbnails clip to the slide).

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_engine::Target;
use deckcraft_geom::Rect;
use deckcraft_model::{Master, Presentation, ShapeId, Slide};
use deckcraft_render::{Image, Region, RenderOpts};
use egui::{ColorImage, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode};

#[derive(Clone, PartialEq)]
struct Key {
    slide: usize,
    master: usize,
    size: (u32, u32),
    edit: bool,
    extra: u64,
    /// The pasteboard region the slide's drawing calls for (canvas only).
    want: Region,
    editing_text: Option<ShapeId>,
}

struct Entry {
    key: Key,
    tex: TextureHandle,
    /// The region the texture covers (at least `key.want`).
    region: Region,
    // Keep the Arcs alive so their addresses can't be reused while cached.
    _slide: Arc<Slide>,
    _master: Option<Arc<Master>>,
    stamp: u64,
}

/// A master, layout, handout or notes page as the canvas shows it.
struct MasterEntry {
    /// Held so that its address can't be reused.
    doc: Arc<Presentation>,
    target: Target,
    size: (u32, u32),
    editing_text: Option<ShapeId>,
    tex: TextureHandle,
    region: Region,
}

struct LayoutPictures {
    master: Arc<Master>,
    size: deckcraft_geom::Size,
    pictures: HashMap<usize, TextureHandle>,
}

#[derive(Default)]
pub struct Textures {
    canvas: Option<Entry>,
    /// How far the canvas slide's shapes reach (from their boxes), for the slide and master `Arc`s
    /// held (kept alive so their addresses can't be reused).
    estimate: Option<(Arc<Slide>, Option<Arc<Master>>, Rect)>,
    /// How far the last canvas render of a slide (by index) actually drew: text spilling out of
    /// its box shows there.
    drawn: Option<(usize, Rect)>,
    /// Canvas renders so far (tests, performance checks).
    pub canvas_renders: u64,
    thumbs: HashMap<usize, Entry>,
    /// Thumbnails actually rendered, over the life of this cache. The number *held*
    /// ([`Textures::thumb_count`]) cannot see a pane that renders the same rows over and over --
    /// the cache thrash behind #969 -- because the count settles while the work does not.
    thumb_renders: u64,
    /// SmartArt gallery pictures by layout, style and colours (and, for hover previews, the
    /// outline's hash).
    smartart: HashMap<String, TextureHandle>,
    /// The canvas in the master views.
    master: Option<MasterEntry>,
    /// The first master's layouts drawn small, for the master and slide size held.
    layouts: Option<LayoutPictures>,
    clock: u64,
    pub last_render_ms: f64,
}

impl Textures {
    /// SmartArt gallery pictures cached so far (tests).
    pub fn smartart_cached(&self) -> usize {
        self.smartart.len()
    }

    /// Layout `li` of the first master drawn small, cached until the master or slide size changes.
    pub fn layout(&mut self, ctx: &egui::Context, p: &Presentation, li: usize) -> Option<TextureHandle> {
        let (master, size) = (p.masters.first()?, p.slide_size);
        if !self.layouts.as_ref().is_some_and(|c| Arc::ptr_eq(&c.master, master) && c.size == size) {
            self.layouts = Some(LayoutPictures { master: master.clone(), size, pictures: HashMap::new() });
        }
        let pictures = &mut self.layouts.as_mut()?.pictures;
        if let Some(t) = pictures.get(&li) {
            return Some(t.clone());
        }
        let shape = (size.height / size.width.max(1.0)).clamp(0.25, 4.0);
        let opts =
            RenderOpts { scale: 192.0 / size.width.max(1.0), edit: true, size: Some((192, (192.0 * shape).round() as u32)), ..Default::default() };
        let img = deckcraft_render::render_layout(p, 0, Some(li), &opts);
        let tex = upload_editor(ctx, format!("layout-{li}"), to_color_image(&img, false));
        pictures.insert(li, tex.clone());
        Some(tex)
    }

    /// A SmartArt layout drawn small for a gallery (`nodes` for a preview of the selected
    /// graphic's own outline), cached; `look` is the layout kind, style and colours; drawn with the active presentation's theme.
    pub fn smartart(
        &mut self,
        ctx: &egui::Context,
        p: &deckcraft_model::Presentation,
        slide: usize,
        (kind, style, colors): (&str, &str, &str),
        nodes: Option<&[deckcraft_model::DiagramNode]>,
        width_px: u32,
    ) -> Option<TextureHandle> {
        let mut key = format!("{kind}|{style}|{colors}|{width_px}");
        if let Some(n) = nodes {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            for x in n {
                (x.text.as_str(), x.level).hash(&mut h);
            }
            key.push_str(&format!("|{:x}", h.finish()));
        }
        if let Some(t) = self.smartart.get(&key) {
            return Some(t.clone());
        }
        let mut s = p.slides.get(slide).or_else(|| p.slides.first())?.as_ref().clone();
        let g = deckcraft_engine::cmd::smartart::preview(kind, style, colors, nodes);
        let id = g.id;
        s.shapes = vec![g];
        let img = deckcraft_render::render_shape(p, &s, id, width_px as f64 / 336.0)?;
        let tex = upload(ctx, format!("smartart-{key}"), to_color_image(&img, false));
        if self.smartart.len() > 300 {
            self.smartart.clear();
        }
        self.smartart.insert(key, tex.clone());
        Some(tex)
    }
}

/// Snap `rect` onto the physical pixel grid.
///
/// The editor draws the slide as a texture of device pixels. A rect that starts or ends
/// between pixels is sampled with a linear filter, so every glyph edge is a blend of two
/// texels and small text looks soft. On a Retina display that offset is half a point, which
/// is the whole edge of an editing-size glyph. The slide show draws much larger glyphs, so
/// the same blend is not visible there (#184).
pub fn device_pixel_rect(rect: egui::Rect, ppp: f32) -> egui::Rect {
    if !ppp.is_finite() || ppp <= 0.0 || !rect.is_finite() {
        return rect;
    }
    let snap = |v: f32| {
        let p = v * ppp;
        if p.is_finite() { p.round() / ppp } else { v }
    };
    let step = 1.0 / ppp;
    // Snap origin and size separately (not min and max independently), so translating the rect
    // during panning/scrolling never oscillates its snapped pixel width/height by ±1 px and
    // thrashes the canvas texture cache.
    let min = egui::pos2(snap(rect.min.x), snap(rect.min.y));
    let size = egui::vec2(snap(rect.width()).max(step), snap(rect.height()).max(step));
    egui::Rect::from_min_size(min, size)
}

/// Editor slide textures. Nearest magnification keeps a texel that is stretched by a
/// fraction of a pixel from blurring the glyph; minification still blends when many texels
/// share a screen pixel.
pub fn editor_texture_options() -> TextureOptions {
    TextureOptions {
        magnification: TextureFilter::Nearest,
        minification: TextureFilter::Linear,
        wrap_mode: TextureWrapMode::ClampToEdge,
        mipmap_mode: None,
    }
}

pub fn to_color_image(img: &Image, grayscale: bool) -> ColorImage {
    let w = img.width as usize;
    let h = img.height as usize;
    let mut px = Vec::with_capacity(w * h);
    for c in img.pixels.as_chunks::<4>().0 {
        let (r, g, b, a) = (c[0], c[1], c[2], c[3]);
        if grayscale {
            let y = ((r as u32 * 77 + g as u32 * 150 + b as u32 * 29) >> 8) as u8;
            px.push(egui::Color32::from_rgba_premultiplied(y, y, y, a));
        } else {
            px.push(egui::Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    px.resize(w * h, egui::Color32::TRANSPARENT);
    ColorImage::new([w, h], px)
}

/// The largest texture side the renderer (GPU or software fallback) takes; egui panics on
/// a bigger texture.
pub fn max_side(ctx: &egui::Context) -> u32 {
    ctx.input(|i| i.max_texture_side).clamp(1, u32::MAX as usize) as u32
}

/// `(w, h)` scaled down, keeping its shape, so neither side exceeds `max` (and none is 0).
/// Render sizes go through this so a huge display, DPI or slide shape doesn't render a
/// picture the GPU can't hold.
pub fn fit_size((w, h): (u32, u32), max: u32) -> (u32, u32) {
    let (w, h, max) = (w.max(1), h.max(1), max.max(1));
    let big = w.max(h);
    if big <= max {
        return (w, h);
    }
    let k = max as f64 / big as f64;
    (((w as f64 * k).floor() as u32).clamp(1, max), ((h as f64 * k).floor() as u32).clamp(1, max))
}

/// `img` shrunk by whole-pixel box averaging until both sides fit `max`.
pub fn shrink_to(img: ColorImage, max: u32) -> ColorImage {
    let [w, h] = img.size;
    let max = max.max(1) as usize;
    if w <= max && h <= max {
        return img;
    }
    let f = w.max(h).div_ceil(max);
    let (nw, nh) = (w.div_ceil(f).max(1), h.div_ceil(f).max(1));
    let mut px = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for sy in y * f..((y + 1) * f).min(h) {
                for sx in x * f..((x + 1) * f).min(w) {
                    if let Some(c) = img.pixels.get(sy * w + sx) {
                        for (a, v) in acc.iter_mut().zip(c.to_array()) {
                            *a += v as u32;
                        }
                        n += 1;
                    }
                }
            }
            let n = n.max(1);
            px.push(egui::Color32::from_rgba_premultiplied((acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8, (acc[3] / n) as u8));
        }
    }
    ColorImage::new([nw, nh], px)
}

/// Upload a texture, shrunk to the renderer's limit if need be.
pub fn upload(ctx: &egui::Context, name: impl Into<String>, img: ColorImage) -> TextureHandle {
    ctx.load_texture(name, shrink_to(img, max_side(ctx)), TextureOptions::LINEAR)
}

/// Replace a texture's picture, shrunk to the renderer's limit if need be.
pub fn replace(ctx: &egui::Context, tex: &mut TextureHandle, img: ColorImage) {
    tex.set(shrink_to(img, max_side(ctx)), TextureOptions::LINEAR);
}

/// [`upload`] for editor slide pictures, drawn on the device pixel grid with
/// [`editor_texture_options`] (#184).
pub fn upload_editor(ctx: &egui::Context, name: impl Into<String>, img: ColorImage) -> TextureHandle {
    ctx.load_texture(name, shrink_to(img, max_side(ctx)), editor_texture_options())
}

/// [`replace`] for editor slide pictures (#184).
pub fn replace_editor(ctx: &egui::Context, tex: &mut TextureHandle, img: ColorImage) {
    tex.set(shrink_to(img, max_side(ctx)), editor_texture_options());
}

fn master_of(p: &Presentation, slide: &Slide) -> Option<Arc<Master>> {
    p.masters.iter().find(|m| m.layout(slide.layout).is_some()).cloned()
}

fn same(a: &Option<Arc<Master>>, b: &Option<Arc<Master>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// Mix the preview playhead into the canvas cache key. Zero means "no preview", so a playhead of
/// 0s still misses the at-rest texture (entrances start hidden).
fn anim_key(anim: Option<(&deckcraft_anim::Timeline, f64)>) -> u64 {
    let Some((_, t)) = anim else { return 0 };
    let ms = if t.is_finite() { (t * 1000.0).clamp(0.0, 1.0e12) as u64 } else { 0 };
    ms.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

fn threads() -> u16 {
    if cfg!(target_arch = "wasm32") { 0 } else { std::thread::available_parallelism().map(|n| n.get().min(8) as u16).unwrap_or(0) }
}

impl Textures {
    /// The canvas texture for slide `index`, the slide being `size` pixels, and the region it
    /// covers: the slide, grown over the pasteboard to show what reaches off the slide within
    /// `visible` (the canvas, in pixels from the slide's top-left corner). `extra` changes with the
    /// GIF frames. `editing_text` replaces its placeholder prompt with gray empty list markers.
    #[allow(clippy::too_many_arguments)]
    pub fn slide(
        &mut self,
        ctx: &egui::Context,
        p: &Presentation,
        index: usize,
        size: (u32, u32),
        visible: Region,
        edit: bool,
        extra: u64,
        grayscale: bool,
        gif_times: &[(ShapeId, f64)],
        editing_text: Option<ShapeId>,
        anim: Option<(&deckcraft_anim::Timeline, f64)>,
    ) -> Option<(TextureHandle, Region)> {
        let slide = p.slides.get(index)?.clone();
        let master = master_of(p, &slide);
        let scale = size.0 as f64 / p.slide_size.width.max(1.0);
        let estimate = match &self.estimate {
            Some((s, m, r)) if Arc::ptr_eq(s, &slide) && same(m, &master) => *r,
            _ => {
                let r = deckcraft_render::slide_extent(p, index);
                self.estimate = Some((slide.clone(), master.clone(), r));
                r
            }
        };
        let reach = match self.drawn {
            Some((i, d)) if i == index => estimate.union(d),
            _ => estimate,
        };
        // The GPU's (or software fallback's) texture limit: a larger canvas texture panics in egui.
        let max_side = max_side(ctx);
        let full = deckcraft_render::pasteboard_region(size, scale, reach, visible);
        let want = fit_texture(full, visible, max_side);
        let need = visible_need(full, visible, max_side);
        let key = Key {
            slide: Arc::as_ptr(&slide) as usize,
            master: master.as_ref().map(|m| Arc::as_ptr(m) as usize).unwrap_or(0),
            size,
            edit,
            extra: extra ^ grayscale as u64 ^ anim_key(anim),
            want,
            editing_text,
        };
        if let Some(e) = &self.canvas
            && e.key.slide == key.slide
            && e.key.master == key.master
            && e.key.size == key.size
            && e.key.edit == key.edit
            && e.key.extra == key.extra
            && e.key.editing_text == key.editing_text
            && e.region.contains(&need)
        {
            return Some((e.tex.clone(), e.region));
        }
        let t0 = crate::now_ms();
        let render = |region: Region| {
            let state_of = |id: ShapeId| anim.map(|(tl, time)| crate::preview::shape_state_at(tl, id, time)).unwrap_or_default();
            let state: Option<&dyn Fn(ShapeId) -> deckcraft_render::ShapeState> = if anim.is_some() { Some(&state_of) } else { None };
            let opts = RenderOpts {
                scale,
                edit,
                gif_times,
                threads: threads(),
                offset: region.offset(),
                size: Some(region.size()),
                state,
                editing_text,
                ..Default::default()
            };
            deckcraft_render::render_slide_drawn(p, index, &opts)
        };
        let (mut img, drawn) = render(want);
        self.canvas_renders += 1;
        let mut region = want;
        // Text spilling out of its box can reach further than the boxes said. Once drawn, the
        // region it calls for is known (and is next frame's key): render again only if it shows
        // more than this render covered.
        let key =
            Key { want: fit_texture(deckcraft_render::pasteboard_region(size, scale, estimate.union(drawn), visible), visible, max_side), ..key };
        if !region.contains(&key.want) {
            region = key.want;
            img = render(region).0;
            self.canvas_renders += 1;
        }
        self.drawn = Some((index, drawn));
        self.last_render_ms = crate::now_ms() - t0;
        let ci = to_color_image(&img, grayscale);
        let tex = match self.canvas.take() {
            Some(mut e) => {
                replace_editor(ctx, &mut e.tex, ci);
                e.tex
            }
            None => upload_editor(ctx, "slide-canvas", ci),
        };
        self.canvas = Some(Entry { key, tex: tex.clone(), region, _slide: slide, _master: master, stamp: 0 });
        Some((tex, region))
    }

    /// The canvas picture last drawn, for a zoom gesture to stretch: with the slide's size in its
    /// pixels and the region it covers. `None` unless it still is slide `index` of `p` as it is now
    /// and shows all of the slide within `seen` (0 to 1 across and down the slide).
    pub fn stretched(
        &self,
        p: &Presentation,
        index: usize,
        editing_text: Option<ShapeId>,
        seen: egui::Rect,
    ) -> Option<(TextureHandle, Region, (u32, u32))> {
        let e = self.canvas.as_ref()?;
        let slide = p.slides.get(index)?;
        if !Arc::ptr_eq(&e._slide, slide) || !same(&e._master, &master_of(p, slide)) || e.key.editing_text != editing_text {
            return None;
        }
        let (w, h) = (e.key.size.0.max(1) as f32, e.key.size.1.max(1) as f32);
        let r = e.region;
        let has = egui::Rect::from_min_size(egui::pos2(r.x as f32 / w, r.y as f32 / h), egui::vec2(r.w as f32 / w, r.h as f32 / h));
        let need = seen.intersect(egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)));
        (!need.is_positive() || has.expand(0.002).contains_rect(need)).then(|| (e.tex.clone(), r, e.key.size))
    }

    /// The canvas texture in the master views: `target` of `doc`, the page being `size` pixels, and
    /// the region it covers. Drawn again only when one of them changes.
    pub fn master(
        &mut self,
        ctx: &egui::Context,
        doc: &Arc<Presentation>,
        target: Target,
        size: (u32, u32),
        visible: Region,
        editing_text: Option<ShapeId>,
    ) -> Option<(TextureHandle, Region)> {
        let page;
        let (p, master, layout): (&Presentation, usize, Option<usize>) = match target {
            Target::Master { master } => (doc, master, None),
            Target::Layout { master, layout } => (doc, master, Some(layout)),
            _ => {
                page = deckcraft_engine::master_page(doc, target)?;
                (&page, 0, None)
            }
        };
        let scale = size.0 as f64 / p.slide_size.width.max(1.0);
        let extent = deckcraft_render::layout_extent(p, master, layout);
        let max = max_side(ctx);
        let full = deckcraft_render::pasteboard_region(size, scale, extent, visible);
        let need = visible_need(full, visible, max);
        if let Some(e) = &self.master
            && Arc::ptr_eq(&e.doc, doc)
            && (e.target, e.size, e.editing_text) == (target, size, editing_text)
            && e.region.contains(&need)
        {
            return Some((e.tex.clone(), e.region));
        }
        let region = fit_texture(full, visible, max);
        let opts = RenderOpts { scale, edit: true, editing_text, offset: region.offset(), size: Some(region.size()), ..Default::default() };
        let img = to_color_image(&deckcraft_render::render_layout(p, master, layout, &opts), false);
        self.canvas_renders += 1;
        let tex = match self.master.take() {
            Some(mut e) => {
                replace_editor(ctx, &mut e.tex, img);
                e.tex
            }
            None => upload_editor(ctx, "master-canvas", img),
        };
        self.master = Some(MasterEntry { doc: Arc::clone(doc), target, size, editing_text, tex: tex.clone(), region });
        Some((tex, region))
    }

    /// Cached thumbnails (bounded; soak tests check it).
    pub fn thumb_count(&self) -> usize {
        self.thumbs.len()
    }

    /// How many thumbnails this cache has rendered, ever. A pane that is done asks for no more:
    /// the number stops climbing, which is what tells a thrashing pane from a settled one.
    pub fn thumb_renders(&self) -> u64 {
        self.thumb_renders
    }

    /// Force the canvas to re-render next time (fonts loaded, theme changed in place…).
    pub fn invalidate(&mut self) {
        self.canvas = None;
        self.master = None;
        self.estimate = None;
        self.drawn = None;
        self.thumbs.clear();
    }

    /// A thumbnail texture; renders at most `budget` new thumbnails per frame. Over budget it
    /// returns the slide's previous thumbnail if there is one (and asks for another frame), else
    /// None, so the caller draws a placeholder.
    /// When `grayscale` is true, the thumbnail renders in black-and-white (matching Grayscale view).
    pub fn thumb(
        &mut self,
        ctx: &egui::Context,
        p: &Presentation,
        index: usize,
        width_px: u32,
        grayscale: bool,
        budget: &mut u32,
    ) -> Option<TextureHandle> {
        let slide = p.slides.get(index)?.clone();
        let master = master_of(p, &slide);
        let h = (width_px as f64 * p.slide_size.height / p.slide_size.width.max(1.0)).round().max(1.0) as u32;
        let key = Key {
            slide: Arc::as_ptr(&slide) as usize,
            master: master.as_ref().map(|m| Arc::as_ptr(m) as usize).unwrap_or(0),
            size: (width_px, h),
            edit: false,
            extra: grayscale as u64,
            want: Region::slide(width_px, h),
            editing_text: None,
        };
        self.clock += 1;
        let clock = self.clock;
        if let Some(e) = self.thumbs.get_mut(&key.slide)
            && e.key == key
        {
            e.stamp = clock;
            return Some(e.tex.clone());
        }
        if *budget == 0 {
            // Keep showing the stale thumbnail while the new one waits; request a repaint to finish rendering.
            ctx.request_repaint();
            return self.thumbs.get(&key.slide).map(|e| e.tex.clone());
        }
        *budget -= 1;
        let (tw, th) = fit_size((width_px, h), max_side(ctx));
        let scale = tw as f64 / p.slide_size.width.max(1.0);
        let img = deckcraft_render::render_slide(p, index, &RenderOpts { scale, size: Some((tw, th)), threads: 0, ..Default::default() });
        self.thumb_renders += 1;
        let tex = upload_editor(ctx, format!("thumb-{index}"), to_color_image(&img, grayscale));
        // Drop the old entry for this slide address; entries for slides that no longer exist age out.
        let region = key.want;
        self.thumbs.insert(key.slide, Entry { key, tex: tex.clone(), region, _slide: slide, _master: master, stamp: clock });
        if self.thumbs.len() > 600 {
            let mut v: Vec<(usize, u64)> = self.thumbs.iter().map(|(k, e)| (*k, e.stamp)).collect();
            v.sort_by_key(|x| x.1);
            for (k, _) in v.into_iter().take(200) {
                self.thumbs.remove(&k);
            }
        }
        Some(tex)
    }
}

#[cfg(test)]
mod tests {
    use super::device_pixel_rect;
    use egui::{Rect, pos2, vec2};

    fn on_grid(v: f32, ppp: f32) -> bool {
        let px = v * ppp;
        (px - px.round()).abs() < 1e-3
    }

    #[test]
    fn a_retina_slide_rect_lands_on_device_pixels() {
        let ppp = 2.0;
        let r = Rect::from_min_size(pos2(10.3, 20.25), vec2(100.2, 50.4));
        let s = device_pixel_rect(r, ppp);
        assert!(on_grid(s.min.x, ppp) && on_grid(s.min.y, ppp) && on_grid(s.max.x, ppp) && on_grid(s.max.y, ppp));
        assert!(s.width() > 0.0 && s.height() > 0.0);
        // One texture pixel per device pixel: the snapped size is an integer pixel count.
        let px = ((s.width() * ppp).round() as u32, (s.height() * ppp).round() as u32);
        assert!((s.width() / px.0 as f32 * ppp - 1.0).abs() < 1e-3);
        assert!((s.height() / px.1 as f32 * ppp - 1.0).abs() < 1e-3);
        let aligned = Rect::from_min_max(pos2(1.0, 2.5), pos2(80.0, 40.0));
        assert_eq!(device_pixel_rect(aligned, ppp), aligned);
    }

    #[test]
    fn to_color_image_turns_colors_to_grayscale_when_flag_is_set() {
        let img = deckcraft_render::Image { width: 2, height: 1, pixels: vec![0, 0, 255, 255, 255, 0, 0, 255] };
        let color = super::to_color_image(&img, false);
        assert_eq!(color.pixels[0], egui::Color32::from_rgba_premultiplied(0, 0, 255, 255));
        assert_eq!(color.pixels[1], egui::Color32::from_rgba_premultiplied(255, 0, 0, 255));

        let gray = super::to_color_image(&img, true);
        assert_eq!(gray.pixels[0].r(), gray.pixels[0].g());
        assert_eq!(gray.pixels[0].g(), gray.pixels[0].b());
        assert_eq!(gray.pixels[1].r(), gray.pixels[1].g());
        assert_eq!(gray.pixels[1].g(), gray.pixels[1].b());
    }

    #[test]
    fn device_pixel_rect_keeps_constant_pixel_size_while_panning() {
        let ppp = 2.0;
        let base = Rect::from_min_size(pos2(10.0, 20.0), vec2(2044.8, 1150.2));
        let expected_px = {
            let s = device_pixel_rect(base, ppp);
            ((s.width() * ppp).round() as u32, (s.height() * ppp).round() as u32)
        };
        for step in 0..40 {
            let offset = vec2(step as f32 * 0.17, step as f32 * 0.23);
            let s = device_pixel_rect(base.translate(-offset), ppp);
            assert!(on_grid(s.min.x, ppp) && on_grid(s.min.y, ppp) && on_grid(s.max.x, ppp) && on_grid(s.max.y, ppp));
            let px = ((s.width() * ppp).round() as u32, (s.height() * ppp).round() as u32);
            assert_eq!(px, expected_px, "panning offset {offset:?} must not oscillate texture size");
        }
    }

    #[test]
    fn a_bad_scale_does_not_move_the_rect() {
        let r = Rect::from_min_size(pos2(3.0, 4.0), vec2(10.0, 12.0));
        assert_eq!(device_pixel_rect(r, 0.0), r);
        assert_eq!(device_pixel_rect(r, f32::NAN), r);
    }
}

/// `r` cut to at most `max` pixels a side, centered around `visible` so panning in either
/// direction has margin before another render is needed.
pub(crate) fn fit_texture(mut r: Region, visible: Region, max: u32) -> Region {
    fn axis(start: &mut i32, len: &mut u32, vis: i32, vis_len: u32, max: u32) {
        if *len > max {
            let lo = *start as i64;
            let hi = lo + (*len - max) as i64;
            let ideal = vis as i64 + (vis_len as i64 - max as i64) / 2;
            *start = ideal.clamp(lo, hi) as i32;
            *len = max;
        }
    }
    axis(&mut r.x, &mut r.w, visible.x, visible.w, max);
    axis(&mut r.y, &mut r.h, visible.y, visible.h, max);
    r
}

/// The portion of `full` that must be present in the cached texture for this frame's `visible`
/// viewport (bounded by `max`).
fn visible_need(full: Region, visible: Region, max: u32) -> Region {
    fn axis(f0: i32, flen: u32, v0: i32, vlen: u32, max: u32) -> (i32, u32) {
        if flen <= max {
            return (f0, flen);
        }
        let f1 = f0 as i64 + flen as i64;
        let v1 = v0 as i64 + vlen as i64;
        let lo = (f0 as i64).max(v0 as i64);
        let hi = f1.min(v1);
        if lo >= hi {
            let c = (v0 as i64).clamp(f0 as i64, f1 - 1);
            return (c as i32, 1);
        }
        let len = (hi - lo).min(max as i64).max(1) as u32;
        (lo as i32, len)
    }
    let (x, w) = axis(full.x, full.w, visible.x, visible.w, max);
    let (y, h) = axis(full.y, full.h, visible.y, visible.h, max);
    Region { x, y, w, h }
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    #[test]
    fn canvas_textures_stay_within_the_texture_limit() {
        let r = Region { x: -100, y: -50, w: 5000, h: 1000 };
        let vis = Region { x: 300, y: 0, w: 800, h: 600 };
        let f = fit_texture(r, vis, 2048);
        assert_eq!((f.w, f.h), (2048, 1000));
        assert!(f.contains(&visible_need(r, vis, 2048)), "centered window covers visible region");
        // Visible past the far end: the cut is pinned there.
        let f = fit_texture(r, Region { x: 4800, y: 0, w: 800, h: 600 }, 2048);
        assert_eq!((f.x, f.w), (-100 + 5000 - 2048, 2048));
        assert_eq!(fit_texture(r, r, 8192), r);
    }

    #[test]
    fn render_sizes_and_pictures_shrink_to_the_limit_keeping_their_shape() {
        assert_eq!(fit_size((195, 10920), 2048), (36, 2048));
        assert_eq!(fit_size((3000, 1500), 2048), (2048, 1024));
        assert_eq!(fit_size((800, 600), 2048), (800, 600));
        assert_eq!(fit_size((0, 0), 0), (1, 1));
        // A 5000 × 3 picture: half red, half blue, averaged down to 1667 × 1.
        let img = ColorImage::new(
            [5000, 3],
            (0..3)
                .flat_map(|y| (0..5000).map(move |x| (x, y)))
                .map(|(x, _)| if x < 2500 { egui::Color32::RED } else { egui::Color32::BLUE })
                .collect(),
        );
        let small = shrink_to(img, 2048);
        assert_eq!(small.size, [1667, 1]);
        assert_eq!(small.pixels[0], egui::Color32::RED);
        assert_eq!(small.pixels[1666], egui::Color32::BLUE);
        let ok = ColorImage::filled([10, 10], egui::Color32::WHITE);
        assert_eq!(shrink_to(ok.clone(), 2048).size, ok.size);
    }
}
