//! The GridCraft document model: workbooks, sheets, a copy-on-write cell store, interned
//! styles, defined names, tables, conditional formats, validation, comments, charts and print
//! settings. Pure data; calculation lives in `gridcraft-calc`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod b64;
pub mod cell;
mod cellmap;
pub mod features;
pub mod macros;
pub mod password;
pub mod preserved;
pub mod python;
pub mod rich;
pub mod sheet;
pub mod store;
pub mod style;
pub mod workbook;

pub use cell::{Cell, CellPicture, Formula};
pub use features::*;
pub use macros::*;
pub use password::PasswordHash;
pub use preserved::{Preserved, PreservedPart, PreservedRel, PreservedSheet, PreservedXml};
pub use python::{PyCode, PyOutput};
pub use rich::{RichText, RunFont, RunPart, TextRun};
pub use sheet::{DEFAULT_COL_WIDTH, DEFAULT_ROW_HEIGHT, LineIndex, Sheet, SheetUid, SheetViewMode, Visibility, points_to_chars};
pub use store::CellStore;
pub use style::{
    Alignment, BorderLine, BorderStyle, Borders, Color, Fill, Font, HAlign, NumFmt, PatternType, ReadingOrder, Style, StyleId, StyleTable, Theme,
    Underline, VAlign, VertAlign,
};
pub use workbook::{
    CalcMode, CalcSettings, DefinedName, DocProps, EQUATION_BUDGET_MESSAGE, MAX_EQUATION_LAYOUT_BYTES, PhoneticProps, PhoneticRun, PhoneticString,
    ShowObjects, Workbook, WorkbookView,
};

/// Font used for new workbooks. Only a name: renderers substitute an available open font when it
/// isn't installed. KhitKrub's default is TH Sarabun New at [`NEW_WORKBOOK_FONT_SIZE`] (owner,
/// 2026-12-06, in place of Google Sarabun 11 pt): the font Thai offices use, as KhianKrub's
/// documents. The web ships it; elsewhere it is used when installed.
pub const DEFAULT_FONT: &str = "TH Sarabun New";
/// The size new workbooks' Normal style starts at (TH Sarabun New is drawn small, so 16 pt reads
/// like 11 pt of other fonts).
pub const NEW_WORKBOOK_FONT_SIZE: f32 = 16.0;
/// The theme font a spreadsheet file means when it names none (no theme part, or a theme font
/// without a typeface): the usual Office body font. New workbooks use [`DEFAULT_FONT`] instead;
/// reading a file must not put KhitKrub's choice into someone else's workbook.
pub const FILE_THEME_FONT: &str = "Calibri";
/// The base font size: an unset size in a file, and the size [`DEFAULT_ROW_HEIGHT`] fits.
pub const DEFAULT_FONT_SIZE: f32 = 11.0;

/// The tallest a row can be made by hand or read from a file, in pixels (1500 points). Excel stops at
/// 409.5 points and shows taller rows of a file at that height; LibreOffice keeps them.
pub const MAX_ROW_HEIGHT: f32 = 2000.0;

/// The height (pixels) a row needs for one line of `size`-point text, the default height up to
/// [`DEFAULT_FONT_SIZE`]. Rows fitted to their text and sheets' default height both use it, so a
/// row of Normal-size text keeps the default height.
pub fn row_height_for_font_size(size: f32) -> f32 {
    if size <= DEFAULT_FONT_SIZE || !size.is_finite() {
        return DEFAULT_ROW_HEIGHT;
    }
    // Whole pixels, so objects anchored to rows keep whole sizes.
    (size * 1.8).max(DEFAULT_ROW_HEIGHT * size / DEFAULT_FONT_SIZE).round().min(546.0)
}
