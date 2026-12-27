//! Design tokens (light, PowerPoint-like; and dark) and fonts for the UI.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Ui, Visuals};
use serde::{Deserialize, Serialize};

/// PhutKrub's coral, the app icon's background (as KhianKrub's band is its icon's navy): the title bar
/// and tab strip in the light theme.
pub const BAND_CORAL: Color32 = Color32::from_rgb(0x9A, 0x3A, 0x1F);
/// The band in the dark theme: the same coral, darker.
pub const BAND_CORAL_DARK: Color32 = Color32::from_rgb(0x6B, 0x29, 0x15);
/// The icon's gold, a touch lighter so it reaches 4.5:1 on the coral: what stands out on the band (the
/// Present button, contextual tabs).
pub const BAND_GOLD: Color32 = Color32::from_rgb(0xFF, 0xCB, 0x2E);
/// Marks a Ui as part of the band (its text colour override): [`Tokens::of`] then gives the band's
/// colours to everything drawn in it, while a menu opened from it (its own layer, with the context's
/// style) keeps the normal ones.
const BAND_MARK: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFE);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Brightness {
    #[default]
    Light,
    Dark,
}

/// The ribbon bar's visual style (File › Settings › Display, `ui.ribbonStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum RibbonStyle {
    /// Style 1 (default): Seamless frosted translucent sheet across both the tab strip and icon capsules.
    #[default]
    FullGlass,
    /// Style 2: PhutKrub's coloured top band + floating frosted pill capsules.
    NavyBubbles,
    /// Style 3: PhutKrub's coloured top band + a single continuous translucent icon bar.
    ClassicGlass,
}

impl RibbonStyle {
    /// In menu order.
    pub const ALL: [RibbonStyle; 3] = [RibbonStyle::FullGlass, RibbonStyle::NavyBubbles, RibbonStyle::ClassicGlass];

    /// The value used in `ui.json` and by `ui.ribbonStyle`.
    pub fn code(self) -> &'static str {
        match self {
            RibbonStyle::NavyBubbles => "navy-bubbles",
            RibbonStyle::FullGlass => "full-glass",
            RibbonStyle::ClassicGlass => "classic-glass",
        }
    }

    pub fn from_code(code: &str) -> Option<RibbonStyle> {
        let key = code.trim();
        RibbonStyle::ALL.into_iter().find(|s| s.code().eq_ignore_ascii_case(key))
    }

    /// The English label (translated with `tl!` where shown).
    pub fn label(self) -> &'static str {
        match self {
            RibbonStyle::NavyBubbles => "Grouped capsules",
            RibbonStyle::FullGlass => "Translucent",
            RibbonStyle::ClassicGlass => "Single bar",
        }
    }

    /// Whether icons are grouped into floating frosted pill capsules.
    pub fn has_bubbles(self) -> bool {
        matches!(self, RibbonStyle::NavyBubbles | RibbonStyle::FullGlass)
    }

    /// Whether the top tab strip itself renders as a seamless translucent sheet instead of the solid band.
    pub fn full_glass(self) -> bool {
        matches!(self, RibbonStyle::FullGlass)
    }
}

impl From<String> for RibbonStyle {
    fn from(s: String) -> Self {
        RibbonStyle::from_code(&s).unwrap_or_default()
    }
}

impl From<RibbonStyle> for String {
    fn from(s: RibbonStyle) -> Self {
        s.code().to_string()
    }
}

/// Every colour the chrome uses.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub dark: bool,
    /// The band at the top (title bar and tab row).
    pub band: Color32,
    /// The band's light-theme colour, as text on the gold accent and on the white active tab.
    pub band_ink: Color32,
    /// Window background (side panes).
    pub chrome: Color32,
    /// The ribbon card and popovers.
    pub card: Color32,
    pub card_border: Color32,
    /// Text fields. They have no outline, so the fill alone must set them apart from the card.
    pub text_field: Color32,
    /// Canvas around the slide.
    pub canvas: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub border: Color32,
    pub separator: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    /// The outline of a selected button or tile.
    pub selected_border: Color32,
    /// Draw icons in one colour (on the coloured band, where their fixed accent colours would not show).
    pub flat_icons: bool,
    /// DeckCraft's accent (tabs underline, selected thumbnail, primary buttons).
    pub accent: Color32,
    pub accent_text: Color32,
    pub contextual: Color32,
    pub selection: Color32,
    pub handle_fill: Color32,
    pub handle_stroke: Color32,
    pub guide: Color32,
    pub caret: Color32,
    pub text_selection: Color32,
    pub field_bg: Color32,
    /// Unchecked checkbox and radio boxes and slider rails, drawn without an outline, so they
    /// must stand apart from the card and the chrome.
    pub control: Color32,
    /// [`Tokens::control`] under the pointer and pressed: a step darker each in light mode.
    pub control_hover: Color32,
    pub control_pressed: Color32,
    pub shadow: Color32,
    /// Destructive actions ("Delete all drafts").
    pub red: Color32,
}

