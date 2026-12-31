//! The dock around the page: the Tools panel, the toolbar rail and the eleven side panels
//! ([`crate::RightPanel`]) as panels of one [`Workspace`], shown by a [`DockArea`].
//!
//! The workspace is the one record of which panels are open and where they sit. Settings written
//! by earlier versions (`side_panels`, `docking`) are read once by [`migrate`].

use std::collections::BTreeSet;
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
use craft::automation::dock as dock_rpc;
use craft::behavior::dock::{
    Action, Column, DockEdge, DockError, DockPlacement, Group, Layout, Node, PanelState, Permissions, SplitSize, Target, Workspace,
};
use craft::behavior::{Axis, DockSide, IconId};
use craft::keymap::CommandRef;
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Bind, BodyCx, PlainData, Props as _, Show as _};
use craft::ui::docking::{DockConfig, DockPanels, GroupAt, HidePanels, IconicMode, PanelKey, PanelSpec, PanelSpecs};
use craft::ui::patterns::dock::DockArea;
use craft::ui::primitives::IconSpec;
use egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{LeftPanel, Mode, PdfCraftApp, RightPanel};

/// Deepest split tree the old layout migration walks; the old renderer allowed far fewer.
const MAX_DEPTH: usize = 32;

/// A panel of the dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelId {
    /// The tool panels (All tools, a tool's options).
    Tools,
    /// The rail of panel buttons and page navigation.
    Toolbar,
    /// The page area: the document canvas, which no action closes or moves.
    Document,
    /// [`RightPanel::Comments`].
    Comments,
    /// [`RightPanel::Bookmarks`].
    Bookmarks,
    /// [`RightPanel::Pages`].
    Pages,
    /// [`RightPanel::Fields`].
    Fields,
    /// [`RightPanel::Layers`].
    Layers,
    /// [`RightPanel::Attachments`].
    Attachments,
    /// [`RightPanel::Signatures`].
    Signatures,
    /// [`RightPanel::Accessibility`].
    Accessibility,
    /// [`RightPanel::Tags`].
    Tags,
    /// [`RightPanel::Search`].
    Search,
    /// [`RightPanel::Compare`].
    Compare,
}

/// The side panels, in the order the rail lists them.
const SIDE: [PanelId; 11] = [
    PanelId::Comments,
    PanelId::Bookmarks,
    PanelId::Pages,
    PanelId::Fields,
    PanelId::Layers,
    PanelId::Attachments,
    PanelId::Signatures,
    PanelId::Accessibility,
    PanelId::Tags,
    PanelId::Search,
    PanelId::Compare,
];

impl PanelId {
    /// The name `ui.panel` and the panel's toggle command use.
    pub fn name(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::Toolbar => "toolbar",
            Self::Document => "document",
            Self::Comments => "comments",
            Self::Bookmarks => "bookmarks",
            Self::Pages => "pages",
            Self::Fields => "fields",
            Self::Layers => "layers",
            Self::Attachments => "attachments",
            Self::Signatures => "signatures",
            Self::Accessibility => "accessibility",
            Self::Tags => "tags",
            Self::Search => "search",
            Self::Compare => "compare",
        }
    }

    /// The panel `name` names.
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Tools, Self::Toolbar].into_iter().chain(SIDE).find(|panel| panel.name() == name)
    }

    /// The side panel this is, `None` for Tools and the toolbar.
    pub fn side(self) -> Option<RightPanel> {
        Some(match self {
            Self::Comments => RightPanel::Comments,
            Self::Bookmarks => RightPanel::Bookmarks,
            Self::Pages => RightPanel::Pages,
            Self::Fields => RightPanel::Fields,
            Self::Layers => RightPanel::Layers,
            Self::Attachments => RightPanel::Attachments,
            Self::Signatures => RightPanel::Signatures,
            Self::Accessibility => RightPanel::Accessibility,
            Self::Tags => RightPanel::Tags,
            Self::Search => RightPanel::Search,
            Self::Compare => RightPanel::Compare,
            Self::Tools | Self::Toolbar | Self::Document => return None,
        })
    }
}

impl From<RightPanel> for PanelId {
    /// The panel of side panel `panel`.
    fn from(panel: RightPanel) -> Self {
        match panel {
            RightPanel::Comments => Self::Comments,
            RightPanel::Bookmarks => Self::Bookmarks,
            RightPanel::Pages => Self::Pages,
            RightPanel::Fields => Self::Fields,
            RightPanel::Layers => Self::Layers,
            RightPanel::Attachments => Self::Attachments,
            RightPanel::Signatures => Self::Signatures,
            RightPanel::Accessibility => Self::Accessibility,
            RightPanel::Tags => Self::Tags,
            RightPanel::Search => Self::Search,
            RightPanel::Compare => Self::Compare,
        }
    }
}

impl From<LeftPanel> for PanelId {
    /// Every left panel is a view of the Tools panel.
    fn from(_: LeftPanel) -> Self {
        Self::Tools
    }
}

/// What may happen to `panel`. Tools and the toolbar never collapse to icons and never share their column; the page
/// area is protected; every other panel may close.
fn permissions(panel: &PanelId) -> Permissions {
    match panel {
        PanelId::Document => Permissions::PROTECTED,
        PanelId::Tools | PanelId::Toolbar => Permissions::ALL.collapses(false).shares_column(false),
        _ => Permissions::ALL,
    }
}

/// The edge of the rail's dock; the rail is on the start or the end side, never above or below.
fn rail_edge(side: DockSide) -> DockEdge {
    if side == DockSide::Start { DockEdge::Start } else { DockEdge::End }
}

/// Share of the window the start dock takes.
const START_SHARE: f32 = 0.2;
/// Share of the rest the page area takes beside the end dock.
const PAGE_SHARE: f32 = 0.8;

/// The Tools pane's default width at every window width. KaeKrub: 280 points, as every KrubOffice side panel.
pub(crate) const TOOLS_WIDTH: f32 = 280.0;
/// The least width of the panels, and the Tools pane's in a narrow window.
pub(super) const LEAST_WIDTH: f32 = 240.0;
const NARROW_TOOLS_WIDTH: f32 = LEAST_WIDTH;
/// The default width before the panels floated: a layout saved with it takes the new default.
const DOCKED_WIDTH: f32 = 340.0;
/// The arrangement of a new install: Tools at one edge and the side panels at the other. The side panels form one collapsed group.
pub fn default_workspace(rail_side: DockSide) -> Workspace<PanelId> {
    let single = |panel| Column::new(vec![Group::new(vec![panel], 0)]);
    // The Tools pane opens at `TOOLS_WIDTH`, not the theme's column width.
    let tools = single(PanelId::Tools).with_width(TOOLS_WIDTH);
    let side = Column::new(vec![Group::new(SIDE.to_vec(), 0)]).with_iconic(true);
    // KaeKrub: Tools sit opposite the side panels' rail, at the end edge unless the sides are swapped (SIDE.1).
    let (start, end) = if rail_edge(rail_side) == DockEdge::Start { (vec![side], vec![tools]) } else { (vec![tools], vec![side]) };
    let page = Node::split(Axis::X, SplitSize::Ratio(PAGE_SHARE), Node::tabs(vec![PanelId::Document], 0), Node::dock(DockEdge::End, end));
    let root = Node::split(Axis::X, SplitSize::Ratio(START_SHARE), Node::dock(DockEdge::Start, start), page);
    // KaeKrub: the ribbon carries the quick tools, so there is no toolbar.
    Workspace::new(Layout::new(Some(root), Vec::new()))
}

