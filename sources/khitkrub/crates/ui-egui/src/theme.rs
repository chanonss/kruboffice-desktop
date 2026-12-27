//! Design tokens and fonts.
//!
//! Colours are our own, tuned to read like a modern desktop spreadsheet. Fonts come from egui's
//! bundled faces and the operating system at runtime: the UI uses the platform UI font, cells use
//! the best available match for the workbook font (Calibri/Carlito/Aptos/Arial…), and egui's
//! bundled Ubuntu/Hack/egui-icons and monochrome emoji faces are the last resort. A build with
//! `CRAFT_FONTS_DIR` also embeds the permitted OFL craft-fonts faces (barred Adobe/Source/Noto CJK
//! families never enter it, and a web build keeps only its explicit allowlist). Native builds opt
//! into craft-fonts' OFL LXGW Chinese face, so a host without a Han system face still draws Chinese
//! interface text; no font file is stored in this repo.
//!
//! Chrome colours belong in [`Tokens`], each with a light and a dark value; colours
//! drawn on the sheet keep their light value in both themes, because the sheet stays white. The
//! foreground/background pairs are listed in `contrast_tests`, which holds them to WCAG 2 (4.5:1
//! for text, 3:1 for glyphs) in both themes: a new token goes there too.

use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
use egui::epaint::text::Blob;
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, Ui, Visuals};

mod font_fallback;
mod font_setup;
mod pdf_faces;

pub use font_fallback::symbol_face_installed;
#[cfg(test)]
use font_fallback::{
    PREFERRED_ARABIC, arabic, cjk_han_japanese, cjk_han_simplified, cjk_hangul, fallback_faces, hebrew, lao, load_faces, preferred_file,
    symbols_more, thai,
};
#[cfg(all(test, unix, not(target_os = "macos")))]
use font_fallback::{covers_arabic, fontconfig_arabic, parse_fc_match};
use font_setup::pick;
pub use font_setup::{
    CELL, CELL_BOLD, CELL_BOLD_ITALIC, CELL_ITALIC, CraftFont, FontKey, HanOrder, HostFace, MATH, MATH_BOLD, MATH_ITALIC, MONO, SERIF, UI, UI_BOLD,
    UI_FONT, UI_FONT_CREDIT, UI_FONT_URL, USES_UI_FONT, WEB_SYSTEM_UI_LATIN, WEB_SYSTEM_UI_THAI, add_host_faces, available_text, cell_family,
    cell_slanted, cell_text_width, chinese_font_loaded, craft_font_scripts, craft_fonts_cover, craft_fonts_loaded, craft_fonts_required,
    font_definitions, font_definitions_for_language, font_definitions_with, font_key, pinned_font_definitions, set_host_faces, symbol_fallback,
    sync_pdf_faces, system_ui_fonts_loaded, ui_bold, ui_font,
};
#[cfg(test)]
use font_setup::{candidates, craft_font_faces, font_definitions_impl, try_load};
#[cfg(test)]
pub(crate) use font_setup::{drop_unparseable_fonts, font_parses};
pub use pdf_faces::prepare as prepare_pdf_faces;
pub use pdf_faces::register_used as register_pdf_families;

/// The ribbon bar's visual style (File › Options › Display › Ribbon, `ui.ribbonStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "String", into = "String")]
pub enum RibbonStyle {
    /// Style 1 (default): Full seamless frosted translucent sheet across both the tab strip and icon capsules.
    #[default]
    FullGlass,
    /// Style 2: KrubOffice's coloured top band + seamless frosted pill capsules.
    NavyBubbles,
    /// Style 3: KrubOffice's coloured top band + a single continuous translucent icon bar.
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

