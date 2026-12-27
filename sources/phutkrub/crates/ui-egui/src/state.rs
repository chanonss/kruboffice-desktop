use super::{Deserialize, LayoutId, MasterId, Serialize, SlideId, Target, qat, theme};

/// The operation the user asked for. Kept with the request so a late completion does not
/// guess a command from the file name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FilePurpose {
    Open,
    Picture,
    Audio,
    Video,
    /// Change Picture: the picture replaces the selected one (`picture.change`).
    ChangePicture,
    /// A picture chosen for the slide background.
    BackgroundPicture,
    /// A font file to add (Add Font…, web).
    Font,
    /// A picture for the QR code dialog's logo (QRLOGO.1): it goes to the open dialog.
    QrLogo,
    /// A drop, or any other purpose: decide from the name and bytes.
    Infer,
}

/// Where in a presentation a file should land. Ids, not indices: slides can move while
/// the browser is still reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FilePlace {
    Slide(SlideId),
    Master(MasterId),
    Layout {
        master: MasterId,
        layout: LayoutId,
    },
    /// The handout or notes master (one per presentation, so no id is needed).
    NotesPage(Target),
    /// The document was open but had no current slide, master or layout.
    Unspecified,
}

pub(crate) struct LocatedPlace {
    pub(crate) target: Target,
    pub(crate) slide: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewMode {
    #[default]
    Normal,
    Outline,
    Sorter,
    NotesPage,
    Reading,
}

/// Persisted UI state.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UiState {
    pub brightness: theme::Brightness,
    pub ribbon_style: theme::RibbonStyle,
    /// Toolbar translucency (`0.0` = clearest, `0.5` = balanced default, `1.0` = solid).
    pub glass_opacity: f32,
    /// Animation effects: on, off, or as the system has it.
    pub animations: krub_glass::Animations,
    pub tab: String,
    pub ribbon_collapsed: bool,
    pub show_ribbon_tab_numbers: bool,
    /// The ribbon tabs sit in the middle of the strip, or start at the left after File (the
    /// default since RIBBON.2, owner 2026-12-06). A new key, so settings saved while centring was
    /// the default start at the left too.
    #[serde(rename = "ribbonTabsCentred2")]
    pub ribbon_tabs_centered: bool,
    /// The Draw tab is hidden until turned on (File › Settings › General), as in KhianKrub.
    pub show_draw_tab: bool,
    pub view: ViewMode,
    pub notes: bool,
    pub notes_height: f32,
    pub thumbs_width: f32,
    pub outline_width: f32,
    /// Whether the left slide thumbnails panel is shown (toggled by the left sidebar button).
    pub show_thumbs: bool,
    /// Vertical scroll offset of the thumbnail pane, recorded each frame for the control
    /// channel and tests; not persisted.
    #[serde(skip)]
    pub thumbs_scroll: f32,
    /// The colours the Font Color and Text Highlight Color buttons show and apply: the last ones
    /// picked in their palettes.
    #[serde(skip, default = "red")]
    pub font_color: deckcraft_model::ColorRef,
    #[serde(skip, default = "yellow")]
    pub highlight_color: deckcraft_model::ColorRef,
    /// Open task pane: `format`, `animation`, `selection`, `comments`, `designer`, `background`,
    /// `smartart` (Text Pane).
    pub pane: Option<String>,
    pub pane_width: f32,
    pub ruler: bool,
    pub gridlines: bool,
    /// Slides per page previewed in Handout Master view (1, 2, 3, 4, 6 or 9).
    pub handout_per_page: u8,
    pub guides: bool,
    pub smart_guides: bool,
    /// None = fit to window.
    pub zoom: Option<f32>,
    pub sorter_zoom: f32,
    pub recent: Vec<String>,
    /// Fonts pinned to the top of the font lists, in the order they were pinned ([`krub_icons::fonts`]).
    pub pinned_fonts: Vec<String>,
    pub presenter_view: bool,
    /// Set Up Slide Show ▸ Keep mouse cursor visible: full-screen shows never hide a still pointer,
    /// for decks with clickable choices (#1445).
    pub show_keep_cursor: bool,
    pub ui_scale: f32,
    /// The mouse pointer's arrow: the system's (the default) or one of KrubOffice's pictures
    /// ([`crate::pointer`]). An unknown saved value reads as the system's.
    pub pointer: crate::pointer::Pointer,
    /// The sub-panel a Format Shape command asks for (`fill`, `effects`, `size`, `picture`, `text`);
    /// empty keeps the one shown last.
    pub format_tab: String,
    /// The Text Pane's current SmartArt line (Add Shape, Promote and Demote act on it).
    pub smartart_row: usize,
    /// A Text Pane line to focus once it is drawn (after Enter, Tab or Backspace rebuilt the list).
    pub smartart_focus: Option<usize>,
    /// The Text Pane's line drafts, for the SmartArt group they were read from.
    pub smartart_drafts: (u32, Vec<String>),
    pub grayscale: bool,
    /// Comment the Review Previous/Next buttons last landed on: `(slide, index)`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment_focus: Option<(usize, usize)>,
    /// Quick Access Toolbar buttons, left to right.
    pub qat: Vec<qat::QatItem>,
    /// Ribbon command IDs hidden via the centered customize sheet.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub hidden_ribbon_items: std::collections::BTreeSet<String>,
    /// Whether the centered toolbar customize sheet is open.
    #[serde(skip)]
    pub ribbon_customize_open: bool,
    /// Interface language: `auto` (follow the system) or a code from [`crate::i18n::LANGUAGES`].
    pub language: String,
    /// Desktop AutoSave: save presentations that already have a file shortly after they change.
    #[serde(default)]
    pub autosave: bool,
}