/// KaeKrub: the Tools pane's tiles keep one width on Home and over a document. Home's fit to production's narrower tool
/// list was saved with the layout, and the next launch showed both panels with their labels cut (KAE.79).
fn fit_tools_to_window(app: &mut PdfCraftApp, ui: &Ui) {
    // A narrow window keeps 240 points, so the page keeps its room.
    let width = TOOLS_WIDTH.min((ui.ctx().content_rect().width() * 0.45).max(NARROW_TOOLS_WIDTH));
    let previous = app.default_tools_width;
    if (width - previous).abs() < 1.0 {
        return;
    }
    let Some(edge) = edge_of(&app.dock, PanelId::Tools) else { return };
    let column_width = dock_columns(&app.dock, edge).iter().find(|col| col.panels().any(|p| *p == PanelId::Tools)).and_then(|col| col.width);
    if column_width.is_some_and(|current| (current - width).abs() < 1.0) {
        app.default_tools_width = width;
        return;
    }
    if column_width.is_some_and(|current| (current - previous).abs() >= 1.0) {
        return;
    }
    if Arc::make_mut(&mut app.dock).apply(Action::resize_column(PanelId::Tools, width), false, permissions).is_ok() {
        app.default_tools_width = width;
    }
}

/// The width of the column holding `panel`, `None` while it has none of its own.
fn column_width(workspace: &Workspace<PanelId>, panel: PanelId) -> Option<f32> {
    let edge = edge_of(workspace, panel)?;
    dock_columns(workspace, edge).iter().find(|column| column.panels().any(|p| *p == panel)).and_then(|column| column.width)
}

/// The room one open panel leaves the page beside it, in points.
const PAGE_ROOM: f32 = 240.0;

/// KaeKrub: the width the navigation and Tools columns share.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PanelWidth {
    /// The width the user chose; a window too small for it shows less, and gets it back when it grows.
    chosen: f32,
    /// The width both columns were last given.
    given: f32,
    /// Whether Tools and navigation were open when it was given: one just opened brings an old width, not a choice.
    open: [bool; 2],
}

impl PanelWidth {
    /// The width both panels are drawn at.
    pub(super) fn width(self) -> f32 {
        self.given
    }
}

impl Default for PanelWidth {
    fn default() -> Self {
        Self { chosen: TOOLS_WIDTH, given: TOOLS_WIDTH, open: [false; 2] }
    }
}

/// Takes the width of a layout just loaded, in place of the one in use.
pub(crate) fn take_saved_panel_width(app: &mut PdfCraftApp) {
    let saved = column_width(&app.dock, SIDE[0]).or_else(|| column_width(&app.dock, PanelId::Tools));
    // Narrower than the panels go was never chosen: builds before KAE.79 saved Home's fit.
    let chosen = saved.filter(|width| width.is_finite() && *width >= NARROW_TOOLS_WIDTH);
    let chosen = chosen.filter(|width| (width - DOCKED_WIDTH).abs() >= 1.0).unwrap_or(TOOLS_WIDTH);
    app.panel_width = PanelWidth { chosen, ..PanelWidth::default() };
}

/// KaeKrub: the navigation column is as wide as the Tools pane, as the drafts draw them. The one the user (or the
/// Tools pane's fit to the window) resized sets the width, and the other follows. Both give way alike in a window
/// without room for them, where the dock would squeeze only one.
fn keep_panel_widths_equal(app: &mut PdfCraftApp, ui: &Ui) {
    let panels = [PanelId::Tools, SIDE[0]];
    let widths = panels.map(|panel| column_width(&app.dock, panel));
    let open = panels.map(|panel| edge_of(&app.dock, panel).is_some());
    let PanelWidth { mut chosen, given, open: was_open } = app.panel_width;
    for (width, was_open) in widths.into_iter().zip(was_open) {
        if let Some(width) = width.filter(|width| was_open && width.is_finite() && (width - given).abs() >= 1.0) {
            chosen = width.max(NARROW_TOOLS_WIDTH);
        }
    }
    let window = ui.ctx().content_rect().width();
    let both = open == [true; 2] && app.right().is_some();
    let most = if both { (window - COMFORTABLE_PAGE) / 2.0 - krub_glass::GAP } else { window - PAGE_ROOM };
    let width = chosen.min(most.max(NARROW_TOOLS_WIDTH));
    for (panel, current) in panels.into_iter().zip(widths) {
        if app.dock.layout().contains(&panel) && current.is_none_or(|current| (current - width).abs() >= 1.0) {
            drop(Arc::make_mut(&mut app.dock).apply(Action::resize_column(panel, width), false, permissions));
        }
    }
    app.panel_width = PanelWidth { chosen, given: width, open };
}

/// The window edge whose dock holds `panel`, `None` when it is closed or floating.
fn edge_of(workspace: &Workspace<PanelId>, panel: PanelId) -> Option<DockEdge> {
    let mut pending: Vec<(&Node<PanelId>, usize)> = workspace.layout().root.iter().map(|node| (node, 0)).collect();
    while let Some((node, depth)) = pending.pop() {
        if depth > MAX_DEPTH {
            continue;
        }
        match node {
            Node::Split { first, second, .. } => {
                pending.push((&**first, depth + 1));
                pending.push((&**second, depth + 1));
            }
            Node::Dock { side, columns, .. } if columns.iter().any(|column| column.panels().any(|p| *p == panel)) => {
                return Some(*side);
            }
            _ => {}
        }
    }
    None
}

/// The columns of the dock at `edge`, from the window edge inward; empty when there is no such dock.
fn dock_columns(workspace: &Workspace<PanelId>, edge: DockEdge) -> &[Column<PanelId>] {
    let mut pending: Vec<(&Node<PanelId>, usize)> = workspace.layout().root.iter().map(|node| (node, 0)).collect();
    while let Some((node, depth)) = pending.pop() {
        if depth > MAX_DEPTH {
            continue;
        }
        match node {
            Node::Split { first, second, .. } => {
                pending.push((&**first, depth + 1));
                pending.push((&**second, depth + 1));
            }
            Node::Dock { side, columns, .. } if *side == edge => return columns,
            _ => {}
        }
    }
    &[]
}

/// Where a column moved to the `edge` dock goes: a dock holding columns takes it as a new column of its own (a new
/// dock is refused there), inward of the rail as in the default arrangement, else at the window edge.
fn edge_target(workspace: &Workspace<PanelId>, edge: DockEdge) -> Target<PanelId> {
    let columns = dock_columns(workspace, edge);
    if columns.iter().any(|column| column.panels().any(|p| *p == PanelId::Toolbar)) {
        return Target::at(PanelId::Toolbar, DockPlacement::column(true));
    }
    match columns.first().and_then(|column| column.panels().next()) {
        Some(outer) => Target::at(*outer, DockPlacement::column(false)),
        None => Target::new_dock(edge),
    }
}

fn edge_name(edge: Option<DockEdge>) -> &'static str {
    if edge == Some(DockEdge::End) { "right" } else { "left" }
}

/// The side panel that is open, if any: the front tab of the side panels' expanded column. Collapsed to its icons,
/// the column shows none.
pub(super) fn open_side(workspace: &Workspace<PanelId>) -> Option<PanelId> {
    SIDE.into_iter().find(|panel| workspace.layout().panel_state(panel) == PanelState::Front)
}

/// The label of a side panel, which its icon in the collapsed column and its tab share: production's rail button name.
fn side_label(panel: RightPanel) -> String {
    let title = match panel {
        RightPanel::Comments => "Comments",
        RightPanel::Bookmarks => "Bookmarks",
        RightPanel::Pages => "Page thumbnails",
        RightPanel::Fields => "Form fields",
        RightPanel::Layers => "Layers",
        RightPanel::Attachments => "Attachments",
        RightPanel::Signatures => "Signatures",
        RightPanel::Accessibility => "Accessibility Checker",
        RightPanel::Tags => "Tags",
        RightPanel::Search => "Search",
        RightPanel::Compare => "Compare",
    };
    crate::i18n::t(title).to_owned()
}