    /// The English label (translated with `i18n` where shown).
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

/// KhitKrub's teal, the app icon's background (as KhianKrub's band is its icon's navy): the title bar
/// and tab strip in the light theme.
pub const BAND_TEAL: Color32 = Color32::from_rgb(0x0F, 0x6E, 0x56);
/// The band in the dark theme: the same teal, darker.
pub const BAND_TEAL_DARK: Color32 = Color32::from_rgb(0x09, 0x50, 0x40);
/// The icon's gold, lightened so it reaches 4.5:1 on the teal (the icon's own `#F2B705` is only 3.4:1):
/// what stands out on the band (contextual tabs, the AutoSave switch).
pub const BAND_GOLD: Color32 = Color32::from_rgb(0xFF, 0xDA, 0x5C);
/// Marks a Ui as part of the band (its text colour override): [`Tokens::of`] then gives the band's
/// colours to everything drawn in it, while a menu opened from it (its own layer, with the context's
/// style) keeps the normal ones.
const BAND_MARK: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFE);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    /// The band at the top: the title bar, the tab strip and the File page's side menu.
    pub band: Color32,
    /// The band's light-theme colour, as text on the gold accent and on the white active tab.
    pub band_ink: Color32,
    /// A selected or switched-on button, tile or row (a tint of the icon's gold) and its outline.
    pub selected: Color32,
    pub selected_border: Color32,
    /// Draw icons in one colour (on the coloured band, where their fixed accent colours would not show).
    pub flat_icons: bool,
    pub window: Color32,
    pub ribbon: Color32,
    pub ribbon_border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_disabled: Color32,
    pub accent: Color32,
    pub accent_dark: Color32,
    pub accent_soft: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub separator: Color32,
    pub grid_bg: Color32,
    /// Behind the pages in Page Layout view.
    pub desk: Color32,
    pub gridline: Color32,
    pub header_bg: Color32,
    pub header_text: Color32,
    pub header_line: Color32,
    pub header_sel_bg: Color32,
    pub header_sel_text: Color32,
    pub header_all_bg: Color32,
    pub sel_fill: Color32,
    /// The tint over the active cell's row (File ▸ Options ▸ General).
    pub active_row: Color32,
    pub sel_border: Color32,
    pub input_bg: Color32,
    pub input_border: Color32,
    pub tab_bar: Color32,
    pub tab_active: Color32,
    pub status_bar: Color32,
    pub cell_text: Color32,
    pub menu_bg: Color32,
    pub shadow: Color32,
    pub danger: Color32,
    /// Background error checking: the corner triangle, and the warning button's diamond and mark.
    pub error_check_green: Color32,
    pub warning_fill: Color32,
    pub warning_ink: Color32,
    /// Info-bar (notice strip) fills, by severity.
    pub notice_warn_bg: Color32,
    pub notice_warn_border: Color32,
    pub notice_info_bg: Color32,
    pub notice_info_border: Color32,
    /// Text and glyphs drawn on an `accent` fill (primary buttons, switched-on toggles).
    pub on_accent: Color32,
    /// The category palette, indexed by [`Cat`]: the coloured parts of icons, gallery highlights.
    pub cat: [Color32; 8],
    /// The page colour inside icons (documents, cells, clipboards).
    pub paper: Color32,
    /// Reference colours for formulas edited in the window-coloured formula bar.
    pub ref_colors: [Color32; 8],
    /// Reference colours on the sheet (outlines and the in-cell editor). The sheet stays white.
    pub sheet_ref_colors: [Color32; 8],
    /// Code colours in the code editor (and the window-coloured fields it sits in).
    pub syntax: Syntax,
    /// The message box warning disc and its glyph.
    pub warning: Color32,
    pub on_warning: Color32,
    /// Controls drawn on the sheet (filter and validation buttons, object handles). They follow
    /// the sheet, so they are light in both themes.
    pub sheet_control_bg: Color32,
    pub sheet_control_border: Color32,
    pub sheet_control_text: Color32,
    /// A placeholder fill on the sheet (a picture that has not loaded), and a form slider's track.
    pub sheet_track: Color32,
    /// A form slider's thumb.
    pub sheet_thumb: Color32,
    /// A form button or spin arrow under the pointer, and pressed.
    pub sheet_control_hover: Color32,
    pub sheet_control_pressed: Color32,
    /// The filled part of a form slider's track (from the minimum to the thumb).
    pub sheet_fill: Color32,
    /// The ring around the form control that takes the arrow keys.
    pub sheet_focus: Color32,
    /// The macro recording dot (Record Macro, the status bar).
    pub recording: Color32,
    /// A breakpoint dot in the macro step editor's gutter.
    pub breakpoint: Color32,
    /// Macro overlays on the sheet (Check and debugging): the inputs, the cells the macro writes,
    /// the cells it would write over, and the current step's target. Sheet colours.
    pub sheet_macro_input: Color32,
    pub sheet_macro_footprint: Color32,
    pub sheet_macro_conflict: Color32,
    pub sheet_macro_target: Color32,
    /// The PY badge in the formula bar (Python mode) and its text.
    pub badge_py: Color32,
    pub on_badge: Color32,
    /// The PY tag on a Python cell and its text. They follow the sheet, so they are the same in
    /// both themes.
    pub sheet_py_tag: Color32,
    pub on_sheet_py_tag: Color32,
    /// Trace arrows on the sheet: precedents and dependents, and the links Trace Error follows
    /// between cells showing an error. Sheet colours.
    pub sheet_trace_arrow: Color32,
    pub sheet_trace_error: Color32,
}

