//! The quick tools: the saved list of the user's commands, and the style controls of the tool in hand, which the
//! right-hand panel shows. KaeKrub's ribbon holds the tools themselves.
use craft::behavior::{DockSide, IconId};
use craft::theme::Srgba;
use craft::ui::buttons::IconButton;
use craft::ui::choice::Swatch;
use craft::ui::contract::{Bind, Entry, Props as _, Show};
use craft::ui::form::SliderField;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::UnitKind;
use craft::ui::value_drag::SliderScale;
use pdfcraft_engine::commands::command;
use pdfcraft_engine::{Edit, Rgb};
use serde::{Deserialize, Serialize};

use crate::fill_sign::FillTool;
use crate::{PdfCraftApp, QuickTool, comments};

/// The tool ids of the tools that are not registry commands; the rail's current tool and its slots are keyed by
/// command id.
const TOOL_SELECT: &str = "view.select_tool";
const TOOL_HAND: &str = "view.hand_tool";
const TOOL_CROP: &str = "page.crop";
const TOOL_EDIT_TEXT: &str = "edit.edit_text";

/// Persistent state and UI state for the toolbar.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Hotbar {
    /// The commands the user put on the toolbar, in order.
    pub tools: Vec<String>,
}

impl Hotbar {
    /// Drops tool ids the command registry no longer has, and duplicates.
    pub fn normalize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.tools.retain(|id| command(id).is_some() && seen.insert(id.clone()));
    }
}

/// Reads a `hotbar` object saved before the toolbar became a dock panel: its tool list (filtered as `normalize`
/// does) and the side it was docked to. Position, size, full-side and placement are dropped. The old physical
/// `"left"` maps to `Start`, as `DockSide`'s own aliases do, so a right-to-left window docks it on the right.
pub(crate) fn migrate_legacy(value: &serde_json::Value) -> (Vec<String>, Option<DockSide>) {
    let mut bar = Hotbar {
        tools: value
            .get("tools")
            .and_then(|tools| tools.as_array())
            .map(|tools| tools.iter().filter_map(|id| id.as_str().map(str::to_owned)).collect())
            .unwrap_or_default(),
    };
    bar.normalize();
    let side = match value.get("dock").and_then(|dock| dock.as_str()) {
        Some("left") => Some(DockSide::Start),
        Some("right") => Some(DockSide::End),
        Some("top") => Some(DockSide::Top),
        Some("bottom") => Some(DockSide::Bottom),
        _ => None,
    };
    (bar.tools, side)
}

/// The id of the rail tool the app's current tool stands for; empty when the rail has none for it.
pub(crate) fn current_tool(app: &PdfCraftApp) -> String {
    match app.quick_tool {
        QuickTool::Select => TOOL_SELECT.to_owned(),
        QuickTool::Hand => TOOL_HAND.to_owned(),
        QuickTool::Crop => TOOL_CROP.to_owned(),
        QuickTool::EditText => TOOL_EDIT_TEXT.to_owned(),
        QuickTool::Comment(tool) => tool.command().to_owned(),
        QuickTool::Fill(tool) => tool.command().to_owned(),
        _ => String::new(),
    }
}

// Every conversion between the engine's `f64` colour and the framework's goes through these two.
fn to_srgba(color: Rgb) -> Srgba {
    Srgba::rgb(color[0] as f32, color[1] as f32, color[2] as f32)
}

fn from_srgba(color: Srgba) -> Rgb {
    let [r, g, b] = color.to_rgb_array();
    [f64::from(r), f64::from(g), f64::from(b)]
}

/// Opens the colour picker in the main window and runs `then` with the answer.
fn open_picker(
    app: &mut PdfCraftApp,
    request: craft::ui::runtime::requests::ColorRequest,
    then: impl FnOnce(&mut PdfCraftApp, &egui::Context, Srgba) + 'static,
) {
    app.open_colour_picker(request, then);
}

fn selected_fill_text(app: &PdfCraftApp) -> Option<(usize, usize)> {
    let (index, id) = app.active_ids()?;
    let (page, annotation) = app.views.get(index)?.session.comments.primary()?;
    let doc = app.session.get(id).filter(|doc| doc.allows_annotation())?;
    doc.info
        .annotations
        .iter()
        .any(|a| a.page == page && a.index == annotation && a.fill_sign && a.subtype == "FreeText" && !a.locked)
        .then_some((page, annotation))
}