/// The icon of a side panel's cell in its collapsed column, production's rail icon.
/// KaeKrub: the panels the navigation panel switches between, as the KrubOffice drafts name its tiles (in English
/// apart from the rail's names for the same panels, so each control keeps a name of its own).
/// KaeKrub: the side panels that show the navigation tiles over their body: the four the tiles switch between, and
/// Comments, so with no rail of panel icons the pages and bookmarks stay one click away from the comments. The tool
/// panels (Tags, Layers, Signatures and the rest) keep their full height for their own controls.
pub(crate) fn carries_navigation_tiles(panel: RightPanel) -> bool {
    panel == RightPanel::Comments || NAVIGATION.iter().any(|(p, _, _)| *p == panel)
}

const NAVIGATION: [(RightPanel, &str, &str); 4] = [
    (RightPanel::Pages, "Pages", "Pages"),
    (RightPanel::Bookmarks, "Bookmark list", "Bookmarks"),
    (RightPanel::Attachments, "Attached files", "Attachments"),
    (RightPanel::Search, "Search results", "Results"),
];

/// KaeKrub: the navigation panel's head over the page thumbnails, bookmarks, attachments and search results: a tile
/// for each, the shown one selected (the results' tile opens the search field). The tiles fire the panels' commands.
pub(super) fn navigation_header(app: &mut PdfCraftApp, ui: &mut Ui, shown: RightPanel) {
    const CONTEXT: &str = "KaeKrub ribbon";
    let open = |panel: RightPanel| {
        let name = crate::menus::PANELS.iter().find(|(p, _, _)| *p == panel).map_or("pages", |(_, name, _)| *name);
        CommandRef::with_params(crate::menus::PANEL, json!({ "panel": name }))
    };
    // KhianKrub's "Search in document" field over the tiles: Enter finds the words and lists them under Search
    // results.
    ui.add_space(4.0);
    let label = tl_ctx!(CONTEXT, "Search in document");
    let field = craft::ui::text::TextField::search(label.to_owned(), Bind::bound(&mut app.navigation_find))
        .placeholder(label)
        .submits()
        .sizing(craft::ui::contract::Sizing::FillWidth)
        .show(ui);
    if field.submitted && !app.navigation_find.trim().is_empty() {
        crate::chrome::find_in_document(app, app.navigation_find.trim().to_owned());
        craft::ui::runtime::commands::fire(ui.ctx(), open(RightPanel::Search), craft::ui::runtime::commands::FireSource::Key);
    }
    let tabs: Vec<super::floating::Tab> = NAVIGATION
        .iter()
        .map(|&(panel, name, short)| super::floating::Tab {
            icon: side_icon(panel),
            name: tl_ctx!(CONTEXT, name).to_owned(),
            short: tl_ctx!(CONTEXT, short).to_owned(),
            on: panel == shown,
        })
        .collect();
    let id = ui.scope_id().with("navigation-tabs");
    if let Some(&(panel, _, _)) = super::floating::tabs(ui, id, &tabs).and_then(|picked| NAVIGATION.get(picked)) {
        craft::ui::runtime::commands::fire(ui.ctx(), open(panel), craft::ui::runtime::commands::FireSource::Pointer);
    }
    ui.add_space(4.0);
}

/// The ▾ menu of a side panel: its own rows, then closing it.
pub(super) fn panel_menu(app: &PdfCraftApp, ui: &mut Ui, panel: PanelId) {
    use craft::ui::contract::{PopupKind, ShowContainer as _, Trigger};
    use craft::ui::menu::{Menu, MenuItem, PanelMenu};
    let label = tl_ctx!("KaeKrub ribbon", "Navigation menu");
    let button = IconButton::new(IconSpec::svg(IconId::new("tb-chevron-down"))).label(label).popup(PopupKind::Menu).show(ui);
    Menu::new(label).opened_by(&button.response, Trigger::Press).show(ui, |ui, _| {
        let rows = match panel {
            PanelId::Pages => super::pages::tools_menu(app),
            PanelId::Layers => super::layers::menu_rows(app),
            PanelId::Bookmarks => super::bookmarks::options_menu(app),
            _ => Vec::new(),
        };
        if !rows.is_empty() {
            let _ = PanelMenu::new(rows, Vec::new()).show(ui);
            ui.separator();
        }
        let side = if panels_swapped(app) { "Move the panel to the left" } else { "Move the panel to the right" };
        MenuItem::command(CommandRef::new("view.panels.swap")).label(tl_ctx!("KaeKrub ribbon", side)).show(ui);
        MenuItem::command(CommandRef::new("view.side_panel")).label(tl_ctx!("KaeKrub ribbon", "Close the panel")).show(ui);
    });
}

/// KaeKrub: the Tools panel's ▾ menu (`12-search`): All tools and the tools people open most, then moving the panel
/// to the other side and closing it. Every row fires a registered command.
pub(super) fn tools_panel_menu(ui: &mut Ui, tools_right: bool) {
    use craft::ui::contract::{PopupKind, Props as _, ShowContainer as _, Trigger};
    use craft::ui::menu::{Menu, MenuItem};
    const CONTEXT: &str = "KaeKrub ribbon";
    let label = tl_ctx!(CONTEXT, "Panel menu");
    let button = IconButton::new(IconSpec::svg(IconId::new("tb-chevron-down"))).label(label).popup(PopupKind::Menu).show(ui);
    Menu::new(label).opened_by(&button.response, Trigger::Press).show(ui, |ui, _| {
        MenuItem::command(CommandRef::new("tools.all")).label(tl_ctx!(CONTEXT, "All tools")).show(ui);
        // KaeKrub: the header's expand button moved here, as KhianKrub's panel headers carry the title and its menu only.
        MenuItem::command(CommandRef::new("tools.expand")).show(ui);
        for (group, text) in [
            ("edit", "Edit text"),
            ("organize", "Arrange pages"),
            ("comment", "Comments"),
            ("fill_sign", "Fill and sign"),
            ("form", "Forms"),
            ("redact", "Redact"),
            ("scan", "Thai OCR"),
        ] {
            MenuItem::command(CommandRef::with_params("tool.group", json!({ "group": group }))).label(tl_ctx!(CONTEXT, text)).show(ui);
        }
        ui.separator();
        let side = if tools_right { "Move the panel to the left" } else { "Move the panel to the right" };
        MenuItem::command(CommandRef::new("view.panels.swap")).label(tl_ctx!(CONTEXT, side)).show(ui);
        MenuItem::command(CommandRef::new("view.tools_pane")).label(tl_ctx!(CONTEXT, "Close the panel")).show(ui);
    });
}

/// Whether a panel is one the navigation strip switches between.
pub(super) fn carries_navigation_tiles_id(panel: PanelId) -> bool {
    panel.side().is_some_and(carries_navigation_tiles)
}

/// The icon before a panel's title.
pub(super) fn panel_icon(panel: PanelId) -> &'static str {
    panel.side().map_or("tb-layout-grid", side_icon)
}

/// The title of a side panel: the ones the navigation strip switches between share one, as KhianKrub's Navigation.
pub(super) fn side_title(panel: RightPanel) -> String {
    if NAVIGATION.iter().any(|(p, _, _)| *p == panel) { crate::i18n::t("Navigation").to_owned() } else { side_label(panel) }
}

/// What the Tools panel shows: Organize pages whenever the page grid does.
pub(super) fn tools_shown(app: &PdfCraftApp) -> LeftPanel {
    if app.active.is_some() && crate::organize_panel::showing(app) { LeftPanel::Tool("organize") } else { app.left }
}

/// The Tools panel's title: the tool's name, All tools or Calculation order.
pub(super) fn tools_title(app: &PdfCraftApp) -> &'static str {
    match tools_shown(app) {
        LeftPanel::CalculationOrder => crate::i18n::t("Calculation order"),
        LeftPanel::Tool(id) => super::catalog::group(id).map_or_else(|| crate::i18n::t("All tools"), |g| crate::i18n::t(g.label)),
        LeftPanel::AllTools => crate::i18n::t("All tools"),
    }
}

