//! Preferences: the draft File's settings panel edits and the model that applies each change to the app.

use std::sync::{Arc, Mutex};

use craft::theme::color::{Rgba, Srgba};
use craft::theme::selection::MotionChoice;
use craft::theme::variant::Tone;
use craft::ui::contract::{Bind, Entry, Show as _};
use craft::ui::notices::{Notice, NoticeLayout};
use craft::ui::patterns::preferences::{
    GroupSpec, PageSpec, PrefValue, PreferencesLayout, PreferencesModel, PreferencesPage, PreferencesState, RowKind, RowSpec,
};
use craft::ui::runtime::env::Label;
use craft::ui::text::TextField;
use craft::window::policy::TitleBarPref;
use egui::Ui;
use krub_icons::file_panel::{self, Tile};
use krub_icons::file_windows::{Go, Look, View, Words};

use crate::PdfCraftApp;
use crate::canvas::{Fit, PageDisplay, ViewDefaults};
use crate::chrome::file::{CONTEXT, Page, paint_icon};
use crate::i18n::{self, Lang};
use crate::scroll_speed::ScrollSpeed;
use crate::state::Mode;
use crate::ui_scale;
use crate::units::Unit;

/// What the open settings keep between passes; `PdfCraftApp::preferences` holds it while they show.
pub struct PreferencesSession {
    state: PreferencesState,
    draft: PrefsDraft,
    /// The colours the picker answered, waiting for `Prefs::take_answers` to write them into the draft.
    answers: Answers,
    /// The AI Integrations page, where the window lets agents in.
    #[cfg(not(target_arch = "wasm32"))]
    agents: Option<AgentsPart>,
}

/// Preferences › AI Integrations: the agent settings, saved apart from the preferences where
/// `pdfcraft-cli mcp` reads them ([`crate::agents`]), and the link's state the page shows.
#[cfg(not(target_arch = "wasm32"))]
struct AgentsPart {
    /// The settings as the page edits them, under [`crate::agents::PAGE`].
    draft: craft::ui::patterns::preferences::SettingsDraft,
    /// The settings last saved.
    saved: craft::automation::agents::AgentSettings,
    status: craft::automation::agents::AgentLinkStatus,
    mcp_flag: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl AgentsPart {
    fn new((saved, status, mcp_flag): (craft::automation::agents::AgentSettings, craft::automation::agents::AgentLinkStatus, bool)) -> Self {
        let mut part = Self { draft: Default::default(), saved, status, mcp_flag };
        part.reset();
        part
    }

    /// The draft back to the settings last saved.
    fn reset(&mut self) {
        self.draft.set(crate::agents::PAGE, &self.saved);
    }

    /// The settings the draft holds.
    fn edited(&self) -> craft::automation::agents::AgentSettings {
        self.draft.get(crate::agents::PAGE).unwrap_or_else(|| self.saved.clone())
    }

    /// Follows the settings and the link as the window has them now.
    fn refresh(&mut self, app: &PdfCraftApp) {
        let Some((saved, status, mcp_flag)) = app.agents_page_state() else { return };
        if saved != self.saved {
            self.saved = saved;
            self.reset();
        }
        self.status = status;
        self.mcp_flag = mcp_flag;
    }

    /// The page: with the suite's `AI-MCP` flag, the framework's Agents page over the draft (the
    /// ArtCraft Launcher's switch decides; the page has none of its own); without it, a line that
    /// says so, as PdfCraft had no agent settings before the switch. Returns whether the draft changed.
    fn show(&mut self, ui: &mut Ui) -> bool {
        if !self.mcp_flag {
            craft::ui::display::Text::new(tl!(
                "Agents use PdfCraft without a window. The ArtCraft Launcher's Settings › AI agents switch lets them into the open window once the suite's AI-MCP flag is on."
            ))
            .shade(craft::ui::display::Shade::Muted)
            .show(ui);
            return false;
        }
        craft::automation::ui::agents::AgentsPage::new(crate::agents::PAGE, &mut self.draft, &self.status).mcp_flag(true).show(ui).changed
    }
}

/// Colour answers by row key, filled by the picker's `then` and drained in the settings' next pass.
type Answers = Arc<Mutex<Vec<(String, Srgba)>>>;

impl PreferencesSession {
    fn new(app: &PdfCraftApp) -> Self {
        Self {
            state: PreferencesState::default(),
            draft: PrefsDraft::from_app(app),
            answers: Answers::default(),
            #[cfg(not(target_arch = "wasm32"))]
            agents: app.agents_page_state().map(AgentsPart::new),
        }
    }
}

/// Every setting the window edits, copied from the app when the window opens and applied as it changes.
#[derive(Clone, PartialEq)]
struct PrefsDraft {
    language: String,
    ui_scale: Option<f32>,
    /// KaeKrub: Tools on the left and navigation on the right (`side_panels::panels_swapped`).
    swapped: bool,
    /// KaeKrub: which panels show at start (`side_panels::StartupPanels`).
    startup_panels: crate::side_panels::StartupPanels,
    animation: MotionChoice,
    /// KaeKrub: how solid the glass of the ribbon and the side panels is, 0 (clear) to 1.
    glass_opacity: f32,
    /// KaeKrub: light, dark, or as the system says; one theme for each.
    mode: craft::theme::ModeChoice,
    reopen_last_session: bool,
    restore_last_view: bool,
    reload_changed_files: bool,
    update_check_at_start: bool,
    show_secured_notice: bool,
    recent_limit: usize,
    system_title_bar: bool,
    show_page_edge_shadows: bool,
    /// KaeKrub: View ▸ Grid's spacing, in millimetres.
    grid_spacing_mm: u16,
    reading_colors: pdfcraft_render::ReadingColors,
    // The picker stays editable even when the custom palette currently equals a preset.
    custom_reading_colors: bool,
    default_mode: Mode,
    view_defaults: ViewDefaults,
    full_screen_fill: bool,
    full_screen_escape_exits: bool,
    show_form_field_reminder: bool,
    highlight_fields: bool,
    always_default_view: bool,
    text_links: bool,
    units: Unit,
    show_page_boxes: bool,
    scroll_speed: ScrollSpeed,
    invert_middle_drag: bool,
    author: String,
    hide_empty_highlight_hover: bool,
    flatten_fill_sign_on_save: bool,
    ask_to_lock_signatures: bool,
    date_format: String,
    date_language: Option<String>,
    javascript: bool,
}

impl PrefsDraft {
    fn from_app(app: &PdfCraftApp) -> Self {
        Self {
            language: app.language.clone(),
            ui_scale: app.ui_scale,
            swapped: crate::side_panels::panels_swapped(app),
            startup_panels: app.startup_panels,
            animation: app.animation_effects,
            glass_opacity: app.glass_opacity,
            mode: app.theme_preference,
            reopen_last_session: app.reopen_last_session,
            restore_last_view: app.restore_last_view,
            reload_changed_files: app.reload_changed_files,
            update_check_at_start: app.update_check_at_start,
            show_secured_notice: app.show_secured_notice,
            recent_limit: app.recent_limit,
            system_title_bar: app.title_bar_choice == TitleBarPref::System,
            show_page_edge_shadows: app.show_page_edge_shadows,
            grid_spacing_mm: app.grid_spacing_mm,
            reading_colors: app.reading_colors,
            custom_reading_colors: app.reading_colors.mode_name() == "custom",
            default_mode: app.default_mode,
            view_defaults: app.view_defaults,
            full_screen_fill: app.full_screen_fill,
            full_screen_escape_exits: app.full_screen_escape_exits,
            show_form_field_reminder: app.show_form_field_reminder,
            highlight_fields: app.highlight_fields,
            always_default_view: app.always_default_view,
            text_links: app.text_links,
            units: app.units,
            show_page_boxes: app.show_page_boxes,
            scroll_speed: app.scroll_speed,
            invert_middle_drag: app.invert_middle_drag,
            author: app.comment_prefs.author.clone(),
            hide_empty_highlight_hover: app.comment_prefs.hide_empty_highlight_hover,
            flatten_fill_sign_on_save: app.flatten_fill_sign_on_save,
            ask_to_lock_signatures: app.ask_to_lock_signatures,
            date_format: app.session.date_format().to_string(),
            date_language: app.session.date_language().map(str::to_string),
            javascript: app.session.javascript(),
        }
    }