fn red() -> deckcraft_model::ColorRef {
    deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::rgb(0xC0, 0, 0))
}

fn yellow() -> deckcraft_model::ColorRef {
    deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::rgb(0xFF, 0xFF, 0))
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            brightness: theme::Brightness::Light,
            ribbon_style: theme::RibbonStyle::default(),
            glass_opacity: 0.5,
            animations: krub_glass::Animations::default(),
            tab: "Home".into(),
            ribbon_collapsed: false,
            show_ribbon_tab_numbers: true,
            ribbon_tabs_centered: false,
            show_draw_tab: false,
            view: ViewMode::Normal,
            notes: true,
            notes_height: 52.0,
            thumbs_width: crate::floating::THUMBS.1,
            outline_width: crate::floating::OUTLINE.1,
            show_thumbs: true,
            thumbs_scroll: 0.0,
            font_color: red(),
            highlight_color: yellow(),
            pane: None,
            pane_width: 300.0,
            ruler: false,
            gridlines: false,
            handout_per_page: 6,
            guides: false,
            smart_guides: true,
            zoom: None,
            sorter_zoom: 1.0,
            recent: vec![],
            pinned_fonts: Vec::new(),
            presenter_view: true,
            show_keep_cursor: false,
            ui_scale: 1.0,
            pointer: crate::pointer::Pointer::System,
            format_tab: "fill".into(),
            smartart_row: 0,
            smartart_focus: None,
            smartart_drafts: (0, vec![]),
            grayscale: false,
            comment_focus: None,
            qat: qat::defaults(),
            hidden_ribbon_items: std::collections::BTreeSet::new(),
            ribbon_customize_open: false,
            language: crate::i18n::AUTO.into(),
            autosave: false,
        }
    }
}

/// The editor's zoom range (1 = 100 %).
pub const ZOOM_RANGE: std::ops::RangeInclusive<f32> = 0.1..=4.0;

impl UiState {
    /// The pinned fonts the web app keeps in the browser's storage (a JSON array of names), read
    /// back cleaned; nothing stored or a damaged value reads as none.
    pub fn pinned_fonts_from_json(stored: Option<&str>) -> Vec<String> {
        let names = stored.filter(|s| s.len() <= 64 << 10).and_then(|s| serde_json::from_str::<Vec<String>>(s).ok()).unwrap_or_default();
        krub_icons::fonts::sanitized(names)
    }