/// What the Comments panel's title counts: the comments, and the replies when there are any.
pub(super) fn comment_counts(app: &PdfCraftApp) -> Option<String> {
    let info = &app.active_ids().and_then(|(_, id)| app.session.get(id))?.info;
    let replies = crate::comments_panel::reply_count(info);
    let count = crate::comments_panel::count(info);
    Some(if replies == 0 {
        count.to_string()
    } else {
        format!("{count} · {}", crate::i18n::trn(crate::i18n::current(), replies as u64, "{n} reply", "{n} replies"))
    })
}

/// Carries out `action` on the workspace; one it refuses changes nothing.
pub(super) fn apply(app: &mut PdfCraftApp, action: Action<PanelId>) {
    drop(Arc::make_mut(&mut app.dock).apply(action, false, permissions));
}

fn side_icon(panel: RightPanel) -> &'static str {
    match panel {
        RightPanel::Comments => "tb-message-2",
        RightPanel::Bookmarks => "tb-bookmark",
        RightPanel::Pages => "tb-files",
        RightPanel::Fields => "tb-forms",
        RightPanel::Layers => "tb-layers-subtract",
        RightPanel::Attachments => "tb-paperclip",
        RightPanel::Signatures => "tb-signature",
        RightPanel::Accessibility => "tb-accessible",
        RightPanel::Tags => "tb-tag",
        RightPanel::Search => "tb-search",
        RightPanel::Compare => "tb-git-compare",
    }
}

/// What the dock reads of the panels: their names, which its accessibility nodes and drop targets show.
#[derive(Clone, Debug, Default, PartialEq, PlainData)]
pub(crate) struct DockSpecs {
    /// The page area's title.
    document_title: String,
}

impl PanelSpecs<PanelId> for DockSpecs {
    fn spec(&self, panel: &PanelId) -> PanelSpec {
        match panel {
            PanelId::Document => PanelSpec::new(self.document_title.clone()).canvas(),
            other => PanelSpec::new(other.name()),
        }
    }

    fn permissions(&self, panel: &PanelId) -> Permissions {
        permissions(panel)
    }
}

/// Reads the specs' inputs, moving the specs' revision only when one changed.
fn refresh_specs(app: &mut PdfCraftApp) {
    let specs = DockSpecs { document_title: crate::i18n::t("Document").to_owned() };
    if *app.dock_specs != specs {
        *app.dock_specs = specs;
    }
}

/// The dock over the app in one pass: only the page area, over which the side panels float.
struct Panels<'a> {
    app: &'a mut PdfCraftApp,
}

impl DockPanels<PanelId> for Panels<'_> {
    fn body(&mut self, _: &PanelId, _: &mut Ui, _: &mut BodyCx<'_>) {}

    fn group_view(&mut self, panels: &[PanelId], _active: usize, ui: &mut Ui, at: GroupAt, _cx: &mut BodyCx<'_>) -> Option<f32> {
        match at {
            GroupAt::Show(rect) if panels.contains(&PanelId::Document) => {
                document_view(self.app, ui, rect);
                Some(rect.height())
            }
            _ => None,
        }
    }
}

/// The Comments panel's buttons beside its title.
pub(super) fn comments_header(app: &mut PdfCraftApp, ui: &mut Ui) {
    let Some((index, id)) = app.active_ids() else { return };
    let enabled: Vec<&str> = ["comment.hide_all", "comment.summarize", "comment.export", "comment.import", "comment.flatten"]
        .into_iter()
        .filter(|id| pdfcraft_engine::commands::command(id).is_some_and(|spec| app.command_enabled(spec)))
        .collect();
    let command = {
        let Some(doc) = app.session.get(id) else { return };
        crate::comments_panel::header(ui, doc, &mut app.views[index], &app.comment_prefs, |id| enabled.contains(&id))
    };
    if let Some(command) = command {
        app.run_command(&ui.ctx().clone(), command);
    }
}

/// The document panel's view in `rect`: the active document alone on black in full screen, the OCR Verify screen
/// (its four panes under the window's tabs, menus and toolbar, which stay, #6485), the expanded All tools view, or
/// the page area.
fn document_view(app: &mut PdfCraftApp, ui: &mut Ui, rect: egui::Rect) {
    app.settle_document_view();
    if app.full_screen_document() {
        ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
        if let Some(i) = app.active {
            match crate::compare_ui::side_by_side(app, i) {
                Some((old, new)) => crate::compare_ui::compare_area(app, old, new, ui),
                None => crate::canvas::document_area(app, i, ui),
            }
        }
    } else if app.ocr_verify.open {
        // Verify's four panes keep to the room between the side panels.
        let beside = beside(app, ui, rect);
        let clear = beside.sides.clear(rect).0;
        super::floating::navigation(app, ui, &beside);
        crate::ocr_verify::show(app, &mut ui.new_child(egui::UiBuilder::new().max_rect(clear).id_salt("kaekrub-verify")));
        super::floating::tools(app, ui, &beside);
    } else if app.mode == Mode::AllTools && app.all_tools_full && !app.hidden_interface().window_ui {
        crate::all_tools_ui::show(app, ui);
    } else if crate::chrome::status_bar_shown(app) {
        // KaeKrub: the status bar across the whole window, and the side panels floating over the page above it.
        let env = craft::ui::runtime::env::Env::of(ui);
        let height = env.tokens.size.bar.status;
        let (fill, line) = (crate::home::start::token(env.tokens.color.surface.panel), crate::home::start::token(env.tokens.color.line.divider));
        let bar = egui::Rect::from_min_max(egui::pos2(rect.left(), (rect.bottom() - height).max(rect.top())), rect.max);
        let page = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), bar.top()));
        let beside = beside(app, ui, page);
        let clear = beside.sides.clear(page).0;
        super::floating::navigation(app, ui, &beside);
        app.page_room = runs_on_beneath(app).then(|| egui::Rect::from_min_max(egui::pos2(page.left(), ui.ctx().content_rect().top()), page.max));
        let mut page_ui = ui.new_child(egui::UiBuilder::new().max_rect(clear).id_salt("kaekrub-page-area"));
        crate::panes::page_area(app, &mut page_ui);
        app.page_room = None;
        super::floating::tools(app, ui, &beside);
        ui.painter().rect_filled(bar, 0.0, fill);
        ui.painter().hline(bar.x_range(), bar.top() + 0.5, egui::Stroke::new(1.0, line));
        let mut bar_ui =
            ui.new_child(egui::UiBuilder::new().max_rect(bar).id_salt("kaekrub-status-bar").layout(egui::Layout::left_to_right(egui::Align::Center)));
        bar_ui.set_clip_rect(bar);
        crate::chrome::status_bar::show(app, &mut bar_ui);
    } else {
        crate::panes::page_area(app, ui);
    }
}

/// Whether the document runs on beneath the bars and the panels when it is larger than the room between them: one page
/// view alone does. Two views side by side and the page grid keep to the clear room.
fn runs_on_beneath(app: &PdfCraftApp) -> bool {
    let Some(index) = app.active else { return false };
    app.panes.split.is_none() && app.views.get(index).is_some_and(|view| !view.organize) && crate::compare_ui::side_by_side(app, index).is_none()
}

/// The side panels to draw over the document's area `room`: which are open, and where they lie.
fn beside(app: &PdfCraftApp, ui: &Ui, room: egui::Rect) -> super::floating::Beside {
    let active = app.active.is_some();
    // Read mode hides the tools, not the navigation panels. The start page shows neither, as the drafts draw it.
    let tools = active && app.mode != Mode::Read && app.dock.layout().contains(&PanelId::Tools);
    let navigation = active && open_side(&app.dock).is_some();
    let room = egui::Rect::from_min_max(egui::pos2(room.left(), (room.top() + app.notice_inset).min(room.bottom())), room.max);
    super::floating::place(app, ui, room, navigation, tools)
}

/// The page's room between the two panels below which the navigation panel gives way, a little under an A4 page at 100%.
const COMFORTABLE_PAGE: f32 = 480.0;

