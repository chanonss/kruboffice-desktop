//! `PreferencesPage`: the preferences body without a window, applying each value at once.

#[cfg(feature = "suite")]
pub(crate) mod stories;

use super::model::{PageSpec, PreferencesModel};
use super::rows::{RowsOut, ShownRow, reset_button, show_row};
use super::search::{self, Listed};
use super::window::PreferencesState;
use super::words::PreferencesWords;
use crate::contract::{
    ActivateOn, Bind, CollectionEvent, NoValue, Outcome, Pad, Pattern, Props, Scroll, SelectMode, Show as _, ShowCollection as _, ShowContainer as _,
    Sizing,
};
use crate::display::{Divider, Shade, Text};
use crate::form::FieldGroup;
use crate::layout_components::{Row, Stack};
use crate::list::{List, ListRow, RowInk};
use crate::notices::{Notice, NoticeLayout};
use crate::primitives::IconSpec;
use crate::runtime::env::{Env, Label, Units};
use crate::runtime::memory::Remember as _;
use crate::runtime::requests::ColorRequest;
use crate::sections::Section;
use crate::style::{SurfaceKind, TypeRole};
use crate::text::TextField;
use craft_behavior::{DisplayOrder, EditEvent, IconId, ItemSource, Mixed, Selection, SelectionChange};
use craft_i18n::matcher::Matcher;
use craft_theme::variant::Tone;
use egui::{Response, Ui};
use std::sync::Arc;

/// How a [`PreferencesPage`] lays out the host's pages. Both keep the same search, rows, edits and Reset Section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum PreferencesLayout {
    /// A page list beside the shown page, each row's control in a field named by the row: WordCraft's preferences.
    #[default]
    Paged,
    /// One scrolling column of cards, a card per listed page with its groups, each row's label then its control on one
    /// line and a short choice as a segmented control ([`RowSpec::pills`](super::RowSpec::pills)); the search field
    /// shows its match count beside it, and the column brings the picked page into view once: PdfCraft's preferences.
    Cards,
    /// A page list with icons under the search field, beside the shown page; each titled group is a heading with an
    /// accent mark over a bordered box of rows, and each row has its label and help at the start and its control at
    /// the end, a switch for an on/off row: KrubOffice's options.
    Categories,
    /// The shown page alone, its groups as in [`Categories`](Self::Categories), with no list, search field, title or
    /// scrolling: for a host that draws those itself (KrubOffice's floating settings). The host sets
    /// [`PreferencesState::search`] and [`PreferencesState::selected`]; a search shows every page that matches, each
    /// under its title.
    ///
    /// [`PreferencesState::search`]: super::PreferencesState::search
    /// [`PreferencesState::selected`]: super::PreferencesState::selected
    Bare,
}

/// A preferences page that applies each value at once, with search and Reset Section. [`PreferencesWindow`] shows its
/// body through this page, so one page path remains.
///
/// - **Pages and search.** The page lists the host's pages that match the search (the empty ones dimmed) and shows
///   the picked one, or the first listed when the search hides it. Up, Down and Enter in the search field go to the
///   page list. With [`PreferencesLayout::Cards`] every listed page shows as a card in one scrolling column instead,
///   the search field shows how many settings match, and a picked page the column has not scrolled to is brought
///   into view once.
/// - **Edits.** Each edit reaches [`PreferencesModel::set`] in the pass it lands in, and Reset Section reaches
///   [`PreferencesModel::reset_page`]; the page has no OK, Cancel or Apply of its own.
/// - **State.** The search, the picked page and the error live in the bound [`PreferencesState`]. A page that has just
///   appeared starts with no search and no error; an edit, a custom row's or page's change, or a Reset clears the
///   error.
///
/// [`PreferencesWindow`]: super::PreferencesWindow
#[derive(Pattern, Props)]
pub struct PreferencesPage<'a> {
    state: Bind<'a, PreferencesState>,
    /// Lays the pages out as `layout` says.
    #[prop]
    layout: PreferencesLayout,
}

/// What a [`PreferencesPage`] reports: its response, the colour the host should pick and the page shown.
#[derive(Debug)]
#[non_exhaustive]
pub struct PreferencesPageOutput {
    /// The page's response.
    pub response: Response,
    /// A colour row asked for the picker; the host answers through [`PreferencesModel::set_color`].
    pub pick_color: Option<ColorRequest>,
    /// The id of the page shown, `None` when the search lists no page. With [`PreferencesLayout::Cards`], the picked
    /// page while the search lists it, else the first card.
    pub page: Option<String>,
}

