use super::{Rect, Sense, SheetApp, Stroke, StrokeKind, Style, Tokens, Ui, keytip_table, pos2, theme, vec2};

pub(super) fn sep(ui: &mut Ui) {
    if crate::widgets::pane_mode() {
        return;
    }
    if crate::ribbon_layout::split_capsule(ui) {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let color = if t.dark { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, 32) };
    let (r, _) = ui.allocate_exact_size(vec2(13.0, crate::ribbon_layout::CONTENT_H), Sense::hover());
    ui.painter().line_segment([pos2(r.center().x, r.top() + 6.0), pos2(r.center().x, r.bottom() - 6.0)], Stroke::new(1.0, color));
}

pub(super) fn active_style(app: &SheetApp) -> Style {
    app.session
        .active()
        .and_then(|d| {
            let sh = d.wb.active()?;
            Some(d.wb.styles.get(sh.style_id(d.selection.active)).clone())
        })
        .unwrap_or_default()
}

pub(super) fn theme_colors(app: &SheetApp) -> [u32; 12] {
    app.session.active().map(|d| d.wb.theme.colors).unwrap_or(gridcraft_engine::model::Theme::default().colors)
}

/// Runs a command from a ribbon click (menu-style: no params may open a dialog).
pub(super) fn act(app: &mut SheetApp, id: &str, params: serde_json::Value) {
    app.run_or_alert(id, params);
}

/// Keytips are painted, not focusable widgets: the grid retains keyboard focus.
pub(super) fn keytip(app: &SheetApp, ui: &Ui, sequence: &str, at: egui::Pos2) {
    let Some(rest) = app
        .keytips
        .prefix()
        .filter(|prefix| keytip_table::paints_badges(prefix))
        .and_then(|prefix| sequence.strip_prefix(prefix))
        .filter(|s| !s.is_empty())
    else {
        return;
    };
    let t = Tokens::get(ui.ctx());
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("ribbon_keytips"))).with_clip_rect(ui.clip_rect());
    let text = painter.layout_no_wrap(rest.into(), theme::ui_bold(10.5), t.text);
    let rect = Rect::from_center_size(at, text.size() + vec2(7.0, 3.0));
    painter.rect_filled(rect, 2.0, t.input_bg);
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, t.text_dim), StrokeKind::Inside);
    painter.galley(rect.min + vec2(3.5, 1.5), text, t.text);
}

/// Paint the badge for a control that runs command `id`, when the armed prefix matches.
pub(super) fn control_keytip(app: &SheetApp, ui: &Ui, response: &egui::Response, id: &str) {
    if let Some(sequence) = keytip_table::control_badge(app.keytips.prefix().unwrap_or_default(), id) {
        keytip(app, ui, sequence, response.rect.center_bottom());
    }
}

/// Paint the single badge for a menu anchor whose popup items run `targets`.
pub(super) fn anchor_keytip(app: &SheetApp, ui: &Ui, response: &egui::Response, targets: &[&str]) {
    if let Some(sequence) = keytip_table::anchor_badge(app.keytips.prefix().unwrap_or_default(), targets) {
        keytip(app, ui, sequence, response.rect.center_bottom());
    }
}

/// The `on` value for a ribbon checkbox command. A click has already flipped the checkbox bool, so
/// it is sent as is; a key tip leaves the bool untouched, so the command gets the opposite.
pub(super) fn checkbox_on(clicked: bool, shown: bool) -> bool {
    shown == clicked
}

/// Consume a one-shot keytip request for control `id` (set by `Action::Control`).
pub(super) fn invoke(app: &mut SheetApp, id: &str) -> bool {
    if app.ui.keytip_invoke == Some(id) {
        app.ui.keytip_invoke = None;
        true
    } else {
        false
    }
}

/// Force-open command for a popup: either a keytip invoke (open it) or a click (toggle).
pub(super) fn popup_command(forced: bool, clicked: bool) -> Option<egui::SetOpenCommand> {
    if forced { Some(egui::SetOpenCommand::Bool(true)) } else { clicked.then_some(egui::SetOpenCommand::Toggle) }
}

