#![allow(clippy::unwrap_used)]

use super::*;

fn pass(ctx: &egui::Context, events: Vec<egui::Event>, mut f: impl FnMut(&mut Ui)) {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(280.0, 600.0));
    let input = egui::RawInput { events, screen_rect: Some(screen), ..Default::default() };
    ctx.run_ui(input, |ui| f(ui)).textures_delta.clear();
}

fn click(at: egui::Pos2) -> [Vec<egui::Event>; 3] {
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    [vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)]]
}

/// The WCAG contrast ratio of two opaque colours (1 to 21).
fn contrast(a: Color32, b: Color32) -> f32 {
    fn lum(c: Color32) -> f32 {
        let ch = |x: u8| {
            let x = f32::from(x) / 255.0;
            if x <= 0.039_28 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    }
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn text_reads_on_every_face_in_both_themes() {
    for c in [Colors::light(rgb(0x16_2A63)), Colors::light(rgb(0x0F_6E56)), Colors::light(rgb(0x8A_3016)), Colors::DARK] {
        for back in [c.pane, c.surface, c.track, c.gold] {
            assert!(contrast(c.text, back) >= 4.5, "{back:?}");
        }
        for back in [c.pane, c.surface, c.track] {
            assert!(contrast(c.muted, back) >= 4.5, "muted on {back:?}");
        }
        assert!(contrast(c.heading, c.pane) >= 4.5);
    }
}

#[test]
fn the_heading_ink_is_the_apps_own() {
    let ctx = egui::Context::default();
    ctx.set_visuals(egui::Visuals::light());
    set_heading(&ctx, rgb(0x0F_6E56));
    let mut got = Color32::TRANSPARENT;
    pass(&ctx, vec![], |ui| got = Colors::of(ui).heading);
    assert_eq!(got, rgb(0x0F_6E56));
}

#[test]
fn nothing_changes_size_under_the_pointer() {
    let ctx = egui::Context::default();
    let mut rects = Vec::new();
    let mut draw = |ui: &mut Ui| {
        let mut on = false;
        rects.push([
            Pill::new("Bring to Front").icon("lock").menu().show(ui).rect,
            Tile::new("Outer", Pic::Named("lock")).show(ui).rect,
            Field::new("Color", "Blue").swatch(Some(Color32::BLUE)).show(ui).rect,
            check(ui, &mut on, "Keep ratio").rect,
            radio(ui, true, "Move").rect,
        ]);
    };
    pass(&ctx, vec![], &mut draw);
    for y in [20.0, 60.0, 110.0, 140.0, 165.0] {
        pass(&ctx, vec![egui::Event::PointerMoved(pos2(20.0, y))], &mut draw);
        pass(&ctx, vec![], &mut draw);
    }
    assert!(rects.iter().all(|r| r == &rects[0]), "{rects:?}");
}

#[test]
fn a_strip_reports_the_slot_clicked_and_a_disabled_one_never() {
    let ctx = egui::Context::default();
    let id = crate::pane_ui::id("strip");
    for (enabled, want) in [(true, Some(1)), (false, None)] {
        let mut got = None;
        let mut at = pos2(0.0, 0.0);
        let mut draw = |ui: &mut Ui, at: &mut egui::Pos2| {
            let top = ui.cursor().min;
            *at = top + vec2(150.0, 14.0);
            let slots = [Slot::text("Top", true), Slot { enabled, ..Slot::text("Middle", false) }, Slot::text("Bottom", false)];
            if let Some(i) = strip(ui, id, 240.0, &slots) {
                got = Some(i);
            }
        };
        pass(&ctx, vec![], |ui| draw(ui, &mut at));
        for events in click(at) {
            pass(&ctx, events, |ui| draw(ui, &mut at));
        }
        assert_eq!(got, want);
    }
}

#[test]
fn a_row_and_a_grid_stay_within_the_pane() {
    let ctx = egui::Context::default();
    let long = "ป้ายชื่อที่ยาวมากจนไม่พอดีกับความกว้างของช่องในแผงด้านข้าง";
    pass(&ctx, vec![], |ui| {
        let right = ui.max_rect().right();
        ui.set_max_width(ui.available_width());
        row(ui, long, |ui, _, w| Field::new(long, long).width(w).show(ui));
        let w = col_w(ui, 2);
        grid(ui, |ui| {
            for _ in 0..4 {
                Pill::new(long).icon("lock").menu().width(w).show(ui);
            }
        });
        let slots = [Slot::text(long, true), Slot::text(long, false)];
        let w = ui.available_width();
        strip(ui, crate::pane_ui::id("long"), w, &slots);
        lock_banner(ui, long, "ปลดล็อก");
        assert!(ui.min_rect().right() <= right + 0.5, "{} > {right}", ui.min_rect().right());
    });
}

#[test]
fn colours_have_everyday_names() {
    for (hex, en, th) in [
        (0x3B_82F6, "Blue", "น้ำเงิน"),
        (0xFF_FFFF, "White", "ขาว"),
        (0x00_0000, "Black", "ดำ"),
        (0xFF_0000, "Red", "แดง"),
        (0x16_2A63, "Dark blue", "น้ำเงินเข้ม"),
        (0xF2_B705, "Yellow", "เหลือง"),
    ] {
        assert_eq!((color_name(rgb(hex), false), color_name(rgb(hex), true)), (en, th));
    }
}

#[test]
fn the_fields_of_every_row_line_up() {
    let ctx = egui::Context::default();
    let mut lefts = Vec::new();
    pass(&ctx, vec![], |ui| {
        for label in ["W", "Transparency", "A label far too long for its column"] {
            let r = row(ui, label, |ui, _, w| Field::new(label, "x").width(w).show(ui)).rect;
            lefts.push((r.left(), r.right()));
        }
    });
    assert!(lefts.iter().all(|x| x == &lefts[0]), "{lefts:?}");
}

/// A mixed box reports its click and leaves the change to the caller; a list row with a sample stays in the pane however long the two are.
#[test]
fn a_mixed_box_and_a_sample_row() {
    let ctx = egui::Context::default();
    let mut at = egui::Pos2::ZERO;
    pass(&ctx, vec![], |ui| at = check_mixed(ui, None, "Locked").rect.center());
    let mut clicks = 0;
    for events in click(at) {
        pass(&ctx, events, |ui| clicks += usize::from(check_mixed(ui, None, "Locked").clicked()));
    }
    assert_eq!(clicks, 1);
    pass(&ctx, vec![], |ui| {
        let long = "a very long name for a number format that cannot fit";
        let r = sample_row(ui, long, long, true);
        assert!(r.rect.width() <= 280.0 && r.rect.height() == FIELD_H, "{:?}", r.rect);
    });
}

/// What follows a number box on its line starts after the whole box.
#[test]
fn a_control_after_a_number_box_does_not_cover_it() {
    pass(&egui::Context::default(), vec![], |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let left = ui.cursor().left();
            number_shell(ui, 120.0, egui::Id::NULL, ["Increase", "Decrease"], |ui, w| ui.add_sized(vec2(w, 20.0), egui::Label::new("16")));
            assert_eq!(ui.cursor().left(), left + 120.0);
        });
    });
}