impl Outcome for PreferencesPageOutput {
    type Value = NoValue;

    fn response(&self) -> &Response {
        &self.response
    }
}

/// What the rows of one run ask of the host: the values they edited, the page whose Reset Section was pressed and
/// whether a custom page changed the draft.
#[derive(Default)]
struct BodyOut {
    rows: RowsOut,
    reset: Option<String>,
    custom_changed: bool,
}

/// What one run of the page's body did: the state it read and the state it leaves, and what the rows asked for.
struct PageRun {
    before: PreferencesState,
    work: PreferencesState,
    out: BodyOut,
    page: Option<String>,
}

impl<'a> PreferencesPage<'a> {
    /// A page over the host's `state`, laid out as [`PreferencesLayout::Paged`].
    pub fn new(state: Bind<'a, PreferencesState>) -> Self {
        PreferencesPage { state, layout: PreferencesLayout::default() }
    }

    /// Shows the page for this pass over `host`. The values the rows edit and Reset Section reach the host once, after
    /// the body's real run, so a measuring run of the body applies nothing.
    pub fn show<H: PreferencesModel + ?Sized>(self, ui: &mut Ui, host: &mut H) -> PreferencesPageOutput {
        let PreferencesPage { mut state, layout } = self;
        let env = Env::of(ui);
        let words = env.words::<PreferencesWords>();
        let units = env.units();
        let title: Arc<str> = words.title.as_str().into();
        let bare = layout == PreferencesLayout::Bare;
        let stack = if bare { Stack::new().fill_width() } else { Stack::new().fill() };
        let mut shown = stack.show(ui, |ui, cx| {
            let before = match state.reborrow().read(cx) {
                Some(Mixed::Same(held)) => held,
                _ => PreferencesState::default(),
            };
            let mut work = before.clone();
            if cx.appeared() {
                if !bare {
                    work.search.clear();
                }
                work.error = None;
            }
            let matcher = Matcher::new(&env.folder(), work.search.trim());
            let mut out = BodyOut::default();
            let page = match layout {
                PreferencesLayout::Paged => {
                    let snap = snapshot(&*host, &matcher, &work.selected);
                    show_body(ui, &mut *host, &snap, &mut work, &words, &units, &mut out);
                    snap.shown.map(|page| page.id)
                }
                PreferencesLayout::Categories => {
                    let snap = snapshot(&*host, &matcher, &work.selected);
                    show_categories(ui, &mut *host, &snap, &mut work, &words, &units, &mut out);
                    snap.shown.map(|page| page.id)
                }
                PreferencesLayout::Bare => {
                    let page = show_bare(ui, &mut *host, &matcher, &work.selected, &words, &units, &mut out);
                    page.or_else(|| Some(work.selected.clone()).filter(|page| !page.is_empty()))
                }
                PreferencesLayout::Cards => {
                    let snap = cards_snapshot(&*host, &matcher);
                    show_cards(ui, &mut *host, &snap, &mut work, &words, &units, &mut out);
                    let shown = snap.shown.iter().find(|page| page.id == work.selected).or(snap.shown.first());
                    shown.map(|page| page.id.clone())
                }
            };
            PageRun { before, work, out, page }
        });
        let pick_color = shown
            .settle(|cx, run| {
                let edits = std::mem::take(&mut run.out.rows.edits);
                if !edits.is_empty() || run.out.reset.is_some() || run.out.custom_changed || run.out.rows.custom_changed {
                    run.work.error = None;
                }
                for (key, value) in edits {
                    host.set(&key, value);
                }
                if let Some(page) = &run.out.reset {
                    host.reset_page(page);
                }
                if run.work != run.before {
                    let event = EditEvent::set(Mixed::Same(run.before.clone()), run.work.clone(), title.clone(), None);
                    let _ = state.reborrow().write(cx, &event);
                }
                run.out.rows.pick_color.take()
            })
            .flatten();
        let page = shown.inner.and_then(|run| run.page);
        PreferencesPageOutput { response: shown.output, pick_color, page }
    }
}

/// One entry of the page list.
struct PageEntry {
    id: String,
    title: Label,
    dimmed: bool,
    icon: Option<&'static str>,
}

/// A group of the shown page: its title and the rows the search keeps.
struct ShownGroup {
    title: Option<Label>,
    rows: Vec<ShownRow>,
}

