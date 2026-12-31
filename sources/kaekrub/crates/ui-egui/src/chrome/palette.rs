//! KaeKrub's command palette (draft `12-search`): the framework palette's dialog face, laid out as the draft draws it.
//!
//! Adapted from craft-libs' `CommandPalette` (`ui-patterns/src/patterns/panels/palette.rs`, our own framework), whose
//! width, row icons, headings and highlight are not open to an app: a wider box, each row's icon, a Tools heading over
//! the matches and an In this document heading over the find row, the lead row in KaeKrub's gold, and a hint of what to
//! try under the list. The search, the keys, the modal box and firing the picked command are the framework's.

use std::hash::{Hash as _, Hasher as _};
use std::sync::{Arc, LazyLock};

use craft::behavior::IconId;
use craft::behavior::{DisplayOrder, ItemSource, Selection};
use craft::keymap::CommandRef;
use craft::ui::contract::Props as _;
use craft::ui::contract::overlay::{OverlayFit, ViewportShare};
use craft::ui::contract::{Bind, CollectionEvent, Overlay, Politeness, Show as _, ShowCollection as _, ShowContainer as _, Sizing, announce};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::Stack;
use craft::ui::list::{List, ListRow};
use craft::ui::menu::HelpEntry;
use craft::ui::menu::search::search_order;
use craft::ui::patterns::panels::PanelWords;
use craft::ui::popover::Popover;
use craft::ui::primitives::IconSpec;
use craft::ui::runtime::commands::{self, FireSource};
use craft::ui::runtime::env::{Env, EnvView, Label, ThemeScope, WordTemplate};
use craft::ui::runtime::memory::Remember as _;
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;

/// The box's least width in points: the draft's search box spans the page under it.
const WIDTH: f32 = 620.0;
/// The box's widest share of the window; its height is capped at the same share of the window's height.
const SHARE: ViewportShare = ViewportShare::new(0.7, 0.7);

/// What the palette is asked to show.
pub(crate) struct PaletteSpec<'a> {
    pub label: Label,
    pub entries: &'a [HelpEntry],
    /// The heading and the commands of the empty query.
    pub suggested: (Label, Vec<CommandRef>),
    /// The heading over a query's matches.
    pub found: Label,
    /// The heading over the find row, and the find row's text with the query as `{text}`; `None` without a document.
    pub fallback: Option<(Label, WordTemplate)>,
    /// The line of examples under the list.
    pub hint: Label,
}

/// What a pass of the palette chose: the command it fired, or the query the find row handed back.
#[derive(Default)]
pub(crate) struct Picked {
    pub command: Option<CommandRef>,
    pub fallback: Option<String>,
}

/// The query, the active row and the number of results last announced, kept while the box is open.
#[derive(Clone, Default)]
struct Session {
    query: String,
    selection: Selection<Line>,
    announced: Option<usize>,
}

/// A row of the list: a heading, a command by its position in the entries, or the find row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Line {
    #[default]
    Suggested,
    Found,
    InDocument,
    Entry(usize),
    Fallback,
}

/// KaeKrub's theme with the command highlight in the selection's gold, dark ink on it: the palette's lead row as the
/// draft draws it. The search field's outline keeps the cinnabar focus line.
static GOLD_LEAD: LazyLock<Option<Arc<craft::theme::ThemeDef>>> = LazyLock::new(|| {
    let mut file: serde_json::Value = serde_json::from_slice(include_bytes!("../../themes/kaekrub-cinnabar.json")).ok()?;
    let lead = |tokens: &mut serde_json::Value| {
        let (Some(selected), Some(ink)) = (tokens.get("state.selected").cloned(), tokens.get("text.normal").cloned()) else { return };
        tokens["accent.solid"] = selected;
        tokens["text.on_accent"] = ink;
    };
    for path in [&["light"][..], &["dark"], &["apps", "pdfcraft", "light"], &["apps", "pdfcraft", "dark"]] {
        let mut at = &mut file;
        for key in path {
            at = at.get_mut(*key)?;
        }
        lead(at);
    }
    let bytes = serde_json::to_vec(&file).ok()?;
    craft::theme::format::parse(&bytes).ok().map(|parsed| Arc::new(parsed.theme))
});