/// KaeKrub: whether the right-hand panel shows the style controls: a Fill & Sign text or comment tool is in hand, or a
/// Fill & Sign text or a comment is selected.
pub(crate) fn has_style_controls(app: &PdfCraftApp) -> bool {
    styled_tool_in_hand(app) || selected_fill_text(app).is_some() || selected_comment_tool(app).is_some()
}

/// KaeKrub: whether a Fill & Sign text or comment tool is in hand: picking one opens the right-hand panel on its style.
/// A selection shows its style there only while the panel is open: opened by a click on the page, the panel would move
/// the page under the pointer that is about to drag what it selected.
pub(crate) fn styled_tool_in_hand(app: &PdfCraftApp) -> bool {
    matches!(app.quick_tool, QuickTool::Fill(FillTool::Text | FillTool::Date) | QuickTool::Comment(_))
}

/// KaeKrub: the comment tool that made the selected comment, when it can be restyled (not locked, in a document that
/// allows comments): its controls restyle it, as the tool's do with the tool in hand.
fn selected_comment_tool(app: &PdfCraftApp) -> Option<comments::CommentTool> {
    let (index, id) = app.active_ids()?;
    let (page, annotation) = app.views.get(index)?.session.comments.primary()?;
    let doc = app.session.get(id).filter(|doc| doc.allows_annotation())?;
    let all = &doc.info.annotations;
    let a = all.iter().find(|a| a.page == page && a.index == annotation && !a.locked && !a.fill_sign)?;
    comments::tool_for_default(all, a, None)
}

/// KaeKrub: the style controls (size, colour, border, opacity…) in the right-hand panel, as the toolbar's footer had
/// them: the tool's in hand, else the selected Fill & Sign text's.
pub(crate) fn style_controls(ui: &mut egui::Ui, app: &mut PdfCraftApp) {
    ui.horizontal_wrapped(|ui| match app.quick_tool {
        QuickTool::Fill(FillTool::Text | FillTool::Date) => fill_text_controls(ui, app),
        QuickTool::Comment(tool) => comment_controls(ui, app, tool),
        _ if selected_fill_text(app).is_some() => fill_text_controls(ui, app),
        _ => {
            if let Some(tool) = selected_comment_tool(app) {
                comment_controls(ui, app, tool);
            }
        }
    });
}

/// The colour of new Fill & Sign text, and of the selected text.
fn set_fill_text_colour(app: &mut PdfCraftApp, ctx: &egui::Context, color: Rgb) {
    app.fill_text_color = color;
    if let Some((page, index)) = selected_fill_text(app) {
        app.apply_edit(ctx, Edit::StyleAnnotation { page, index, color: Some(color), opacity: None, width: None, endings: None });
    }
}

/// Fill & Sign's text controls: its colour, font size and border, for the selected text, or for new text when none
/// is selected. Each opens a popover from the bar, as the comment tools' controls do.
fn fill_text_controls(ui: &mut egui::Ui, app: &mut PdfCraftApp) {
    let picked = selected_fill_text(app);
    let mut colour = comments::colours::PalettePick::default();
    let current = app.fill_text_color;
    comments::popover_from(
        ui,
        tl!("Colour"),
        |ui| Swatch::new(tl!("Colour").to_string(), to_srgba(current)).show(ui).response,
        |ui| {
            let pick = comments::palette(ui, tl!("Colour"), Some(current), "hotbar.fill-text-colour", &app.recent_colours);
            let done = pick.picked.is_some();
            colour.picked = colour.picked.take().or(pick.picked);
            colour.request = colour.request.take().or(pick.request);
            done
        },
    );
    if let Some(color) = colour.picked {
        set_fill_text_colour(app, ui.ctx(), color);
    }
    if let Some(request) = colour.request {
        open_picker(app, request, move |app: &mut PdfCraftApp, ctx: &egui::Context, picked_colour: Srgba| {
            set_fill_text_colour(app, ctx, from_srgba(picked_colour));
        });
    }

    let (min, max) = (crate::fill_sign::MIN_TEXT_SIZE, crate::fill_sign::MAX_TEXT_SIZE);
    let mut size = app.fill_text_size;
    // #1274: the size also applies to the Fill & Sign text that is selected, once per committed change (a typed
    // value, or the end of a drag), so a drag adds one undo step and not one per frame.
    let mut committed = false;
    comments::popover_from(
        ui,
        tl!("Font size"),
        |ui| IconButton::new(IconId::new("a-large-small")).label(tl!("Font size")).show(ui).response,
        |ui| {
            let field = SliderField::new(tl!("Font size"), Bind::bound(&mut size), min..=max)
                .scale(SliderScale::Log)
                .typed_decimals(12)
                .unit_kind(UnitKind::Points)
                .show(ui);
            committed |= field.edit.events.committed().is_some();
            false
        },
    );
    app.fill_text_size = size;
    if committed
        && let Some((page, index)) = picked
        && app
            .active_ids()
            .and_then(|(_, id)| app.session.get(id)?.comment_props(page, index)?.font_size)
            .is_none_or(|stored| format!("{stored:.3}") != format!("{size:.3}"))
    {
        app.apply_edit(ui.ctx(), Edit::FontSizeAnnotation { page, index, size });
    }

    comments::popover_from(
        ui,
        tl!("Border"),
        |ui| IconButton::new(IconId::new("square")).label(tl!("Border")).show(ui).response,
        |ui| {
            fill_text_border_controls(ui, app, picked);
            false
        },
    );
}