    /// The draft a fresh install starts with: the values `PdfCraftApp::with_host` starts the app with, and the
    /// engine session's own for the date format, date language and JavaScript.
    // PLAN: the app's starting values are literals in `PdfCraftApp::with_host`, not a shared item; this list repeats them.
    fn defaults() -> Self {
        let engine = pdfcraft_engine::Session::new();
        let prefs = crate::comments::CommentPrefs::default();
        Self {
            language: i18n::AUTO.to_string(),
            ui_scale: None,
            swapped: false,
            startup_panels: crate::side_panels::StartupPanels::default(),
            animation: MotionChoice::System,
            glass_opacity: krub_glass::DEFAULT,
            mode: craft::theme::ModeChoice::System,
            reopen_last_session: false,
            restore_last_view: true,
            reload_changed_files: true,
            update_check_at_start: false, // KaeKrub: as the app's own default (no upstream update checks)
            show_secured_notice: true,
            recent_limit: crate::RECENT_FILES_DEFAULT,
            system_title_bar: false,
            show_page_edge_shadows: true,
            grid_spacing_mm: crate::GRID_SPACING_MM,
            reading_colors: Default::default(),
            custom_reading_colors: false,
            default_mode: Mode::AllTools,
            view_defaults: ViewDefaults::default(),
            full_screen_fill: true,
            full_screen_escape_exits: true,
            show_form_field_reminder: true,
            highlight_fields: true,
            always_default_view: false,
            text_links: true,
            units: Unit::default(),
            show_page_boxes: false,
            scroll_speed: ScrollSpeed::default(),
            invert_middle_drag: false,
            author: prefs.author,
            hide_empty_highlight_hover: prefs.hide_empty_highlight_hover,
            flatten_fill_sign_on_save: false,
            ask_to_lock_signatures: true,
            date_format: engine.date_format().to_string(),
            date_language: engine.date_language().map(str::to_string),
            javascript: engine.javascript(),
        }
    }
}

impl PdfCraftApp {
    /// Opens the settings on every category, or leaves them on what they show.
    pub fn open_preferences(&mut self) {
        self.open_file_page(Page::Settings);
        if self.preferences.is_none() {
            self.preferences = Some(PreferencesSession::new(self));
        }
    }

    /// Opens the settings on the page `page` (the id its `PageSpec` has); empty: every category.
    pub(crate) fn open_preferences_at(&mut self, page: &str) {
        self.open_preferences();
        self.file.windows.query.clear();
        if let Some(session) = self.preferences.as_mut() {
            session.state.selected = page.to_string();
        }
    }

    /// Reflect an external format update without replacing the draft's language.
    pub(crate) fn sync_open_date_format(&mut self) {
        if let Some(prefs) = self.preferences.as_mut() {
            prefs.draft.date_format = self.session.date_format().to_owned();
        }
    }

    /// Reflect an external language update without replacing a partially typed pattern.
    pub(crate) fn sync_open_date_language(&mut self) {
        if let Some(prefs) = self.preferences.as_mut() {
            prefs.draft.date_language = self.session.date_language().map(str::to_owned);
        }
    }

    /// Keep a control-channel page-box change in an open Preferences draft.
    pub(crate) fn sync_open_show_page_boxes(&mut self) {
        if let Some(prefs) = self.preferences.as_mut() {
            prefs.draft.show_page_boxes = self.show_page_boxes;
        }
    }

    /// Keeps an open Preferences or Options page on the theme the title bar or a command just chose, so its next change
    /// doesn't put the old one back.
    pub(crate) fn sync_open_theme(&mut self) {
        let mode = self.theme_preference;
        if let Some(prefs) = &mut self.preferences {
            prefs.draft.mode = mode;
        }
    }

    /// Keeps a swap of the side panels from outside Preferences in an open draft.
    pub(crate) fn sync_open_panels_swapped(&mut self) {
        let swapped = crate::side_panels::panels_swapped(self);
        if let Some(prefs) = self.preferences.as_mut() {
            prefs.draft.swapped = swapped;
        }
    }

    /// KaeKrub: the settings in File's floating panel (`chrome/file.rs`): a tile for each page, or one page, or what a
    /// search finds. A change applies at once.
    pub(crate) fn show_settings(&mut self, ctx: &egui::Context, look: &Look) {
        let Some(mut session) = self.preferences.take() else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(agents) = session.agents.as_mut() {
            agents.refresh(self);
        }
        let mut windows = std::mem::take(&mut self.file.windows);
        let answers = Arc::clone(&session.answers);
        #[cfg(not(target_arch = "wasm32"))]
        let PreferencesSession { state, draft, agents, .. } = &mut session;
        #[cfg(target_arch = "wasm32")]
        let PreferencesSession { state, draft, .. } = &mut session;
        let mut prefs = Prefs::new(self, draft, ctx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            prefs.agents = agents.as_mut();
        }
        let before = prefs.draft.clone();
        prefs.take_answers(&answers);
        let tiles: Vec<Tile> = prefs
            .pages()
            .iter()
            .map(|page| Tile { id: page.id.into(), icon: tile_icon(page.id).into(), label: page.title.into(), live: true })
            .collect();
        let title = match tiles.iter().find(|tile| tile.id == state.selected) {
            Some(tile) => tile.label.clone(),
            None => {
                state.selected.clear();
                tl!("Settings").to_owned()
            }
        };
        let words = Words {
            search: tl!("Search settings"),
            results: tl_ctx!(CONTEXT, "Search results"),
            buttons: [tl_ctx!(CONTEXT, "Close panel"), tl!("Back"), tl_ctx!(CONTEXT, "Forward"), tl_ctx!(CONTEXT, "All categories")],
        };
        let category = state.selected.clone();
        let mut pick_color = None;
        let went = windows.settings(ctx, look, &words, &category, &title, |ui, view| {
            match view {
                View::All => return file_panel::tiles(ui, &tiles, file_panel::COLUMNS, &paint_icon, &egui::FontId::proportional(12.5)),
                View::Search(text) => state.search = text.to_owned(),
                View::Category(_) => state.search.clear(),
            }
            pick_color = PreferencesPage::new(Bind::bound(state)).layout(PreferencesLayout::Bare).show(ui, &mut prefs).pick_color;
            None
        });
        // A refused draft (a date pattern part-way typed) stays as typed and is tried again at the next change.
        #[cfg(not(target_arch = "wasm32"))]
        let agents_edited = prefs.agents.as_deref().is_some_and(|agents| agents.edited() != agents.saved);
        #[cfg(target_arch = "wasm32")]
        let agents_edited = false;
        if *prefs.draft != before || agents_edited {
            let _ = prefs.apply();
        }
        match went {
            Some(Go::Category(id)) => state.selected = id,
            Some(Go::Close) => {
                self.file.windows = windows;
                self.close_file_page();
                return;
            }
            None => {}
        }
        if let Some(request) = pick_color {
            let key = request.key.clone();
            self.open_colour_picker(request, move |_, _, colour| {
                if let Ok(mut queue) = answers.lock() {
                    queue.push((key, colour));
                }
            });
        }
        self.file.windows = windows;
        self.preferences = Some(session);
    }
}

/// The icon of the page `id`'s tile, the shared one where every KrubOffice app has the category.
fn tile_icon(id: &str) -> &'static str {
    match id {
        "appearance" => krub_icons::options::icon("display"),
        "documents" => "printLayout",
        "comment" => "newComment",
        "fill" => "signature",
        "javascript" => krub_icons::options::icon("advanced"),
        #[cfg(not(target_arch = "wasm32"))]
        crate::agents::PAGE => "agent",
        id => krub_icons::options::icon(id),
    }
}

