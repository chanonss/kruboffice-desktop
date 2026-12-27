//! Interface size safety, shared by the KrubOffice apps (SIZEGUARD.1, owner 2026-12-08).
//!
//! A user set Interface size to 300 % on a 2560×1440 screen: File › Options no longer fitted on
//! the screen, so the size could not be set back, and reinstalling kept the saved setting. Three
//! guards, the same in every app:
//!
//! 1. A new size picked in Options is tried first: [`confirm`] asks "Keep this interface size?"
//!    and goes back to the previous size after [`CONFIRM_SECONDS`] unless the user keeps it, as
//!    a display-resolution change does.
//! 2. Ctrl+Alt+0 (⌘⌥0 on the Mac) puts the interface size back to its default from anywhere
//!    ([`reset_shortcut_pressed`]). Plain Ctrl+0 is a document shortcut in KhianKrub (paragraph
//!    spacing) and KhitKrub (hide columns), so the reset adds Alt.
//! 3. A chosen size is never drawn so large that the window has less than [`MIN_SCREEN`] points of
//!    room on its screen ([`max_pixels_per_point`], [`clamp_zoom`]); the system's own display
//!    scale is always allowed.
//!
//! [`nav_column`] lets a File menu's side column scroll when the window is shorter than it.

use egui::{Align, Layout, Ui, Vec2, vec2};

/// How long a new interface size waits for "Keep" before it goes back.
pub const CONFIRM_SECONDS: f64 = 15.0;

/// The least room, in points, the interface keeps on the screen: a chosen size larger than this
/// allows is drawn at the largest size that still leaves it.
pub const MIN_SCREEN: Vec2 = vec2(1024.0, 640.0);

/// A size waiting for the user's "Keep": the size to go back to and when (in `egui::InputState::time`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pending<T> {
    pub previous: T,
    pub deadline: f64,
}

impl<T: Copy> Pending<T> {
    /// A trial of a new size starting now. A trial already running keeps its own `previous`
    /// (the last size the user kept) and starts its countdown again.
    pub fn start(current: Option<Pending<T>>, previous: T, now: f64) -> Pending<T> {
        Pending { previous: current.map_or(previous, |p| p.previous), deadline: now + CONFIRM_SECONDS }
    }

    /// Whole seconds left, never below 0.
    pub fn seconds_left(&self, now: f64) -> u32 {
        let left = (self.deadline - now).ceil();
        if left.is_finite() && left > 0.0 { left.min(f64::from(u32::MAX)) as u32 } else { 0 }
    }
}

/// The physical size of the screen the window is on, in pixels, when the host reports it (the
/// desktop does; a browser doesn't). egui reports the screen in points at the zoom of a frame or
/// two ago, so a reading right after a zoom change is off: [`Screen`] skips those.
pub fn monitor_pixels(ctx: &egui::Context) -> Option<Vec2> {
    let points = ctx.input(|i| i.viewport().monitor_size)?;
    let px = points * ctx.pixels_per_point();
    (px.x.is_finite() && px.y.is_finite() && px.x > 0.0 && px.y > 0.0).then_some(px)
}

/// The screen the window is on, in pixels, read only once the zoom has stayed the same for a few
/// frames (a reading taken while it changes would feed back into the size it limits).
#[derive(Clone, Copy, Debug, Default)]
pub struct Screen {
    px: Option<Vec2>,
    zoom: f32,
    steady: u8,
}

impl Screen {
    /// Call once a frame, before the zoom factor is changed.
    pub fn update(&mut self, ctx: &egui::Context) -> Option<Vec2> {
        let zoom = ctx.zoom_factor();
        if (zoom - self.zoom).abs() > 1e-4 {
            self.zoom = zoom;
            self.steady = 0;
        } else {
            self.steady = self.steady.saturating_add(1);
        }
        if (self.px.is_none() || self.steady >= 2)
            && let Some(px) = monitor_pixels(ctx)
        {
            self.px = Some(px);
        }
        self.px
    }

    /// The last good reading.
    pub fn pixels(&self) -> Option<Vec2> {
        self.px
    }
}

/// The largest pixels-per-point that leaves [`MIN_SCREEN`] points on a screen of `monitor_px`
/// pixels. Never below the display's own scale `native` (Auto must always work) or 1.0.
pub fn max_pixels_per_point(monitor_px: Vec2, native: f32) -> f32 {
    let fit = (monitor_px.x / MIN_SCREEN.x).min(monitor_px.y / MIN_SCREEN.y);
    let native = if native.is_finite() && native > 0.0 { native } else { 1.0 };
    if fit.is_finite() { fit.max(native).max(1.0) } else { f32::MAX }
}

