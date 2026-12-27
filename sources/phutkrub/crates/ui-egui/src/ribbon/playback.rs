use super::{Icon, ShapeKind, SlideApp, Ui, big, big_button, check, group, json, rows, run};

pub(super) fn playback(app: &mut SlideApp, ui: &mut Ui) {
    let m = app
        .session
        .active()
        .and_then(|d| d.selected_shapes().into_iter().find_map(|s| if let ShapeKind::Media(m) = &s.kind { Some(m.clone()) } else { None }));
    group(ui, |ui| {
        let playing = app.session.active().and_then(|d| d.selection.shapes.first().copied()).is_some_and(|id| app.media.is_playing(id));
        if big_button(ui, if playing { Icon::Pause } else { Icon::Play }, if playing { tl!("Pause") } else { tl!("Play") }, m.is_some()).clicked() {
            run(app, "media.toggle", json!({}));
        }
        big(app, ui, Icon::TrimMedia, tl!("Trim"), "app.dialog", json!({"id": "trim"}));
    });
    group(ui, |ui| {
        rows(ui, |ui| {
            let mut auto = m.as_ref().is_some_and(|x| x.autoplay);
            if check(ui, &mut auto, tl!("Start Automatically")) {
                run(app, "media.options", json!({"autoplay": auto}));
            }
            let mut across = m.as_ref().is_some_and(|x| x.play_across_slides);
            if check(ui, &mut across, tl!("Play Across Slides")) {
                run(app, "media.options", json!({"acrossSlides": across}));
            }
        });
        rows(ui, |ui| {
            let mut lp = m.as_ref().is_some_and(|x| x.loop_play);
            if check(ui, &mut lp, tl!("Loop until Stopped")) {
                run(app, "media.options", json!({"loop": lp}));
            }
            let mut hide = m.as_ref().is_some_and(|x| x.hide_while_not_playing);
            if check(ui, &mut hide, tl!("Hide During Show")) {
                run(app, "media.options", json!({"hide": hide}));
            }
        });
        rows(ui, |ui| {
            let mut rw = m.as_ref().is_some_and(|x| x.rewind);
            if check(ui, &mut rw, tl!("Rewind after Playing")) {
                run(app, "media.options", json!({"rewind": rw}));
            }
            let mut fs = m.as_ref().is_some_and(|x| x.full_screen);
            if check(ui, &mut fs, tl!("Play Full Screen")) {
                run(app, "media.options", json!({"fullScreen": fs}));
            }
        });
    });
    group(ui, |ui| {
        let r = big_button(ui, Icon::Volume, tl!("Volume"), m.is_some());
        egui::Popup::menu(&r).show(|ui| {
            for (l, v) in [("Low", 0.25), ("Medium", 0.5), ("High", 1.0), ("Mute", 0.0)] {
                if ui.button(tl!(l)).clicked() {
                    run(app, "media.options", json!({"volume": v}));
                }
            }
        });
    });
}
