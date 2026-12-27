//! The few egui calls that differ between the versions the apps run: 0.36 in KhianKrub (feature
//! `egui-036`), 0.37 in KhitKrub and PhutKrub. Everything else in this crate uses only what both
//! versions share.

#[cfg(not(feature = "egui-036"))]
pub use egui::Role;
/// What a widget is, for assistive technology (`Role` since 0.37).
#[cfg(feature = "egui-036")]
pub use egui::WidgetType as Role;

/// A check box, for assistive technology (the name's spelling differs too).
#[cfg(feature = "egui-036")]
pub const CHECK_BOX: Role = Role::Checkbox;
/// A check box, for assistive technology (the name's spelling differs too).
#[cfg(not(feature = "egui-036"))]
pub const CHECK_BOX: Role = Role::CheckBox;

/// The id of the scope `ui` draws in, to derive widget ids from.
pub fn scope_id(ui: &egui::Ui) -> egui::Id {
    #[cfg(feature = "egui-036")]
    return ui.id();
    #[cfg(not(feature = "egui-036"))]
    return ui.scope_id();
}

/// A one-line text box with its text in the middle of its height.
pub fn centred(edit: egui::TextEdit<'_>) -> egui::TextEdit<'_> {
    #[cfg(feature = "egui-036")]
    return edit.vertical_align(egui::Align::Center);
    #[cfg(not(feature = "egui-036"))]
    return edit.align(egui::Align2::LEFT_CENTER);
}

/// A one-line text box with its text in the middle, across and down.
pub fn middle(edit: egui::TextEdit<'_>) -> egui::TextEdit<'_> {
    #[cfg(feature = "egui-036")]
    return edit.horizontal_align(egui::Align::Center);
    #[cfg(not(feature = "egui-036"))]
    return edit.align(egui::Align2::CENTER_CENTER);
}

/// The name of a part of a button, to find where it was drawn.
#[cfg(feature = "egui-036")]
pub type AtomId = egui::Id;
/// The name of a part of a button, to find where it was drawn.
#[cfg(not(feature = "egui-036"))]
pub type AtomId = egui::IdSalt;

/// A button part's name, from `source`.
pub fn atom_id(source: &str) -> AtomId {
    AtomId::new(source)
}

/// `button` with the arrow of one that opens a menu beside it.
pub fn right_arrow(button: egui::Button<'_>) -> egui::Button<'_> {
    use egui::containers::menu::SubMenuButton;
    #[cfg(feature = "egui-036")]
    return button.right_text(SubMenuButton::RIGHT_ARROW);
    #[cfg(not(feature = "egui-036"))]
    return button.right_text(SubMenuButton::arrow_atom(None));
}
