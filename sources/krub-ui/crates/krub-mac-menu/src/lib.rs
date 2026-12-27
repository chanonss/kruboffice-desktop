//! The macOS menu bar of the KrubOffice apps.
//!
//! An app describes its menus every frame as a [`Bar`]: titles, rows with a command id, a label, a
//! shortcut, whether the row can be used now and whether it is ticked. [`MacMenu`] shows them and
//! keeps them in step, so a change of language, a new recent file or another open window needs no
//! code of its own. The first menu (About, Settings, Hide, Quit) and the standard rows of Window
//! are written here, the same in every app.
//!
//! What a chosen row does:
//! - **Clicked:** the app gets the row's id ([`Picked::Row`]) and runs the command.
//! - **Its shortcut pressed:** AppKit takes the key before the window sees it, so the app gets the
//!   key press back ([`Picked::Key`]) and gives it to the window with [`Keys`]. The key then does
//!   exactly what it does without a menu bar, whatever has the focus.
//! - [`Row::as_key`] makes a click act as the key too (Undo in a text field undoes there), and
//!   [`Row::as_row`] makes the key act as a click (Copy, Cut and Paste, which the window system
//!   turns into clipboard events).
//!
//! Only the menus themselves are macOS code; the rest builds and is tested everywhere.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod keys;
mod list;
#[cfg(target_os = "macos")]
mod native;
mod words;

pub use keys::{Keys, parse as parse_shortcut};
pub use list::{Item, Source, command, entries};
#[cfg(target_os = "macos")]
pub use native::MacMenu;

/// Ids of the rows this crate writes; an app handles the first four.
pub const ABOUT: &str = "krub.about";
pub const SETTINGS: &str = "krub.settings";
pub const UPDATES: &str = "krub.updates";
pub const QUIT: &str = "krub.quit";
/// How a row's click and its shortcut are told apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Acts {
    #[default]
    Each,
    /// A click presses the shortcut.
    AsKey,
    /// The shortcut counts as a click.
    AsRow,
}

/// One row the user can choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// What the app gets when the row is chosen; unique in the bar.
    pub id: String,
    pub label: String,
    /// `Cmd+Shift+S`: see [`Row::shortcut`].
    pub shortcut: Option<String>,
    pub enabled: bool,
    /// `Some` for a row that is ticked or not.
    pub checked: Option<bool>,
    pub acts: Acts,
}

impl Row {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Row {
        Row { id: id.into(), label: label.into(), shortcut: None, enabled: true, checked: None, acts: Acts::Each }
    }
    /// The row's shortcut. One the menu can't stand for is left out: a key without ⌘ or ⌃ (AppKit
    /// would take it from typing), and the keys of the standard rows (⌘H hides the app).
    pub fn shortcut(mut self, keys: Option<impl Into<String>>) -> Row {
        self.shortcut = keys.map(Into::into).filter(|k| parse_shortcut(k).is_some() && !keys::standard(k));
        self
    }
    pub fn enabled(mut self, on: bool) -> Row {
        self.enabled = on;
        self
    }
    pub fn checked(mut self, on: Option<bool>) -> Row {
        self.checked = on;
        self
    }
    pub fn as_key(mut self) -> Row {
        self.acts = Acts::AsKey;
        self
    }
    pub fn as_row(mut self) -> Row {
        self.acts = Acts::AsRow;
        self
    }
}

/// An entry of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Row(Row),
    Line,
    /// A submenu; greyed while it is empty.
    Sub(String, Vec<Entry>),
}

impl From<Row> for Entry {
    fn from(row: Row) -> Entry {
        Entry::Row(row)
    }
}

/// A menu with its title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub title: String,
    pub entries: Vec<Entry>,
}

/// The menu bar of one app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    /// The app's name, in About, Hide and Quit.
    pub app: String,
    /// The rows this crate writes are in Thai; otherwise in English.
    pub thai: bool,
    /// Whether the app can look for updates.
    pub updates: bool,
    /// File, Edit, View… up to the last one before Window.
    pub menus: Vec<Menu>,
    /// The app's own rows of Window, after Minimize and Zoom: its open windows, for one.
    pub window: Vec<Entry>,
    pub help: Vec<Entry>,
}

impl Bar {
    /// Every row the app wrote, submenus included.
    pub fn rows(&self) -> Vec<&Row> {
        fn walk<'a>(entries: &'a [Entry], out: &mut Vec<&'a Row>) {
            for e in entries {
                match e {
                    Entry::Row(r) => out.push(r),
                    Entry::Sub(_, inner) => walk(inner, out),
                    Entry::Line => {}
                }
            }
        }
        let mut out = Vec::new();
        for entries in self.menus.iter().map(|m| &m.entries).chain([&self.window, &self.help]) {
            walk(entries, &mut out);
        }
        out
    }

    /// What is wrong with the bar, for an app's tests: two rows with one id or one shortcut.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let (mut ids, mut keys) = (std::collections::HashSet::new(), std::collections::HashMap::new());
        for r in self.rows() {
            if !ids.insert(&r.id) {
                out.push(format!("two rows have the id {}", r.id));
            }
            if let Some((key, m)) = r.shortcut.as_deref().and_then(parse_shortcut)
                && let Some(other) = keys.insert((key, m.command, m.ctrl, m.alt, m.shift), &r.id)
            {
                out.push(format!("{} and {other} share a shortcut", r.id));
            }
        }
        out
    }
}

/// What the user chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// A row, by its id.
    Row(String),
    /// A shortcut: give it to the window with [`Keys::press`].
    Key(egui::Key, egui::Modifiers),
}