/// The eight category colours, in the order of [`Tokens::cat`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cat {
    Blue,
    Green,
    Orange,
    Red,
    Purple,
    Teal,
    Amber,
    Slate,
}

impl Cat {
    pub const ALL: [Cat; 8] = [Cat::Blue, Cat::Green, Cat::Orange, Cat::Red, Cat::Purple, Cat::Teal, Cat::Amber, Cat::Slate];
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Reference colours on the white sheet, the same in both themes (the sheet does not follow the
/// theme). The light theme's formula bar is white too, so it uses them as well.
const SHEET_REF_COLORS: [Color32; 8] =
    [rgb(0x2E6FD8), rgb(0xD03C3C), rgb(0x7A4FC9), rgb(0x23803D), rgb(0xB5531A), rgb(0x16798A), rgb(0xB83B8E), rgb(0x77681A)];
/// Macro overlays on the sheet, the same in both themes (the sheet stays white).
const SHEET_MACRO_INPUT: Color32 = rgb(0x2E6FD8);
const SHEET_MACRO_FOOTPRINT: Color32 = rgb(0x23803D);
const SHEET_MACRO_CONFLICT: Color32 = rgb(0xC42B1C);
const SHEET_MACRO_TARGET: Color32 = rgb(0x6B3FC0);
/// Trace arrows on the sheet, the same in both themes.
const SHEET_TRACE_ARROW: Color32 = rgb(0x1F5FC9);
const SHEET_TRACE_ERROR: Color32 = rgb(0xD13438);

/// Code colours for one background; plain text uses the surface's own text colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Syntax {
    pub keyword: Color32,
    pub string: Color32,
    pub number: Color32,
    pub comment: Color32,
    pub builtin: Color32,
}

const LIGHT_SYNTAX: Syntax =
    Syntax { keyword: rgb(0x0B57B3), string: rgb(0xA3361B), number: rgb(0x157A5A), comment: rgb(0x6B7280), builtin: rgb(0x7B3FB5) };
const DARK_SYNTAX: Syntax =
    Syntax { keyword: rgb(0x6FAEFF), string: rgb(0xF09A7A), number: rgb(0x7FD1A8), comment: rgb(0x9AA3AE), builtin: rgb(0xC69BF2) };
const SHEET_CONTROL_BG: Color32 = rgb(0xF3F3F3);
const SHEET_CONTROL_BORDER: Color32 = rgb(0x8A8A8A);
const SHEET_CONTROL_TEXT: Color32 = rgb(0x1F1F1F);
const SHEET_TRACK: Color32 = rgb(0xD6D6D6);
const SHEET_THUMB: Color32 = rgb(0x6B6B6B);
const SHEET_CONTROL_HOVER: Color32 = rgb(0xE4E4E4);
const SHEET_CONTROL_PRESSED: Color32 = rgb(0xCFCFCF);
const SHEET_FILL: Color32 = rgb(0x107C41);
const SHEET_FOCUS: Color32 = rgb(0x107C41);
/// The PY tag on Python cells: a deep green, white text on it.
const SHEET_PY_TAG: Color32 = rgb(0x1E6E4E);

impl Tokens {
    pub fn light() -> Tokens {
        Tokens::palette(false)
    }

    pub fn dark() -> Tokens {
        Tokens::palette(true)
    }