/// Fill & Sign's Border controls for typed text: its width, colour and shape, for the selected text (`picked`), or
/// for new text when none is selected.
fn fill_text_border_controls(ui: &mut egui::Ui, app: &mut PdfCraftApp, picked: Option<(usize, usize)>) {
    // The selected text's own border (Comment Properties may have changed it since): the controls below show it and
    // change only it. Without one they set what new text gets until PdfCraft quits; Make Current Properties Default
    // on typed text keeps it.
    let selected = picked.and_then(|(page, annotation)| {
        let p = app.active_ids().and_then(|(_, id)| app.session.get(id))?.comment_props(page, annotation)?;
        let own = crate::fill_sign::TextBorder { width: p.width.unwrap_or(0.0), color: p.border_color, shape: p.border_shape.unwrap_or_default() };
        Some((page, annotation, own))
    });
    let was = selected.map_or(
        crate::fill_sign::TextBorder { width: app.fill_text_border, color: app.fill_text_border_color, shape: app.fill_text_border_shape },
        |(_, _, own)| own,
    );
    let mut border = was;
    let border_label = |w: f64| if w > 0.0 { format!("{w} pt") } else { tl!("None").to_string() };
    let widths: Vec<Entry<usize>> = crate::fill_sign::TEXT_BORDERS.iter().enumerate().map(|(i, w)| Entry::new(i, border_label(*w))).collect();
    let mut width_at = crate::fill_sign::TEXT_BORDERS.iter().position(|w| *w == was.width).unwrap_or(0);
    Select::new(tl!("Border:").to_string(), Bind::bound(&mut width_at), &widths).show(ui);
    if let Some(width) = crate::fill_sign::TEXT_BORDERS.get(width_at) {
        border.width = *width;
    }
    // The border's own colour (the text's unless picked).
    if was.width > 0.0 {
        let text_colour = selected
            .and_then(|(page, index, _)| app.active_ids().and_then(|(_, id)| app.session.get(id))?.comment_props(page, index)?.color)
            .unwrap_or(app.fill_text_color);
        let pick = border_colour_control(ui, was.color, text_colour, "hotbar.fill-border-colour", &app.recent_colours);
        if let Some(color) = pick.choice {
            border.color = color;
        }
        if let Some(request) = pick.request {
            let target = selected.map(|(page, index, _)| (page, index));
            open_picker(app, request, move |app: &mut PdfCraftApp, ctx: &egui::Context, picked_colour: Srgba| {
                let color = from_srgba(picked_colour);
                match target {
                    Some((page, index)) => {
                        app.apply_edit(ctx, Edit::BorderColorAnnotation { page, index, color: Some(color) });
                    }
                    None => app.fill_text_border_color = Some(color),
                }
            });
        }
        // Its shape: an oval or a circle goes around the text, which keeps its place.
        let shapes: Vec<Entry<usize>> =
            pdfcraft_engine::BorderShape::ALL.iter().enumerate().map(|(i, shape)| Entry::new(i, tl!(shape.name()).to_string())).collect();
        let mut shape_at = pdfcraft_engine::BorderShape::ALL.iter().position(|shape| *shape == was.shape).unwrap_or(0);
        Select::new(tl!("Border shape").to_string(), Bind::bound(&mut shape_at), &shapes).show(ui);
        if let Some(shape) = pdfcraft_engine::BorderShape::ALL.get(shape_at) {
            border.shape = *shape;
        }
    }
    // No border, no shape: an oval or a circle left without its line would keep its box grown around a shape that
    // isn't drawn.
    if border.width <= 0.0 {
        border.shape = pdfcraft_engine::BorderShape::Rectangle;
    }
    match selected {
        Some((page, index, _)) => {
            // One undo step for what one choice changed (Border ▸ None takes a circle's line and its shape).
            let mut edits = Vec::new();
            if border.width != was.width {
                edits.push(Edit::StyleAnnotation { page, index, color: None, opacity: None, width: Some(border.width), endings: None });
            }
            if border.color != was.color {
                edits.push(Edit::BorderColorAnnotation { page, index, color: border.color });
            }
            if border.shape != was.shape {
                edits.push(Edit::BorderShapeAnnotation { page, index, shape: border.shape });
            }
            if edits.len() > 1 {
                app.apply_edit(ui.ctx(), Edit::Batch { label: "Change comment properties".into(), edits });
            } else if let Some(edit) = edits.pop() {
                app.apply_edit(ui.ctx(), edit);
            }
        }
        None => {
            app.fill_text_border = border.width;
            app.fill_text_border_color = border.color;
            app.fill_text_border_shape = border.shape;
        }
    }
}