/// Closes the navigation panel in a window too narrow for both panels and the page, and opens it again once there is
/// room. One the user opens there stays.
fn make_room(app: &mut PdfCraftApp, ui: &Ui) {
    if app.active.is_none() || app.full_screen_document() {
        return;
    }
    let shown = app.right().is_some();
    let other = app.mode != Mode::Read && app.dock.layout().contains(&PanelId::Tools);
    // Panels the user made wider narrow first.
    let need = 2.0 * (app.panel_width.width().min(TOOLS_WIDTH) + krub_glass::GAP) + COMFORTABLE_PAGE;
    let show = app.make_room.step(ui.ctx().content_rect().width(), need, shown, other);
    if show != shown {
        app.set_right(show.then_some(app.last_right));
    }
}

/// Draws the dock. Call after the top bars and before the central panel.
///
/// The area gets the app's workspace `Arc` and reports every change of the pass; they are applied to `app.dock` here,
/// the area's own actions first, then the ones the bodies requested. A pass applies only what it reported.
pub fn dock(app: &mut PdfCraftApp, ui: &mut Ui) {
    fit_tools_to_window(app, ui);
    make_room(app, ui);
    keep_panel_widths_equal(app, ui);
    refresh_specs(app);
    let workspace = Arc::clone(&app.dock);
    // KaeKrub: the dock shows the page area alone; the side panels float over it (`document_view`).
    let keep = BTreeSet::from([PanelKey::of(&PanelId::Document)]);
    if *app.dock_shown != keep {
        *app.dock_shown = keep;
    }
    let shown = std::mem::take(&mut app.dock_shown);
    // The specs leave the app while its panels borrow it, and come back with their revision.
    let specs = std::mem::take(&mut app.dock_specs);
    let inset = app.notice_inset;
    let mut panels = Panels { app: &mut *app };
    let config = DockConfig::default().native_windows(false).iconic_mode(IconicMode::Flyouts).column_bars(false);
    let output =
        DockArea::new("Dock", Bind::given(workspace), &specs, &mut panels, config).hide(HidePanels::Except(&shown)).top_inset(inset).show(ui);
    app.dock_specs = specs;
    app.dock_shown = shown;
    let before = right_of(&app.dock);
    let actions: Vec<_> = output.actions.into_iter().chain(output.requested).filter_map(keep_rail_icons).collect();
    if !actions.is_empty() {
        let dock = Arc::make_mut(&mut app.dock);
        for action in actions {
            // The area drops what the workspace refuses; one refused here is stale, not the user's mistake.
            drop(dock.apply(action, false, permissions));
        }
    }
    let after = right_of(&app.dock);
    if after != before {
        app.right_panel_chosen(before, after);
    }
    if let Some(panel) = open_side(&app.dock).and_then(PanelId::side) {
        app.last_right = panel;
    }
}

/// A side panel's close collapses the rail to its icons instead of taking panels out of the layout, which would drop
/// their rail icons and leave no way back to them; Close Others in the rail's group closes nothing.
fn keep_rail_icons(action: Action<PanelId>) -> Option<Action<PanelId>> {
    match action {
        Action::Close { panel, .. } | Action::CloseGroup { panel, .. } if SIDE.contains(&panel) => Some(Action::set_iconic(panel, true)),
        Action::CloseOthers { panel, .. } if SIDE.contains(&panel) => None,
        action => Some(action),
    }
}

/// What `ui.panel` and `ui.state` report.
pub fn state(app: &PdfCraftApp) -> Value {
    let side = open_side(&app.dock);
    json!({
        "tools_side": edge_name(edge_of(&app.dock, PanelId::Tools)),
        "tools_open": app.dock.layout().contains(&PanelId::Tools),
        "rail_side": edge_name(Some(rail_edge(app.rail_side))),
        "panels_swapped": panels_swapped(app),
        "side_open": side.is_some(),
        "side_panel": side.and_then(PanelId::side).map(|r| format!("{r:?}")),
    })
}

/// The reply when the dock does not allow a change to a panel.
fn refused() -> String {
    crate::i18n::t("The dock does not allow that change to this panel").to_owned()
}

/// Opens or closes `panel` in the workspace, the one write path for panel visibility.
fn show_panel(app: &mut PdfCraftApp, panel: PanelId, visible: bool) -> Result<(), String> {
    set_shown(Arc::make_mut(&mut app.dock), panel, visible).map_err(|_| refused())
}

/// Shows or hides `panel` in `workspace`. A side panel stays in the layout as an icon of its column: showing it
/// expands the column with it in front, hiding it collapses the column to its icons. One closed from its tab comes
/// back to its recorded place first.
fn set_shown(workspace: &mut Workspace<PanelId>, panel: PanelId, visible: bool) -> Result<(), DockError> {
    let fallback = (panel != PanelId::Toolbar && workspace.layout().contains(&PanelId::Toolbar)).then_some(PanelId::Toolbar);
    if panel.side().is_none() {
        return workspace.set_visible(panel, visible, fallback, false, permissions);
    }
    if visible {
        workspace.set_visible(panel, true, fallback, false, permissions)?;
        return workspace.apply(Action::set_iconic(panel, false), false, permissions).map(drop);
    }
    if workspace.layout().panel_state(&panel) != PanelState::Front {
        return Ok(());
    }
    workspace.apply(Action::set_iconic(panel, true), false, permissions).map(drop)
}

/// The side panel `workspace` has open, `None` when every side panel is closed.
pub(crate) fn right_of(workspace: &Workspace<PanelId>) -> Option<RightPanel> {
    open_side(workspace).and_then(PanelId::side)
}

/// Opens or closes `panel`, telling the user when the dock refuses.
pub(crate) fn set_panel_visible(app: &mut PdfCraftApp, panel: PanelId, visible: bool) {
    if let Err(error) = show_panel(app, panel, visible) {
        app.notify(error);
    }
}

/// Whether the left panel `panel` is the one the tool panels show and the dock has them open.
pub(crate) fn panel_visible(app: &PdfCraftApp, panel: LeftPanel) -> bool {
    app.left == panel && app.dock.layout().contains(&PanelId::Tools)
}

/// Moves the column holding `panel` to the `edge` dock.
fn move_to_edge(app: &mut PdfCraftApp, panel: PanelId, edge: DockEdge) -> Result<(), String> {
    if !app.dock.layout().contains(&panel) {
        return Err(format!("open the {} panel first", panel.name()));
    }
    if edge_of(&app.dock, panel) == Some(edge) {
        return Ok(());
    }
    let to = if SIDE.contains(&panel) && edge_of(&app.dock, PanelId::Toolbar) == Some(edge) {
        Target::at(PanelId::Toolbar, DockPlacement::column(false))
    } else {
        edge_target(&app.dock, edge)
    };
    Arc::make_mut(&mut app.dock).apply(Action::move_column(panel, to), false, permissions).map(drop).map_err(|_| refused())
}

/// Puts the rail, and the side panels that share its edge, on `side`.
pub(crate) fn set_rail_side(app: &mut PdfCraftApp, side: DockSide) -> Result<(), String> {
    let edge = rail_edge(side);
    for panel in [PanelId::Toolbar].into_iter().chain(SIDE) {
        if app.dock.layout().contains(&panel) {
            move_to_edge(app, panel, edge)?;
        }
    }
    app.rail_side = side;
    Ok(())
}

/// KaeKrub: which panels show when the app starts, as KhianKrub's Show at start (SIDE.2). Named by panel, not by side,
/// so it holds when the sides are swapped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartupPanels {
    /// The navigation panel (page thumbnails) and Tools, as the drafts draw them (`02-home`).
    Both,
    /// The default, as KhianKrub's: Tools shown, navigation's panel closed, whatever the opened file asks for.
    #[default]
    ToolsOnly,
    NavigationOnly,
    None,
}

impl StartupPanels {
    /// Whether (navigation's panel, the Tools pane) show.
    pub fn shows(self) -> (bool, bool) {
        match self {
            Self::Both => (true, true),
            Self::ToolsOnly => (false, true),
            Self::NavigationOnly => (true, false),
            Self::None => (false, false),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            // Settings saved while this was the default say "both", chosen or not: they get the new default.
            Self::Both => "navigation_and_tools",
            Self::ToolsOnly => "tools",
            Self::NavigationOnly => "navigation",
            Self::None => "none",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Both, Self::ToolsOnly, Self::NavigationOnly, Self::None].into_iter().find(|which| which.name() == name)
    }
}