/// Per-control state of an [`editable_combo`]: the filter text and highlighted row.
#[derive(Clone, Default)]
struct ComboState {
    text: String,
    sel: i32,
    was_open: bool,
}

/// What the user did with an [`editable_combo`].
pub(crate) enum ComboResult {
    None,
    /// A row was applied: clicked or Enter on the highlighted row.
    Picked(String),
}

/// Excel-style dropdown: a filter field (type to narrow the list) plus arrow/Enter selection.
/// `items` are `(value, display)`; the value is what comes back. When `forced` (keytip invoke)
/// or clicked, the popup opens, focuses the filter field, and selects its text.
pub(crate) fn editable_combo(
    ui: &mut Ui,
    anchor: &egui::Response,
    salt: &'static str,
    current_value: &str,
    items: &[(&str, String)],
    forced: bool,
) -> ComboResult {
    combo_popup(ui, anchor, salt, current_value, items, ComboPopupOptions { forced, filter: true, under: None, pins: None })
}

/// The pins of a font list ([`krub_icons::fonts`]): their look and the translated headings.
pub(crate) struct FontPins {
    pub style: krub_icons::fonts::PinStyle,
    pub pinned_heading: String,
    pub all_heading: String,
}

impl FontPins {
    pub(crate) fn new(ui: &Ui, lang: crate::i18n::Language) -> Self {
        let t = Tokens::get(ui.ctx());
        FontPins {
            style: krub_icons::fonts::PinStyle {
                ink: t.text_dim,
                hover: t.hover,
                pin: lang.tr(krub_icons::fonts::PIN).to_string(),
                unpin: lang.tr(krub_icons::fonts::UNPIN).to_string(),
                announce: |resp, label| resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label)),
            },
            pinned_heading: lang.tr(krub_icons::fonts::PINNED_FONTS).to_string(),
            all_heading: lang.tr(krub_icons::fonts::ALL_FONTS).to_string(),
        }
    }
}

/// [`editable_combo`] for fonts: with nothing typed, the pinned fonts head the list under Pinned
/// Fonts, then every font under All Fonts; each row has a pin at its right end. The list stays
/// open while fonts are pinned and closes when one is picked.
pub(crate) fn font_editable_combo(
    ui: &mut Ui,
    anchor: &egui::Response,
    salt: &'static str,
    current_value: &str,
    items: &[(&str, String)],
    forced: bool,
    pins: FontPins,
) -> ComboResult {
    combo_popup(ui, anchor, salt, current_value, items, ComboPopupOptions { forced, filter: true, under: None, pins: Some(pins) })
}

/// The dropdown of [`editable_combo`] without the filter field: the whole list, picked by click or
/// arrows and Enter. It drops directly below `under` and is as wide as it, like Excel's Font Size
/// list under its box.
pub(super) fn list_combo(
    ui: &mut Ui,
    anchor: &egui::Response,
    under: Rect,
    salt: &'static str,
    current_value: &str,
    items: &[(&str, String)],
) -> ComboResult {
    combo_popup(ui, anchor, salt, current_value, items, ComboPopupOptions { forced: false, filter: false, under: Some(under), pins: None })
}

