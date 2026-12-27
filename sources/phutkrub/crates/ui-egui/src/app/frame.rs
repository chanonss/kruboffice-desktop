use super::{SlideApp, json, media, monotonic_secs, theme};
use crate::i18n;

impl SlideApp {
    /// "Keep this interface size?" over everything while a size picked in Options is on trial
    /// (SIZEGUARD.1): Keep ends the trial, anything else (Go back, Escape, 15 seconds) goes back.
    pub(crate) fn size_trial_box(&mut self, ctx: &egui::Context) {
        let Some(trial) = self.size_trial else { return };
        // Picked the size it started from again: nothing to keep.
        if (trial.previous - self.ui.ui_scale).abs() < 1e-3 {
            self.size_trial = None;
            return;
        }
        let texts = krub_icons::ui_size::Texts {
            title: crate::tl!("Keep this interface size?"),
            body: crate::tl!("The interface goes back to its previous size in {seconds} seconds."),
            keep: crate::tl!("Keep this size"),
            revert: crate::tl!("Go back"),
            hint: crate::tl!("Ctrl+Alt+0 (Cmd+Option+0 on a Mac) puts the interface size back to 100% at any time."),
            accent: theme::Tokens::get(ctx).band,
        };
        match krub_icons::ui_size::confirm(ctx, &trial, &texts) {
            Some(krub_icons::ui_size::Answer::Keep) => self.size_trial = None,
            Some(krub_icons::ui_size::Answer::Revert) => {
                self.ui.ui_scale = trial.previous;
                self.size_trial = None;
            }
            None => {}
        }
    }

    /// Style, fonts and zoom setup. Runs in a real UI pass, not from `run_logic`, because
    /// `set_fonts`/`set_visuals` only take effect for the pass that lays out the UI.
    pub(super) fn ui_setup(&mut self, ctx: &egui::Context) -> bool {
        // SIZEGUARD.1 (owner, 2026-12-08): Ctrl+Alt+0 (⌘⌥0) puts the size back to 100 % from
        // anywhere, and a chosen size is never so large that the window loses its room on the
        // screen. The screen is read before the zoom changes.
        let monitor = self.screen.update(ctx);
        if krub_icons::ui_size::reset_shortcut_pressed(ctx) {
            self.ui.ui_scale = 1.0;
            self.size_trial = None;
        }
        let native = ctx.native_pixels_per_point().unwrap_or(1.0);
        let scale = krub_icons::ui_size::clamp_zoom(self.ui.ui_scale.clamp(0.5, 3.0), native, monitor);
        if (ctx.zoom_factor() - scale).abs() > 1e-3 {
            ctx.set_zoom_factor(scale);
        }
        let lang = i18n::Lang::from_pref(&self.ui.language);
        i18n::set_current(lang);
        // Fonts are reinstalled when the language changes after the first install (a host that
        // marks the app styled itself keeps its fonts).
        if !self.styled || self.fonts_lang.is_some_and(|l| l != lang) || self.fonts_epoch != theme::system_ui_epoch() {
            theme::install_fonts_for(ctx, lang, &self.ui_fonts.faces);
            self.fonts_lang = Some(lang);
            self.fonts_epoch = theme::system_ui_epoch();
            self.styled = true;
            self.restyle = true;
            // Font definitions take effect at the next pass boundary. Do not paint a language
            // or symbol with the old font set while the new set is still pending.
            ctx.request_discard("install interface fonts before layout");
            return false;
        }
        self.fonts_lang.get_or_insert(lang);
        if self.restyle {
            theme::apply(ctx, &theme::Tokens::for_brightness(self.ui.brightness));
            self.restyle = false;
        }
        self.read_system_animations();
        let animate = self.ui.animations.enabled(self.system_animations);
        if self.applied_animations != animate {
            theme::apply_animations(ctx, animate);
            self.applied_animations = animate;
        }
        self.fonts_ready = true;
        true
    }