/// Shows the palette while `open` is true and fires the command picked in it.
pub(crate) fn show(ui: &mut egui::Ui, spec: &PaletteSpec<'_>, open: &mut bool) -> Picked {
    let ctx = ui.ctx().clone();
    let env = Env::of(ui);
    let words = env.words::<PanelWords>();
    let list_id = ui.scope_id().with("kaekrub-palette-rows");
    let mut picked = Picked::default();
    Popover::new(spec.label.clone(), Bind::bound(open))
        .collection_body()
        .overlay(|_| {
            let mut overlay = Overlay::modal();
            overlay.fit = OverlayFit::ContentCapped(SHARE);
            overlay
        })
        .show(ui, |ui, cx| {
            ui.set_min_width(WIDTH);
            let stack = match GOLD_LEAD.as_ref() {
                Some(def) => Stack::new().theme(ThemeScope::new().theme(Arc::clone(def))),
                None => Stack::new(),
            };
            stack
                .sizing(Sizing::FillWidth)
                .header(|ui, stack| {
                    let state = stack.memory::<Session>();
                    TextField::search(words.palette_search.clone(), Bind::bound(&mut state.query))
                        .placeholder(spec.label.clone())
                        .drives(list_id)
                        // The draft's field spans the box.
                        .width_chars(90)
                        .show(ui);
                })
                .footer(|ui, _| {
                    Text::new(spec.hint.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                })
                .show(ui, |ui, stack| {
                    let mut state = stack.memory::<Session>().clone();
                    picked = rows(ui, spec, &words, list_id, &mut state, &stack.env);
                    *stack.memory::<Session>() = state;
                });
            if picked.command.is_some() || picked.fallback.is_some() {
                cx.request_close();
            }
            if let Some(command) = &picked.command {
                commands::fire_beneath(&ctx, command.clone(), FireSource::Palette);
            }
        });
    picked
}

/// Shows the list of `state`'s query and reports what the user picked in it.
fn rows(ui: &mut egui::Ui, spec: &PaletteSpec<'_>, words: &PanelWords, list_id: egui::Id, state: &mut Session, env: &EnvView<'_>) -> Picked {
    let ctx = ui.ctx().clone();
    let texts = texts_of(spec.entries, env);
    let query = state.query.trim().to_owned();
    let keys = layout(spec, &query, &env.folder(), &texts);
    let fallback_text = spec.fallback.as_ref().map(|(_, template)| template.fill(&[("text", query.as_str())])).unwrap_or_default();
    let data: Vec<RowData> = keys.iter().map(|key| row_data(&ctx, spec, &texts, *key, &fallback_text, env)).collect();
    let source = Listed { keys: &keys, rows: &data };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    query.hash(&mut hasher);
    let events = List::options(words.palette_list.clone())
        .id(list_id)
        .arrows_wrap(true)
        .empty(words.palette_empty.clone())
        .selection(Bind::bound(&mut state.selection))
        .rows_stamp(hasher.finish())
        .sizing(Sizing::Fill)
        .show_items(ui, &source, &mut |key, _| data[keys.iter().position(|at| at == key).unwrap_or(0)].row())
        .events;
    let mut picked = Picked::default();
    for event in events {
        if let CollectionEvent::Activate(key) = event {
            match key {
                Line::Entry(at) => picked.command = spec.entries.get(at).map(|entry| entry.command().clone()),
                Line::Fallback => picked.fallback = Some(query.clone()),
                Line::Suggested | Line::Found | Line::InDocument => {}
            }
        }
    }
    let results = keys.iter().filter(|key| matches!(key, Line::Entry(_))).count();
    if state.announced != Some(results) && !query.is_empty() {
        let n = results as u64;
        announce(&ctx, words.palette_results.text(n, &env.format().integer(n)), Politeness::Polite);
    }
    state.announced = Some(results);
    picked
}

/// The `[label, English label, menu path, command id]` texts of `entries` for the matcher.
fn texts_of(entries: &[HelpEntry], env: &EnvView<'_>) -> Vec<[String; 4]> {
    entries
        .iter()
        .map(|entry| {
            let path: Vec<String> = entry.path().iter().map(|label| env.resolve(label).as_str().to_owned()).collect();
            let english = entry.english().map(|label| env.resolve(label).as_str().to_owned()).unwrap_or_default();
            [env.resolve(entry.label()).as_str().to_owned(), english, path.join(" › "), entry.command().id.clone()]
        })
        .collect()
}

/// The rows in display order. The empty query lists the suggested commands under their heading; a query lists its
/// matches, best first and each command once, under the found heading, then the find row under its own.
fn layout(spec: &PaletteSpec<'_>, query: &str, folder: &craft::i18n::Folder, texts: &[[String; 4]]) -> Vec<Line> {
    let position = |command: &CommandRef| spec.entries.iter().position(|entry| entry.command() == command);
    if query.is_empty() {
        let mut at: Vec<usize> = Vec::new();
        for found in spec.suggested.1.iter().filter_map(position) {
            if !at.contains(&found) {
                at.push(found);
            }
        }
        return std::iter::once(Line::Suggested).chain(at.into_iter().map(Line::Entry)).collect();
    }
    let refs: Vec<[&str; 4]> =
        texts.iter().map(|[label, english, path, id]| [label.as_str(), english.as_str(), path.as_str(), id.as_str()]).collect();
    let mut seen: Vec<&CommandRef> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    for at in search_order(folder, query, &refs) {
        let command = spec.entries[at].command();
        if !seen.contains(&command) {
            seen.push(command);
            lines.push(Line::Entry(at));
        }
    }
    if !lines.is_empty() {
        lines.insert(0, Line::Found);
    }
    if spec.fallback.is_some() {
        lines.extend([Line::InDocument, Line::Fallback]);
    }
    lines
}

/// What one listed row shows.
struct RowData {
    label: String,
    icon: Option<std::borrow::Cow<'static, str>>,
    path: Option<String>,
    chord: Option<String>,
    enabled: bool,
    heading: bool,
}

impl RowData {
    fn row(&self) -> ListRow<'static> {
        if self.heading {
            // The draft's headings are small and quiet, over the rows they head.
            return ListRow::new(self.label.clone()).heading().role(TypeRole::Caption);
        }
        let mut row = ListRow::new(self.label.clone()).option().command_row().enabled(self.enabled);
        if let Some(icon) = &self.icon {
            row = row.icon(IconSpec::svg(IconId::from(icon.clone())));
        }
        // The first trailing item is the outermost: the chord ends the row and the path sits before it.
        if let Some(chord) = &self.chord {
            row = row.trailing(chord.clone());
        }
        match &self.path {
            Some(path) => row.optional(path.clone()),
            None => row,
        }
    }
}