/// What the header of a combo popup hands to its list: the rows to show and the highlighted one.
struct ComboHead {
    filtered: Vec<usize>,
    /// Per row of `filtered` with pins: the heading drawn above it, if any, and whether it's pinned.
    marks: Vec<(Option<&'static str>, bool)>,
    sel: i32,
    down: bool,
    up: bool,
    enter: bool,
}

struct ComboPopupOptions {
    forced: bool,
    filter: bool,
    under: Option<Rect>,
    pins: Option<FontPins>,
}

/// The rows a combo shows for filter text `lower` (lowercase): indices into `items`, and with
/// `pins` each row's heading and pinned mark. Pinned fonts head the list only while nothing is
/// typed; typing lists each match once.
fn display_rows(items: &[(&str, String)], lower: &str, pins: Option<&[String]>) -> (Vec<usize>, Vec<(Option<&'static str>, bool)>) {
    let Some(pins) = pins else {
        let filtered = items.iter().enumerate().filter(|(_, (_, d))| d.to_lowercase().contains(lower)).map(|(i, _)| i).collect();
        return (filtered, Vec::new());
    };
    let names: Vec<String> = items.iter().map(|(v, _)| v.to_string()).collect();
    let mut filtered = Vec::new();
    let mut marks = Vec::new();
    if lower.is_empty() {
        let mut heading = None;
        for row in krub_icons::fonts::rows(&names, pins) {
            match row {
                krub_icons::fonts::Row::Heading(h) => heading = Some(h),
                krub_icons::fonts::Row::Font { index, pinned } => {
                    filtered.push(index);
                    marks.push((heading.take(), pinned));
                }
            }
        }
    } else {
        for (i, (v, d)) in items.iter().enumerate() {
            if d.to_lowercase().contains(lower) {
                filtered.push(i);
                marks.push((None, krub_icons::fonts::is_pinned(pins, v)));
            }
        }
    }
    (filtered, marks)
}

/// Arrow and Enter keys (taken out of the input so a filter field never sees them), the filter
/// field when `text` is given, and the rows its text matches.
fn combo_head(
    ui: &mut Ui,
    text: Option<(&mut String, egui::Id)>,
    open_now: bool,
    sel: i32,
    items: &[(&str, String)],
    pins: Option<&[String]>,
) -> ComboHead {
    let (mut down, mut up, mut enter) = (false, false, false);
    ui.input(|i| {
        down = i.key_pressed(egui::Key::ArrowDown);
        up = i.key_pressed(egui::Key::ArrowUp);
        enter = i.key_pressed(egui::Key::Enter);
    });
    if down || up || enter {
        ui.ctx().input_mut(|i| {
            i.events
                .retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::ArrowDown | egui::Key::ArrowUp | egui::Key::Enter, pressed: true, .. }));
        });
    }
    let mut lower = String::new();
    if let Some((text, text_id)) = text {
        let te = ui.add(egui::TextEdit::singleline(text).id(text_id).desired_width(220.0).hint_text("Type to filter…"));
        if open_now && !te.has_focus() {
            ui.ctx().memory_mut(|m| m.request_focus(text_id));
            // Select all once focus lands so typing replaces the filter.
            if let Some(mut s) = egui::text_edit::TextEditState::load(ui.ctx(), text_id) {
                let len = text.chars().count();
                s.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(len))));
                s.store(ui.ctx(), text_id);
            }
        }
        ui.separator();
        lower = text.to_lowercase();
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    enum FontCategory {
        #[default]
        All,
        Sipa,
        Tlwg,
        Google,
        Other,
    }

    impl FontCategory {
        const ALL: [Self; 5] = [Self::All, Self::Sipa, Self::Tlwg, Self::Google, Self::Other];

        fn pill(self) -> &'static str {
            match self {
                Self::All => "ทั้งหมด",
                Self::Sipa => "SIPA",
                Self::Tlwg => "TLWG",
                Self::Google => "Google",
                Self::Other => "Other",
            }
        }

        fn heading(self) -> &'static str {
            match self {
                Self::All => "All Fonts",
                Self::Sipa => "SIPA (ฟอนต์แห่งชาติ)",
                Self::Tlwg => "TLWG",
                Self::Google => "Google Fonts",
                Self::Other => "Other Fonts",
            }
        }
    }

    fn font_category(name: &str) -> FontCategory {
        if name.starts_with("TH ") {
            return FontCategory::Sipa;
        }
        const TLWG: &[&str] = &["Garuda", "Kinnari", "Laksaman", "Loma", "Lomaputta", "Norasi", "Purisa", "Sawasdee", "Tlwg", "Umpush", "Waree"];
        if TLWG.iter().any(|p| name == *p || name.starts_with(p)) {
            return FontCategory::Tlwg;
        }
        const GOOGLE: &[&str] = &[
            "Anuphan",
            "Arimo",
            "Athiti",
            "Bai Jamjuree",
            "Caladea",
            "Carlito",
            "Chakra Petch",
            "Charm",
            "Chonburi",
            "Cousine",
            "Fahkwang",
            "IBM Plex",
            "Inter",
            "Itim",
            "JetBrains Mono",
            "Kanit",
            "K2D",
            "Kodchasan",
            "KoHo",
            "Krub",
            "Lato",
            "Mali",
            "Mitr",
            "Montserrat",
            "Niramit",
            "Noto ",
            "Open Sans",
            "Pattaya",
            "Poppins",
            "Pridi",
            "Prompt",
            "Roboto",
            "Sarabun",
            "Source Sans",
            "Sriracha",
            "Srisakdi",
            "Taviraj",
            "Tinos",
            "Trirong",
        ];
        if GOOGLE.iter().any(|p| name == *p || name.starts_with(p)) {
            return FontCategory::Google;
        }
        FontCategory::Other
    }

    let mut active_cat = FontCategory::All;
    if pins.is_some() {
        let t = Tokens::get(ui.ctx());
        let cat_id = egui::Id::unique("gridcraft_font_list_category");
        active_cat = ui.ctx().data(|d| d.get_temp(cat_id)).unwrap_or_default();
        let count_for = |c: FontCategory| match c {
            FontCategory::All => items.len(),
            _ => items.iter().filter(|(v, _)| font_category(v) == c).count(),
        };
        if active_cat != FontCategory::All && count_for(active_cat) == 0 {
            active_cat = FontCategory::All;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for c in FontCategory::ALL {
                if c != FontCategory::All && count_for(c) == 0 {
                    continue;
                }
                let selected = active_cat == c;
                let font = if selected { theme::ui_bold(11.5) } else { theme::ui_font(11.5) };
                let label = c.pill();
                let galley = ui.ctx().fonts_mut(|f| f.layout_no_wrap(label.to_string(), font.clone(), egui::Color32::WHITE));
                let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, 24.0), egui::Sense::click());
                let (fill, stroke, text_col) = if selected {
                    (t.accent, egui::Stroke::NONE, egui::Color32::WHITE)
                } else if resp.hovered() {
                    (t.hover, egui::Stroke::new(1.0, t.ribbon_border), t.text)
                } else {
                    (t.ribbon, egui::Stroke::new(1.0, t.ribbon_border), t.text)
                };
                ui.painter().rect(rect, egui::CornerRadius::same((rect.height() * 0.5).round() as u8), fill, stroke, egui::StrokeKind::Inside);
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, font, text_col);
                if resp.clicked() {
                    active_cat = c;
                }
            }
        });
        ui.ctx().data_mut(|d| d.insert_temp(cat_id, active_cat));
        if active_cat != FontCategory::All {
            ui.add_space(4.0);
            let n = count_for(active_cat);
            let (hr, _) = ui.allocate_exact_size(vec2(280.0, 22.0), egui::Sense::hover());
            ui.painter().rect_filled(hr, 3.0, t.hover);
            ui.painter().text(
                egui::pos2(hr.min.x + 8.0, hr.center().y),
                egui::Align2::LEFT_CENTER,
                format!("{} — {n}", active_cat.heading()),
                theme::ui_bold(11.0),
                t.text,
            );
        }
        ui.add_space(2.0);
    }
    let (mut filtered, mut marks) = display_rows(items, &lower, pins);
    if pins.is_some() && active_cat != FontCategory::All {
        let mut nf = Vec::new();
        let mut nm = Vec::new();
        for (idx, m) in filtered.into_iter().zip(marks) {
            if font_category(items[idx].0) == active_cat {
                nf.push(idx);
                nm.push((None, m.1));
            }
        }
        filtered = nf;
        marks = nm;
    }
    let mut sel = sel;
    if !filtered.is_empty() {
        let n = filtered.len() as i32;
        sel = sel.clamp(0, n - 1);
        if down {
            sel = (sel + 1).rem_euclid(n);
        }
        if up {
            sel = (sel - 1).rem_euclid(n);
        }
    }
    ComboHead { filtered, marks, sel, down, up, enter }
}