impl Tokens {
    pub fn light() -> Self {
        Tokens {
            dark: false,
            band: BAND_CORAL,
            band_ink: BAND_CORAL,
            chrome: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            card: Color32::WHITE,
            card_border: Color32::from_rgb(0xE3, 0xE3, 0xE3),
            text_field: Color32::from_rgb(0xEB, 0xEB, 0xEB),
            canvas: Color32::from_rgb(0xF0, 0xF0, 0xF0),
            text: Color32::from_rgb(0x24, 0x24, 0x24),
            text_dim: Color32::from_rgb(0x5C, 0x5C, 0x5C),
            text_faint: Color32::from_rgb(0x99, 0x99, 0x99),
            border: Color32::from_rgb(0xD6, 0xD6, 0xD6),
            separator: Color32::from_rgb(0xE1, 0xE1, 0xE1),
            // Hover and selected in tints of the icon's gold.
            hover: Color32::from_rgb(0xFD, 0xF3, 0xD2),
            pressed: Color32::from_rgb(0xFA, 0xE3, 0x9C),
            selected: Color32::from_rgb(0xFC, 0xEA, 0xB0),
            selected_border: Color32::from_rgb(0xE0, 0xA8, 0x00),
            flat_icons: false,
            accent: Color32::from_rgb(0xD9, 0x5A, 0x1A),
            accent_text: Color32::WHITE,
            contextual: Color32::from_rgb(0xC2, 0x4E, 0x14),
            selection: Color32::from_rgb(0x7A, 0x7A, 0x7A),
            handle_fill: Color32::WHITE,
            handle_stroke: Color32::from_rgb(0x6E, 0x6E, 0x6E),
            guide: Color32::from_rgb(0xE8, 0x5D, 0x2A),
            caret: Color32::BLACK,
            text_selection: Color32::from_rgba_unmultiplied(0x5A, 0x8F, 0xE0, 90),
            field_bg: Color32::WHITE,
            control: Color32::from_rgb(0xD6, 0xD6, 0xD6),
            control_hover: Color32::from_rgb(0xC8, 0xC8, 0xC8),
            control_pressed: Color32::from_rgb(0xBC, 0xBC, 0xBC),
            shadow: Color32::from_black_alpha(28),
            red: Color32::from_rgb(0xD1, 0x3B, 0x3B),
        }
    }
    pub fn dark() -> Self {
        Tokens {
            dark: true,
            band: BAND_CORAL_DARK,
            band_ink: BAND_CORAL,
            chrome: Color32::from_rgb(0x26, 0x26, 0x26),
            card: Color32::from_rgb(0x33, 0x33, 0x33),
            card_border: Color32::from_rgb(0x44, 0x44, 0x44),
            text_field: Color32::from_rgb(0x2A, 0x2A, 0x2A),
            canvas: Color32::from_rgb(0x1E, 0x1E, 0x1E),
            text: Color32::from_rgb(0xEE, 0xEE, 0xEE),
            text_dim: Color32::from_rgb(0xBB, 0xBB, 0xBB),
            text_faint: Color32::from_rgb(0x88, 0x88, 0x88),
            border: Color32::from_rgb(0x4A, 0x4A, 0x4A),
            separator: Color32::from_rgb(0x48, 0x48, 0x48),
            hover: Color32::from_rgb(0x40, 0x3A, 0x28),
            pressed: Color32::from_rgb(0x57, 0x4B, 0x24),
            selected: Color32::from_rgb(0x4D, 0x42, 0x1C),
            selected_border: Color32::from_rgb(0xC9, 0x96, 0x08),
            flat_icons: false,
            accent: Color32::from_rgb(0xF2, 0x6B, 0x1D),
            accent_text: Color32::WHITE,
            contextual: Color32::from_rgb(0xF5, 0x8A, 0x4B),
            selection: Color32::from_rgb(0xAA, 0xAA, 0xAA),
            handle_fill: Color32::WHITE,
            handle_stroke: Color32::from_rgb(0x6E, 0x6E, 0x6E),
            guide: Color32::from_rgb(0xF2, 0x8A, 0x4B),
            caret: Color32::BLACK,
            text_selection: Color32::from_rgba_unmultiplied(0x5A, 0x8F, 0xE0, 90),
            field_bg: Color32::from_rgb(0x2A, 0x2A, 0x2A),
            control: Color32::from_rgb(0x2A, 0x2A, 0x2A),
            control_hover: Color32::from_rgb(0x40, 0x40, 0x40),
            control_pressed: Color32::from_rgb(0x4C, 0x4C, 0x4C),
            shadow: Color32::from_black_alpha(90),
            red: Color32::from_rgb(0xEE, 0x6A, 0x6A),
        }
    }
    pub fn for_brightness(b: Brightness) -> Self {
        match b {
            Brightness::Light => Self::light(),
            Brightness::Dark => Self::dark(),
        }
    }
    pub fn get(ctx: &egui::Context) -> Self {
        let mut t = if ctx.global_style().visuals.dark_mode { Self::dark() } else { Self::light() };
        // On a see-through panel dim text would be too faint over what shows behind it.
        if krub_icons::kit::on_glass(ctx) {
            (t.text_dim, t.text_faint) = (t.text, t.text_dim);
        }
        t
    }

    /// The colours for `ui`: the band's inside the title bar and tab row ([`band_ui`]), else
    /// [`Tokens::get`]'s.
    pub fn of(ui: &Ui) -> Self {
        let t = Self::get(ui.ctx());
        if ui.visuals().override_text_color == Some(BAND_MARK) { t.on_band() } else { t }
    }

    /// The colours on the coral band: white text and icons, lighter coral for hover, the gold for
    /// what is selected or stands out.
    pub fn on_band(&self) -> Tokens {
        let base = self.band;
        let white = |a: u8| base.lerp_to_gamma(Color32::WHITE, a as f32 / 255.0);
        Tokens {
            text: Color32::WHITE,
            text_dim: white(0xD8),
            text_faint: white(0x80),
            separator: white(0x50),
            border: white(0x50),
            hover: white(0x30),
            pressed: white(0x48),
            selected: white(0x48),
            selected_border: BAND_GOLD,
            flat_icons: true,
            accent: BAND_GOLD,
            accent_text: self.band_ink,
            ..*self
        }
    }
}

/// Make `ui` part of the coral band: white text, band hover colours, and [`Tokens::of`] giving the
/// band's colours to what is drawn in it.
pub fn band_ui(ui: &mut Ui) {
    let b = Tokens::get(ui.ctx()).on_band();
    let v = ui.visuals_mut();
    v.override_text_color = Some(BAND_MARK);
    for (w, fill) in [
        (&mut v.widgets.noninteractive, Color32::TRANSPARENT),
        (&mut v.widgets.inactive, Color32::TRANSPARENT),
        (&mut v.widgets.hovered, b.hover),
        (&mut v.widgets.active, b.pressed),
        (&mut v.widgets.open, b.hover),
    ] {
        w.fg_stroke.color = Color32::WHITE;
        w.weak_bg_fill = fill;
        w.bg_fill = fill;
        w.bg_stroke.color = if fill == Color32::TRANSPARENT { Color32::TRANSPARENT } else { b.border };
    }
}