/// The window width under which the app starts with no panels, so the page has the room.
const NARROW_START: f32 = 900.0;

/// Shows the panels [`StartupPanels`] names (none in a window under [`NARROW_START`] points wide): at launch, once the
/// window's width is known.
pub(crate) fn show_at_start(app: &mut PdfCraftApp, window_width: f32) {
    let (nav, tools) = if window_width < NARROW_START { (false, false) } else { app.startup_panels.shows() };
    // A closed navigation panel stays closed when a document opens; Comments with it. A shown one opens on its last
    // panel (the page thumbnails at first), with a document or none.
    app.right_panel_closed = !nav;
    if nav {
        if app.right().is_none() {
            app.set_right(Some(app.last_right));
        }
    } else if let Some(panel) = open_side(&app.dock) {
        let _ = show_panel(app, panel, false);
    }
    let _ = show_panel(app, PanelId::Tools, tools);
}

/// KaeKrub: whether the side panels are swapped, as KhianKrub's Options › Side panels (SIDE.1): the Tools pane on the
/// left and the navigation rail with its panels on the right. KaeKrub's own arrangement has navigation on the left and
/// Tools on the right; the rail's side says which.
pub(crate) fn panels_swapped(app: &PdfCraftApp) -> bool {
    app.rail_side != DockSide::Start
}

/// Puts navigation and Tools on the sides `swapped` says ([`panels_swapped`]). A closed Tools pane moves too, so it
/// opens on its new side.
pub(crate) fn set_panels_swapped(app: &mut PdfCraftApp, swapped: bool) -> Result<(), String> {
    set_rail_side(app, if swapped { DockSide::End } else { DockSide::Start })?;
    let closed = !app.dock.layout().contains(&PanelId::Tools);
    if closed {
        show_panel(app, PanelId::Tools, true)?;
    }
    let moved = move_to_edge(app, PanelId::Tools, if swapped { DockEdge::Start } else { DockEdge::End });
    if closed {
        show_panel(app, PanelId::Tools, false)?;
    }
    moved
}

fn edge_param(value: &str, key: &str) -> Result<DockEdge, String> {
    match value {
        "left" => Ok(DockEdge::Start),
        "right" => Ok(DockEdge::End),
        _ => Err(format!("{key} must be left or right")),
    }
}

/// `ui.panel {panel, open?, edge?}`, `ui.panel {rail_side}`, `ui.panel {swapped: bool | "toggle"}` (KaeKrub: navigation and
/// Tools swap sides; production's `rail_controls` is refused) and `ui.dock.reset` (`reset`).
///
/// A request is checked whole before anything changes. Panel sizes are not parameters: they are the dock's, set by
/// dragging a divider or by `ui.dock.apply`.
pub fn command(app: &mut PdfCraftApp, reset: bool, params: &Value) -> Result<Value, String> {
    if reset {
        Arc::make_mut(&mut app.dock).replace(default_workspace(app.rail_side));
        return Ok(json!({ "side_panels": state(app) }));
    }
    if params.get("width").is_some_and(|width| !width.is_null()) {
        return Err("panel sizes are set by dragging a divider or by ui.dock.apply".into());
    }
    let rail = match params.get("rail_side") {
        None | Some(Value::Null) => None,
        Some(Value::String(side)) if side == "toggle" => {
            Some(if rail_edge(app.rail_side) == DockEdge::Start { DockSide::End } else { DockSide::Start })
        }
        Some(value) => {
            let edge = edge_param(value.as_str().unwrap_or_default(), "rail_side")?;
            Some(if edge == DockEdge::Start { DockSide::Start } else { DockSide::End })
        }
    };
    // KaeKrub: the view controls live in the status bar only; production's bar at the top is gone.
    if params.get("rail_controls").is_some_and(|value| !value.is_null()) {
        return Err("the page navigation controls are in the status bar; rail_controls is gone".into());
    }
    // KaeKrub: navigation and Tools swap sides together (`swapped`: true, false or "toggle").
    let swapped = match params.get("swapped") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(on)) => Some(*on),
        Some(Value::String(toggle)) if toggle == "toggle" => Some(!panels_swapped(app)),
        Some(_) => return Err("swapped must be true, false or \"toggle\"".into()),
    };
    let panel = match params.get("panel") {
        None | Some(Value::Null) if rail.is_some() || swapped.is_some() => None,
        value => {
            let name = value.and_then(Value::as_str).ok_or("panel must be \"tools\", \"side\" or a side panel's name")?;
            // KaeKrub: the ribbon holds the quick tools; production's toolbar panel is gone.
            if name == "toolbar" {
                return Err("the toolbar is gone: the ribbon holds its tools (ui.set ribbon picks a tab)".into());
            }
            Some(if name == "side" {
                PanelId::from(app.last_right)
            } else {
                PanelId::parse(name).ok_or("panel must be \"tools\", \"side\" or a side panel's name")?
            })
        }
    };
    let open = match params.get("open") {
        None | Some(Value::Null) => None,
        Some(value) => Some(value.as_bool().ok_or("open must be a boolean")?),
    };
    let edge = match params.get("edge") {
        None | Some(Value::Null) => None,
        Some(value) => Some(edge_param(value.as_str().unwrap_or_default(), "edge")?),
    };
    if let Some(panel) = panel {
        if let Some(open) = open {
            show_panel(app, panel, open)?;
        }
        if let Some(edge) = edge {
            move_to_edge(app, panel, edge)?;
        }
    }
    if let Some(side) = rail {
        set_rail_side(app, side)?;
    }
    if let Some(swapped) = swapped {
        set_panels_swapped(app, swapped)?;
        app.sync_open_panels_swapped();
    }
    Ok(json!({ "side_panels": state(app) }))
}

/// `ui.dock.apply {action}`: one dock action applied to the workspace under the panels' permissions.
#[cfg(not(target_arch = "wasm32"))]
pub fn dock_method(app: &mut PdfCraftApp, method: &str, params: &Value) -> Option<Result<Value, String>> {
    dock_rpc::dock_method(Arc::make_mut(&mut app.dock), &*app.dock_specs, false, method, params)
}

/// The framework's dock table is the desktop's (`craft::automation::dock`): the web answers no dock method.
#[cfg(target_arch = "wasm32")]
pub fn dock_method(_app: &mut PdfCraftApp, _method: &str, _params: &Value) -> Option<Result<Value, String>> {
    None
}

/// The dock's layout for `ui.inspect`.
#[cfg(not(target_arch = "wasm32"))]
pub fn dock_inspect(app: &PdfCraftApp) -> Value {
    dock_rpc::inspect(&app.dock)
}

/// The dock's layout for `ui.inspect`: the web has no dock table to read it with.
#[cfg(target_arch = "wasm32")]
pub fn dock_inspect(_app: &PdfCraftApp) -> Value {
    Value::Null
}

/// What [`migrate`] read from settings written before the dock.
pub(crate) struct Migrated {
    /// The arrangement the old layout stood for.
    pub workspace: Workspace<PanelId>,
    /// The side the old rail was on.
    pub rail_side: DockSide,
}

/// The old layout's facts, from either old format.
struct Old {
    tools_right: bool,
    rail: DockSide,
    tools_open: bool,
    tools_width: Option<f64>,
    side_open: bool,
    side_width: Option<f64>,
}

/// Where the old docking tree held a panel.
struct Found {
    /// The panel's group held only it: a tab group or stack of its own.
    alone: bool,
    /// The innermost split around the panel's own group.
    split: Option<Split>,
}

struct Split {
    horizontal: bool,
    /// The panel is in the split's second (right or bottom) child.
    second: bool,
    /// The split's fixed size, when it is the panel's side.
    size: Option<f64>,
}