/// The rows of a combo popup. Returns the picked value and the highlighted row.
fn combo_rows(ui: &mut Ui, head: ComboHead, items: &[(&str, String)], row_w: f32, pins: Option<&FontPins>) -> (Option<String>, i32) {
    let ComboHead { filtered, marks, mut sel, down, up, enter } = head;
    let list_id = ui.scope_id().with("font_pins");
    let mut picked = None;
    if enter && !filtered.is_empty() {
        let idx = filtered[sel.clamp(0, filtered.len() as i32 - 1) as usize];
        picked = Some(items[idx].0.to_string());
    }
    for (pos, i) in filtered.iter().enumerate() {
        let (value, disp) = &items[*i];
        let (heading, pinned) = marks.get(pos).copied().unwrap_or((None, false));
        if let (Some(h), Some(p)) = (heading, pins) {
            let text = if h == krub_icons::fonts::PINNED_FONTS { &p.pinned_heading } else { &p.all_heading };
            let t = Tokens::get(ui.ctx());
            krub_icons::fonts::heading(ui, row_w, 20.0, text, t.text_dim, theme::ui_font(11.5));
        }
        let row = ui.add(egui::Button::selectable(pos as i32 == sel, egui::RichText::new(disp)).min_size(vec2(row_w, 20.0)));
        let pin_clicked = pins.is_some_and(|p| krub_icons::fonts::pin_button(ui, list_id.with(pos), row.rect, value, pinned, &p.style));
        if (down || up) && pos as i32 == sel && !ui.clip_rect().contains_rect(row.rect) {
            row.scroll_to_me(Some(if down { egui::Align::Max } else { egui::Align::Min }));
        }
        if row.clicked() && !pin_clicked {
            picked = Some(value.to_string());
        }
        if row.hovered() {
            sel = pos as i32;
        }
    }
    if picked.is_some() {
        ui.close();
    }
    (picked, sel)
}

