use super::clock::{monotonic_secs, now_ms};
use super::ime_hooks::ime_in_ui_pass_key;
use super::services::{InboxEvent, Services};
use super::state::{FilePlace, FilePurpose, ImeDescriptorKey, ImeDestination, ImeTerminalStamp, LocatedPlace, RECENT_MAX, UiState, ViewMode};
#[cfg(not(target_arch = "wasm32"))]
use super::updates_ui;
use super::{
    AnimPreview, ControlRequest, FileTarget, HashMap, ImeCancelled, ImeComposition, ImeResetPhase, ImeTerminalPending, InputTarget, Mods,
    PendingFile, Perf, Receiver, Session, SlideApp, Target, UI_COMMANDS, UiRequest, Value, backstage, canvas, capture, dialogs, doc_window,
    eyedropper, json, media, menus, notes, panes, preview, qat, ribbon, selpane, show, sorter, status, textures, theme, thumbs, toast, uifonts,
};

mod clipboard;
mod commands;
mod control;
pub(crate) mod files;
mod frame;
mod ime;
mod input;
mod keys;
mod playback;

#[cfg(test)]
pub(crate) use clipboard::{OBJECTS_MARKER, system_clipboard_text};
#[cfg(test)]
pub(crate) use files::web_image_files;
pub use keys::key_name;

/// How long a transient status message stays visible.
const STATUS_LINGER_MS: f64 = 6000.0;

impl SlideApp {
    /// Opens the side panel with its side panes (Text first), as the apps start (owner,
    /// 2026-12-06: the main panel open by default). The test harness starts without it.
    pub fn open_default_pane(&mut self) {
        self.open_side_panel = true;
    }

    /// Remove temporary PDFs created for printing.
    pub fn cleanup_print_previews(&mut self) {
        self.print_previews.cleanup();
    }

    /// Build application UI state, taking ownership of audio output and initialising media, dialogs,
    /// synthetic input, and timing fields.
    pub fn new(session: Session, mut services: Services) -> Self {
        let audio_out = services.audio_out.take();
        SlideApp {
            open_side_panel: false,
            last_fill: serde_json::json!("accent1"),
            last_outline: serde_json::json!("tx1"),
            table_pen: serde_json::json!({"width": 1.0}),
            pen_whole_table: false,
            session,
            services,
            ui: UiState::default(),
            size_trial: None,
            screen: krub_icons::ui_size::Screen::default(),
            textures: textures::Textures::default(),
            control_rx: None,
            squiggles: Default::default(),
            dialog: None,
            find_hits: Default::default(),
            thesaurus_query: String::new(),
            show: None,
            anim_preview: None,
            reuse_target: None,
            media: media::MediaHost::new(audio_out),
            status: None,
            opening: None,
            toast: None,
            fonts_noted: Default::default(),
            perf: Perf { frame_ms: 0.0, render_ms: 0.0, fps: 0.0 },
            synthetic: vec![],
            synthetic_pending: false,
            synthetic_next: vec![],
            synthetic_next_target: None,
            synthetic_injected: vec![],
            synthetic_injected_at: None,
            synthetic_generation: 0,
            synthetic_target: None,
            synthetic_focus: None,
            synthetic_injected_time: None,
            ribbon_scroll: HashMap::new(),
            show_instance: 0,
            #[cfg(not(target_arch = "wasm32"))]
            opening_generation: 0,
            canvas_rect: None,
            canvas_view: None,
            glass: krub_glass::Glass::default(),
            sides: krub_glass::Sides::default(),
            notes_room: 0.0,
            make_room: krub_glass::MakeRoom::default(),
            left_gave_way: false,
            outline_hidden: false,
            system_animations: None,
            applied_animations: true,
            eyedropper: None,
            canvas_scale: 1.0,
            slide_rect: None,
            canvas_region: None,
            palette: None,
            tab_keys: Default::default(),
            keytip_tabs: Vec::new(),
            integrated_titlebar: false,
            open_gallery: None,
            backstage: None,
            file: Default::default(),
            pending_urls: vec![],
            print_previews: files::PrintPreviews::default(),
            #[cfg(not(target_arch = "wasm32"))]
            updates_rt: updates_ui::Runtime::default(),
            pending_copy: None,
            capture: capture::Capture::default(),
            styled: false,
            fonts_lang: None,
            fonts_epoch: 0,
            restyle: true,
            fonts_ready: false,
            last_time: 0.0,
            last_recovery: 0.0,
            last_autosave: 0.0,
            quit_confirmed: false,
            notes_buf: (0, usize::MAX, notes::Draft::default()),
            ui_fonts: uifonts::UiFonts::default(),
            thumb_drag: None,
            selpane: selpane::State::default(),
            align_to: None,
            format_for: Vec::new(),
            doc_window: None,
            sorter: sorter::State::default(),
            slides_focused: false,
            v_seen: false,
            recent_checked: HashMap::new(),
            twisting: false,
            next_file_id: 1,
            font_generation: deckcraft_fonts::FontDb::global().generation(),
            pending_files: Vec::new(),
            host_start: None,
            blank_start: None,
            ime_tracker: egui::ime_context::ImeContextTracker::new(),
            ime_pending: None,
            ime_frame_viewport: None,
            ime_viewport: None,
            ime_composition: None,
            ime_terminal_pending: None,
            ime_cancelled: None,
            ime_generation: 0,
            ime_settles_seen: 0,
            ime_interrupt_pending: false,
            ime_reset: HashMap::new(),
        }
    }

