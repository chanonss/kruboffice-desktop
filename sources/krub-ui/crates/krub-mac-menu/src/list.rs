//! An app's menus written down as constants, and turned into rows with the app's own words,
//! shortcuts and state.

use crate::{Entry, Row};

/// An entry of a menu as an app writes it. An id is a command, or a command and its parameters as
/// JSON after a space (`view.pane {"pane":"selection"}`): see [`command`].
#[derive(Clone, Copy, Debug)]
pub enum Item {
    /// English label and id, with the command's own shortcut.
    Do(&'static str, &'static str),
    /// The same with a shortcut the command table doesn't have.
    Key(&'static str, &'static str, &'static str),
    Line,
    Sub(&'static str, &'static [Item]),
    /// Entries only the app knows (recent files), by a name of its choice.
    Fill(&'static str),
}

/// What an app knows about its rows.
pub trait Source {
    /// `english` in the interface's language.
    fn label(&self, english: &str) -> String;
    /// The row for `id`: its shortcut (`keys` when the list gives one), whether it can be used now
    /// and its tick.
    fn row(&self, label: String, id: &str, keys: Option<&str>) -> Row;
    /// The entries for [`Item::Fill`].
    fn fill(&self, name: &str) -> Vec<Entry>;
}

pub fn entries(app: &impl Source, items: &[Item]) -> Vec<Entry> {
    let mut out = Vec::new();
    for item in items {
        match *item {
            Item::Do(label, id) => out.push(app.row(app.label(label), id, None).into()),
            Item::Key(label, id, keys) => out.push(app.row(app.label(label), id, Some(keys)).into()),
            Item::Line => out.push(Entry::Line),
            Item::Sub(label, inner) => out.push(Entry::Sub(app.label(label), entries(app, inner))),
            Item::Fill(name) => out.extend(app.fill(name)),
        }
    }
    out
}

/// A row's id as its command and parameters (`{}` when it has none).
pub fn command(id: &str) -> (&str, &str) {
    id.split_once(' ').unwrap_or((id, "{}"))
}