    /// One palette for both modes: each colour is written once, with its light and dark values.
    fn palette(dark: bool) -> Tokens {
        Tokens {
            dark,
            band: pick(dark, BAND_TEAL, BAND_TEAL_DARK),
            band_ink: BAND_TEAL,
            selected: pick(dark, rgb(0xFC_EAB0), rgb(0x4D_421C)),
            selected_border: pick(dark, rgb(0xE0_A800), rgb(0xC9_9608)),
            flat_icons: false,
            window: pick(dark, Color32::from_rgb(0xF3, 0xF3, 0xF3), Color32::from_rgb(0x29, 0x29, 0x29)),
            ribbon: pick(dark, Color32::from_rgb(0xFF, 0xFF, 0xFF), Color32::from_rgb(0x33, 0x33, 0x33)),
            ribbon_border: pick(dark, Color32::from_rgb(0xE3, 0xE3, 0xE3), Color32::from_rgb(0x40, 0x40, 0x40)),
            text: pick(dark, Color32::from_rgb(0x24, 0x24, 0x24), Color32::from_rgb(0xEE, 0xEE, 0xEE)),
            text_dim: pick(dark, Color32::from_rgb(0x61, 0x61, 0x61), Color32::from_rgb(0xB0, 0xB0, 0xB0)),
            text_disabled: pick(dark, Color32::from_rgb(0xB0, 0xB0, 0xB0), Color32::from_rgb(0x70, 0x70, 0x70)),
            accent: pick(dark, BAND_TEAL, rgb(0x4F_C8A4)),
            accent_dark: pick(dark, rgb(0x0B_5A47), rgb(0x2F_A588)),
            accent_soft: pick(dark, rgb(0xD5_EDE5), rgb(0x1F_4A3F)),
            // Hover, pressed and selected are tints of the icon's gold.
            hover: pick(dark, rgb(0xFD_F3D2), rgb(0x40_3A28)),
            pressed: pick(dark, rgb(0xFA_E39C), rgb(0x57_4B24)),
            separator: pick(dark, Color32::from_rgb(0xE0, 0xE0, 0xE0), Color32::from_rgb(0x48, 0x48, 0x48)),
            grid_bg: Color32::WHITE,
            desk: pick(dark, Color32::from_rgb(0xDE, 0xDE, 0xDE), Color32::from_rgb(0x3A, 0x3A, 0x3A)),
            gridline: Color32::from_rgb(0xE1, 0xE1, 0xE1),
            header_bg: pick(dark, Color32::from_rgb(0xF8, 0xF8, 0xF8), Color32::from_rgb(0x30, 0x30, 0x30)),
            header_text: pick(dark, Color32::from_rgb(0x42, 0x42, 0x42), Color32::from_rgb(0xCC, 0xCC, 0xCC)),
            header_line: pick(dark, Color32::from_rgb(0xD6, 0xD6, 0xD6), Color32::from_rgb(0x45, 0x45, 0x45)),
            header_sel_bg: pick(dark, Color32::from_rgb(0xE1, 0xE1, 0xE1), Color32::from_rgb(0x45, 0x45, 0x45)),
            header_sel_text: pick(dark, rgb(0x0B_5A47), rgb(0x7B_DCC0)),
            header_all_bg: pick(dark, rgb(0xC9_E8DE), rgb(0x2B_5A4C)),
            sel_fill: pick(dark, Color32::from_rgba_unmultiplied(0x0F, 0x6E, 0x56, 0x1C), Color32::from_rgba_unmultiplied(0x0F, 0x6E, 0x56, 0x30)),
            active_row: pick(dark, Color32::from_rgba_unmultiplied(0x0F, 0x6E, 0x56, 0x2C), Color32::from_rgba_unmultiplied(0x7B, 0xDC, 0xC0, 0x30)),
            sel_border: BAND_TEAL,
            input_bg: pick(dark, Color32::WHITE, Color32::from_rgb(0x1F, 0x1F, 0x1F)),
            input_border: pick(dark, Color32::from_rgb(0xD1, 0xD1, 0xD1), Color32::from_rgb(0x50, 0x50, 0x50)),
            tab_bar: pick(dark, Color32::from_rgb(0xF3, 0xF3, 0xF3), Color32::from_rgb(0x29, 0x29, 0x29)),
            tab_active: pick(dark, Color32::WHITE, Color32::from_rgb(0x3A, 0x3A, 0x3A)),
            status_bar: pick(dark, Color32::from_rgb(0xF3, 0xF3, 0xF3), Color32::from_rgb(0x29, 0x29, 0x29)),
            cell_text: Color32::BLACK,
            menu_bg: pick(dark, Color32::WHITE, Color32::from_rgb(0x30, 0x30, 0x30)),
            shadow: pick(dark, Color32::from_black_alpha(40), Color32::from_black_alpha(90)),
            danger: pick(dark, Color32::from_rgb(0xC4, 0x2B, 0x1C), Color32::from_rgb(0xFF, 0x95, 0x85)),
            error_check_green: pick(dark, Color32::from_rgb(0x1E, 0x8E, 0x3E), Color32::from_rgb(0x4C, 0xC2, 0x6B)),
            warning_fill: Color32::from_rgb(0xF2, 0xB7, 0x05),
            warning_ink: Color32::BLACK,
            notice_warn_bg: pick(dark, Color32::from_rgb(0xFF, 0xF4, 0xCE), Color32::from_rgb(0x4A, 0x3F, 0x1E)),
            notice_warn_border: pick(dark, Color32::from_rgb(0xF0, 0xC3, 0x6E), Color32::from_rgb(0x7A, 0x67, 0x30)),
            notice_info_bg: pick(dark, Color32::from_rgb(0xEA, 0xF2, 0xFB), Color32::from_rgb(0x24, 0x33, 0x44)),
            notice_info_border: pick(dark, Color32::from_rgb(0xB9, 0xD2, 0xEC), Color32::from_rgb(0x3B, 0x55, 0x72)),
            on_accent: pick(dark, Color32::WHITE, rgb(0x072B22)),
            cat: pick(
                dark,
                [rgb(0x2F6FCF), rgb(0x1E8A4C), rgb(0xC8601A), rgb(0xC8372D), rgb(0x8350C8), rgb(0x13808A), rgb(0x9C6C00), rgb(0x5A6B7D)],
                [rgb(0x6EA8F7), rgb(0x5CC587), rgb(0xF0965A), rgb(0xF07B6E), rgb(0xB394EE), rgb(0x4CC7CF), rgb(0xF2C14E), rgb(0xA9B6C4)],
            ),
            paper: pick(dark, Color32::WHITE, rgb(0x454545)),
            ref_colors: pick(
                dark,
                SHEET_REF_COLORS,
                [rgb(0x6FA3F5), rgb(0xF27C7C), rgb(0xB394EE), rgb(0x6CCB85), rgb(0xF0A061), rgb(0x5CC9DA), rgb(0xE77FC4), rgb(0xD4C25A)],
            ),
            sheet_ref_colors: SHEET_REF_COLORS,
            syntax: pick(dark, LIGHT_SYNTAX, DARK_SYNTAX),
            warning: rgb(0xF2C32E),
            on_warning: rgb(0x1F1F1F),
            sheet_control_bg: SHEET_CONTROL_BG,
            sheet_control_border: SHEET_CONTROL_BORDER,
            sheet_control_text: SHEET_CONTROL_TEXT,
            sheet_track: SHEET_TRACK,
            sheet_thumb: SHEET_THUMB,
            sheet_control_hover: SHEET_CONTROL_HOVER,
            sheet_control_pressed: SHEET_CONTROL_PRESSED,
            sheet_fill: SHEET_FILL,
            sheet_focus: SHEET_FOCUS,
            recording: pick(dark, rgb(0xC42B1C), rgb(0xF1705F)),
            breakpoint: pick(dark, rgb(0xD13438), rgb(0xF1707A)),
            sheet_macro_input: SHEET_MACRO_INPUT,
            sheet_macro_footprint: SHEET_MACRO_FOOTPRINT,
            sheet_macro_conflict: SHEET_MACRO_CONFLICT,
            sheet_macro_target: SHEET_MACRO_TARGET,
            badge_py: pick(dark, SHEET_PY_TAG, rgb(0x5CBF94)),
            on_badge: pick(dark, Color32::WHITE, rgb(0x0B1F17)),
            sheet_py_tag: SHEET_PY_TAG,
            on_sheet_py_tag: Color32::WHITE,
            sheet_trace_arrow: SHEET_TRACE_ARROW,
            sheet_trace_error: SHEET_TRACE_ERROR,
        }
    }