/// Strings the pages borrow, built once per pass from the app and the draft.
struct Texts {
    auto_scale: String,
    scale_ids: Vec<(String, String)>,
    date_samples: Vec<String>,
    date_follow: String,
    today: Result<String, String>,
    unwritable: String,
    date_help: String,
    date_custom_id: &'static str,
}

impl Texts {
    fn new(app: &PdfCraftApp, draft: &PrefsDraft, ctx: &egui::Context) -> Self {
        use pdfcraft_engine::dates::DATE_FORMATS;
        let native_pixels = ctx.native_pixels_per_point().unwrap_or(1.0);
        let system_text_scale = craft::ui::runtime::env::system_text_scale(ctx).unwrap_or(1.0);
        let auto_percent = ui_scale::percent(ui_scale::drawn(None, system_text_scale, native_pixels));
        let sample = |f: &str| format!("{}   {f}", app.date_text(Some(f)).unwrap_or_default());
        let interface = i18n::current().picker_name(|text| picker_text_is_drawable(ctx, text));
        let bad = app.date_text(None).map(|today| pdfcraft_engine::dates::unwritable(&today)).unwrap_or_default();
        let unwritable = if bad.is_empty() {
            String::new()
        } else {
            i18n::fmt(
                tl!(
                    "{chars} can't be written into the PDF yet: Fill & Sign text is Western European only. Pick a numeric format such as dd.mm.yyyy."
                ),
                &[("chars", &bad)],
            )
        };
        Self {
            auto_scale: i18n::fmt(tl!("Auto ({percent}%)"), &[("percent", &auto_percent.to_string())]),
            scale_ids: ui_scale::PRESETS.iter().map(|p| (p.to_string(), format!("{p}%"))).collect(),
            date_samples: DATE_FORMATS.iter().map(|f| sample(f)).collect(),
            date_follow: i18n::fmt(tl!("Same as interface ({language})"), &[("language", interface)]),
            today: app.date_text(Some(&draft.date_format)),
            unwritable,
            date_help: i18n::fmt(
                tl!(
                    "yyyy or yy year · m or mm month · mmm or mmmm month name · d or dd day · ddd or dddd weekday. H, h, M, s and t are time letters and can't be used on their own: put {escape} before a letter to show it as is."
                ),
                &[("escape", "\\")],
            ),
            date_custom_id: "custom",
        }
    }
}

/// The id a choice row reports for the "no value" option of the date language and the interface size.
const AUTO_ID: &str = "auto";
/// The date language option that follows the interface language.
const FOLLOW_ID: &str = "";

/// The app's side of the window: maps rows to the draft and the draft to the app.
struct Prefs<'a> {
    app: &'a mut PdfCraftApp,
    draft: &'a mut PrefsDraft,
    ctx: &'a egui::Context,
    texts: Texts,
    /// The AI Integrations page, when the window lets agents in.
    #[cfg(not(target_arch = "wasm32"))]
    agents: Option<&'a mut AgentsPart>,
}

impl<'a> Prefs<'a> {
    fn new(app: &'a mut PdfCraftApp, draft: &'a mut PrefsDraft, ctx: &'a egui::Context) -> Self {
        let texts = Texts::new(app, draft, ctx);
        Self {
            app,
            draft,
            ctx,
            texts,
            #[cfg(not(target_arch = "wasm32"))]
            agents: None,
        }
    }
}

type Table<'a, T> = Vec<(T, &'static str, &'a str)>;

/// KaeKrub: a page of titled groups (KAE.76), added with [`PageSpec::group`]; the library's plain page starts with an
/// untitled one.
fn grouped<'a>(id: &'a str, title: &'a str) -> PageSpec<'a> {
    let mut page = PageSpec::new(id, title, Vec::new());
    page.groups.clear();
    page
}

/// A choice row over `table` (value, id, label) with `current` chosen.
fn choice_row<'a, T: Copy + PartialEq>(key: &'a str, label: &'a str, current: T, table: &Table<'a, T>) -> RowSpec<'a> {
    let value = table.iter().find(|(v, ..)| *v == current).map_or("", |(_, id, _)| *id);
    RowSpec::new(key, label, RowKind::choice(value, table.iter().map(|(_, id, l)| Entry::new(*id, l.to_string())).collect()))
}

/// The value a choice row's `id` stands for.
fn lookup<T: Copy>(table: &Table<'_, T>, id: &str) -> Option<T> {
    table.iter().find(|(_, i, _)| *i == id).map(|(v, ..)| *v)
}

/// KaeKrub: which side navigation and Tools sit on.
fn sides_table<'a>() -> Table<'a, bool> {
    vec![(false, "navigation-left", tl!("Navigation left, Tools right")), (true, "tools-left", tl!("Tools left, Navigation right"))]
}

/// KaeKrub: which panels show when the app starts.
fn startup_table<'a>() -> Table<'a, crate::side_panels::StartupPanels> {
    use crate::side_panels::StartupPanels;
    vec![
        (StartupPanels::Both, "both", tl!("Navigation and Tools")),
        (StartupPanels::ToolsOnly, "tools", tl!("Tools only (default)")),
        (StartupPanels::NavigationOnly, "navigation", tl!("Navigation only")),
        (StartupPanels::None, "none", tl!("No panels")),
    ]
}

fn mode_choices<'a>() -> Table<'a, craft::theme::ModeChoice> {
    use craft::theme::ModeChoice;
    vec![
        (ModeChoice::System, "system", tl!("Use system setting")),
        (ModeChoice::Light, "light", tl!("Light")),
        (ModeChoice::Dark, "dark", tl!("Dark")),
    ]
}