/// Turn egui's own animations on or off: hover and press fades, menus, tooltips and windows fading
/// in, sections sliding open, and the glide when a scroll area brings something into view.
pub fn apply_animations(ctx: &egui::Context, on: bool) {
    let defaults = egui::Style::default();
    ctx.all_styles_mut(|s| {
        s.animation_time = if on { defaults.animation_time } else { 0.0 };
        s.scroll_animation = if on { defaults.scroll_animation } else { egui::style::ScrollAnimation::none() };
    });
}

/// Apply tokens to egui's style.
pub fn apply(ctx: &egui::Context, t: &Tokens) {
    // The side panel's section headings in PhutKrub's brown (owner, 2026-12-22).
    krub_icons::kit::set_heading(ctx, Color32::from_rgb(0x8A, 0x30, 0x16));
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = t.chrome;
    v.window_fill = t.card;
    v.extreme_bg_color = t.field_bg;
    v.text_edit_bg_color = Some(t.text_field);
    v.faint_bg_color = if t.dark { Color32::from_rgb(0x40, 0x40, 0x40) } else { Color32::from_rgb(0xEB, 0xEB, 0xEB) };
    v.window_stroke = Stroke::new(1.0, t.card_border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.selection.bg_fill = t.accent.gamma_multiply(0.85);
    v.selection.stroke = Stroke::new(1.0, t.accent_text);
    v.hyperlink_color = t.accent;
    v.override_text_color = Some(t.text);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(10);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(12);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.separator);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = t.control;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.weak_bg_fill = t.hover;
    v.widgets.hovered.bg_fill = t.control_hover;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.weak_bg_fill = t.pressed;
    v.widgets.active.bg_fill = t.control_pressed;
    v.widgets.open.weak_bg_fill = t.pressed;
    v.window_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 18, spread: 0, color: t.shadow };
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 3], blur: 12, spread: 0, color: t.shadow };
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(18.0));
    });
}

/// UI fonts: Inter (from craft-fonts) when embedded, a Japanese UI face for CJK, then egui's.
pub fn install_fonts(ctx: &egui::Context) {
    install_fonts_with(ctx, &[]);
}

/// [`install_fonts`], with `extra` faces from the font database after every interface font: the
/// installed or embedded faces that draw text the interface faces lack (Hangul, Simplified
/// Chinese, Devanagari…, #101). See [`crate::uifonts`].
pub fn install_fonts_with(ctx: &egui::Context, extra: &[std::sync::Arc<deckcraft_fonts::FontFace>]) {
    ctx.set_fonts(font_definitions(extra));
}

/// [`install_fonts_with`] for an interface language: Thai puts Sarabun (the web's interface font,
/// loaded before the app starts) or an installed Thai face first, so menus draw in the same
/// face everywhere instead of per-character fallbacks.
pub fn install_fonts_for(ctx: &egui::Context, lang: crate::i18n::Lang, extra: &[std::sync::Arc<deckcraft_fonts::FontFace>]) {
    ctx.set_fonts(font_definitions_for(lang, extra));
}

/// The interface font definitions for `lang`; see [`install_fonts_for`].
pub fn font_definitions_for(lang: crate::i18n::Lang, extra: &[std::sync::Arc<deckcraft_fonts::FontFace>]) -> FontDefinitions {
    let mut defs = font_definitions(extra);
    // Thai first in the Thai interface; in the others, after the interface faces, so the Thai
    // letters of the logo and of the app names (พ, ข, ค) still draw.
    let (regular, bold) = thai_ui_faces();
    for (face, families) in [(regular, vec![FontFamily::Proportional]), (bold, vec![FontFamily::Name("bold".into())])] {
        let Some(face) = face else { continue };
        let name = format!("thai-ui {} {} {}", face.family, face.style, face.id());
        let mut data = FontData::from_owned(face.data().to_vec());
        data.index = face.index();
        defs.font_data.insert(name.clone(), std::sync::Arc::new(data));
        for family in families {
            if let Some(chain) = defs.families.get_mut(&family) {
                if lang.is_thai() {
                    chain.insert(0, name.clone());
                } else {
                    chain.push(name.clone());
                }
            }
        }
    }
    // The computer's own interface font goes in front of the Thai face too.
    apply_system_ui_fonts(&mut defs, deckcraft_fonts::FontDb::global());
    apply_linux_sarabun_ui(&mut defs);
    apply_ui_font(&mut defs, deckcraft_fonts::FontDb::global());
    defs
}

/// The interface font (owner, 2026-11-29): Lomaputta (โลมาบุตร), a hinted TLWG Loma by
/// thaitux.info under GPL-2+ with the font exception. It draws the whole interface, Thai and
/// Latin, on Windows, Linux and the web; the macOS app keeps the system font ([`USES_UI_FONT`]).
/// Slide fonts are untouched. Characters it lacks (€, CJK, symbols) fall through to the faces
/// behind it.
pub const UI_FONT: &str = "Lomaputta";

/// Whether this build draws its interface in [`UI_FONT`]: everywhere but the macOS app, which uses
/// the system font (SF and Thonburi) (owner, 2026-11-29). The web uses it on a Mac too.
pub const USES_UI_FONT: bool = !cfg!(all(target_os = "macos", not(target_arch = "wasm32")));

/// The credit line for [`UI_FONT`] (About › Licences), in English; translated in `th.tsv`.
pub const UI_FONT_CREDIT: &str = "Interface font: Lomaputta (โลมาบุตร) by wd, thaitux.info, based on Loma by Sirichai Lerdvorawut, © NECTEC 2003, modified by TLWG. GNU GPL 2 or later, with the font exception.";

/// Where [`UI_FONT`] comes from.
pub const UI_FONT_URL: &str = "https://www.thaitux.info/node/582";