fn row_data(ctx: &egui::Context, spec: &PaletteSpec<'_>, texts: &[[String; 4]], key: Line, fallback: &str, env: &EnvView<'_>) -> RowData {
    let heading =
        |label: &Label| RowData { label: env.resolve(label).as_str().to_owned(), icon: None, path: None, chord: None, enabled: true, heading: true };
    match key {
        Line::Suggested => heading(&spec.suggested.0),
        Line::Found => heading(&spec.found),
        Line::InDocument => spec.fallback.as_ref().map_or_else(|| heading(&spec.found), |(label, _)| heading(label)),
        Line::Fallback => RowData {
            label: fallback.to_owned(),
            icon: Some(std::borrow::Cow::Borrowed("tb-search")),
            path: None,
            chord: None,
            enabled: true,
            heading: false,
        },
        Line::Entry(at) => {
            let command = spec.entries[at].command();
            let resolved = commands::resolve_beneath(ctx, command.clone());
            let icon = match command.id.as_str() {
                "tool.group" => {
                    command.params.get("group").and_then(|g| g.as_str()).map(|g| std::borrow::Cow::Borrowed(super::ribbon::group_icon(g)))
                }
                _ => resolved.icon.clone(),
            };
            let (os, layout) = (env.shell().os, env.keyboard_layout());
            RowData {
                label: texts[at][0].clone(),
                icon,
                path: Some(texts[at][2].clone()).filter(|path| !path.is_empty()),
                chord: resolved.chord.as_ref().map(|chord| chord.display_for(os, layout)),
                enabled: resolved.enabled,
                heading: false,
            }
        }
    }
}

/// The listed rows as the options of the list.
struct Listed<'a> {
    keys: &'a [Line],
    rows: &'a [RowData],
}

impl DisplayOrder<Line> for Listed<'_> {
    fn len(&self) -> usize {
        self.keys.len()
    }

    fn key(&self, at: usize) -> Line {
        self.keys[at]
    }

    fn is_section(&self, at: usize) -> bool {
        self.rows[at].heading
    }

    fn enabled(&self, at: usize) -> bool {
        self.rows[at].enabled
    }

    fn text(&self, at: usize) -> Option<std::borrow::Cow<'_, str>> {
        (!self.is_section(at)).then(|| std::borrow::Cow::Borrowed(self.rows[at].label.as_str()))
    }
}

impl ItemSource<Line> for Listed<'_> {}