    /// The pinned fonts as the web app stores them ([`Self::pinned_fonts_from_json`]).
    pub fn pinned_fonts_json(&self) -> String {
        serde_json::to_string(&self.pinned_fonts).unwrap_or_else(|_| "[]".into())
    }

    /// The state with every value usable: `ui.json` is a file on disk, and a damaged or
    /// hand-edited one must not stop the window from opening. A zoom of 10,000 % asked the
    /// renderer for a texture larger than memory at start-up; panel sizes, scales and names are
    /// brought into range the same way, and the recent list is cut to its usual length.
    pub fn sanitized(mut self) -> UiState {
        let d = UiState::default();
        let within = |v: f32, lo: f32, hi: f32, default: f32| if v.is_finite() { v.clamp(lo, hi) } else { default };
        self.zoom = self.zoom.filter(|z| z.is_finite() && *z > 0.0).map(|z| z.clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end()));
        self.sorter_zoom = within(self.sorter_zoom, 0.5, 3.0, d.sorter_zoom);
        self.ui_scale = within(self.ui_scale, 0.5, 3.0, d.ui_scale);
        self.notes_height = within(self.notes_height, 0.0, 2000.0, d.notes_height);
        self.thumbs_width = within(self.thumbs_width, 60.0, 1000.0, d.thumbs_width);
        self.pane_width = within(self.pane_width, 240.0, 520.0, d.pane_width);
        // A toolbar nobody customized still holds the old default buttons: move it to the
        // KrubOffice layout. A customized one stays as it is.
        let ids = || self.qat.iter().map(|q| q.id.as_str());
        if ids().eq(qat::OLD_DEFAULTS) || ids().eq(qat::SHARED_DEFAULTS_2025) {
            self.qat = qat::defaults();
        }
        let short = |s: &String| s.len() <= 64;
        if !short(&self.tab) {
            self.tab = d.tab;
        }
        if !short(&self.format_tab) {
            self.format_tab = d.format_tab;
        }
        // A pane saved by an older version that is part of the Shape pane now is not opened again.
        self.pane = self.pane.filter(|p| short(p) && !crate::panels::RETIRED.contains(&p.as_str()));
        if crate::i18n::normalize_pref(&self.language).is_none() {
            self.language = d.language;
        }
        self.recent.retain(|p| !p.is_empty() && p.len() <= 4096 && !p.contains('\0'));
        self.recent.dedup();
        self.recent.truncate(RECENT_MAX);
        self.pinned_fonts = krub_icons::fonts::sanitized(std::mem::take(&mut self.pinned_fonts));
        self
    }
}

/// How many recent files File › Open and Home list.
pub const RECENT_MAX: usize = 12;

/// The live target/selection stamp used to detect a new application interruption without
/// discarding the retired composition's origin. Owner is optional because an interruption can
/// remove the canvas target entirely.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImeTerminalStamp {
    pub(crate) owner: Option<egui::Id>,
    pub(crate) revision: u64,
    pub(crate) anchor: Option<(usize, usize)>,
    pub(crate) caret: Option<(usize, usize)>,
}

/// The live canvas target and caret/selection stamp a reset fence is bound to.
///
/// The retired composition's origin is deliberately absent: an app-originated interruption can
/// move the destination, and the replacement request belongs to the current destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImeDestination {
    pub(crate) owner: egui::Id,
    pub(crate) revision: u64,
    pub(crate) anchor: Option<(usize, usize)>,
    pub(crate) caret: Option<(usize, usize)>,
}

/// The actual custom descriptor identity a reset request is allowed to acknowledge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImeDescriptorKey {
    owner: egui::Id,
    context_generation: u64,
    purpose: egui::IMEPurpose,
}

impl ImeDescriptorKey {
    /// Construct the exact custom-IME descriptor identity from owner, context generation, and
    /// purpose.
    pub(crate) fn new(owner: egui::Id, context_generation: u64, purpose: egui::IMEPurpose) -> Self {
        Self { owner, context_generation, purpose }
    }
}