/// [`UI_FONT`]'s files: regular, and bold for the bold family.
#[cfg(not(target_arch = "wasm32"))]
const UI_FONT_FILES: (&str, &str) = ("Lomaputta.ttf", "Lomaputta-Bold.ttf");

/// Leads the interface families with [`UI_FONT`]: from the `fonts` folder next to the program
/// (Windows, Linux), else a loaded or installed face (the web loads it at startup). Without it
/// the interface keeps the faces chosen before.
fn apply_ui_font(defs: &mut FontDefinitions, db: &deckcraft_fonts::FontDb) {
    if cfg!(test) || !USES_UI_FONT {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("fonts")))
        && lead_with_bundled_faces(defs, &dir, UI_FONT_FILES, "krubui-font")
    {
        return;
    }
    apply_ui_font_from_db(defs, db);
}

/// [`apply_ui_font`] with the faces of `db`. Returns whether the regular face was added.
fn apply_ui_font_from_db(defs: &mut FontDefinitions, db: &deckcraft_fonts::FontDb) -> bool {
    if !db.has_family(UI_FONT) {
        return false;
    }
    let usable = |face: &std::sync::Arc<deckcraft_fonts::FontFace>| face.family.eq_ignore_ascii_case(UI_FONT) && face.covers('ก') && face.covers('A');
    let regular = db.face(UI_FONT, "Regular");
    if !usable(&regular) {
        return false;
    }
    let bold = Some(db.face(UI_FONT, "Bold")).filter(usable).unwrap_or_else(|| regular.clone());
    for (face, family) in [(&regular, FontFamily::Proportional), (&bold, FontFamily::Name("bold".into()))] {
        let name = format!("krubui-font {} {}", face.style, face.id());
        let mut data = FontData::from_owned(face.data().to_vec());
        data.index = face.index();
        defs.font_data.insert(name.clone(), std::sync::Arc::new(data));
        if let Some(chain) = defs.families.get_mut(&family) {
            chain.retain(|n| n != &name);
            chain.insert(0, name);
        }
    }
    true
}

/// On Linux the whole interface (Latin and Thai) is drawn in Sarabun from the `fonts` folder
/// KrubOffice installs next to the program: the installed fonts are found differently on every
/// distribution, and some (CachyOS, Arch) left Thai menus as boxes (owner, 2026-11-28). Without
/// the folder (a build outside KrubOffice) the interface keeps the faces found above.
fn apply_linux_sarabun_ui(defs: &mut FontDefinitions) {
    if cfg!(test) || !LINUX_SARABUN_UI {
        return;
    }
    let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("fonts"))) else { return };
    apply_sarabun_ui_from(defs, &dir);
}