/// The page to draw, copied from the host's model so that the host can be borrowed again to draw custom rows.
struct ShownPage {
    id: String,
    title: Label,
    custom: bool,
    footnote: Option<Label>,
    groups: Vec<ShownGroup>,
}

/// What the host's pages look like under the search: the pages to list and the page to show.
struct Snapshot {
    list: Vec<PageEntry>,
    shown: Option<ShownPage>,
    searching: bool,
}

/// What the host's pages look like under the search as cards: the cards to show, in order, and how many settings the
/// search matched.
struct CardsSnapshot {
    shown: Vec<ShownPage>,
    searching: bool,
    /// The settings the search matched: rows whose text matches, and a listed page that has none counts itself.
    matches: usize,
}

/// The listed pages of `host` under `matcher`, and the part of the selected page the search keeps (the first listed
/// page when the search hides the selected one).
fn snapshot<H: PreferencesModel + ?Sized>(host: &H, matcher: &Matcher, selected: &str) -> Snapshot {
    let pages = host.pages();
    let listed = search::list_pages(&pages, matcher);
    let list = listed
        .iter()
        .map(|l| PageEntry {
            id: pages[l.index].id.to_owned(),
            title: Label::from(pages[l.index].title.to_owned()),
            dimmed: l.dimmed,
            icon: pages[l.index].icon,
        })
        .collect();
    let shown = search::shown_position(&listed, &pages, selected).map(|at| shown_page(matcher, &listed[at], &pages[listed[at].index]));
    Snapshot { list, shown, searching: !matcher.is_empty() }
}

/// The cards of `host` under `matcher`: every listed page, each with the rows the search keeps.
fn cards_snapshot<H: PreferencesModel + ?Sized>(host: &H, matcher: &Matcher) -> CardsSnapshot {
    let pages = host.pages();
    let listed = search::list_pages(&pages, matcher);
    let searching = !matcher.is_empty();
    let mut matches = 0;
    let shown = listed
        .iter()
        .map(|l| {
            let page = &pages[l.index];
            if searching {
                let rows = page.groups.iter().flat_map(|g| &g.rows).filter(|r| r.visible && search::row_matches(matcher, r)).count();
                matches += rows.max(usize::from(!page.has_content() || l.all_rows && rows == 0));
            }
            shown_page(matcher, l, page)
        })
        .collect();
    CardsSnapshot { shown, searching, matches }
}

fn shown_page(matcher: &Matcher, listed: &Listed, page: &PageSpec<'_>) -> ShownPage {
    let groups = page
        .groups
        .iter()
        .filter_map(|group| {
            let rows: Vec<ShownRow> = group.rows.iter().filter(|row| search::row_shown(matcher, listed, row)).map(ShownRow::of).collect();
            (!rows.is_empty()).then(|| ShownGroup { title: group.title.map(|title| Label::from(title.to_owned())), rows })
        })
        .collect();
    ShownPage {
        id: page.id.to_owned(),
        title: Label::from(page.title.to_owned()),
        custom: page.custom,
        footnote: page.footnote.map(|note| Label::from(note.to_owned())),
        groups,
    }
}

/// The page list's rows: one per listed page, keyed by the page id.
struct Pages<'a>(&'a [PageEntry]);

impl DisplayOrder<String> for Pages<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> String {
        self.0[at].id.clone()
    }

    fn text(&self, at: usize) -> Option<std::borrow::Cow<'_, str>> {
        Some(std::borrow::Cow::Borrowed(self.0[at].title.as_str()))
    }
}

impl ItemSource<String> for Pages<'_> {}