/// `zoom` (egui's zoom factor, on top of the display scale `native`) made small enough to leave
/// [`MIN_SCREEN`] on the screen; unchanged when the screen is unknown. Never below 1.0 (the
/// display's own scale) when `zoom` was at least that.
pub fn clamp_zoom(zoom: f32, native: f32, monitor_px: Option<Vec2>) -> f32 {
    let Some(px) = monitor_px else { return zoom };
    let native = if native.is_finite() && native > 0.0 { native } else { 1.0 };
    let max_zoom = (max_pixels_per_point(px, native) / native).max(1.0);
    if zoom.is_finite() { zoom.min(max_zoom) } else { 1.0 }
}

/// Whether `zoom` is drawn as asked on this screen (an Options list greys out the sizes that
/// aren't).
pub fn fits(zoom: f32, native: f32, monitor_px: Option<Vec2>) -> bool {
    clamp_zoom(zoom, native, monitor_px) >= zoom - 0.001
}

/// Ctrl+Alt+0 (⌘⌥0 on the Mac) was pressed this frame: the key is taken out of the input so
/// nothing else acts on it. The number row's 0 and the keypad's both count, and the key's place
/// is read as well, so a Thai keyboard layout (where that key types จ) works too.
pub fn reset_shortcut_pressed(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| {
        let before = i.events.len();
        i.events.retain(|e| !is_reset_key(e));
        i.events.len() != before
    })
}

fn is_reset_key(e: &egui::Event) -> bool {
    match e {
        egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
            modifiers.command && modifiers.alt && !modifiers.shift && (*key == egui::Key::Num0 || *physical_key == Some(egui::Key::Num0))
        }
        _ => false,
    }
}

/// The words of the confirmation, in the app's language. `body` may hold `{seconds}`.
pub struct Texts<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub keep: &'a str,
    pub revert: &'a str,
    pub hint: &'a str,
    /// The app's own colour, for the Keep button (white text on it).
    pub accent: egui::Color32,
}

/// What the user did with the confirmation this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Keep,
    /// Revert, Escape, a click outside, or the time ran out.
    Revert,
}

/// Draw the "Keep this interface size?" box over everything while `pending` waits; `None` while
/// the user hasn't answered. It is small and centred so it fits even at the largest size, and it
/// asks for a repaint every quarter second so the countdown and the time-out happen untouched.
/// Call it before the rest of the frame is drawn, so Escape reaches only this box.
pub fn confirm<T: Copy>(ctx: &egui::Context, pending: &Pending<T>, texts: &Texts<'_>) -> Option<Answer> {
    let now = ctx.input(|i| i.time);
    // Escape is taken here, so it only goes back (call this before the rest of the frame).
    if now >= pending.deadline || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        return Some(Answer::Revert);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
    let seconds = pending.seconds_left(now).to_string();
    let body = texts.body.replace("{seconds}", &seconds);
    let mut answer = None;
    // The box sits in the middle of the window, at its size from the last frame (egui's modal
    // area spans the whole window because of its backdrop, so it is placed here).
    let id = egui::Id::NULL.with("krub_ui_size_confirm");
    let screen = ctx.content_rect();
    let last: Vec2 = ctx.data(|d| d.get_temp(id.with("size"))).unwrap_or(vec2(420.0, 170.0));
    let at = egui::Rect::from_center_size(screen.center(), last.min(screen.size()));
    let modal = egui::Modal::new(id).frame(egui::Frame::NONE).show(ctx, |ui| {
        let inner = ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
            crate::dialog::window_frame(ui.style()).show(ui, |ui| {
                crate::dialog::rim(ui, |ui| {
                    crate::dialog::field_style(ui.style_mut());
                    ui.set_width(380.0);
                    ui.label(egui::RichText::new(texts.title).strong().size(18.0));
                    ui.add_space(6.0);
                    let (font, ink) = (crate::word_wrap::body(ui, 15.0), ui.visuals().text_color());
                    crate::word_wrap::label(ui, &body, font, ink);
                    ui.add_space(2.0);
                    let (font, ink) = (crate::word_wrap::body(ui, 12.5), ui.visuals().weak_text_color());
                    crate::word_wrap::label(ui, texts.hint, font, ink);
                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(egui::RichText::new(texts.revert).size(14.0)).clicked() {
                            answer = Some(Answer::Revert);
                        }
                        let fill = texts.accent;
                        let keep = egui::Button::new(egui::RichText::new(texts.keep).size(14.0).strong().color(egui::Color32::WHITE)).fill(fill);
                        if ui.add(keep).clicked() {
                            answer = Some(Answer::Keep);
                        }
                    });
                })
            })
        });
        let size = inner.response.rect.size();
        if (size - last).length() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(id.with("size"), size));
            ui.ctx().request_repaint();
        }
    });
    if answer.is_none() && modal.backdrop_response.clicked() {
        answer = Some(Answer::Revert);
    }
    answer
}