fn animation_table<'a>() -> Table<'a, MotionChoice> {
    vec![
        (MotionChoice::System, "system", tl_ctx!("animation effects", "Use system setting")),
        (MotionChoice::Full, "on", tl_ctx!("animation effects", "On")),
        (MotionChoice::Off, "off", tl_ctx!("animation effects", "Off")),
    ]
}

fn mode_table<'a>() -> Table<'a, Mode> {
    vec![
        (Mode::AllTools, "all", tl!("All tools")),
        (Mode::Read, "read", tl!("Read")),
        (Mode::Edit, "edit", tl!("Edit")),
        (Mode::Convert, "convert", tl!("Convert")),
        (Mode::Sign, "sign", tl!("E-Sign")),
    ]
}

fn layout_table<'a>() -> Table<'a, PageDisplay> {
    vec![(PageDisplay::Single, "single", tl!("Single page")), (PageDisplay::TwoUp, "two-up", tl!("Two-page view"))]
}

fn fit_table<'a>() -> Table<'a, Fit> {
    vec![(Fit::Width, "width", tl!("Fit to width")), (Fit::Page, "page", tl!("Zoom to page level")), (Fit::None, "custom", tl!("Custom"))]
}

fn unit_table<'a>() -> Table<'a, Unit> {
    vec![
        (Unit::Inches, "in", Unit::Inches.label()),
        (Unit::Millimetres, "mm", Unit::Millimetres.label()),
        (Unit::Centimetres, "cm", Unit::Centimetres.label()),
        (Unit::Points, "pt", Unit::Points.label()),
    ]
}

fn speed_table<'a>() -> Table<'a, ScrollSpeed> {
    vec![
        (ScrollSpeed::Slow, "slow", tl_ctx!("scroll speed", ScrollSpeed::Slow.label())),
        (ScrollSpeed::Normal, "normal", tl_ctx!("scroll speed", ScrollSpeed::Normal.label())),
        (ScrollSpeed::Fast, "fast", tl_ctx!("scroll speed", ScrollSpeed::Fast.label())),
    ]
}

/// The reading-colour presets by the id `ReadingColors::mode_name` gives them.
fn reading_presets() -> [(&'static str, &'static str, pdfcraft_render::ReadingColors); 5] {
    [
        ("off", tl!("Off"), pdfcraft_render::ReadingColors::default()),
        ("black-on-white", tl!("Black on white"), pdfcraft_render::ReadingColors::BLACK_ON_WHITE),
        ("white-on-black", tl!("White on black"), pdfcraft_render::ReadingColors::WHITE_ON_BLACK),
        ("yellow-on-black", tl!("Yellow on black"), pdfcraft_render::ReadingColors::YELLOW_ON_BLACK),
        ("green-on-black", tl!("Green on black"), pdfcraft_render::ReadingColors::GREEN_ON_BLACK),
    ]
}

fn rgb(c: [u8; 3]) -> Rgba {
    Rgba([c[0], c[1], c[2], 255])
}

/// Whether the interface can draw a language picker's native name in both the body and semibold faces.
fn picker_text_is_drawable(ctx: &egui::Context, text: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (ctx, text);
        true
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        ctx.fonts_mut(|fonts| {
            fonts.has_glyphs(&egui::FontId::proportional(13.0), text)
                && fonts.has_glyphs(&egui::FontId::new(13.0, egui::FontFamily::Name("semibold".into())), text)
        })
    }
}

/// The name a date-language option shows: the language's own name when the fonts can draw it, else English.
fn date_language_picker_name(ctx: &egui::Context, l: &pdfcraft_engine::dates::DateLanguage) -> &'static str {
    if picker_text_is_drawable(ctx, l.name) { l.name } else { i18n::english_name_for_code(l.code) }
}