fn combo_popup(
    ui: &mut Ui,
    anchor: &egui::Response,
    salt: &'static str,
    current_value: &str,
    items: &[(&str, String)],
    options: ComboPopupOptions,
) -> ComboResult {
    let ComboPopupOptions { forced, filter, under, pins } = options;
    let pinned = pins.as_ref().map(|_| krub_icons::fonts::pinned(ui.ctx()));
    let popup_id = egui::Popup::default_response_id(anchor);
    let state_id = anchor.id.with(salt).with("__combo_state");
    let mut st = ui.data_mut(|d| d.get_temp::<ComboState>(state_id)).unwrap_or_default();
    if forced {
        egui::Popup::open_id(ui.ctx(), popup_id);
    }
    let open_now = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if open_now && !st.was_open {
        st.text = String::new();
        let (order, _) = display_rows(items, "", pinned.as_deref());
        st.sel = order.iter().position(|&i| items.get(i).is_some_and(|(v, _)| *v == current_value)).map(|i| i as i32).unwrap_or(0);
        // The reset lands on the frame AFTER the popup opens, which usually has no input of
        // its own — without a repaint request the stale filtered list stays on screen.
        ui.ctx().request_repaint();
    }
    st.was_open = open_now;
    // Below `under` and as wide as it, or below the anchor itself.
    let mut field = anchor.clone();
    if let Some(r) = under {
        field.rect = r;
    }
    let row_w = under.map_or(220.0, |r| r.width() - 12.0);
    // Nine rows as today, plus the filter field and its separator, plus the popup frame.
    let button_h = ui.spacing().interact_size.y.max(20.0);
    let spacing = ui.spacing().item_spacing.y;
    let max_rows = 9.0_f32;
    let mut height = max_rows * button_h + (max_rows - 1.0) * spacing + egui::Frame::popup(ui.style()).total_margin().sum().y;
    if filter {
        height += ui.spacing().interact_size.y + 4.0 * spacing + 1.0;
    }
    let mut menu = craft_ui::combo::Menu::new(ui, &field).height(height);
    if pins.is_some() {
        // Pinning keeps the list open; a pick closes it (`combo_rows`).
        menu = menu.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    }
    let text_id = anchor.id.with(salt).with("__combo_text");
    let sel0 = st.sel;
    let shown = if filter {
        menu.show_ui_with_header(
            |ui| combo_head(ui, Some((&mut st.text, text_id)), open_now, sel0, items, pinned.as_deref()),
            |ui, head| combo_rows(ui, head, items, row_w, pins.as_ref()),
        )
    } else {
        menu.show_ui(|ui| {
            let head = combo_head(ui, None, open_now, sel0, items, pinned.as_deref());
            combo_rows(ui, head, items, row_w, pins.as_ref())
        })
    };
    let mut result = ComboResult::None;
    if let Some((picked, sel)) = shown {
        st.sel = sel;
        if let Some(value) = picked {
            result = ComboResult::Picked(value);
        }
    }
    ui.data_mut(|d| d.insert_temp(state_id, st));
    result
}