/// Whether the interface leads with the bundled Sarabun (Linux and the BSDs, never the web).
const LINUX_SARABUN_UI: bool = cfg!(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")));

/// Largest bundled interface face read (Sarabun is about 90 KB; a hostile file is refused).
const MAX_BUNDLED_UI_FACE_BYTES: u64 = 4 << 20;

/// Puts `Sarabun-Regular.ttf` (and `Sarabun-SemiBold.ttf` for the bold family) from `dir` in
/// front of the interface families. Returns whether the regular face was added.
fn apply_sarabun_ui_from(defs: &mut FontDefinitions, dir: &std::path::Path) -> bool {
    lead_with_bundled_faces(defs, dir, ("Sarabun-Regular.ttf", "Sarabun-SemiBold.ttf"), "krubui-sarabun")
}

/// Puts the `files` (regular, then the face for the bold family) from `dir` in front of the
/// interface families under `key` and `{key}-semibold`. Returns whether the regular face was added.
fn lead_with_bundled_faces(defs: &mut FontDefinitions, dir: &std::path::Path, files: (&str, &str), key: &str) -> bool {
    let read = |file: &str| -> Option<Vec<u8>> {
        let path = dir.join(file);
        let meta = std::fs::metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > MAX_BUNDLED_UI_FACE_BYTES {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        // Only a face that parses and draws Thai: a damaged file must not blank the menus.
        use skrifa::MetadataProvider;
        let face = skrifa::FontRef::new(&bytes).ok()?;
        face.charmap().map('ก').is_some().then_some(bytes)
    };
    let Some(regular) = read(files.0) else { return false };
    let bold = read(files.1);
    let mut put = |key: &str, bytes: Vec<u8>, family: FontFamily| {
        defs.font_data.insert(key.into(), std::sync::Arc::new(FontData::from_owned(bytes)));
        if let Some(chain) = defs.families.get_mut(&family) {
            chain.retain(|n| n != key);
            chain.insert(0, key.into());
        }
    };
    let bold_bytes = bold.unwrap_or_else(|| regular.clone());
    put(key, regular, FontFamily::Proportional);
    put(&format!("{key}-semibold"), bold_bytes, FontFamily::Name("bold".into()));
    true
}

/// The Thai interface faces (regular, bold): Sarabun when the font database has it (the web loads
/// it at startup), else an installed face with Thai letters, else none.
fn thai_ui_faces() -> (Option<std::sync::Arc<deckcraft_fonts::FontFace>>, Option<std::sync::Arc<deckcraft_fonts::FontFace>>) {
    let db = deckcraft_fonts::FontDb::global();
    if db.has_family("Sarabun") {
        let regular = db.face("Sarabun", "Regular");
        let bold = db.face("Sarabun", "SemiBold");
        if regular.covers('ก') {
            let bold = if bold.covers('ก') { bold } else { regular.clone() };
            return (Some(regular), Some(bold));
        }
    }
    for family in ["Thonburi", "Leelawadee UI", "Noto Sans Thai UI", "Noto Sans Thai", "Tahoma"] {
        if db.has_family(family) {
            let regular = db.face(family, "Regular");
            if regular.covers('ก') {
                let bold = db.face(family, "Bold");
                let bold = if bold.covers('ก') { bold } else { regular.clone() };
                return (Some(regular), Some(bold));
            }
        }
    }
    let any = db.fallback_for('ก', u32::MAX);
    (any.clone(), any)
}

/// Platform interface families the interface leads with when the font database has them (installed
/// on a computer, or loaded by the web's "Use system interface fonts"), best first.
pub const SYSTEM_UI_LATIN: &[&str] = &[
    "SF Pro Text",
    "SF Pro",
    ".AppleSystemUIFont",
    ".SF NS",
    ".SFNS",
    "System Font",
    "Segoe UI Variable Text",
    "Segoe UI Variable",
    "Segoe UI",
    "Helvetica Neue",
    "Cantarell",
    "Noto Sans",
];
/// The Thai interface families, best first.
pub const SYSTEM_UI_THAI: &[&str] = &["Thonburi UI", "Thonburi", "Leelawadee UI", "Leelawadee", "Noto Sans Thai UI", "Noto Sans Thai"];
/// Largest system face copied into the interface fonts (egui keeps its own copy).
const MAX_SYSTEM_UI_FACE_BYTES: usize = 24 << 20;

static SYSTEM_UI_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Called when system faces were added to the font database: the interface fonts are installed again.
pub fn system_fonts_changed() {
    SYSTEM_UI_EPOCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Changes whenever [`system_fonts_changed`] is called.
pub fn system_ui_epoch() -> u64 {
    SYSTEM_UI_EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}

/// Puts the platform's interface faces first (Latin, then Thai behind it) when the font database has
/// them; the document defaults such as TH Sarabun New never become interface faces.
fn apply_system_ui_fonts(defs: &mut FontDefinitions, db: &deckcraft_fonts::FontDb) {
    // Tests lay the interface out in the same fonts on every machine.
    if cfg!(test) {
        return;
    }
    apply_system_ui_fonts_from(defs, db, SYSTEM_UI_LATIN, SYSTEM_UI_THAI);
}

fn apply_system_ui_fonts_from(defs: &mut FontDefinitions, db: &deckcraft_fonts::FontDb, latin: &[&str], thai: &[&str]) {
    let targets = [(FontFamily::Proportional, "Regular"), (FontFamily::Name("bold".into()), "Bold")];
    // Again with the same faces: drop what an earlier pass put in front.
    for (target, _) in &targets {
        if let Some(chain) = defs.families.get_mut(target) {
            chain.retain(|name| !name.starts_with("system-ui "));
        }
    }
    // Thai first, so that the Latin face ends up in front of it.
    for (candidates, sample) in [(thai, 'ก'), (latin, 'A')] {
        let regular_of = |family: &str| {
            let face = db.face(family, "Regular");
            (face.family.eq_ignore_ascii_case(family) && face.covers(sample) && face.data().len() <= MAX_SYSTEM_UI_FACE_BYTES).then_some(face)
        };
        let Some((family, regular)) = candidates.iter().find_map(|f| db.has_family(f).then(|| regular_of(f)).flatten().map(|r| (*f, r))) else {
            continue;
        };
        for (target, style) in &targets {
            let face = Some(db.face(family, style))
                .filter(|f| f.family.eq_ignore_ascii_case(family) && f.covers(sample) && f.data().len() <= MAX_SYSTEM_UI_FACE_BYTES)
                .unwrap_or_else(|| regular.clone());
            let name = format!("system-ui {} {} {}", face.family, face.style, face.id());
            let mut data = FontData::from_owned(face.data().to_vec());
            data.index = face.index();
            defs.font_data.insert(name.clone(), std::sync::Arc::new(data));
            if let Some(chain) = defs.families.get_mut(target) {
                chain.insert(0, name);
            }
        }
    }
}

/// The interface font definitions; see [`install_fonts_with`].
pub fn font_definitions(extra: &[std::sync::Arc<deckcraft_fonts::FontFace>]) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut names = vec![];
    for (i, f) in deckcraft_fonts::CRAFT_FONTS.iter().enumerate() {
        let wanted = (f.family == "Inter" && (f.style == "Regular" || f.style == "SemiBold" || f.style == "Bold"))
            || (f.family == "BIZ UDPGothic" && f.style == "Regular")
            // Exact craft-fonts family names: the Korean face is "NanumGothic" (no space), and
            // the symbol faces are "Noto Sans Symbols" / "Noto Sans Symbols 2". A near-miss here
            // would leave Hangul and the ◉ laser toggle without a glyph. Hebrew backs the
            // Language dialog's native "עברית" label where no system font supplies it.
            || matches!(f.family, "Noto Sans Arabic" | "Noto Sans Hebrew" | "NanumGothic" | "Noto Sans Symbols" | "Noto Sans Symbols 2")
            // This opt-in native face follows the existing families. Keep per-character
            // fallback and Latin metrics; no Chinese payload enters the wasm allowlist.
            || (cfg!(not(target_arch = "wasm32")) && f.family == "LXGW WenKai Lite" && f.style == "Regular");
        if !wanted {
            continue;
        }
        let name = format!("craft-{i}-{}-{}", f.family, f.style);
        defs.font_data.insert(name.clone(), std::sync::Arc::new(FontData::from_static(f.bytes)));
        names.push((f.family, f.style, name));
    }
    let regular: Vec<String> = names.iter().filter(|(fam, st, _)| !(*fam == "Inter" && *st != "Regular")).map(|(_, _, n)| n.clone()).collect();
    if let Some(list) = defs.families.get_mut(&FontFamily::Proportional) {
        for (k, n) in regular.iter().enumerate() {
            list.insert(k, n.clone());
        }
    }
    // A bold family for headings and selected tabs.
    let mut bold: Vec<String> = names.iter().filter(|(fam, st, _)| *fam == "Inter" && *st == "SemiBold").map(|(_, _, n)| n.clone()).collect();
    bold.extend(defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    defs.families.insert(FontFamily::Name("bold".into()), bold);
    // Hack is already bundled for Monospace and covers the interface's arrows and triangles.
    // Keep it after every proportional face so ordinary text metrics stay unchanged.
    if defs.font_data.contains_key("Hack") {
        for chain in defs.families.values_mut() {
            if !chain.iter().any(|name| name == "Hack") {
                chain.push("Hack".into());
            }
        }
    }
    add_fallback_faces(&mut defs, extra);
    apply_system_ui_fonts(&mut defs, deckcraft_fonts::FontDb::global());
    // The Japanese interface face (the first one when Inter isn't embedded) hints its en and em
    // dashes, bars thinner than a pixel, down to nothing, so they drew as gaps in interface text;
    // unhinted, they draw.
    for (name, d) in defs.font_data.iter_mut() {
        if name.contains("BIZ UDPGothic") {
            let mut data = (**d).clone();
            data.tweak.hinting = Some(false);
            *d = std::sync::Arc::new(data);
        }
    }
    defs
}

/// Add `faces` after every other font of each interface family (the last fallbacks).
pub fn add_fallback_faces(defs: &mut FontDefinitions, faces: &[std::sync::Arc<deckcraft_fonts::FontFace>]) {
    for f in faces {
        let name = format!("fallback {} {} {}", f.family, f.style, f.id());
        if defs.font_data.contains_key(&name) {
            continue;
        }
        let mut data = FontData::from_owned(f.data().to_vec());
        data.index = f.index();
        defs.font_data.insert(name.clone(), std::sync::Arc::new(data));
        for list in defs.families.values_mut() {
            list.push(name.clone());
        }
    }
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn font(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

pub fn to_color32(c: deckcraft_color::Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_font_leads_only_when_it_is_there() {
        // No such family: nothing changes.
        let mut defs = font_definitions(&[]);
        let before = defs.families.clone();
        assert!(!apply_ui_font_from_db(&mut defs, &deckcraft_fonts::FontDb::with_font_dirs(vec![])));
        assert_eq!(defs.families, before);
        // Its files beside the program (a Thai face standing in) lead both interface families.
        let dir = std::env::temp_dir().join(format!("deckcraft-ui-font-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        if let Some(thai) = deckcraft_fonts::CRAFT_FONTS.iter().find(|f| f.scripts.contains(&"Thai")) {
            assert!(std::fs::write(dir.join(UI_FONT_FILES.0), thai.bytes).is_ok());
            assert!(lead_with_bundled_faces(&mut defs, &dir, UI_FONT_FILES, "krubui-font"));
            let lead = |f: FontFamily| defs.families.get(&f).and_then(|c| c.first().cloned()).unwrap_or_default();
            assert_eq!(lead(FontFamily::Proportional), "krubui-font");
            assert_eq!(lead(FontFamily::Name("bold".into())), "krubui-font-semibold");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_bundled_sarabun_leads_the_interface_only_when_it_draws_thai() {
        let dir = std::env::temp_dir().join(format!("deckcraft-sarabun-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // No folder: nothing changes.
        let mut defs = font_definitions(&[]);
        let before = defs.families.clone();
        assert!(!apply_sarabun_ui_from(&mut defs, &dir));
        assert_eq!(defs.families, before);
        // A file named like Sarabun that has no Thai (egui's Hack) is refused.
        let hack = FontDefinitions::default().font_data.get("Hack").map(|d| (*d.font).as_ref().to_vec()).unwrap_or_default();
        assert!(std::fs::create_dir_all(&dir).is_ok());
        assert!(std::fs::write(dir.join("Sarabun-Regular.ttf"), &hack).is_ok());
        assert!(!apply_sarabun_ui_from(&mut defs, &dir));
        assert_eq!(defs.families, before);
        // A Thai face (the embedded Noto Sans Thai standing in for Sarabun) leads both families,
        // once however often it is applied.
        if let Some(thai) = deckcraft_fonts::CRAFT_FONTS.iter().find(|f| f.scripts.contains(&"Thai")) {
            assert!(std::fs::write(dir.join("Sarabun-Regular.ttf"), thai.bytes).is_ok());
            assert!(apply_sarabun_ui_from(&mut defs, &dir));
            assert!(apply_sarabun_ui_from(&mut defs, &dir));
            let chain = |f: FontFamily| defs.families.get(&f).cloned().unwrap_or_default();
            assert_eq!(chain(FontFamily::Proportional).first().map(String::as_str), Some("krubui-sarabun"));
            assert_eq!(chain(FontFamily::Name("bold".into())).first().map(String::as_str), Some("krubui-sarabun-semibold"));
            assert_eq!(chain(FontFamily::Proportional).iter().filter(|n| n.starts_with("krubui-")).count(), 1);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_system_interface_face_leads_the_interface_and_is_replaced_not_stacked() {
        // egui's own Hack stands in for a platform font: a database that knows only that family.
        let ubuntu = FontDefinitions::default().font_data.get("Hack").map(|d| (*d.font).as_ref().to_vec()).unwrap_or_default();
        let db = deckcraft_fonts::FontDb::with_font_dirs(vec![]);
        assert!(db.add_font(ubuntu) > 0);
        let mut defs = FontDefinitions::default();
        defs.families.insert(FontFamily::Name("bold".into()), vec!["Ubuntu-Light".into()]);
        for _ in 0..2 {
            apply_system_ui_fonts_from(&mut defs, &db, &["Hack"], &["No Such Thai Font"]);
        }
        let lead = |family: FontFamily| defs.families.get(&family).and_then(|c| c.first().cloned()).unwrap_or_default();
        assert!(lead(FontFamily::Proportional).starts_with("system-ui Hack"));
        assert!(lead(FontFamily::Name("bold".into())).starts_with("system-ui Hack"));
        let count = defs.families[&FontFamily::Proportional].iter().filter(|n| n.starts_with("system-ui ")).count();
        assert_eq!(count, 1, "a second pass replaces the first");
        // Nothing installed that is on the list: the chain is as it was.
        let mut plain = FontDefinitions::default();
        let before = plain.families[&FontFamily::Proportional].clone();
        apply_system_ui_fonts_from(&mut plain, &db, &["Not Installed"], &[]);
        assert_eq!(plain.families[&FontFamily::Proportional], before);
    }

    /// Each character of `text` laid out in the interface fonts at interface sizes, and whether it
    /// has ink (a glyph image).
    fn drawn(text: &str) -> Vec<(char, f32, bool)> {
        let ctx = egui::Context::default();
        // A replacement glyph also gets a nonempty atlas rectangle. Fail before layout when no
        // font can draw a character, so `uv_rect` cannot mistake tofu for real ink.
        ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Panic);
        ctx.set_fonts(super::font_definitions(&[]));
        let mut o = ctx.run_ui(Default::default(), |_| {});
        o.textures_delta.clear();
        let mut out = vec![];
        ctx.fonts_mut(|f| {
            for size in [11.0, 12.0, 13.0, 16.0] {
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Name("bold".into())] {
                    let font = egui::FontId::new(size, family);
                    for c in text.chars() {
                        assert!(f.has_glyph(&font, c), "no font supplies {c:?} at {size} px in {font:?}");
                    }
                    let g = f.layout_no_wrap(text.to_string(), font, egui::Color32::WHITE);
                    for gl in g.rows.iter().flat_map(|r| &r.glyphs) {
                        out.push((gl.chr, size, gl.uv_rect.size.x > 0.0 && gl.uv_rect.size.y > 0.0));
                    }
                }
            }
        });
        let mut o = ctx.run_ui(Default::default(), |_| {});
        o.textures_delta.clear();
        out
    }

    /// The UI font library supplies default text fonts and an explicit monochrome emoji face,
    /// independent of kittest defaults.
    #[test]
    fn the_ui_library_has_default_fonts_and_explicit_monochrome_emoji_for_tests() {
        // `egui`'s `default_fonts` is no longer a default feature and kittest's own dev
        // dependencies do not propagate. This library enables it (and the test build enables
        // `monochrome_emoji_fonts`) explicitly.
        let defs = FontDefinitions::default();
        assert!(defs.font_data.contains_key("Hack"), "default_fonts must be enabled by deckcraft-ui-egui itself");
        assert!(defs.font_data.contains_key("Ubuntu-Light"));
        assert!(defs.font_data.contains_key("NotoEmoji-Regular"), "monochrome_emoji_fonts is an explicit test feature");
        assert!(defs.families.contains_key(&FontFamily::Proportional));
        // The production font policy still owns the UI families: craft faces first, then egui's.
        let ours = super::font_definitions(&[]);
        assert!(ours.families.contains_key(&FontFamily::Name("bold".into())));
        assert!(ours.font_data.contains_key("Hack"));
    }

    /// When the Chinese face is present (required builds guarantee it), exactly one LXGW WenKai
    /// Lite Regular is embedded, and Chinese labels have glyph coverage and ink; builds without the
    /// optional face skip this test.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_chinese_fallback_draws_initial_document_labels() {
        let faces: Vec<_> = deckcraft_fonts::CRAFT_FONTS.iter().filter(|f| f.family == "LXGW WenKai Lite").collect();
        if faces.is_empty() {
            assert!(option_env!("CRAFT_FONTS_REQUIRED").is_none(), "required native font input must include the reviewed Chinese fallback");
            eprintln!("optional Chinese input absent: bundled Chinese coverage was not qualified");
            return;
        }
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0].style, "Regular");
        assert_eq!(faces[0].bytes.len(), 13_949_472);
        let face = skrifa::FontRef::new(faces[0].bytes).unwrap();
        use skrifa::MetadataProvider as _;
        assert!(face.charmap().map('简').is_some(), "the approved fallback supplies the original missing glyph");
        let defs = font_definitions(&[]);
        for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
            let chain = &defs.families[&family];
            let chinese = chain.iter().position(|name| name.contains("LXGW WenKai Lite")).unwrap();
            let japanese = chain.iter().position(|name| name.contains("BIZ UDPGothic")).unwrap();
            assert!(japanese < chinese, "retain existing glyph selection and Latin metrics");
            assert_eq!(chain.iter().filter(|name| name.contains("LXGW WenKai Lite")).count(), 1);
        }
        let text = "简体中文演示文稿";
        let ctx = egui::Context::default();
        ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Panic);
        ctx.set_fonts(defs);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        ctx.fonts_mut(|fonts| {
            for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
                let font = egui::FontId::new(13.0, family);
                for c in text.chars() {
                    assert!(fonts.has_glyph(&font, c), "the embedded fallback does not supply {c:?} in {font:?}");
                }
            }
        });
        let ink = drawn(text);
        assert_eq!(ink.len(), text.chars().count() * 4 * 2);
        for (c, size, visible) in ink {
            assert!(visible, "Chinese label {c:?} has no ink at {size} px");
        }
    }

    /// When the face is present (required builds guarantee it), the native Hebrew fallback is exactly
    /// one static Regular Noto Sans Hebrew face with glyph coverage and ink for language labels.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_hebrew_fallback_is_one_regular_face_and_draws_language_labels() {
        let faces: Vec<_> = deckcraft_fonts::CRAFT_FONTS.iter().filter(|f| f.family == "Noto Sans Hebrew").collect();
        if faces.is_empty() {
            assert!(option_env!("CRAFT_FONTS_REQUIRED").is_none(), "required native font input must include Noto Sans Hebrew Regular");
            eprintln!("optional font input absent: native Hebrew coverage was not qualified");
            return;
        }
        assert_eq!(faces.len(), 1, "one static face, without variable named instances");
        assert_eq!(faces[0].style, "Regular");
        assert_eq!(faces[0].bytes.len(), 66_156, "use the approved full static Regular face");
        use skrifa::raw::{ReadError, TableProvider};
        let face = skrifa::FontRef::new(faces[0].bytes).unwrap();
        assert_eq!(face.os2().unwrap().us_weight_class(), 400, "the embedded bytes must be Regular, not a renamed Thin face");
        assert!(matches!(face.fvar(), Err(ReadError::TableIsMissing(_))), "embed one static face, not variable named instances");
        let defs = super::font_definitions(&[]);
        let names: Vec<_> = defs.font_data.keys().filter(|name| name.contains("Noto Sans Hebrew")).collect();
        assert_eq!(names.len(), 1);
        for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
            assert_eq!(defs.families[&family].iter().filter(|name| *name == names[0]).count(), 1);
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(defs);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        ctx.fonts_mut(|fonts| {
            for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
                let font = egui::FontId::new(13.0, family);
                for c in "עבריתשלוםdeck42".chars() {
                    assert!(fonts.has_glyph(&font, c), "missing language-label glyph {c:?}");
                }
            }
        });
        // This checks ink and coverage only, not bidi ordering or GPOS mark positioning.
        for (c, size, ink) in drawn("עבריתשלוםdeck42") {
            assert!(ink, "{c:?} has no ink at {size} px");
        }
    }

    /// Hebrew fallback preserves logical-order editing in mixed-direction text.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_hebrew_fallback_keeps_mixed_text_editing_in_logical_order() {
        if !deckcraft_fonts::CRAFT_FONTS.iter().any(|f| f.family == "Noto Sans Hebrew") {
            assert!(option_env!("CRAFT_FONTS_REQUIRED").is_none(), "required native Hebrew face is absent");
            return;
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(super::font_definitions(&[]));
        let id = egui::Id::unique("mixed-hebrew-label-edit");
        let mut text = "deck שלום 42".to_owned();
        let frame = |text: &mut String, events: Vec<egui::Event>| {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 100.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.memory_mut(|m| m.request_focus(id));
                    ui.add(egui::TextEdit::singleline(text).id(id));
                },
            );
            output.drop_without_applying_deltas();
        };
        frame(&mut text, vec![]);
        // Character offsets remain logical even though the Hebrew glyphs are drawn right-to-left.
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(7))));
        egui::TextEdit::store_state(&ctx, id, state);
        frame(&mut text, vec![egui::Event::Text("א".into())]);
        assert_eq!(text, "deck שלאום 42");
        let state = egui::TextEdit::load_state(&ctx, id).unwrap();
        assert_eq!(state.cursor.char_range().unwrap().primary.index.0, 8);
        frame(
            &mut text,
            vec![egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
        );
        assert_eq!(text, "deck שלום 42");
        ctx.fonts_mut(|fonts| {
            let galley = fonts.layout_no_wrap(text.clone(), egui::FontId::proportional(13.0), egui::Color32::WHITE);
            let row = &galley.rows[0];
            let x = |c| row.glyphs.iter().find(|g| g.chr == c).unwrap().pos.x;
            assert!(x('ש') > x('ל') && x('ל') > x('ו') && x('ו') > x('ם'), "Hebrew paints in visual RTL order");
            assert!(x('4') < x('2'), "the adjacent number keeps its LTR order");
        });
        frame(&mut text, vec![]); // consume the atlas updates from the explicit layout above
    }

    #[test]
    fn light_checkboxes_and_slider_rails_stand_out_from_their_background() {
        // An unchecked checkbox and a slider rail are filled with the inactive widget fill and
        // have no outline, so in light mode they vanished into the white dialog (#766).
        let ctx = egui::Context::default();
        super::apply(&ctx, &super::Tokens::light());
        let v = ctx.global_style().visuals.clone();
        assert_eq!(v.widgets.inactive.bg_stroke, egui::Stroke::NONE, "the test assumes no outline");
        let fill = v.widgets.inactive.bg_fill;
        for (name, bg) in [("dialog", v.window_fill), ("panel", v.panel_fill)] {
            let diff = [fill.r().abs_diff(bg.r()), fill.g().abs_diff(bg.g()), fill.b().abs_diff(bg.b())];
            assert!(diff.iter().all(|d| *d >= 24), "control fill {fill:?} is too close to the {name} background {bg:?}");
        }
        // Hovering and pressing darken the control a step each, as they do buttons.
        let (hovered, active) = (v.widgets.hovered.bg_fill, v.widgets.active.bg_fill);
        assert!(fill.r() > hovered.r() && hovered.r() > active.r(), "idle {fill:?}, hovered {hovered:?}, active {active:?} don't darken in turn");
    }

    #[test]
    fn thin_punctuation_is_drawn_in_interface_text() {
        // En and em dashes (thin bars) were hinted down to nothing in the Japanese interface face,
        // so notes and the outline showed gaps where they were.
        for (c, size, ink) in drawn("\u{2013}\u{2014}-_\u{2026}\u{2022}\u{00b7}\u{2018}\u{2019}\u{201c}\u{201d}=~") {
            assert!(ink, "{c:?} ({:04X}) draws nothing at {size} px", c as u32);
        }
    }
    /// WCAG contrast ratio of two opaque colours.
    fn contrast(a: Color32, b: Color32) -> f32 {
        fn lum(c: Color32) -> f32 {
            let f = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
        }
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// The coral band (title bar, tab strip) stays readable in both themes: white text and the dimmer
    /// labels reach 4.5:1, the gold (Present, contextual tabs) 4.5:1 on the coral and the coral text on
    /// the gold too, and the active tab's coral name 4.5:1 on the white ribbon.
    #[test]
    fn the_band_is_readable() {
        for t in [Tokens::light(), Tokens::dark()] {
            let b = t.on_band();
            for (name, fg) in [("text", b.text), ("text_dim", b.text_dim), ("gold", b.accent)] {
                let r = contrast(fg, t.band);
                assert!(r >= 4.5, "dark={}: {name} on the band is {r:.2}:1", t.dark);
            }
            assert!(contrast(b.accent_text, b.accent) >= 4.5, "dark={}: the band's colour on gold", t.dark);
            if !t.dark {
                assert!(contrast(t.band_ink, t.card) >= 4.5, "the active tab's name on the ribbon");
            }
        }
    }

    /// Text stays readable on the gold hover and selected tints.
    #[test]
    fn text_is_readable_on_the_gold_tints() {
        for t in [Tokens::light(), Tokens::dark()] {
            for (name, bg) in [("hover", t.hover), ("pressed", t.pressed), ("selected", t.selected)] {
                let r = contrast(t.text, bg);
                assert!(r >= 4.5, "dark={}: text on {name} is {r:.2}:1", t.dark);
            }
        }
    }
}