    pub fn get(ctx: &egui::Context) -> Tokens {
        let mut t = if ctx.global_style().visuals.dark_mode { Tokens::dark() } else { Tokens::light() };
        // On the see-through panel dim text would be too faint over what shows behind it.
        if krub_icons::kit::on_glass(ctx) {
            t.text_dim = t.text;
        }
        t
    }

    /// The colours for `ui`: the band's inside the title bar and tab row ([`band_ui`]), else
    /// [`Tokens::get`]'s.
    pub fn of(ui: &Ui) -> Tokens {
        let t = Tokens::get(ui.ctx());
        if ui.visuals().override_text_color == Some(BAND_MARK) { t.on_band() } else { t }
    }

    /// The colours on the teal band: white text and icons, lighter teal for hover, the gold for what
    /// is selected or stands out.
    pub fn on_band(&self) -> Tokens {
        let base = self.band;
        let white = |a: u8| base.lerp_to_gamma(Color32::WHITE, f32::from(a) / 255.0);
        Tokens {
            text: Color32::WHITE,
            text_dim: white(0xD8),
            text_disabled: white(0x80),
            separator: white(0x50),
            hover: white(0x30),
            pressed: white(0x48),
            selected: white(0x48),
            selected_border: BAND_GOLD,
            flat_icons: true,
            accent: BAND_GOLD,
            on_accent: self.band_ink,
            ..*self
        }
    }