/// The pixel size of `size` (`{"FixedFirst": w}` or `{"FixedSecond": w}`) when it fixes the side
/// the panel is on.
fn fixed_size(size: Option<&Value>, second: bool) -> Option<f64> {
    let key = if second { "FixedSecond" } else { "FixedFirst" };
    size?.get(key)?.as_f64()
}

fn group_ids(node: &Value) -> Option<Vec<&str>> {
    if let Some(tabs) = node.get("Tabs") {
        return Some(tabs.get("panels")?.as_array()?.iter().filter_map(Value::as_str).collect());
    }
    let entries = node.get("Stack")?.get("entries")?.as_array()?;
    Some(entries.iter().filter_map(|entry| entry.get("panel")?.as_str()).collect())
}

fn find(node: &Value, panel: &str, depth: usize) -> Option<Found> {
    if depth > MAX_DEPTH {
        return None;
    }
    if let Some(ids) = group_ids(node) {
        return ids.contains(&panel).then(|| Found { alone: ids.iter().all(|id| *id == panel), split: None });
    }
    let split = node.get("Split")?;
    for (key, second) in [("first", false), ("second", true)] {
        if let Some(mut found) = split.get(key).and_then(|child| find(child, panel, depth + 1)) {
            // A panel sharing its group was placed by its group, not by a split.
            if found.alone && found.split.is_none() {
                let horizontal = split.get("axis").and_then(Value::as_str) == Some("Horizontal");
                found.split = Some(Split { horizontal, second, size: fixed_size(split.get("size"), second) });
            }
            return Some(found);
        }
    }
    None
}

/// Whether `node`'s splits nest deeper than [`find`] walks.
fn too_deep(node: &Value, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return true;
    }
    node.get("Split").is_some_and(|split| ["first", "second"].into_iter().any(|key| split.get(key).is_some_and(|child| too_deep(child, depth + 1))))
}

/// The old layout's saved place of a closed panel: whether it was on the right and its width.
fn hidden_place<'a>(old: &'a Value, panel: &str) -> Option<&'a Value> {
    old.get("hidden")?.as_array()?.iter().find_map(|entry| {
        let pair = entry.as_array()?;
        (pair.first()?.as_str()? == panel).then(|| pair.get(1)).flatten()
    })
}

fn floating_contains(old: &Value, panel: &str) -> bool {
    old.get("layout").and_then(|l| l.get("floating")).and_then(Value::as_array).is_some_and(|groups| {
        groups.iter().any(|group| group.get("panels").and_then(Value::as_array).is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(panel))))
    })
}

/// A panel of the old layout: on the right edge, open, and its width where the layout stated it
/// in points. A floating or tabbed panel counts as on the left, as the old Tools side reading did.
fn old_panel(old: &Value, panel: &str) -> (bool, bool, Option<f64>) {
    let root = old.get("layout").and_then(|l| l.get("root"));
    if let Some(found) = root.and_then(|root| find(root, panel, 0)) {
        return match found.split {
            Some(split) if split.horizontal => (split.second, true, split.size),
            _ => (false, true, None),
        };
    }
    if floating_contains(old, panel) {
        return (false, true, None);
    }
    let Some(place) = hidden_place(old, panel) else { return (false, false, None) };
    let right = place.get("placement").and_then(|p| p.get("Split")).and_then(Value::as_str) == Some("Right");
    let left = place.get("placement").and_then(|p| p.get("Split")).and_then(Value::as_str) == Some("Left");
    let size = if right || left { fixed_size(place.get("size"), right) } else { None };
    (right, false, size)
}

/// The `side_panels` value of version 1.
fn read_side_panels(value: &Value) -> Option<Old> {
    if value.get("version").and_then(Value::as_u64) != Some(1) {
        return None;
    }
    let text = |key: &str| value.get(key).and_then(Value::as_str);
    let width = |key: &str| value.get(key).and_then(Value::as_f64);
    Some(Old {
        tools_right: text("tools_side") == Some("right"),
        rail: if text("rail_side") == Some("left") { DockSide::Start } else { DockSide::End },
        tools_open: value.get("tools_open").and_then(Value::as_bool).unwrap_or(true),
        tools_width: width("tools_width"),
        side_open: true,
        side_width: width("side_width"),
    })
}

/// The old `docking` value (craft-ui's `Workspace`) as plain JSON. `None` when it has no document view, which the
/// old layout always held.
fn read_docking(saved: &Value) -> Option<Old> {
    let old = saved.get("docking")?;
    let root = old.get("layout")?.get("root")?;
    // A tree deeper than the walk reads is cut off whole, not read as one that lacks its panels.
    if too_deep(root, 0) {
        return None;
    }
    find(root, "canvas", 0)?;
    let (tools_right, tools_open, tools_width) = old_panel(old, "tools");
    let (_, side_open, side_width) = old_panel(old, "inspector");
    Some(Old {
        tools_right,
        rail: DockSide::End,
        tools_open: saved.get("docking_left_open").and_then(Value::as_bool).unwrap_or(tools_open),
        tools_width,
        side_open,
        side_width,
    })
}

/// The workspace `old` stands for, with its pixel widths when `widths`.
fn build(old: &Old, right: Option<RightPanel>, widths: bool) -> Option<Workspace<PanelId>> {
    let mut workspace = default_workspace(old.rail);
    let apply = |workspace: &mut Workspace<PanelId>, action| workspace.apply(action, false, permissions).ok();
    if old.tools_right {
        let to = edge_target(&workspace, DockEdge::End);
        let moved = workspace.apply(Action::move_column(PanelId::Tools, to), false, permissions);
        moved.ok()?;
    }
    let side = right.filter(|_| old.side_open).map(PanelId::from);
    if let Some(side) = side {
        set_shown(&mut workspace, side, true).ok()?;
    }
    if !old.tools_open {
        workspace.set_visible(PanelId::Tools, false, None, false, permissions).ok()?;
    }
    if widths {
        if let (true, Some(width)) = (old.tools_open, old.tools_width) {
            apply(&mut workspace, Action::resize_column(PanelId::Tools, width as f32))?;
        }
        if let (Some(side), Some(width)) = (side, old.side_width) {
            apply(&mut workspace, Action::resize_column(side, width as f32))?;
        }
    }
    Some(workspace)
}