/// Which part of a File menu's side column [`nav_column`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavPart {
    /// The pages, from the top.
    Top,
    /// The entries kept at the column's foot (About and the like), drawn top-down.
    Bottom,
}

/// A File menu's side column that scrolls when the window is shorter than it: `draw` is called
/// for the [`NavPart::Top`] entries, then for the [`NavPart::Bottom`] ones, which are pushed to the
/// column's foot while everything fits and follow the top inside the scrolling column when it
/// doesn't (at a large interface size the foot used to cover Options).
pub fn nav_column(ui: &mut Ui, id_salt: &str, mut draw: impl FnMut(&mut Ui, NavPart)) {
    let avail = ui.available_height();
    let height_id = egui::Id::NULL.with(("krub_nav_bottom_h", id_salt));
    let last_bottom: f32 = ui.data(|d| d.get_temp(height_id)).unwrap_or(0.0);
    egui::ScrollArea::vertical()
        .id_salt(("krub_nav_column", id_salt))
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            let start = ui.cursor().min.y;
            draw(ui, NavPart::Top);
            let used = ui.cursor().min.y - start;
            ui.add_space((avail - used - last_bottom).max(8.0));
            let b0 = ui.cursor().min.y;
            draw(ui, NavPart::Bottom);
            let h = ui.cursor().min.y - b0;
            if (h - last_bottom).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(height_id, h));
                ui.ctx().request_repaint();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_2560_by_1440_screen_allows_225_percent() {
        let px = vec2(2560.0, 1440.0);
        assert!((max_pixels_per_point(px, 1.0) - 2.25).abs() < 1e-4);
        assert!((clamp_zoom(3.0, 1.0, Some(px)) - 2.25).abs() < 1e-4);
        assert!(fits(2.0, 1.0, Some(px)));
        assert!(!fits(2.5, 1.0, Some(px)));
    }

    #[test]
    fn the_display_scale_itself_is_never_clamped() {
        // A 1366×768 laptop at 125 %: Auto (zoom 1.0) stays, a bigger choice does not.
        let px = vec2(1366.0, 768.0);
        assert_eq!(clamp_zoom(1.0, 1.25, Some(px)), 1.0);
        assert_eq!(clamp_zoom(1.5, 1.25, Some(px)), 1.0);
        // A 2× Mac screen keeps its own scale too.
        assert_eq!(clamp_zoom(1.0, 2.0, Some(vec2(2560.0, 1600.0))), 1.0);
    }

    #[test]
    fn an_unknown_screen_changes_nothing() {
        assert_eq!(clamp_zoom(3.0, 1.0, None), 3.0);
        assert_eq!(clamp_zoom(f32::NAN, 1.0, Some(vec2(100.0, 100.0))), 1.0);
        assert!(max_pixels_per_point(vec2(0.0, 0.0), f32::NAN) >= 1.0);
    }

    #[test]
    fn a_trial_keeps_the_size_to_go_back_to() {
        let first = Pending::start(None, 100u16, 10.0);
        assert_eq!(first.deadline, 25.0);
        assert_eq!(first.seconds_left(10.2), 15);
        assert_eq!(first.seconds_left(30.0), 0);
        let second = Pending::start(Some(first), 150u16, 12.0);
        assert_eq!(second.previous, 100);
        assert_eq!(second.deadline, 27.0);
    }

    fn key(key: egui::Key, physical: Option<egui::Key>, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: physical, pressed: true, repeat: false, modifiers }
    }

    #[test]
    fn ctrl_alt_0_is_the_reset_key_and_is_taken_out() {
        let ctrl_alt = egui::Modifiers { alt: true, ctrl: true, command: true, ..Default::default() };
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        assert!(is_reset_key(&key(egui::Key::Num0, None, ctrl_alt)));
        // A Thai layout: the logical key is not 0, the place is.
        assert!(is_reset_key(&key(egui::Key::J, Some(egui::Key::Num0), ctrl_alt)));
        assert!(!is_reset_key(&key(egui::Key::Num0, None, ctrl)));
        assert!(!is_reset_key(&key(egui::Key::Num0, None, egui::Modifiers { shift: true, ..ctrl_alt })));

        let ctx = egui::Context::default();
        let input = egui::RawInput { events: vec![key(egui::Key::Num0, None, ctrl_alt)], ..Default::default() };
        let mut seen = false;
        let mut output = ctx.run_ui(input, |ui| {
            seen = reset_shortcut_pressed(ui.ctx());
            assert!(!ui.input(|i| i.key_pressed(egui::Key::Num0)));
        });
        output.textures_delta.clear();
        assert!(seen);
    }
}