/// Shows the search field, the page list and the page. `state.search` and `state.selected` change as the user types
/// and picks; the rows' edits and a press of Reset Section go to `out`.
fn show_body<H: PreferencesModel + ?Sized>(
    ui: &mut Ui,
    host: &mut H,
    snap: &Snapshot,
    state: &mut PreferencesState,
    words: &PreferencesWords,
    units: &Units,
    out: &mut BodyOut,
) {
    let list_id = ui.scope_id().with("pages");
    TextField::search(words.search_label.clone(), Bind::bound(&mut state.search))
        .placeholder(words.search_placeholder.clone())
        .drives(list_id)
        .show(ui);
    let Some(page) = &snap.shown else {
        Notice::new(Tone::Info, words.no_matches.clone()).layout(NoticeLayout::Centred).show(ui);
        return;
    };
    Row::new().fill().show(ui, |ui, _| {
        let current = Selection::single(page.id.clone());
        let source = Pages(&snap.list);
        let listed = List::<String>::new(words.pages_label.clone())
            .id(list_id)
            .select(SelectMode::Single)
            .activate(ActivateOn::Click)
            .allow_empty(false)
            .header(false)
            .sizing(Sizing::Content)
            .selection(Bind::given(current))
            .show_items(ui, &source, &mut |key, _| {
                let entry = snap.list.iter().find(|entry| entry.id == *key);
                let row = ListRow::new(entry.map_or_else(Label::default, |entry| entry.title.clone()));
                if entry.is_some_and(|entry| entry.dimmed) { row.ink(RowInk::Dimmed) } else { row }
            });
        for event in listed.events {
            if let CollectionEvent::Selection(SelectionChange::Set(keys)) = event
                && let Some(key) = keys.into_iter().last()
            {
                state.selected = key;
            }
        }
        Divider::vertical().show(ui);
        Stack::new()
            .fill()
            .scroll(Scroll::vertical())
            .label(page.title.clone())
            .show(ui, |ui, _| show_page(ui, host, page, snap.searching, words, units, out));
    });
}