/// Reads the layout of settings written before the dock: `side_panels`, else the older `docking`, with the side panel
/// that was open in `docking_right`. Nothing in it is an error: a malformed or unknown value gives `None`, and the
/// caller takes [`default_workspace`]. A width the dock refuses is dropped and the rest kept.
pub(crate) fn migrate(saved: &Value) -> Option<Migrated> {
    let old = match saved.get("side_panels") {
        Some(value) => read_side_panels(value)?,
        None => read_docking(saved)?,
    };
    let right = saved.get("docking_right").and_then(|v| serde_json::from_value::<Option<RightPanel>>(v.clone()).ok()).flatten();
    let workspace = build(&old, right, true).or_else(|| build(&old, right, false))?;
    Some(Migrated { workspace, rail_side: old.rail })
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;

    /// KaeKrub: a new install has Tools opposite the rail (at the end edge unless the sides are swapped), and no
    /// floating toolbar over the page (the ribbon carries the quick tools).
    #[test]
    fn new_workspace_docks_tools_opposite_the_rail_without_a_floating_toolbar() {
        for side in [DockSide::Start, DockSide::End] {
            let workspace = default_workspace(side);
            assert!(workspace.layout().validate().is_ok());
            assert_ne!(edge_of(&workspace, PanelId::Tools), Some(rail_edge(side)));
            assert!(edge_of(&workspace, PanelId::Tools).is_some());
            assert!(!workspace.layout().contains(&PanelId::Toolbar));
        }
    }

    fn tabs(panels: &[&str]) -> Value {
        json!({"Tabs": {"panels": panels, "active": 0}})
    }

    fn split(size: Value, first: Value, second: Value) -> Value {
        json!({"Split": {"axis": "Horizontal", "size": size, "first": first, "second": second}})
    }

    fn workspace(root: Value, floating: Value, hidden: Value) -> Value {
        json!({"docking": {"layout": {"root": root, "floating": floating}, "hidden": hidden}})
    }

    fn with_side(mut saved: Value, panel: &str) -> Value {
        saved["docking_right"] = json!(panel);
        saved
    }

    /// An old layout migrates to the panels' edges and open state, whatever the old widths were.
    #[test]
    fn an_old_saved_layout_migrates_to_the_dock_workspace() {
        let hidden_place = |side: &str, size: f64| json!({"floating": null, "anchor": "canvas", "placement": {"Split": side}, "size": {"FixedSecond": size}, "stack": null, "sibling": ["canvas"]});
        // (case, saved, Tools open, Tools edge, side panel open). KaeKrub: an old layout keeps production's rail on the
        // right, so Tools sit opposite it, on the left (SIDE.1), unless the old layout named their side.
        let cases = [
            (
                "docked default",
                with_side(
                    workspace(
                        split(
                            json!({"FixedFirst": 300.0}),
                            tabs(&["tools"]),
                            split(json!({"FixedSecond": 400.0}), tabs(&["canvas"]), tabs(&["inspector"])),
                        ),
                        json!([]),
                        json!([]),
                    ),
                    "Bookmarks",
                ),
                true,
                DockEdge::Start,
                true,
            ),
            (
                "tools on the right",
                workspace(
                    split(
                        json!({"FixedSecond": 330.0}),
                        tabs(&["canvas"]),
                        split(json!({"FixedSecond": 290.0}), tabs(&["inspector"]), tabs(&["tools"])),
                    ),
                    json!([]),
                    json!([]),
                ),
                true,
                DockEdge::End,
                false,
            ),
            (
                "floated tools",
                workspace(
                    split(json!({"FixedSecond": 360.0}), tabs(&["canvas"]), tabs(&["inspector"])),
                    json!([{"panels": ["tools"], "active": 0, "rect": [10.0, 20.0, 300.0, 400.0]}]),
                    json!([]),
                ),
                true,
                DockEdge::Start,
                false,
            ),
            (
                "tools tabbed with the inspector",
                with_side(
                    workspace(split(json!({"FixedSecond": 350.0}), tabs(&["canvas"]), tabs(&["inspector", "tools"])), json!([]), json!([])),
                    "Pages",
                ),
                true,
                DockEdge::Start,
                true,
            ),
            (
                "hidden inspector and tools",
                with_side(
                    workspace(
                        tabs(&["canvas"]),
                        json!([]),
                        json!([["inspector", hidden_place("Right", 380.0)], ["tools", hidden_place("Right", 300.0)]]),
                    ),
                    "Bookmarks",
                ),
                false,
                DockEdge::Start,
                false,
            ),
            (
                "version 1 value",
                with_side(
                    json!({"side_panels": {"version": 1, "tools_side": "right", "tools_open": true, "tools_width": 300.0, "side_width": 400.0}}),
                    "Pages",
                ),
                true,
                DockEdge::End,
                true,
            ),
        ];
        for (name, saved, tools_open, edge, side_open) in cases {
            let migrated = migrate(&saved).unwrap_or_else(|| panic!("{name}: not migrated"));
            assert_eq!(migrated.workspace.layout().contains(&PanelId::Tools), tools_open, "{name}: Tools open");
            if tools_open {
                assert_eq!(edge_of(&migrated.workspace, PanelId::Tools), Some(edge), "{name}: Tools edge");
            }
            assert_eq!(open_side(&migrated.workspace).is_some(), side_open, "{name}: side panel open");
            assert_eq!(migrated.rail_side, DockSide::End, "{name}: rail side");
        }
        let left = migrate(&json!({"side_panels": {"version": 1, "rail_side": "left"}})).expect("migrates");
        assert_eq!(left.rail_side, DockSide::Start);
    }

    #[test]
    fn malformed_values_give_the_default_workspace() {
        let default = default_workspace(DockSide::End);
        let take = |saved: &Value| migrate(saved).map_or_else(|| default.clone(), |m| m.workspace);
        for saved in [
            json!({"docking": "not a layout"}),
            json!({"docking": {"layout": [1, 2]}}),
            json!({"docking": {"layout": {"root": {"Split": {"axis": 3, "size": {"FixedFirst": "wide"}, "first": null}}}}}),
            json!({"side_panels": {"version": 2, "tools_side": "right"}}),
            json!({"side_panels": "right"}),
        ] {
            assert_eq!(take(&saved), default, "{saved}");
        }
        // Deep trees are cut off rather than walked.
        let mut deep = tabs(&["tools"]);
        for _ in 0..200 {
            deep = split(json!({"Ratio": 0.5}), tabs(&["canvas"]), deep);
        }
        assert_eq!(take(&workspace(deep, json!([]), json!([]))), default);
    }

    fn harness(setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
            crate::PdfCraftApp::install_runtime(&cc.egui_ctx);
            {
                let mut app = PdfCraftApp::for_unit_tests();
                app.set_option(&egui::Context::default(), "language", "en").unwrap();
                // KaeKrub: a document open, as the start page shows no Tools panel.
                app.open_bytes(&egui::Context::default(), "form.pdf", None, include_bytes!("../../tests/data/form.pdf").to_vec()).unwrap();
                setup(&mut app);
                app
            }
        });
        h.run_steps(6);
        h
    }

    fn toolbar_x(h: &Harness<'static, PdfCraftApp>) -> f32 {
        h.state().dock.layout().floating.iter().find(|window| window.contains(&PanelId::Toolbar)).map_or(f32::NAN, |window| window.rect.min.x)
    }

    /// L-310 (KaeKrub): the default arrangement floats no quick toolbar, so nothing covers the page's left margin,
    /// whether the Tools pane is open or closed.
    #[test]
    fn no_toolbar_floats_over_the_page_by_default() {
        let closed = harness(|app| app.set_left_open(false));
        assert!(toolbar_x(&closed).is_nan(), "left closed: a toolbar floats at {}", toolbar_x(&closed));
        let open = harness(|_| {});
        assert!(toolbar_x(&open).is_nan(), "default: a toolbar floats at {}", toolbar_x(&open));
    }

    /// KaeKrub: the Tools header's Panel menu (the header has no expand button).
    fn tools_x(h: &Harness<'static, PdfCraftApp>) -> f32 {
        h.get_by_label("Panel menu").rect().center().x
    }

    /// A panel moved to the other edge is there again in a new app restored from the saved settings.
    #[test]
    fn saved_value_round_trips() {
        let default = harness(|_| {});
        assert!(tools_x(&default) > 700.0, "KaeKrub: Tools start at the right");
        // KaeKrub: Options › Side panels (swapped) puts Tools on the left; the sides are restored from that choice.
        let mut moved = harness(|app| {
            command(app, false, &json!({"swapped": true})).unwrap();
        });
        moved.run_steps(3);
        assert!(tools_x(&moved) < 700.0);
        let snapshot = moved.state().settings_snapshot();
        let restored = harness(move |app| app.apply_settings(&snapshot));
        assert!(tools_x(&restored) < 700.0);
    }

    /// A side panel closed from its tab, its group's menu or Close Others keeps every rail icon to reopen it by.
    #[test]
    fn closing_a_side_panel_keeps_the_rail_icons() {
        for close in [Action::close(PanelId::Bookmarks), Action::close_group(PanelId::Bookmarks), Action::close_others(PanelId::Bookmarks)] {
            let mut workspace = default_workspace(DockSide::End);
            set_shown(&mut workspace, PanelId::Bookmarks, true).unwrap();
            if let Some(action) = keep_rail_icons(close.clone()) {
                workspace.apply(action, false, permissions).unwrap();
            }
            assert!(SIDE.iter().all(|panel| workspace.layout().contains(panel)), "{close:?} dropped a rail icon");
        }
    }
}