    /// One colour of the category palette.
    pub fn cat(&self, c: Cat) -> Color32 {
        self.cat.get(c as usize).copied().unwrap_or(self.text)
    }

    /// The reference colour for a formula's `index`-th reference, on the bar or on the sheet.
    pub fn ref_color(&self, index: usize, on_sheet: bool) -> Color32 {
        let set = if on_sheet { &self.sheet_ref_colors } else { &self.ref_colors };
        set.get(index % set.len()).copied().unwrap_or(self.text)
    }
}

/// Makes `ui` part of the teal band: white text, band hover colours, and [`Tokens::of`] giving the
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
        w.bg_stroke.color = if fill == Color32::TRANSPARENT { Color32::TRANSPARENT } else { b.separator };
    }
}

/// WCAG 2 relative luminance of an opaque colour.
pub fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG 2 contrast ratio between two opaque colours (1 to 21).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Installs light and dark token visuals in both theme slots, keeps the 2-3 px widget and 8-10 px window/menu corner radii from 0.36, and sets spacing, text styles and the active theme.
pub fn apply(ctx: &egui::Context, dark: bool) {
    krub_icons::kit::set_heading(ctx, BAND_TEAL);
    // Install both palettes before System can switch between the style slots.
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark = theme == egui::Theme::Dark;
        let t = if dark { Tokens::dark() } else { Tokens::light() };
        let mut v = if dark { Visuals::dark() } else { Visuals::light() };
        v.panel_fill = t.window;
        v.window_fill = t.menu_bg;
        v.extreme_bg_color = t.input_bg;
        v.selection.bg_fill = t.accent_soft;
        v.selection.stroke = Stroke::new(1.0, t.accent);
        v.hyperlink_color = t.accent;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, t.text);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, t.text);
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.hovered.weak_bg_fill = t.hover;
        v.widgets.active.weak_bg_fill = t.pressed;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, t.input_border);
        v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(10);
        v.widgets.inactive.corner_radius = egui::CornerRadius::same(12);
        v.widgets.hovered.corner_radius = egui::CornerRadius::same(12);
        v.widgets.active.corner_radius = egui::CornerRadius::same(12);
        v.widgets.open.corner_radius = egui::CornerRadius::same(12);
        v.window_corner_radius = egui::CornerRadius::same(12);
        v.menu_corner_radius = egui::CornerRadius::same(10);
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: t.shadow };
        ctx.set_visuals_of(theme, v);
    }
    ctx.options_mut(|o| o.fallback_theme = egui::Theme::Light);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.text_styles.insert(egui::TextStyle::Body, ui_font(13.0));
        s.text_styles.insert(egui::TextStyle::Button, ui_font(13.0));
        s.text_styles.insert(egui::TextStyle::Small, ui_font(11.0));
        s.text_styles.insert(egui::TextStyle::Heading, ui_bold(18.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::new(12.0, FontFamily::Name(MONO.into())));
    });
}

