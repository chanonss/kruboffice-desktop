//! The capsules around the ribbon's groups of buttons. The glass they and the side panels lie on is
//! [`krub_glass`], and the capsules are `krub_icons::chrome::capsule`, shared by the three apps.

#[cfg(test)]
mod tests {
    use crate::theme::RibbonStyle;
    use serde_json::json;

    #[test]
    fn ribbon_style_command_defaults_switches_and_rejects_unknown() {
        let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        assert_eq!(app.ui.ribbon_style, RibbonStyle::FullGlass);
        assert_eq!(app.run("ui.ribbonStyle", json!({})).unwrap()["style"], "full-glass");
        assert_eq!(app.run("ui.ribbonStyle", json!({"value": "navy-bubbles"})).unwrap()["style"], "navy-bubbles");
        assert_eq!(app.ui.ribbon_style, RibbonStyle::NavyBubbles);
        assert_eq!(app.run("ui.ribbonStyle", json!({"value": "classic-glass"})).unwrap()["style"], "classic-glass");
        assert_eq!(app.ui.ribbon_style, RibbonStyle::ClassicGlass);
        assert!(app.run("ui.ribbonStyle", json!({"value": "unknown-style"})).is_err());
    }
}