impl PreferencesModel for Prefs<'_> {
    fn pages(&self) -> Vec<PageSpec<'_>> {
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut pages = vec![
            self.general_page(),
            self.appearance_page(),
            self.language_page(),
            self.documents_page(),
            self.comment_page(),
            self.fill_sign_page(),
            self.accessibility_page(),
            self.javascript_page(),
        ];
        #[cfg(not(target_arch = "wasm32"))]
        if self.agents.is_some() {
            let keywords = "agents AI MCP ArtCraft Launcher control port folders";
            pages.push(PageSpec::custom(crate::agents::PAGE, tl!(crate::agents::PAGE_TITLE)).keywords(keywords).icon("tb-sparkles"));
        }
        pages
    }

    fn set(&mut self, key: &str, value: PrefValue) {
        let d = &mut *self.draft;
        match (key, value) {
            ("general.language", PrefValue::Choice(id)) => {
                d.language = id;
                // Previews the language; `cancel` installs the saved one again.
                i18n::set_current(Lang::from_pref(&d.language));
            }
            ("general.scale", PrefValue::Choice(id)) => d.ui_scale = id.parse::<u16>().ok().map(|p| f32::from(p) / 100.0),
            ("general.side_panels", PrefValue::Choice(id)) => d.swapped = lookup(&sides_table(), &id).unwrap_or(d.swapped),
            ("general.startup_panels", PrefValue::Choice(id)) => d.startup_panels = lookup(&startup_table(), &id).unwrap_or(d.startup_panels),
            ("general.theme", PrefValue::Choice(id)) => d.mode = lookup(&mode_choices(), &id).unwrap_or(d.mode),
            ("general.animation", PrefValue::Choice(id)) => d.animation = lookup(&animation_table(), &id).unwrap_or(d.animation),
            ("general.reopen", PrefValue::Bool(v)) => d.reopen_last_session = v,
            ("general.restore_view", PrefValue::Bool(v)) => d.restore_last_view = v,
            ("general.reload", PrefValue::Bool(v)) => d.reload_changed_files = v,
            ("general.updates", PrefValue::Bool(v)) => d.update_check_at_start = v,
            ("general.secured_notice", PrefValue::Bool(v)) => d.show_secured_notice = v,
            ("general.recent", PrefValue::Int(v)) => d.recent_limit = usize::try_from(v).unwrap_or(0).min(crate::RECENT_FILES_MAX),
            ("general.title_bar", PrefValue::Bool(v)) => d.system_title_bar = v,
            ("appearance.edge_shadows", PrefValue::Bool(v)) => d.show_page_edge_shadows = v,
            ("appearance.grid_spacing", PrefValue::Int(v)) => {
                d.grid_spacing_mm = u16::try_from(v.clamp(1, i64::from(crate::GRID_SPACING_MAX_MM))).unwrap_or(crate::GRID_SPACING_MM);
            }
            ("view.form_reminder", PrefValue::Bool(v)) => d.show_form_field_reminder = v,
            ("appearance.highlight_fields", PrefValue::Bool(v)) => d.highlight_fields = v,
            ("appearance.reading.mode", PrefValue::Choice(id)) => {
                if id == "custom" {
                    d.custom_reading_colors = true;
                    if d.reading_colors.params.is_none() {
                        d.reading_colors = pdfcraft_render::ReadingColors::BLACK_ON_WHITE;
                    }
                } else if let Some((.., colors)) = reading_presets().into_iter().find(|(name, ..)| *name == id) {
                    d.custom_reading_colors = false;
                    d.reading_colors = colors;
                }
            }
            ("appearance.reading.text", PrefValue::Color(c)) => {
                if let Some(p) = d.reading_colors.params.as_mut() {
                    p.text = [c.0[0], c.0[1], c.0[2]];
                }
            }
            ("appearance.reading.background", PrefValue::Color(c)) => {
                if let Some(p) = d.reading_colors.params.as_mut() {
                    p.background = [c.0[0], c.0[1], c.0[2]];
                }
            }
            ("appearance.reading.only_black", PrefValue::Bool(v)) => {
                if let Some(p) = d.reading_colors.params.as_mut() {
                    p.only_black = v;
                }
            }
            ("appearance.reading.line_art", PrefValue::Bool(v)) => {
                if let Some(p) = d.reading_colors.params.as_mut() {
                    p.line_art = v;
                }
            }
            ("view.mode", PrefValue::Choice(id)) => d.default_mode = lookup(&mode_table(), &id).unwrap_or(d.default_mode),
            ("view.layout", PrefValue::Choice(id)) => d.view_defaults.display = lookup(&layout_table(), &id).unwrap_or(d.view_defaults.display),
            ("view.continuous", PrefValue::Bool(v)) => d.view_defaults.continuous = v,
            ("view.gaps", PrefValue::Bool(v)) => d.view_defaults.page_gaps = v,
            ("view.full_screen_fill", PrefValue::Bool(v)) => d.full_screen_fill = v,
            ("view.full_screen_escape", PrefValue::Bool(v)) => d.full_screen_escape_exits = v,
            ("view.fit", PrefValue::Choice(id)) => d.view_defaults.fit = lookup(&fit_table(), &id).unwrap_or(d.view_defaults.fit),
            ("view.zoom", PrefValue::Int(v)) => {
                d.view_defaults.fit = Fit::None;
                d.view_defaults.zoom = v.clamp(8, 6400) as f64 / 100.0;
            }
            ("view.always", PrefValue::Bool(v)) => d.always_default_view = v,
            ("view.text_links", PrefValue::Bool(v)) => d.text_links = v,
            ("view.show_page_boxes", PrefValue::Bool(on)) => d.show_page_boxes = on,
            ("view.units", PrefValue::Choice(id)) => d.units = lookup(&unit_table(), &id).unwrap_or(d.units),
            ("view.scroll_speed", PrefValue::Choice(id)) => d.scroll_speed = lookup(&speed_table(), &id).unwrap_or(d.scroll_speed),
            ("view.invert_middle", PrefValue::Bool(v)) => d.invert_middle_drag = v,
            ("comment.author", PrefValue::Text(v)) => d.author = v.chars().take(crate::MAX_AUTHOR_CHARS).collect(),
            ("comment.hide_hover", PrefValue::Bool(v)) => d.hide_empty_highlight_hover = v,
            ("fill.flatten", PrefValue::Bool(v)) => d.flatten_fill_sign_on_save = v,
            ("fill.ask_lock", PrefValue::Bool(v)) => d.ask_to_lock_signatures = v,
            ("fill.date_preset", PrefValue::Choice(id)) => {
                if id != self.texts.date_custom_id {
                    d.date_format = id;
                }
            }
            ("fill.date_language", PrefValue::Choice(id)) => d.date_language = (id != FOLLOW_ID).then_some(id),
            ("javascript.enable", PrefValue::Bool(v)) => d.javascript = v,
            _ => {}
        }
    }

    fn custom_row(&mut self, ui: &mut Ui, key: &str) -> bool {
        if key == "general.glass" {
            let tokens = &craft::ui::runtime::env::Env::of(ui).tokens;
            let ink = crate::chrome::glass::token;
            return krub_glass::Setting {
                name: tl!("Transparency"),
                clear: tl_ctx!("KaeKrub ribbon", "Clear"),
                solid: tl_ctx!("KaeKrub ribbon", "Solid"),
                dim: ink(tokens.color.text.muted),
                accent: ink(tokens.color.accent.text),
            }
            .show(ui, &mut self.draft.glass_opacity)
            .changed();
        }
        if key != "fill.date_pattern" {
            return false;
        }
        let before = self.draft.date_format.clone();
        let mut text = self.draft.date_format.clone();
        TextField::new(tl!("Pattern"), Bind::bound(&mut text)).limit(pdfcraft_engine::dates::MAX_DATE_FORMAT_CHARS).show(ui);
        self.draft.date_format = text;
        match &self.texts.today {
            Ok(today) => {
                let line = i18n::fmt(tl!("Today: {date}"), &[("date", today)]);
                Notice::new(Tone::Info, Label::from(line)).layout(NoticeLayout::Inline).show(ui);
            }
            Err(e) => {
                Notice::new(Tone::Bad, Label::from(e.clone())).layout(NoticeLayout::Inline).show(ui);
            }
        }
        if !self.texts.unwritable.is_empty() {
            Notice::new(Tone::Warn, Label::from(self.texts.unwritable.clone())).layout(NoticeLayout::Inline).show(ui);
        }
        self.draft.date_format != before
    }

    fn custom_page(&mut self, ui: &mut Ui, page: &str) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if page == crate::agents::PAGE
            && let Some(agents) = self.agents.as_deref_mut()
        {
            return agents.show(ui);
        }
        false
    }

    fn reset_page(&mut self, page: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        if page == crate::agents::PAGE
            && let Some(agents) = self.agents.as_deref_mut()
        {
            agents.draft.set(crate::agents::PAGE, &craft::automation::agents::AgentSettings::default());
            return;
        }
        let fresh = PrefsDraft::defaults();
        let d = &mut *self.draft;
        match page {
            "general" => {
                d.author = fresh.author;
                d.startup_panels = fresh.startup_panels;
                d.reopen_last_session = fresh.reopen_last_session;
                d.restore_last_view = fresh.restore_last_view;
                d.reload_changed_files = fresh.reload_changed_files;
                d.update_check_at_start = fresh.update_check_at_start;
                d.show_secured_notice = fresh.show_secured_notice;
                d.recent_limit = fresh.recent_limit;
            }
            "language" => {
                d.language = fresh.language;
                i18n::set_current(Lang::from_pref(&d.language));
                d.units = fresh.units;
            }
            "accessibility" => d.animation = fresh.animation,
            "appearance" => {
                d.ui_scale = fresh.ui_scale;
                d.swapped = fresh.swapped;
                d.glass_opacity = fresh.glass_opacity;
                d.system_title_bar = fresh.system_title_bar;
                d.show_page_edge_shadows = fresh.show_page_edge_shadows;
                d.grid_spacing_mm = fresh.grid_spacing_mm;
                d.reading_colors = fresh.reading_colors;
                d.custom_reading_colors = fresh.custom_reading_colors;
                d.highlight_fields = fresh.highlight_fields;
            }
            "documents" => {
                d.default_mode = fresh.default_mode;
                d.view_defaults = fresh.view_defaults;
                d.full_screen_fill = fresh.full_screen_fill;
                d.full_screen_escape_exits = fresh.full_screen_escape_exits;
                d.always_default_view = fresh.always_default_view;
                d.show_form_field_reminder = fresh.show_form_field_reminder;
                d.text_links = fresh.text_links;
                d.show_page_boxes = fresh.show_page_boxes;
                d.scroll_speed = fresh.scroll_speed;
                d.invert_middle_drag = fresh.invert_middle_drag;
            }
            "comment" => d.hide_empty_highlight_hover = fresh.hide_empty_highlight_hover,
            "fill" => {
                d.flatten_fill_sign_on_save = fresh.flatten_fill_sign_on_save;
                d.ask_to_lock_signatures = fresh.ask_to_lock_signatures;
                d.date_format = fresh.date_format;
                d.date_language = fresh.date_language;
            }
            "javascript" => d.javascript = fresh.javascript,
            _ => {}
        }
    }
}