/// The page's title, groups, footnote and Reset Section.
fn show_page<H: PreferencesModel + ?Sized>(
    ui: &mut Ui,
    host: &mut H,
    page: &ShownPage,
    searching: bool,
    words: &PreferencesWords,
    units: &Units,
    out: &mut BodyOut,
) {
    Text::new(page.title.clone()).role(TypeRole::Title).show(ui);
    if page.custom {
        Stack::new().show(ui, |ui, _| out.custom_changed |= host.custom_page(ui, &page.id));
    } else if page.groups.is_empty() && !searching {
        Notice::new(Tone::Info, words.empty_page.clone()).layout(NoticeLayout::Centred).show(ui);
    }
    if !page.groups.is_empty() {
        FieldGroup::new(page.title.clone()).show(ui, |ui, _| {
            for (at, group) in page.groups.iter().enumerate() {
                let mut rows = |ui: &mut Ui| {
                    Stack::new().id_salt(at).show(ui, |ui, _| {
                        for row in &group.rows {
                            show_row(ui, host, row, units, PreferencesLayout::Paged, &mut out.rows);
                        }
                    });
                };
                match &group.title {
                    Some(title) => {
                        Section::fixed(title.clone()).id_salt(at).show(ui, |ui, _| rows(ui));
                    }
                    None => rows(ui),
                }
            }
        });
    }
    if let Some(note) = &page.footnote {
        Text::new(note.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
    }
    if !searching && (page.custom || !page.groups.is_empty()) && reset_button(ui, words.reset_section.clone()) {
        out.reset = Some(page.id.clone());
    }
}

/// Shows the search field with its match count over the cards: one scrolling column, a card per page. `state.search`
/// changes as the user types; a `state.selected` the column has not scrolled to yet is brought into view once.
fn show_cards<H: PreferencesModel + ?Sized>(
    ui: &mut Ui,
    host: &mut H,
    snap: &CardsSnapshot,
    state: &mut PreferencesState,
    words: &PreferencesWords,
    units: &Units,
    out: &mut BodyOut,
) {
    Row::new().fill_width().show(ui, |ui, _| {
        TextField::search(words.search_label.clone(), Bind::bound(&mut state.search)).placeholder(words.search_placeholder.clone()).show(ui);
        if snap.searching {
            let env = Env::of(ui);
            let n = env.format().integer(snap.matches as u64);
            let text = if snap.matches == 1 { words.match_one.fill(&[("n", &n)]) } else { words.match_other.fill(&[("n", &n)]) };
            let shade = if snap.matches == 0 { Shade::Faint } else { Shade::Muted };
            Text::new(text).role(TypeRole::Caption).shade(shade).show(ui);
        }
    });
    if snap.shown.is_empty() {
        Notice::new(Tone::Info, words.no_matches.clone()).layout(NoticeLayout::Centred).show(ui);
        return;
    }
    // The scroll goes to the page the host named once, when it is first shown or changes.
    let jump = !state.selected.is_empty() && state.scrolled_to != state.selected && snap.shown.iter().any(|page| page.id == state.selected);
    Stack::new().fill().scroll(Scroll::vertical()).label(words.cards_label.clone()).show(ui, |ui, _| {
        for page in &snap.shown {
            let top = ui.cursor().min;
            show_card(ui, host, page, snap.searching, words, units, out);
            if jump && page.id == state.selected {
                ui.scroll_to_rect(egui::Rect::from_min_size(top, egui::vec2(1.0, 1.0)), Some(egui::Align::TOP));
            }
        }
    });
    if jump {
        state.scrolled_to = state.selected.clone();
    }
}

/// One page as a card: its title, groups, footnote and Reset Section.
fn show_card<H: PreferencesModel + ?Sized>(
    ui: &mut Ui,
    host: &mut H,
    page: &ShownPage,
    searching: bool,
    words: &PreferencesWords,
    units: &Units,
    out: &mut BodyOut,
) {
    Stack::new().fill_width().surface(SurfaceKind::Raised).pad(Pad::Regular).label(page.title.clone()).id_salt(page.id.as_str()).show(ui, |ui, _| {
        Text::new(page.title.clone()).role(TypeRole::Heading).show(ui);
        if page.custom {
            Stack::new().show(ui, |ui, _| out.custom_changed |= host.custom_page(ui, &page.id));
        } else if page.groups.is_empty() && !searching {
            Notice::new(Tone::Info, words.empty_page.clone()).layout(NoticeLayout::Centred).show(ui);
        }
        for (at, group) in page.groups.iter().enumerate() {
            let mut rows = |ui: &mut Ui| {
                let name = group.title.clone().unwrap_or_else(|| page.title.clone());
                FieldGroup::new(name).show(ui, |ui, _| {
                    for row in &group.rows {
                        show_row(ui, host, row, units, PreferencesLayout::Cards, &mut out.rows);
                    }
                });
            };
            match &group.title {
                Some(title) => {
                    Section::fixed(title.clone()).id_salt(at).show(ui, |ui, _| rows(ui));
                }
                None => rows(ui),
            }
        }
        if let Some(note) = &page.footnote {
            Text::new(note.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
        }
        if !searching && (page.custom || !page.groups.is_empty()) && reset_button(ui, words.reset_section.clone()) {
            out.reset = Some(page.id.clone());
        }
    });
}

/// The width of the page list and its search field in [`PreferencesLayout::Categories`], in points.
const CATEGORY_LIST_WIDTH: f32 = 190.0;
/// The widest the shown page's column grows, in points, so a row's control stays near its label.
const CATEGORY_BODY_WIDTH: f32 = 720.0;
/// The accent mark before a group's heading, in points.
const GROUP_MARK: egui::Vec2 = egui::vec2(3.0, 18.0);

/// Shows the search field over the page list with its icons, beside the shown page. `state.search` and
/// `state.selected` change as the user types and picks; the rows' edits and a press of Reset Section go to `out`.
fn show_categories<H: PreferencesModel + ?Sized>(
    ui: &mut Ui,
    host: &mut H,
    snap: &Snapshot,
    state: &mut PreferencesState,
    words: &PreferencesWords,
    units: &Units,
    out: &mut BodyOut,
) {
    let list_id = ui.scope_id().with("pages");
    Row::new().fill().show(ui, |ui, _| {
        Stack::new().show(ui, |ui, _| {
            ui.set_width(CATEGORY_LIST_WIDTH);
            TextField::search(words.search_label.clone(), Bind::bound(&mut state.search))
                .placeholder(words.search_placeholder.clone())
                .drives(list_id)
                .sizing(Sizing::FillWidth)
                .show(ui);
            let current = Selection::single(snap.shown.as_ref().map(|page| page.id.clone()).unwrap_or_default());
            let source = Pages(&snap.list);
            let listed = List::<String>::new(words.pages_label.clone())
                .id(list_id)
                .select(SelectMode::Single)
                .activate(ActivateOn::Click)
                .allow_empty(false)
                .header(false)
                .sizing(Sizing::FillWidth)
                .selection(Bind::given(current))
                .show_items(ui, &source, &mut |key, _| {
                    let entry = snap.list.iter().find(|entry| entry.id == *key);
                    let mut row = ListRow::new(entry.map_or_else(Label::default, |entry| entry.title.clone()));
                    if let Some(icon) = entry.and_then(|entry| entry.icon) {
                        row = row.icon(IconSpec::svg(IconId::new(icon)));
                    }
                    if entry.is_some_and(|entry| entry.dimmed) { row.ink(RowInk::Dimmed) } else { row }
                });
            for event in listed.events {
                if let CollectionEvent::Selection(SelectionChange::Set(keys)) = event
                    && let Some(key) = keys.into_iter().last()
                {
                    state.selected = key;
                }
            }
        });
        Divider::vertical().show(ui);
        match &snap.shown {
            Some(page) => {
                Stack::new()
                    .fill()
                    .scroll(Scroll::vertical())
                    .label(page.title.clone())
                    .show(ui, |ui, _| show_category_page(ui, host, page, snap.searching, words, units, out));
            }
            None => {
                Stack::new().fill().show(ui, |ui, _| {
                    Notice::new(Tone::Info, words.no_matches.clone()).layout(NoticeLayout::Centred).show(ui);
                });
            }
        }
    });
}

/// Shows the page `selected`, or every page the search keeps, each under its title. Returns the first page shown.
fn show_bare<H: PreferencesModel + ?Sized>(
    ui: &mut Ui,
    host: &mut H,
    matcher: &Matcher,
    selected: &str,
    words: &PreferencesWords,
    units: &Units,
    out: &mut BodyOut,
) -> Option<String> {
    let snap = cards_snapshot(&*host, matcher);
    let mut first = None;
    for page in snap.shown.iter().filter(|page| snap.searching || page.id == selected) {
        first.get_or_insert_with(|| page.id.clone());
        Stack::new().fill_width().id_salt(page.id.as_str()).show(ui, |ui, _| {
            if snap.searching {
                Text::new(page.title.clone()).role(TypeRole::Heading).show(ui);
            }
            show_groups(ui, host, page, snap.searching, words, units, out);
        });
    }
    if first.is_none() {
        Notice::new(Tone::Info, words.no_matches.clone()).layout(NoticeLayout::Centred).show(ui);
    }
    first
}

/// The page's title, its groups (each a heading over a box of rows), its footnote and Reset Section.
fn show_category_page<H: PreferencesModel + ?Sized>(
    ui: &mut Ui,
    host: &mut H,
    page: &ShownPage,
    searching: bool,
    words: &PreferencesWords,
    units: &Units,
    out: &mut BodyOut,
) {
    // A narrow window keeps the rows inside the column, so no control is cut off at its edge.
    ui.set_max_width(ui.available_width().min(CATEGORY_BODY_WIDTH));
    Text::new(page.title.clone()).role(TypeRole::Heading).show(ui);
    show_groups(ui, host, page, searching, words, units, out);
}

/// The page's groups, each a heading over a box of rows, its footnote and Reset Section.
fn show_groups<H: PreferencesModel + ?Sized>(
    ui: &mut Ui,
    host: &mut H,
    page: &ShownPage,
    searching: bool,
    words: &PreferencesWords,
    units: &Units,
    out: &mut BodyOut,
) {
    if page.custom {
        Stack::new().show(ui, |ui, _| out.custom_changed |= host.custom_page(ui, &page.id));
    } else if page.groups.is_empty() && !searching {
        Notice::new(Tone::Info, words.empty_page.clone()).layout(NoticeLayout::Centred).show(ui);
    }
    for (at, group) in page.groups.iter().enumerate() {
        if let Some(title) = &group.title {
            group_heading(ui, title.clone(), at);
        }
        let name = group.title.clone().unwrap_or_else(|| page.title.clone());
        Stack::new().fill_width().surface(SurfaceKind::Raised).pad(Pad::Regular).label(name).id_salt(("group", at)).show(ui, |ui, _| {
            for (i, row) in group.rows.iter().enumerate() {
                if i > 0 {
                    Divider::horizontal().show(ui);
                }
                show_row(ui, host, row, units, PreferencesLayout::Categories, &mut out.rows);
            }
        });
    }
    if let Some(note) = &page.footnote {
        Text::new(note.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
    }
    if !searching && (page.custom || !page.groups.is_empty()) && reset_button(ui, words.reset_section.clone()) {
        out.reset = Some(page.id.clone());
    }
}

/// A group's heading: its title after an accent mark at the page's start edge.
fn group_heading(ui: &mut Ui, title: Label, at: usize) {
    let env = Env::of(ui);
    let mark = crate::style::rgba_color(env.tokens.color.accent.solid);
    ui.add_space(env.tokens.space.gap.item);
    let shown = Row::new().indent(1).id_salt(("heading", at)).show(ui, |ui, _| Text::new(title.clone()).role(TypeRole::BodyStrong).show(ui));
    let rect = shown.response().rect;
    let bar = egui::Rect::from_center_size(egui::pos2(rect.left() + GROUP_MARK.x / 2.0, rect.center().y), GROUP_MARK);
    ui.painter().rect_filled(bar, 1.0, mark);
}