    /// Desktop AutoSave and AutoRecover on monotonic deadlines, even when nothing is painted.
    pub(super) fn autosave_if_due(&mut self, ctx: &egui::Context) {
        self.autosave_file_if_due(ctx);
        if self.session.recovery_dir.is_none() {
            return;
        }
        let every = (self.session.prefs.recovery_minutes * 60.0).max(10.0);
        let now = monotonic_secs();
        if now - self.last_recovery > every {
            self.last_recovery = now;
            if self.session.documents().iter().any(|d| d.is_dirty())
                && let Err(e) = self.session.execute("file.recovery.save", &json!({}))
            {
                self.set_status(crate::i18n::fmt(tl!("Couldn't save AutoRecover information: {e}"), &[("e", &e.to_string())]));
            }
        }
        if self.session.documents().iter().any(|d| d.is_dirty()) {
            let wait = (every - (monotonic_secs() - self.last_recovery)).clamp(0.5, every);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }

    /// Desktop AutoSave: save presentations that already have a writable file shortly after changes.
    fn autosave_file_if_due(&mut self, ctx: &egui::Context) {
        if cfg!(target_arch = "wasm32") || !self.ui.autosave || self.services.host_save.is_some() || self.drive_file_name().is_some() {
            return;
        }
        if self.show.is_some() {
            return;
        }
        let dirty_file = self.session.active().is_some_and(|d| {
            d.is_dirty()
                && d.path.as_deref().is_some_and(|p| {
                    let lower = p.to_ascii_lowercase();
                    lower.ends_with(".pptx") || lower.ends_with(".deckcraft") || lower.ends_with(".slidecraft")
                })
        });
        if !dirty_file {
            return;
        }
        const AUTOSAVE_SECS: f64 = 2.0;
        let now = monotonic_secs();
        if now - self.last_autosave > AUTOSAVE_SECS {
            self.last_autosave = now;
            if let Err(e) = self.session.execute("file.save", &json!({})) {
                log::warn!("AutoSave failed: {e}");
            }
        } else {
            let wait = (AUTOSAVE_SECS - (now - self.last_autosave)).clamp(0.25, AUTOSAVE_SECS);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }

    /// Issue due screenshots and finish pass-local UI bookkeeping. Call once at the end of a real
    /// pass after layout; the outer [`Self::ui`] wrapper observes IME output after this returns.
    pub(super) fn ui_end(&mut self, ctx: &egui::Context) {
        self.ime_frame_viewport = None;
        self.capture.observe_ui(ctx);
        if !ctx.will_discard() {
            let doc = self.session.active().map(|d| d.uid);
            self.capture.issue(ctx, doc, web_time::Instant::now());
        }
        if self.fonts_ready && !ctx.will_discard() {
            self.synthetic_pending = false;
            self.synthetic_injected.clear();
            self.synthetic_injected_at = None;
            self.synthetic_injected_time = None;
            self.synthetic_focus = None;
            if self.synthetic.is_empty() {
                self.synthetic_target = None;
            }
            self.promote_next_synthetic();
        }
        if self.fonts_ready && !ctx.will_discard() {
            let now = ctx.input(|i| i.time);
            let dt = now - self.last_time;
            if dt > 0.0 {
                self.perf.fps = self.perf.fps * 0.9 + (1.0 / dt).min(240.0) * 0.1;
            }
            self.last_time = now;
        }
    }

    /// Media clocks. Voices belong to the open presentation: closing the last one, or switching
    /// decks, stops them. The editor's media also stops when its slide is left. This runs from
    /// `logic` on every call so a minimized window keeps playing; texture upload stays in `ui`.
    pub(super) fn tick_media_clock(&mut self, ctx: &egui::Context) {
        let uid = self.session.active().map(|d| d.uid);
        self.media.set_document(uid);
        if !self.media.any_active() {
            self.session.media_status.clear();
            return;
        }
        if self.show.is_none()
            && let Some(d) = self.session.active()
        {
            let here: Vec<deckcraft_model::ShapeId> = if d.selection.target == deckcraft_engine::Target::Slides {
                media::slide_media(&d.doc, d.selection.slide).into_iter().map(|m| m.0).collect()
            } else {
                vec![]
            };
            let gone: Vec<_> =
                self.media.ids().into_iter().filter(|id| !here.contains(id) && self.media.owner(*id) == Some(media::Owner::Editor)).collect();
            for id in gone {
                self.media.stop(id);
            }
        }
        let playing = self.media.tick_clock(monotonic_secs(), &mut self.session);
        if playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(15));
        }
    }
}