impl Prefs<'_> {
    /// Writes the colours the picker answered into the draft.
    fn take_answers(&mut self, answers: &Answers) {
        let answered = answers.lock().map(|mut queue| std::mem::take(&mut *queue)).unwrap_or_default();
        for (key, colour) in answered {
            self.set_color(&key, colour);
        }
    }

    /// Applies the draft to the app.
    fn apply(&mut self) -> Result<(), String> {
        // The agent settings first: an agent's input clicking through this page is refused, and
        // the page goes back to what is saved.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(agents) = self.agents.as_deref_mut() {
            let edited = agents.edited();
            if edited != agents.saved {
                if let Err(refused) = self.app.set_agent_settings(edited.clone()) {
                    agents.reset();
                    return Err(refused);
                }
                agents.saved = edited;
            }
        }
        let d = self.draft.clone();
        self.app.date_text(Some(&d.date_format))?;
        let old_defaults = self.app.view_defaults;
        let old_always = self.app.always_default_view;

        // The date settings can still be refused by the session; they go first so a failure leaves the app unchanged.
        self.app.session.set_date_format(&d.date_format).map_err(|_| tl!("The date pattern can't be used.").to_string())?;
        self.app.session.set_date_language(d.date_language.as_deref()).map_err(|_| tl!("The date language can't be used.").to_string())?;

        self.app.language = d.language;
        i18n::set_current(Lang::from_pref(&self.app.language));
        self.app.ui_scale = d.ui_scale;
        if crate::side_panels::panels_swapped(self.app) != d.swapped {
            crate::side_panels::set_panels_swapped(self.app, d.swapped)?;
        }
        self.app.startup_panels = d.startup_panels;
        self.app.animation_effects = d.animation;
        self.app.glass_opacity = d.glass_opacity;
        self.app.set_theme_preference(d.mode);
        self.app.reopen_last_session = d.reopen_last_session;
        self.app.restore_last_view = d.restore_last_view;
        self.app.reload_changed_files = d.reload_changed_files;
        self.app.update_check_at_start = d.update_check_at_start;
        self.app.show_secured_notice = d.show_secured_notice;
        self.app.recent_limit = d.recent_limit;
        self.app.recent.truncate(d.recent_limit);
        let title_bar = if d.system_title_bar { TitleBarPref::System } else { TitleBarPref::Integrated };
        if title_bar != self.app.title_bar_choice {
            self.app.title_bar_choice = title_bar;
            self.app.set_title_bar_choice(self.ctx, title_bar);
            self.app.applied_title_bar = Some(title_bar);
        }
        self.app.show_page_edge_shadows = d.show_page_edge_shadows;
        self.app.grid_spacing_mm = d.grid_spacing_mm;
        self.app.set_reading_colors(d.reading_colors);
        self.app.default_mode = d.default_mode;
        self.app.view_defaults = d.view_defaults;
        self.app.full_screen_fill = d.full_screen_fill;
        self.app.full_screen_escape_exits = d.full_screen_escape_exits;
        self.app.show_form_field_reminder = d.show_form_field_reminder;
        self.app.highlight_fields = d.highlight_fields;
        self.app.always_default_view = d.always_default_view;
        self.app.text_links = d.text_links;
        self.app.units = d.units;
        self.app.show_page_boxes = d.show_page_boxes;
        self.app.scroll_speed = d.scroll_speed;
        self.app.invert_middle_drag = d.invert_middle_drag;
        self.app.comment_prefs.author = d.author;
        self.app.comment_prefs.hide_empty_highlight_hover = d.hide_empty_highlight_hover;
        self.app.flatten_fill_sign_on_save = d.flatten_fill_sign_on_save;
        self.app.ask_to_lock_signatures = d.ask_to_lock_signatures;

        self.app.session.set_javascript(d.javascript);

        let defaults = self.app.view_defaults;
        let changes = ViewPrefChanges {
            always_reset: old_always != self.app.always_default_view,
            layout: old_defaults.display != defaults.display,
            continuous: old_defaults.continuous != defaults.continuous,
            gaps: old_defaults.page_gaps != defaults.page_gaps,
            fit: old_defaults.fit != defaults.fit,
            zoom: old_defaults.zoom != defaults.zoom,
        };
        if self.app.always_default_view && changes.any() {
            for view in &mut self.app.views {
                apply_view_pref_changes(view, &defaults, changes);
            }
        } else if let Some(view) = self.app.active.and_then(|i| self.app.views.get_mut(i)) {
            apply_view_pref_changes(view, &defaults, ViewPrefChanges { always_reset: false, ..changes });
        }
        Ok(())
    }
}