/// Model colour → egui colour.
pub fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

#[cfg(test)]
mod contrast_tests {
    use super::*;

    /// Body text needs 4.5:1 (WCAG AA); glyphs, icons and other graphics need 3:1.
    const TEXT: f32 = 4.5;
    const GLYPH: f32 = 3.0;

    /// Every foreground/background pair the chrome draws: ribbon, popups, dialogs, panes, formula
    /// bar, status bar, plus the colours that sit on the white sheet.
    fn pairs(t: &Tokens) -> Vec<(String, Color32, Color32, f32)> {
        let mut v: Vec<(String, Color32, Color32, f32)> = Vec::new();
        let mut add = |name: &str, fg: Color32, bg: Color32, min: f32| v.push((name.to_string(), fg, bg, min));
        let surfaces = [
            ("window", t.window),
            ("ribbon", t.ribbon),
            ("menu", t.menu_bg),
            ("input", t.input_bg),
            ("status bar", t.status_bar),
            ("tab bar", t.tab_bar),
            ("active tab", t.tab_active),
            ("hover", t.hover),
            ("selected", t.selected),
        ];
        for (name, bg) in surfaces {
            add(&format!("text on {name}"), t.text, bg, TEXT);
            add(&format!("dim text on {name}"), t.text_dim, bg, TEXT);
            add(&format!("accent glyph on {name}"), t.accent, bg, GLYPH);
            add(&format!("danger on {name}"), t.danger, bg, TEXT);
        }
        add("text on pressed", t.text, t.pressed, TEXT);
        // The teal band (title bar, tab strip, File side menu): white text and the dimmer labels, the
        // gold accent (contextual tabs, the AutoSave switch), the band's ink on the gold and on the
        // white active tab, and the outline of a selected button on the band's own colours.
        let b = t.on_band();
        add("text on the band", b.text, t.band, TEXT);
        add("dim text on the band", b.text_dim, t.band, TEXT);
        add("gold on the band", b.accent, t.band, TEXT);
        add("band ink on gold", b.on_accent, b.accent, TEXT);
        add("band ink on the active tab", t.band_ink, t.ribbon, if t.dark { 0.0 } else { TEXT });
        add("selected outline on selected", t.selected_border, t.selected, 1.5);
        add("selected outline on the ribbon", t.selected_border, t.ribbon, 1.5);
        add("accent text (File, contextual tabs) on window", t.accent, t.window, TEXT);
        for (name, bg) in [("ribbon", t.ribbon), ("menu", t.menu_bg), ("hover", t.hover), ("pressed", t.pressed)] {
            for c in Cat::ALL {
                add(&format!("{c:?} icon colour on {name}"), t.cat(c), bg, GLYPH);
            }
        }
        add("icon stroke on paper", t.text, t.paper, GLYPH);
        add("on_accent on accent", t.on_accent, t.accent, TEXT);
        add("warning glyph", t.on_warning, t.warning, TEXT);
        add("notice text (warning)", t.text, t.notice_warn_bg, TEXT);
        add("notice text (info)", t.text, t.notice_info_bg, TEXT);
        add("header text", t.header_text, t.header_bg, TEXT);
        add("selected header text", t.header_sel_text, t.header_sel_bg, TEXT);
        for (i, c) in t.ref_colors.iter().enumerate() {
            add(&format!("formula bar reference {i}"), *c, t.input_bg, TEXT);
        }
        let s = t.syntax;
        for (name, c) in [("keyword", s.keyword), ("string", s.string), ("number", s.number), ("comment", s.comment), ("builtin", s.builtin)] {
            add(&format!("code {name} on input"), c, t.input_bg, TEXT);
        }
        // On the sheet.
        add("cell text", t.cell_text, t.grid_bg, TEXT);
        for (i, c) in t.sheet_ref_colors.iter().enumerate() {
            add(&format!("sheet reference {i}"), *c, t.grid_bg, TEXT);
        }
        add("selection border on sheet", t.sel_border, t.grid_bg, GLYPH);
        add("sheet control text", t.sheet_control_text, t.sheet_control_bg, TEXT);
        add("sheet control border on sheet", t.sheet_control_border, t.grid_bg, GLYPH);
        add("slider thumb on track", t.sheet_thumb, t.sheet_track, GLYPH);
        add("sheet control text on hover", t.sheet_control_text, t.sheet_control_hover, TEXT);
        add("sheet control text when pressed", t.sheet_control_text, t.sheet_control_pressed, TEXT);
        add("slider fill on sheet", t.sheet_fill, t.grid_bg, GLYPH);
        add("slider fill on track", t.sheet_fill, t.sheet_track, GLYPH);
        add("control focus ring on sheet", t.sheet_focus, t.grid_bg, GLYPH);
        add("recording dot on ribbon", t.recording, t.ribbon, GLYPH);
        add("recording dot on status bar", t.recording, t.status_bar, GLYPH);
        for (name, c) in [
            ("macro input", t.sheet_macro_input),
            ("macro footprint", t.sheet_macro_footprint),
            ("macro conflict", t.sheet_macro_conflict),
            ("macro target", t.sheet_macro_target),
        ] {
            add(&format!("{name} outline on sheet"), c, t.grid_bg, GLYPH);
        }
        add("trace arrow on sheet", t.sheet_trace_arrow, t.grid_bg, GLYPH);
        add("trace error arrow on sheet", t.sheet_trace_error, t.grid_bg, GLYPH);
        // The macro step editor: breakpoint dots in the gutter, error markers, the current step.
        add("breakpoint on window", t.breakpoint, t.window, GLYPH);
        add("breakpoint on current step", t.breakpoint, t.accent_soft, GLYPH);
        add("text on current step", t.text, t.accent_soft, TEXT);
        add("current step arrow", t.accent, t.accent_soft, GLYPH);
        add("error marker on window", t.danger, t.window, GLYPH);
        add("PY badge text", t.on_badge, t.badge_py, TEXT);
        add("PY badge on window", t.badge_py, t.window, GLYPH);
        add("PY badge on input", t.badge_py, t.input_bg, GLYPH);
        add("PY tag text", t.on_sheet_py_tag, t.sheet_py_tag, TEXT);
        add("PY tag on sheet", t.sheet_py_tag, t.grid_bg, GLYPH);
        v
    }