/// The Border colour control: a swatch of the border as drawn (`own`, else the text's colour `text`) that opens
/// "Same as text" over the palette. `choice` is `Some(None)` for Same as text, `Some(Some(c))` for a colour; a choice
/// closes the popover.
fn border_colour_control(
    ui: &mut egui::Ui,
    own: Option<Rgb>,
    text: Rgb,
    key: &str,
    recent: &comments::RecentColours,
) -> comments::colours::ColourChoice {
    let mut pick = comments::colours::ColourChoice::default();
    comments::popover_from(
        ui,
        tl!("Border colour"),
        |ui| Swatch::new(tl!("Border colour").to_string(), to_srgba(own.unwrap_or(text))).show(ui).response,
        |ui| {
            let this = comments::border_choice(ui, own, key, recent);
            let done = this.choice.is_some();
            pick.choice = pick.choice.take().or(this.choice);
            pick.request = pick.request.take().or(this.request);
            done
        },
    );
    pick
}

/// The controls of the active comment tool: its border colour (text boxes and callouts), and the quick bar's.
fn comment_controls(ui: &mut egui::Ui, app: &mut PdfCraftApp, tool: comments::CommentTool) {
    // Text boxes and callouts: the border's own colour, for new ones and the selected one this tool made (not a
    // locked one). With one selected the well shows its colours (Comment Properties may have changed them), else the
    // tool's.
    if tool.has_border_color() {
        let style = app.comment_prefs.style(tool);
        let selected = app.active_ids().and_then(|(index, id)| {
            let (page, annotation) = app.views.get(index)?.session.comments.primary()?;
            let doc = app.session.get(id)?;
            let made = doc.allows_annotation()
                && doc.info.annotations.iter().any(|a| a.page == page && a.index == annotation && !a.locked && comments::made_by(a, tool));
            made.then(|| (page, annotation, doc.comment_props(page, annotation)))
        });
        let (own, text) = match selected.as_ref().and_then(|(.., p)| p.as_ref()) {
            Some(p) => (p.border_color, p.color.unwrap_or(style.color)),
            None => (style.border_color, style.color),
        };
        let pick = border_colour_control(ui, own, text, "hotbar.comment-border-colour", &app.recent_colours);
        if let Some(color) = pick.choice {
            app.comment_prefs.set_border_color(tool, color);
            if let Some((page, annotation, _)) = &selected {
                app.apply_edit(ui.ctx(), Edit::BorderColorAnnotation { page: *page, index: *annotation, color });
            }
        }
        if let Some(request) = pick.request {
            let target = selected.map(|(page, annotation, _)| (page, annotation));
            open_picker(app, request, move |app: &mut PdfCraftApp, ctx: &egui::Context, picked_colour: Srgba| {
                let color = from_srgba(picked_colour);
                app.comment_prefs.set_border_color(tool, Some(color));
                if let Some((page, annotation)) = target {
                    app.apply_edit(ctx, Edit::BorderColorAnnotation { page, index: annotation, color: Some(color) });
                }
            });
        }
    }
    // The selected comments this tool made take the colour too (locked ones keep theirs).
    let pick = comments::quick_bar_controls(ui, tool, &mut app.comment_prefs, &app.recent_colours);
    if let Some(color) = pick.colour
        && let Some((_, id)) = app.active_ids()
        && app.session.get(id).is_some_and(|doc| doc.allows_annotation())
    {
        app.colour_selection(ui.ctx(), color, |a| comments::made_by(a, tool));
    }
    if let Some(request) = pick.request {
        open_picker(app, request, move |app: &mut PdfCraftApp, ctx: &egui::Context, picked_colour: Srgba| {
            let color = from_srgba(picked_colour);
            if app.active_ids().and_then(|(_, id)| app.session.get(id)).is_some_and(|doc| doc.allows_annotation()) {
                app.colour_selection(ctx, color, |a| comments::made_by(a, tool));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An old `hotbar` object keeps its tools and the side it was docked to, drops what the dock workspace owns now
    /// (position, size, full-side, placement), and a side the dock has no name for docks nowhere.
    #[test]
    fn hotbar_preferences_round_trip() {
        let old = serde_json::json!({
            "tools": ["comment.freehand_highlight", "comment.ink"],
            "position": [0.0, 0.5], "vertical": true, "button_size": 48.0, "dock": "left", "full_side": true, "placed": true,
        });
        let (tools, side) = migrate_legacy(&old);
        assert_eq!(tools, ["comment.freehand_highlight", "comment.ink"]);
        assert_eq!(side, Some(DockSide::Start));
        assert_eq!(migrate_legacy(&serde_json::json!({ "dock": "top" })).1, Some(DockSide::Top));
        assert_eq!(migrate_legacy(&serde_json::json!({ "dock": "float" })).1, None);

        // The list survives a save and a restore, and nothing but the list is saved.
        let bar = Hotbar { tools: vec!["comment.freehand_highlight".into(), "comment.ink".into()] };
        let saved = serde_json::to_value(&bar).unwrap();
        assert_eq!(saved, serde_json::json!({ "tools": ["comment.freehand_highlight", "comment.ink"] }));
        let restored: Hotbar = serde_json::from_value(old).unwrap();
        assert_eq!(restored.tools, bar.tools, "an old object with the dropped keys still deserializes");

        // The floating bar's options are gone from the control channel, and with KaeKrub's ribbon its tool list too.
        let ctx = egui::Context::default();
        let mut app = PdfCraftApp::for_unit_tests();
        for key in ["hotbar-size", "hotbar-side", "hotbar-full-side", "hotbar-tools"] {
            assert!(app.set_option(&ctx, key, "left").is_err(), "{key} is removed");
        }
        app.hotbar.tools = bar.tools.clone();
        let saved = app.settings_snapshot();
        let mut fresh = PdfCraftApp::for_unit_tests();
        fresh.apply_settings(&saved);
        assert_eq!(fresh.hotbar.tools, app.hotbar.tools);
    }

    /// Ids the registry no longer has, and duplicates, are dropped on restore; an unknown id given to the control
    /// channel is refused and leaves the list as it was.
    #[test]
    fn hotbar_restore_filters_unknown_tools_and_offscreen_positions() {
        let (tools, _) = migrate_legacy(&serde_json::json!({ "tools": ["invalid", "comment.ink", "comment.ink"] }));
        assert_eq!(tools, ["comment.ink"]);

        let mut app = PdfCraftApp::for_unit_tests();
        app.hotbar.tools = vec!["comment.ink".into()];
        assert!(app.set_option(&egui::Context::default(), "hotbar-tools", "does.not.exist").is_err());
        assert_eq!(app.hotbar.tools, ["comment.ink"]);
    }
}