#[test]
fn muted_text_on_glass_is_in_the_text_colour() {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let usual = Colors::of(ui);
        assert_ne!(usual.muted, usual.text);
        draw_on_glass(ui, |ui| {
            assert_eq!(Colors::of(ui).muted, usual.text);
            assert_eq!(Colors::of(ui).surface, usual.surface, "controls stay as they are");
        });
        assert_eq!(Colors::of(ui), usual, "only inside");
    });
    out.textures_delta.clear();
}

/// The widths of the menus `rows` make when they open, on their second frame and after it.
fn menu_widths(rows: impl Fn(&mut Ui)) -> Vec<f32> {
    let ctx = egui::Context::default();
    let mut widths = Vec::new();
    for _ in 0..4 {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 800.0));
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        ctx.run_ui(input, |ui| {
            let at = egui::PopupAnchor::Position(pos2(200.0, 100.0));
            let menu = egui::Popup::new(crate::compat::scope_id(ui).with("menu"), ui.ctx().clone(), at, ui.layer_id()).kind(egui::PopupKind::Menu);
            let menu = menu.layout(egui::Layout::top_down_justified(egui::Align::Min)).open(true);
            widths.extend(menu.show(|ui| rows(ui)).map(|r| r.response.rect.width()));
        })
        .textures_delta
        .clear();
    }
    widths.split_off(1)
}

#[test]
fn a_menu_is_as_wide_as_its_longest_row() {
    let text = |name: &str| {
        let ctx = egui::Context::default();
        let mut wide = 0.0;
        pass(&ctx, vec![], |ui| wide = ui.painter().layout_no_wrap(name.to_owned(), FontId::proportional(12.0), Color32::BLACK).size().x);
        wide
    };
    for names in [["Modify…", "Update to Match Selection", "Delete"], ["ปรับเปลี่ยน…", "อัปเดตให้ตรงกับส่วนที่เลือก", "ลบ"]]
    {
        let longest = names.iter().map(|n| text(n)).fold(0.0, f32::max);
        let plain = menu_widths(|ui| {
            for name in names {
                list_row(ui, name, None, false);
            }
        });
        let pictures = menu_widths(|ui| {
            for name in names {
                menu_item(ui, Pic::Named("lock"), name, false);
            }
            ui.separator();
        });
        let samples = menu_widths(|ui| {
            for name in names {
                sample_row(ui, name, "1,234.50", false);
            }
        });
        for (widths, most) in [(plain, longest + 20.0), (pictures, longest + 44.0), (samples, longest * 1.7 + 120.0)] {
            assert!(widths.iter().all(|w| (w - widths[0]).abs() < 0.5), "it changes its width: {widths:?}");
            // The frame round the rows takes up to 16.
            assert!(widths[0] >= longest && widths[0] <= most.max(MENU_MIN_W) + 16.0, "{names:?}: {widths:?} for {most}");
        }
    }
    // Short names still make a menu one can aim at, and a width the app asks for holds.
    assert!((MENU_MIN_W..MENU_MIN_W + 17.0).contains(&menu_widths(|ui| drop(list_row(ui, "A", None, false)))[0]));
    let small = menu_widths(|ui| {
        ui.set_min_width(72.0);
        list_row(ui, "12", None, false);
    });
    assert!((72.0..90.0).contains(&small[0]), "{small:?}");
}