    #[test]
    fn token_pairs_meet_wcag_contrast_in_both_themes() {
        let mut failures = Vec::new();
        for t in [Tokens::light(), Tokens::dark()] {
            for (name, fg, bg, min) in pairs(&t) {
                let ratio = contrast(fg, bg);
                if ratio < min {
                    failures.push(format!("{} theme: {name} is {ratio:.2}:1, needs {min}:1", if t.dark { "dark" } else { "light" }));
                }
            }
        }
        assert!(failures.is_empty(), "contrast failures:\n{}", failures.join("\n"));
    }

    #[test]
    fn contrast_matches_wcag_reference_values() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.001);
        // #767676 on white is the classic 4.54:1 grey.
        assert!((contrast(rgb(0x767676), Color32::WHITE) - 4.54).abs() < 0.01);
    }

    #[test]
    fn sheet_tokens_follow_the_sheet_not_the_theme() {
        let (l, d) = (Tokens::light(), Tokens::dark());
        assert_eq!(l.grid_bg, d.grid_bg);
        assert_eq!(l.sheet_ref_colors, d.sheet_ref_colors);
        assert_eq!(
            (l.sheet_control_bg, l.sheet_control_border, l.sheet_control_text, l.sheet_track),
            (d.sheet_control_bg, d.sheet_control_border, d.sheet_control_text, d.sheet_track)
        );
        assert_eq!(
            (l.sheet_thumb, l.sheet_control_hover, l.sheet_control_pressed, l.sheet_fill, l.sheet_focus),
            (d.sheet_thumb, d.sheet_control_hover, d.sheet_control_pressed, d.sheet_fill, d.sheet_focus)
        );
        assert_eq!(
            (l.sheet_macro_input, l.sheet_macro_footprint, l.sheet_macro_conflict, l.sheet_macro_target),
            (d.sheet_macro_input, d.sheet_macro_footprint, d.sheet_macro_conflict, d.sheet_macro_target)
        );
        assert_eq!((l.sheet_trace_arrow, l.sheet_trace_error), (d.sheet_trace_arrow, d.sheet_trace_error));
        for c in Cat::ALL {
            assert_ne!(l.cat(c), d.cat(c), "{c:?} has a dark-mode value of its own");
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
