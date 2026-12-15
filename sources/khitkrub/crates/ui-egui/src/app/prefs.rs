#[cfg(not(target_arch = "wasm32"))]
use super::updates_ui;
use super::{SheetApp, desktop_theme};

impl SheetApp {
    /// Runs a command and shows its error in a message box (for menu/ribbon clicks).
    /// Follow the desktop's light/dark choice while the app runs (Linux; the desktop app calls
    /// this once — tests and embedders don't start the watcher thread).
    pub fn watch_desktop_theme(&mut self) {
        self.desktop_theme = desktop_theme::DesktopTheme::start();
    }

    /// Follows the desktop/system theme preference and records the effective theme.
    pub(super) fn sync_theme_preference(&mut self, ctx: &egui::Context) {
        let preference = match (
            self.ui.system_theme,
            ctx.system_theme().or_else(|| self.desktop_dark.map(|d| if d { egui::Theme::Dark } else { egui::Theme::Light })),
        ) {
            (true, Some(egui::Theme::Dark)) => egui::ThemePreference::Dark,
            (true, Some(egui::Theme::Light)) => egui::ThemePreference::Light,
            _ => self.ui.theme_preference(),
        };
        if ctx.options(|o| o.theme_preference) != preference {
            ctx.set_theme(preference);
            ctx.request_repaint();
        }
        self.effective_dark = ctx.theme() == egui::Theme::Dark;
    }

    /// Keeps egui's own keyboard zoom and quit shortcuts off and applies GridCraft's zoom factor.
    pub(super) fn sync_input_options(&mut self, ctx: &egui::Context) {
        // Interface size: the preference owns the zoom factor, so egui's own Ctrl/Cmd +/-/0 zoom
        // keys stay off (they would also swallow GridCraft's shortcuts).
        if ctx.options(|o| o.zoom_with_keyboard) {
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
        }
        // egui closes the window on Ctrl+Q (and with Shift or Alt held too) without asking to save
        // (#1443). Excel for Windows has no such key (Ctrl+Q is Quick Analysis). With a native
        // window per workbook egui's Cmd+Q would close only the window it was typed in: the menu
        // bar's Quit item has the key instead (it asks about unsaved workbooks first).
        if (ctx.os() != egui::os::OperatingSystem::Mac || self.native_windows) && ctx.options(|o| !o.quit_shortcuts.is_empty()) {
            ctx.options_mut(|o| o.quit_shortcuts.clear());
        }
        // SIZEGUARD.1 (owner, 2026-12-08): Ctrl+Alt+0 (⌘⌥0) puts the size back to Auto from
        // anywhere (Ctrl+0 hides columns), and a chosen size is never so large that the window
        // loses its room on the screen. The screen is read before the zoom changes.
        let monitor = self.screen.update(ctx);
        self.frame_time = ctx.input(|i| i.time);
        if krub_icons::ui_size::reset_shortcut_pressed(ctx) {
            self.ui.interface_scale = 100;
            self.size_trial = None;
        }
        let native = ctx.native_pixels_per_point().unwrap_or(1.0);
        let zoom = krub_icons::ui_size::clamp_zoom(self.ui.zoom_factor(), native, monitor);
        if (ctx.zoom_factor() - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
            ctx.request_repaint();
        }
    }

    /// "Keep this interface size?" over everything while a size picked in Options is on trial
    /// (SIZEGUARD.1): Keep ends the trial, anything else (Go back, Escape, 15 seconds) goes back.
    pub(super) fn size_trial_box(&mut self, ctx: &egui::Context) {
        let Some(trial) = self.size_trial else { return };
        // Picked the size it started from again: nothing to keep.
        if trial.previous == self.ui.interface_scale {
            self.size_trial = None;
            return;
        }
        let lang = self.ui.language;
        let texts = krub_icons::ui_size::Texts {
            title: lang.tr("Keep this interface size?"),
            body: lang.tr("The interface goes back to its previous size in {seconds} seconds."),
            keep: lang.tr("Keep this size"),
            revert: lang.tr("Go back"),
            hint: lang.tr("Ctrl+Alt+0 (Cmd+Option+0 on a Mac) puts the interface size back to Auto at any time."),
            accent: crate::theme::Tokens::get(ctx).band,
        };
        match krub_icons::ui_size::confirm(ctx, &trial, &texts) {
            Some(krub_icons::ui_size::Answer::Keep) => self.size_trial = None,
            Some(krub_icons::ui_size::Answer::Revert) => {
                self.ui.interface_scale = trial.previous;
                self.size_trial = None;
            }
            None => {}
        }
    }

    /// Look for a newer release once, in the background, as the desktop app starts (a no-op on the
    /// web). A found release opens the update prompt; nothing is shown when GridCraft is current.
    pub fn start_update_check(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        updates_ui::start(self, false);
    }

    /// Help ▸ Check for Updates…: look now, and say so when GridCraft is up to date or the check fails.
    pub fn check_for_updates(&mut self) {
        // KhitKrub's desktop updates come with KrubOffice, not from upstream GridCraft's releases.
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.message = Some(("KhitKrub".into(), "New versions of KhitKrub come with KrubOffice: see kruboffice.app".into()));
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.message = Some(("KhitKrub".into(), "The web version is always the latest release.".into()));
        }
    }

    /// Starts the install helper of an update that is ready, so it installs once the process has
    /// exited (a no-op on the web, and when no update is ready). Call it in `on_exit` when the
    /// process ends there, since the app is then never dropped.
    pub fn start_pending_update(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        updates_ui::start_pending_update(self);
    }
}