impl Prefs<'_> {
    /// KaeKrub: Options as KhianKrub's, a page per category with titled groups (KAE.76): General holds the user and what
    /// happens at start; the interface's look is Display's, its language Language and Region's.
    fn general_page(&self) -> PageSpec<'_> {
        let d = &*self.draft;
        let user = vec![RowSpec::new("comment.author", tl!("Name on new comments"), RowKind::Text(d.author.as_str()))];
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut start = vec![
            // KaeKrub: KhianKrub's Show at start (SIDE.2).
            choice_row("general.startup_panels", tl!("Show at start"), d.startup_panels, &startup_table())
                .help(tl!("In a window under 900 points wide the app starts with no panels, so the page has the room.")),
        ];
        #[cfg(not(target_arch = "wasm32"))]
        {
            start.push(RowSpec::new(
                "general.reopen",
                tl!("Reopen the files that were open when PdfCraft last closed"),
                RowKind::Bool(d.reopen_last_session),
            ));
            start.push(RowSpec::new(
                "general.restore_view",
                tl!("Restore the last view (page, zoom and page display) when a document is opened again"),
                RowKind::Bool(d.restore_last_view),
            ));
            // KaeKrub: no "Check for updates when PdfCraft starts"; new versions come with KrubOffice.
            start.push(
                RowSpec::new("general.recent", tl!("Recent files to keep"), RowKind::int(d.recent_limit as i64, 0..=crate::RECENT_FILES_MAX as i64))
                    .help(tl!("Lowering this forgets the oldest files. At 0 there is no list.")),
            );
        }
        let documents = vec![
            // A browser has no files on disk to watch.
            RowSpec::new("general.reload", tl!("Reload documents when their files change on disk"), RowKind::Bool(d.reload_changed_files))
                .visible(!cfg!(target_arch = "wasm32")),
            RowSpec::new("general.secured_notice", tl!("Show a notice when a document is secured"), RowKind::Bool(d.show_secured_notice)),
        ];
        grouped("general", tl!("General"))
            .group(GroupSpec::new(Some(tl!("User")), user))
            .group(GroupSpec::new(Some(tl!("When KaeKrub starts")), start))
            .group(GroupSpec::new(Some(tl!("Documents")), documents))
            .icon("settings-2")
    }

    fn language_page(&self) -> PageSpec<'_> {
        let d = &*self.draft;
        let mut languages = vec![Entry::new(i18n::AUTO, tl!("Auto"))];
        let drawable = |text: &str| picker_text_is_drawable(self.ctx, text);
        languages.extend(Lang::for_picker_by(|l| l.picker_name(drawable)).into_iter().map(|l| Entry::new(l.code(), l.picker_name(drawable))));
        let language = if Lang::from_code(&d.language).is_some() { d.language.as_str() } else { i18n::AUTO };
        let rows = vec![
            RowSpec::new("general.language", tl!("Interface language"), RowKind::choice(language, languages)),
            choice_row("view.units", tl!("Units"), d.units, &unit_table()).help(tl!("For page sizes and margins.")),
        ];
        grouped("language", tl!("Language and Region")).group(GroupSpec::new(Some(tl!("Language and units")), rows)).icon("languages")
    }

    fn accessibility_page(&self) -> PageSpec<'_> {
        let rows = vec![choice_row("general.animation", tl!("Animation effects"), self.draft.animation, &animation_table())];
        grouped("accessibility", tl!("Accessibility")).group(GroupSpec::new(Some(tl!("Motion")), rows)).icon("accessibility")
    }

    fn appearance_page(&self) -> PageSpec<'_> {
        let d = &*self.draft;
        let mode = if d.custom_reading_colors { "custom" } else { d.reading_colors.mode_name() };
        let presets = reading_presets();
        let mut modes: Vec<_> = presets.iter().map(|(id, label, _)| Entry::new(*id, *label)).collect();
        modes.push(Entry::new("custom", tl!("Custom")));
        let custom = mode == "custom";
        let (text, background, only_black, line_art) =
            d.reading_colors.params.map_or(([0, 0, 0], [255, 255, 255], false, true), |p| (p.text, p.background, p.only_black, p.line_art));
        let reading = vec![
            RowSpec::new("appearance.reading.mode", tl!("Reading colours"), RowKind::choice(mode, modes)),
            RowSpec::new("appearance.reading.text", tl!("Text"), RowKind::Color(rgb(text))).enabled(custom),
            RowSpec::new("appearance.reading.background", tl!("Page background"), RowKind::Color(rgb(background))).enabled(custom),
            RowSpec::new("appearance.reading.only_black", tl!("Only change the colour of black text or line art"), RowKind::Bool(only_black))
                .enabled(custom),
            RowSpec::new("appearance.reading.line_art", tl!("Change the colour of line art as well as text"), RowKind::Bool(line_art))
                .enabled(custom),
        ];
        let t = &self.texts;
        let mut scales = vec![Entry::new(AUTO_ID, t.auto_scale.clone())];
        scales.extend(t.scale_ids.iter().map(|(id, label)| Entry::new(id.as_str(), label.clone())));
        let scale = d.ui_scale.map_or(AUTO_ID, |f| {
            t.scale_ids.iter().find(|(id, _)| id.parse::<u32>().is_ok_and(|p| p == ui_scale::percent(f))).map_or(AUTO_ID, |(id, _)| id.as_str())
        });
        let interface = vec![
            choice_row("general.theme", tl!("Theme"), d.mode, &mode_choices()),
            RowSpec::new("general.scale", tl!("Interface size"), RowKind::choice(scale, scales))
                .help(tl!("Auto follows the system's text size. Pages always render at the display's full resolution.")),
            // KaeKrub: KhianKrub's Side panels (SIDE.1).
            choice_row("general.side_panels", tl!("Side panels"), d.swapped, &sides_table())
                .help(tl!("The buttons at each end of the title bar show or hide the panel on their side.")),
            RowSpec::new("general.glass", tl!("Transparency"), RowKind::Custom)
                .help(tl!("How much of the page shows through the ribbon and the side panels when it is under them.")),
            RowSpec::new("general.title_bar", tl!("Use system title bar"), RowKind::Bool(d.system_title_bar))
                .help(tl!(
                    "Show a basic title bar for the window buttons instead of the tab strip. GNOME doesn't draw title bars for apps, so this one doesn't follow its theme."
                ))
                .visible(self.app.system_title_bar_available(self.ctx)),
        ];
        let pages = vec![
            RowSpec::new("appearance.edge_shadows", tl!("Show Page Edge Shadows"), RowKind::Bool(d.show_page_edge_shadows)),
            RowSpec::new("appearance.highlight_fields", tl!("Highlight fields"), RowKind::Bool(d.highlight_fields)),
            // KaeKrub: View ▸ Grid and View ▸ Snap to grid.
            RowSpec::new(
                "appearance.grid_spacing",
                tl!("Grid spacing (mm)"),
                RowKind::int(i64::from(d.grid_spacing_mm), 1..=i64::from(crate::GRID_SPACING_MAX_MM)),
            )
            .help(tl!("The distance between the lines of View › Grid, which pictures, text boxes and paragraphs snap to with View › Snap to grid.")),
        ];
        grouped("appearance", tl!("Display"))
            .group(GroupSpec::new(Some(tl!("Interface")), interface))
            .group(GroupSpec::new(Some(tl!("Pages")), pages))
            .group(GroupSpec::new(Some(tl!("Reading colours")), reading))
            .footnote(tl!("Colours are remapped while rendering; the document itself never changes."))
            .icon("tb-palette")
    }

    fn documents_page(&self) -> PageSpec<'_> {
        let d = &*self.draft;
        let v = &d.view_defaults;
        let opening = vec![
            choice_row("view.mode", tl!("Default workspace mode"), d.default_mode, &mode_table())
                .help(tl!("Used when opening PDFs. An explicit launch or control mode takes precedence for the session.")),
            RowSpec::new("view.form_reminder", tl!("Show form field reminder"), RowKind::Bool(d.show_form_field_reminder)),
            RowSpec::new("view.always", tl!("Always use my default zoom and page layout"), RowKind::Bool(d.always_default_view)),
            RowSpec::new("view.text_links", tl!("Open web and email addresses written in the page text"), RowKind::Bool(d.text_links))
                .help(tl!("Only web (http, https) and email addresses open, and PdfCraft asks first, as for other links.")),
        ];
        let display = vec![
            choice_row("view.layout", tl!("Default page display"), v.display, &layout_table()),
            RowSpec::new("view.continuous", tl!("Continuous scrolling"), RowKind::Bool(v.continuous)),
            RowSpec::new("view.gaps", tl!("Show gaps between pages"), RowKind::Bool(v.page_gaps))
                .help(tl!("Hide gaps to join page edges. Margins inside the PDF remain unchanged.")),
            choice_row("view.fit", tl!("Default zoom"), v.fit, &fit_table())
                .help(tl!("Used when a PDF doesn't ask for a layout or zoom. Continuous scrolling never snaps between pages.")),
            RowSpec::new("view.zoom", tl!("Custom zoom (%)"), RowKind::int((v.zoom * 100.0).round() as i64, 8..=6400)),
            RowSpec::new("view.show_page_boxes", tl!("Show art, trim and bleed boxes"), RowKind::Bool(d.show_page_boxes))
                .help(tl!("Box edge marks: bleed has one tick, trim has two, and art has three.")),
        ];
        let full_screen = vec![
            RowSpec::new("view.full_screen_fill", tl!("Full screen fills the screen with one page at a time"), RowKind::Bool(d.full_screen_fill))
                .help(tl!("Turn off to keep the page display, such as continuous scrolling, in full screen.")),
            RowSpec::new("view.full_screen_escape", tl!("Esc leaves full screen"), RowKind::Bool(d.full_screen_escape_exits))
                .help(tl!("Turn off so that only Ctrl+L (⌘L on macOS) leaves full screen, as for a kiosk display.")),
        ];
        let scrolling = vec![
            choice_row("view.scroll_speed", tl!("Scroll speed (mouse wheel and arrow keys)"), d.scroll_speed, &speed_table()),
            RowSpec::new("view.invert_middle", tl!("Invert middle-button drag"), RowKind::Bool(d.invert_middle_drag))
                .help(tl!("Panning or auto-scrolling with the middle (wheel) button moves the page the other way.")),
        ];
        grouped("documents", tl!("Documents and view"))
            .group(GroupSpec::new(Some(tl!("Opening documents")), opening))
            .group(GroupSpec::new(Some(tl!("Page display")), display))
            .group(GroupSpec::new(Some(tl!("Full screen")), full_screen))
            .group(GroupSpec::new(Some(tl!("Mouse and scrolling")), scrolling))
            .icon("file-text")
    }

    fn comment_page(&self) -> PageSpec<'_> {
        let d = &*self.draft;
        let rows = vec![RowSpec::new(
            "comment.hide_hover",
            tl!("Hide hover previews for highlights without comment text"),
            RowKind::Bool(d.hide_empty_highlight_hover),
        )];
        grouped("comment", tl!("Comment")).group(GroupSpec::new(Some(tl!("Highlights")), rows)).icon("message-square-text")
    }

    fn fill_sign_page(&self) -> PageSpec<'_> {
        use pdfcraft_engine::dates::{DATE_FORMATS, DATE_LANGUAGES};
        let d = &*self.draft;
        let t = &self.texts;
        let preset = DATE_FORMATS.iter().position(|f| *f == d.date_format).and_then(|i| DATE_FORMATS.get(i).copied()).unwrap_or(t.date_custom_id);
        let mut presets: Vec<_> = DATE_FORMATS.iter().zip(&t.date_samples).map(|(f, sample)| Entry::new(*f, sample.clone())).collect();
        presets.push(Entry::new(t.date_custom_id, tl!("Custom")));
        let mut languages = vec![Entry::new(FOLLOW_ID, t.date_follow.clone())];
        languages.extend(DATE_LANGUAGES.iter().map(|l| Entry::new(l.code, date_language_picker_name(self.ctx, l))));
        let language = d.date_language.as_deref().filter(|c| DATE_LANGUAGES.iter().any(|l| l.code == *c)).unwrap_or(FOLLOW_ID);
        let saving = vec![
            RowSpec::new("fill.flatten", tl!("Flatten Fill & Sign when saving"), RowKind::Bool(d.flatten_fill_sign_on_save))
                .help(tl!("Text, marks and signatures become part of the page. Other comments stay editable.")),
            RowSpec::new(
                "fill.ask_lock",
                tl!("Otherwise, ask on the first save after a signature is placed"),
                RowKind::Bool(d.ask_to_lock_signatures),
            )
            .enabled(!d.flatten_fill_sign_on_save),
        ];
        let dates = vec![
            RowSpec::new("fill.date_preset", tl!("Fill & Sign dates"), RowKind::choice(preset, presets)).keywords(tl!("Date format")),
            RowSpec::new("fill.date_pattern", tl!("Pattern"), RowKind::CustomRows).keywords(tl!("Date format")).help(t.date_help.as_str()),
            RowSpec::new("fill.date_language", tl!("Language"), RowKind::choice(language, languages)).keywords(tl!("Date format")),
        ];
        grouped("fill", tl!("Fill & Sign"))
            .group(GroupSpec::new(Some(tl!("On save")), saving))
            .group(GroupSpec::new(Some(tl!("Dates")), dates))
            .icon("signature")
    }

    fn javascript_page(&self) -> PageSpec<'_> {
        let rows = vec![
            RowSpec::new("javascript.enable", tl!("Enable Acrobat JavaScript"), RowKind::Bool(self.draft.javascript)).help(tl!(
                "Scripts run in a sandbox without file or network access. A script that asks to open a web page needs your permission first. With JavaScript off, Acrobat's standard format, validate and calculate functions still work."
            )),
        ];
        grouped("javascript", tl!("Advanced")).group(GroupSpec::new(Some("JavaScript"), rows)).icon("code-xml")
    }
}