pub(super) fn menu_items(app: &mut SheetApp, ui: &mut Ui, items: &[(&str, &str, serde_json::Value)]) {
    for (label, id, p) in items {
        if *label == "-" {
            ui.separator();
            continue;
        }
        let lang = app.ui.language;
        let response = ui.add(egui::Button::new(lang.tr(label)).frame_when_inactive(false).min_size(vec2(220.0, 22.0)));
        run_menu_item(app, ui, &response, id, p);
    }
}

/// [`menu_items`] with a small icon before each name (an item labelled `-` is a separator).
pub(super) fn icon_menu_items(app: &mut SheetApp, ui: &mut Ui, items: &[(crate::icons::Icon, &str, &str, serde_json::Value)]) {
    for (icon, label, id, p) in items {
        if *label == "-" {
            ui.separator();
            continue;
        }
        let lang = app.ui.language;
        let response = crate::widgets::icon_menu_item(ui, *icon, lang.tr(label), 220.0);
        run_menu_item(app, ui, &response, id, p);
    }
}

/// [`menu_items`] with a picture from the shared set, by name, before each name.
pub(super) fn picture_menu_items(app: &mut SheetApp, ui: &mut Ui, items: &[(&str, &str, &str, serde_json::Value)]) {
    for (pic, label, id, p) in items {
        let lang = app.ui.language;
        let response = crate::widgets::named_icon_menu_item(ui, pic, lang.tr(label), 220.0);
        run_menu_item(app, ui, &response, id, p);
    }
}

/// The keytip badge of a menu item, and what a click on it does.
pub(super) fn run_menu_item(app: &mut SheetApp, ui: &mut Ui, response: &egui::Response, id: &str, p: &serde_json::Value) {
    if let Some(sequence) = keytip_table::item_letter(app.keytips.prefix().unwrap_or_default(), id) {
        keytip(app, ui, sequence, pos2(response.rect.right() - 10.0, response.rect.center().y));
    }
    if response.clicked() {
        if let Some(d) = id.strip_prefix("dialog:") {
            app.open_dialog(d, p.clone());
        } else if id == "edit.paste" {
            app.paste_from_clipboard();
        } else {
            act(app, id, p.clone());
        }
    }
}

#[cfg(test)]
mod checkbox_on_tests {
    use super::*;

    #[test]
    fn click_sends_the_new_checkbox_value_and_key_tip_the_opposite() {
        // Click: the checkbox bool already holds the new choice.
        assert!(!checkbox_on(true, false));
        assert!(checkbox_on(true, true));
        // Key tip: the bool still holds the current setting, so toggle it.
        assert!(checkbox_on(false, false));
        assert!(!checkbox_on(false, true));
    }
}