    pub fn with_control(mut self, rx: Receiver<ControlRequest>) -> Self {
        self.control_rx = Some(rx);
        self
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        // A change a locked object refused also shows on the object (its badge and a note).
        if krub_icons::object_lock::is_lock_error(&msg) {
            krub_icons::object_lock::ask();
        }
        self.status = Some((msg, now_ms()));
    }

    /// After a save that didn't go through `file.save`: say which fonts it couldn't embed
    /// (File › Settings › Save › Embed fonts in the file), if any.
    pub fn report_unembedded_fonts(&mut self) {
        if let Some(report) = deckcraft_engine::embed_fonts::take_report() {
            self.set_status(report);
        }
    }

    /// Turn on the automatic check for a newer release at start-up (desktop shell only; tests and
    /// the web build never touch the network on their own).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn enable_update_checks(&mut self) {
        updates_ui::enable(self);
    }

    /// Start the helper of an update that is ready, so that it installs once the process has
    /// exited. The desktop shell calls it in `on_exit`, which ends the process on macOS before the
    /// app is dropped. Later calls do nothing.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_pending_update(&mut self) {
        updates_ui::start_pending_update(self);
    }

    /// A message that must be seen wherever the user is: a toast, which also shows over the start
    /// screen and the File tab, where there is no status bar.
    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some(toast::Toast { text: msg.into(), at: now_ms() });
    }

    /// The transient status message while it is fresh; clears it once stale. Both the status bar
    /// and the start screen draw it — the start screen has no status bar, and errors raised there
    /// (a missing recent file, a failed sample) used to vanish (issue #172).
    pub fn fresh_status(&mut self) -> Option<String> {
        let (msg, at) = self.status.clone()?;
        if now_ms() - at < STATUS_LINGER_MS {
            Some(msg)
        } else {
            self.status = None;
            None
        }
    }

    /// Return the current document count plus the active document uid, so callers can detect a
    /// replacement document rather than only an index change.
    pub(crate) fn docs_key(&self) -> (usize, Option<u64>) {
        // The document uid, not just its index: closing one presentation and opening another
        // must not look like the same document to the Backstage view or a queued input batch.
        (self.session.documents().len(), self.session.active().map(|d| d.uid))
    }

    /// Is the web start screen showing (nothing open, a host that keeps browser drafts)?
    pub fn web_start_screen(&self) -> bool {
        self.services.browser_recovery.is_some() && self.session.active().is_none()
    }

    /// Whether a page of File shows in its window.
    pub fn backstage_open(&self) -> bool {
        self.backstage.is_some()
    }

    /// Opens `page` of File in its window over the slide (`Home`: the File menu), keeping its state
    /// when it is already open.
    pub fn open_backstage(&mut self, page: backstage::Page) {
        let key = self.docs_key();
        self.file.opens(page == backstage::Page::Home);
        match &mut self.backstage {
            _ if page == backstage::Page::Home => {}
            Some(b) => b.go(page),
            None => self.backstage = Some(backstage::Backstage::new(page, key)),
        }
    }

    /// Opens the settings on the category `pane` (empty: every category).
    pub fn open_settings(&mut self, pane: &str) {
        self.open_backstage(backstage::Page::Options);
        if let Some(b) = self.backstage.as_mut() {
            b.options_pane = pane.to_string();
        }
    }

    /// Closes File's window, or its menu before it opens.
    pub fn close_backstage(&mut self) {
        self.backstage = None;
        self.file.closes();
    }

    /// Keeps File's window in step with the open presentations: it closes when one is opened,
    /// created or closed (the result shows).
    fn sync_backstage(&mut self) {
        self.keep_a_presentation();
        let key = self.docs_key();
        if self.backstage.as_ref().is_some_and(|b| b.docs != key) {
            self.close_backstage();
        }
    }

    /// Background work, run on every logic call (visible, hidden or `run_logic`).
    ///
    /// Only consumed queues and monotonic deadlines live here: control requests, asynchronous
    /// opening/inbox results, screenshot completions/deadlines, AutoRecover pacing and media
    /// clocks. UI events are handled in [`Self::ui`], where a forced hidden paint also arrives.
    pub fn logic(&mut self, ctx: &egui::Context) {
        if !Self::root_viewport_admitted(ctx) {
            log::debug!("ignoring SlideApp::logic for render-only viewport {:?}", ctx.viewport_id());
            return;
        }
        crate::i18n::set_current(crate::i18n::Lang::from_pref(&self.ui.language));
        self.tick_hidden_show(ctx, web_time::Instant::now());
        // `raw_input_hook` runs before `App::logic`. In a full pass egui has already built
        // `PointerState` and `keys_down` from every injected event, so retracting the events after
        // this pass would not stop the derived click or key from reaching the UI. Defer instead:
        // a control request, background-open result or inbox file that changes the document,
        // target or modal owner waits until the admitted batch has been consumed by the old
        // target's UI pass. A logic-only callback carries the RawInput into the next full pass
        // (no live `InputState` here), so that pass still drains normally and the next
        // `raw_input_hook` retracts a batch that went stale.
        if !self.synthetic_batch_is_live(ctx) {
            self.drain_control(ctx);
            self.poll_opening();
            #[cfg(not(target_arch = "wasm32"))]
            updates_ui::tick(self, ctx);
            // Inbox results are host file bytes and do not need fonts or a painted frame. A
            // window that starts hidden must still apply a file picked before its first UI pass.
            self.drain_inbox();
        }
        self.drain_screenshots();
        // `raw_input_hook` ran before this logic pass. This is normally a no-op now that
        // target-changing work is deferred for a live batch; it still covers a target change
        // made by other logic, and keeps a logic-only batch pending for the next hook.
        self.retract_synthetic_after_logic(ctx);
        // Queued/settling screenshots force the bounded hidden paints they need; issued ones
        // rely on the screenshot command and the completion callback, with only a deadline wake.
        self.capture.request_paint_if_needed(ctx, web_time::Instant::now());
        if !self.synthetic.is_empty() || !self.synthetic_next.is_empty() || self.synthetic_pending {
            ctx.request_repaint();
        }
        // Closing the window with unsaved changes asks first.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit_confirmed && self.session.documents().iter().any(|d| d.is_dirty()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show = None;
            if self.dialog.as_ref().is_none_or(|d| d.id != "quit") {
                self.dialog = Some(dialogs::Dialog::new("quit"));
            }
        }
        self.autosave_if_due(ctx);
        self.tick_media_clock(ctx);
        self.note_settled_composition(ctx);
        // In a full run_ui pass the UI callback after this logic half still owns the pass's final
        // IME descriptor. Only a standalone run_logic callback proves that no custom editor was
        // painted for this tick. Do not infer this from cumulative frame counters or stale
        // geometry.
        if !self.ime_in_ui_pass(ctx) {
            self.finalize_ime_logic(ctx);
        }
    }

    /// Lay out the whole window.
    ///
    /// Every return route, including fonts/layout discards, show mode, modal/Backstage and the
    /// no-document paths, reaches the same outer reset observation and finalizer below. No early
    /// route may publish or inspect IME output on its own.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.ui_frame(ui);
        // Last, once every widget has asked for its cursor: the chosen arrow, if any.
        crate::pointer::paint(ui.ctx(), self.ui.pointer);
    }

    /// Fonts were added since the slides were last drawn: draw them again with the new faces.
    fn watch_fonts(&mut self) {
        let generation = deckcraft_fonts::FontDb::global().generation();
        if generation != self.font_generation {
            self.font_generation = generation;
            self.textures.invalidate();
        }
    }

    fn ui_frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !Self::root_viewport_admitted(&ctx) {
            log::debug!("ignoring SlideApp::ui for render-only viewport {:?}", ctx.viewport_id());
            return;
        }
        // Fonts pinned or unpinned in a font list last frame, and the list for this frame's.
        krub_icons::fonts::sync(&ctx, &mut self.ui.pinned_fonts);
        self.watch_fonts();
        // Before the frame, so its Escape goes back instead of closing File as well.
        self.size_trial_box(&ctx);
        self.ui_inner(ui);
        // The last writer (all panels, dialogs, the custom producer and deferred child windows)
        // has run. Observe the actual custom descriptor for this pass, then reconcile the reset
        // lifetime against the actual committed output. This also runs for discarded passes.
        self.ime_frame_viewport = Some(ctx.viewport_id());
        let custom = self.observe_ime(&ctx);
        self.finalize_ime_reset(&ctx, custom);
    }

    /// Run the admitted root UI pass, including setup gating, panels, canvas, dialogs, overlays, and
    /// show mode.
    fn ui_inner(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.ime_frame_viewport = Some(ctx.viewport_id());
        self.ime_pending = None;
        if !self.ui_setup(&ctx) {
            // This pass is discarded for the new fonts. The input events were already consumed
            // by egui, so keep them queued for the next frame instead of silently losing them.
            self.requeue_injected_synthetic();
            return;
        }
        let t0 = now_ms();
        let t = theme::Tokens::get(&ctx);
        self.note_ui_text(&ctx);
        self.media.sync_video_textures(&ctx);
        canvas::trackpad_twist(self, &ctx);
        eyedropper::tick(self, &ctx);
        self.opening_keys(&ctx);
        if self.show.is_some() {
            self.anim_preview = None;
            show::ui(self, ui);
            doc_window::show(self, &ctx);
            self.perf.frame_ms = now_ms() - t0;
            self.ui_end(&ctx);
            return;
        }
        self.sync_backstage();
        backstage::begin(self, &ctx);
        self.keyboard(&ctx);
        self.sync_backstage();
        let floating_ribbon = ribbon::floating_top_inset(self) > 0.0;
        self.glass.begin(&ctx, self.ui.glass_opacity);
        self.sides = krub_glass::Sides::default();
        self.notes_room = 0.0;
        if self.session.active().is_some() {
            if !floating_ribbon {
                ribbon::show(self, ui);
            }
            // Accent colours (style A, owner 2026-11-25), as in KhianKrub: the status bar, the
            // side panels, the slide sorter and the dialogs. Disabled icons stay grey.
            krub_icons::tabler_colour::with_colour(&ctx, !t.flat_icons, || status::status_bar(self, ui));
        }
        let now = ui.input(|i| i.time);
        if self.tick_anim_preview(now) {
            ctx.request_repaint();
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
            if self.session.active().is_none() {
                // The web start screen has a top bar of its own; there is no window title yet.
                if self.web_start_screen() {
                    backstage::web_home(self, ui);
                }
                return;
            }
            match self.ui.view {
                ViewMode::Sorter => krub_icons::tabler_colour::with_colour(&ctx, !t.flat_icons, || sorter::show(self, ui)),
                ViewMode::NotesPage => sorter::notes_page(self, ui),
                ViewMode::Outline | ViewMode::Normal | ViewMode::Reading => {
                    // The right-hand dock: the task pane and the panes that follow the selection.
                    krub_icons::tabler_colour::with_colour(&ctx, !t.flat_icons, || panes::show(self, ui));
                    let right_shown = panes::active_pane(&ctx).is_some();
                    crate::floating::make_room(self, &ctx, right_shown);
                    if self.ui.view == ViewMode::Outline {
                        sorter::outline_pane(self, ui);
                    } else {
                        thumbs::show(self, ui);
                    }
                    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.canvas)).show(ui, |ui| {
                        if self.ui.notes {
                            status::notes_pane(self, ui);
                        }
                        canvas::show(self, ui);
                    });
                }
            }
        });
        if floating_ribbon {
            ribbon::show_floating(self, &ctx);
        }
        backstage::show(self, &ctx);
        crate::floating::keep_windows_above(&ctx, self.dialog.is_some());
        toast::note_missing_fonts(self);
        toast::show(self, &ctx);
        krub_icons::tabler_colour::with_colour(&ctx, !t.flat_icons, || dialogs::show(self, &ctx));
        #[cfg(not(target_arch = "wasm32"))]
        updates_ui::show(self, &ctx);
        menus::palette(self, &ctx);
        self.opening_ui(&ctx);
        // After every window of glass.
        self.glass.finish(&ctx, ui.layer_id(), t.canvas);
        for url in std::mem::take(&mut self.pending_urls) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        if let Some(t) = self.pending_copy.take() {
            ctx.copy_text(t);
        }
        self.drain_requests();
        doc_window::show(self, &ctx);
        self.perf.frame_ms = now_ms() - t0;
        self.ui_end(&ctx);
    }

    pub fn open_url(&mut self, url: &str) {
        self.pending_urls.push(url.to_string());
    }
}