#[derive(Clone, Copy, Default)]
struct ViewPrefChanges {
    always_reset: bool,
    layout: bool,
    continuous: bool,
    gaps: bool,
    fit: bool,
    zoom: bool,
}

impl ViewPrefChanges {
    /// Whether any default or the "always" switch changed.
    fn any(self) -> bool {
        self.always_reset || self.layout || self.continuous || self.gaps || self.fit || self.zoom
    }
}

fn apply_view_pref_changes(view: &mut crate::DocView, defaults: &ViewDefaults, changes: ViewPrefChanges) {
    if changes.always_reset || changes.gaps {
        view.view.page_gaps = defaults.page_gaps;
    }
    if let Some(saved) = view.saved_display_mut() {
        if changes.always_reset || changes.layout {
            saved.display = defaults.display;
        }
        if changes.always_reset || changes.continuous {
            saved.continuous = defaults.continuous;
        }
        if changes.always_reset || changes.fit {
            saved.fit = defaults.fit;
            if defaults.fit == Fit::None {
                saved.zoom = defaults.zoom;
            }
        }
        if changes.zoom {
            saved.fit = Fit::None;
            saved.zoom = defaults.zoom;
        }
    } else {
        // The page view's next pass takes the display, fit and zoom from its state and keeps the current page in view.
        let shown = &mut view.view;
        if changes.always_reset || changes.layout {
            shown.display = defaults.display;
        }
        if changes.always_reset || changes.continuous {
            shown.continuous = defaults.continuous;
        }
        if changes.always_reset || changes.fit {
            shown.fit = defaults.fit;
            if defaults.fit == Fit::None {
                shown.zoom = defaults.zoom;
            }
        }
        if changes.zoom {
            shown.fit = Fit::None;
            shown.zoom = defaults.zoom;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_has_an_icon_on_its_tile() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let r = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(18.0, 18.0));
            for id in ["general", "language", "accessibility", "appearance", "documents", "comment", "fill", "javascript", "integrations"] {
                assert!(krub_icons::paint_named(ui.painter(), r, tile_icon(id), egui::Color32::BLACK, false, false), "{id}");
            }
            #[cfg(not(target_arch = "wasm32"))]
            assert!(krub_icons::paint_named(ui.painter(), r, tile_icon(crate::agents::PAGE), egui::Color32::BLACK, false, false));
        });
        out.textures_delta.clear();
    }
}
