use egui::text::{LayoutJob, TextWrapping};
use krub_icons::kit::{self, Colors, Pic, Pill, Slot};
use krub_icons::parts::Tone;

use super::{
    Align2, AnimClass, AnimStart, CornerRadius, Icon, Rect, Sense, SlideApp, Stroke, Ui, animtimeline, icons, json, pos2, rows, run, theme, vec2,
};

/// When an effect starts, as the lists show it.
const STARTS: [(&str, &str); 3] = [("On Click", "onClick"), ("With Previous", "withPrevious"), ("After Previous", "afterPrevious")];

/// Render the animation pane and route its controls through the engine's animation commands.
pub(super) fn animation(app: &mut SlideApp, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    let Some(slide) = st.current_slide() else { return };
    let anims = slide.animations.clone();
    let size = (st.doc.slide_size.width, st.doc.slide_size.height);
    let tl = deckcraft_anim::Timeline::new(slide, size.0, size.1);
    let effects = tl.effects();
    let names: Vec<(u32, String)> = st.shapes().iter().map(|s| (s.id.0, s.name.clone())).collect();
    let selected: Vec<u32> = st.selection.shapes.iter().map(|i| i.0).collect();
    // Play From starts at the effect last clicked here, or else the first effect of the selected
    // shape; with nothing selected it is Play All. Reordering or removing forgets the click: the
    // index would point at another effect.
    let pick_id = egui::Id::unique(("anim_pane_pick", st.uid, st.selection.slide));
    let pick = ui.data(|m| m.get_temp::<usize>(pick_id));
    // A triggered effect is not on the click sequence, so it can't be played from.
    let eligible = |i: usize| anims.get(i).is_some_and(|a| selected.contains(&a.shape.0)) && tl.start_of(i).is_some();
    let from = pick.filter(|&i| eligible(i)).or_else(|| (0..anims.len()).find(|&i| eligible(i)));
    // The effect the pane shows as current and works on: the one clicked, or the shape's first.
    let on_shape = |i: usize| anims.get(i).is_some_and(|a| selected.contains(&a.shape.0));
    let chosen = pick.filter(|&i| on_shape(i)).or(from).or_else(|| (0..anims.len()).find(|&i| on_shape(i)));
    let playing = app.anim_preview_active();
    let (mark, icon, label) = match (playing, from) {
        (true, _) => ("■", "stop", "Stop"),
        (false, Some(_)) => ("▶", "play", "Play From"),
        (false, None) => ("▶", "play", "Play All"),
    };
    let w = ui.available_width();
    if Pill::new(tl!(label)).name(&format!("{mark} {}", tl!(label))).icon(icon).centred().width(w).show(ui).clicked() {
        let p = match (playing, from) {
            (false, Some(i)) => json!({"on": true, "from": i}),
            _ => json!({"on": !playing}),
        };
        run(app, "animation.preview", p);
    }
    if anims.is_empty() {
        ui.add_space(6.0);
        kit::caption(ui, tl!("Select an object on the slide and add an animation from the Animations tab."));
        return;
    }
    rows::section(ui, "anim-order", crate::i18n::tc("animation", "Order"), true, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        order(app, ui, &Order { anims: &anims, effects: &effects, names: &names, selected: &selected, chosen, pick_id });
        ui.add_space(4.0);
        kit::caption(ui, tl!("Drag a bar to change its delay, or its right end to change the duration."));
        ui.add_space(4.0);
        let slot = |icon, name, enabled| Slot { enabled, ..Slot::icon(Pic::Named(icon), name, false) };
        let last = anims.len().saturating_sub(1);
        let slots = [
            slot("outlineUp", tl!("Move Effect Up"), chosen.is_some_and(|i| i > 0)),
            slot("outlineDown", tl!("Move Effect Down"), chosen.is_some_and(|i| i < last)),
            slot("delete", tl!("Remove Effect"), chosen.is_some()),
        ];
        let w = ui.available_width();
        let hit = kit::strip(ui, ui.scope_id().with("anim-moves"), w, &slots);
        if let (Some(hit), Some(i)) = (hit, chosen) {
            if hit == 2 {
                ui.data_mut(|m| m.remove::<usize>(pick_id));
                run(app, "animation.remove", json!({"index": i}));
            } else {
                // The effect moved stays the current one, so it can go on up or down.
                let to = if hit == 0 { i.saturating_sub(1) } else { i + 1 };
                ui.data_mut(|m| m.insert_temp(pick_id, to));
                run(app, "animation.move", json!({"index": i, "to": to}));
            }
        }
    });
    let Some((i, a)) = chosen.and_then(|i| anims.get(i).map(|a| (i, a))) else { return };
    rows::section(ui, "anim-timing", "Timing", true, |ui| {
        let now = match a.start {
            AnimStart::OnClick => "onClick",
            AnimStart::WithPrevious => "withPrevious",
            AnimStart::AfterPrevious => "afterPrevious",
        };
        if let Some(v) = rows::choice(ui, "Start", now, &STARTS) {
            run(app, "animation.timing", json!({"index": i, "start": v}));
        }
        let unit = format!(" {}", crate::i18n::tc("seconds", "s"));
        for (label, key, ms) in [("Duration", "duration", a.duration_ms), ("Delay", "delay", a.delay_ms)] {
            if let Some(v) = rows::number(ui, label, f64::from(ms) / 1000.0, 0.0..=f64::from(animtimeline::MAX_MS) / 1000.0, 0.25, &unit) {
                run(app, "animation.timing", json!({"index": i, key: (v * 1000.0).round() as u64}));
            }
        }
    });
}

/// What the list of effects shows.
struct Order<'a> {
    anims: &'a [deckcraft_model::Animation],
    effects: &'a [deckcraft_anim::EffectTiming],
    names: &'a [(u32, String)],
    selected: &'a [u32],
    chosen: Option<usize>,
    pick_id: egui::Id,
}

/// The effects in their order, each with its bar on the timeline, and the seconds under them.
fn order(app: &mut SlideApp, ui: &mut Ui, o: &Order<'_>) {
    let c = Colors::of(ui);
    let Order { anims, effects, names, selected, chosen, pick_id } = *o;
    let bars = animtimeline::bars(anims.len(), effects);
    let seconds = animtimeline::ruler_seconds(&bars);
    let track_w = (ui.available_width() * 0.45).max(60.0);
    let pps = animtimeline::pixels_per_second(track_w, seconds);
    let mut click = 0;
    for (i, a) in anims.iter().enumerate() {
        if a.start == AnimStart::OnClick {
            click += 1;
        }
        let name =
            names.iter().find(|(id, _)| *id == a.shape.0).map(|(_, n)| n.clone()).unwrap_or_else(|| crate::i18n::fmtp(tl!("Shape {}"), &[&a.shape]));
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
        let on = chosen == Some(i);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &name));
        if on || resp.hovered() || selected.contains(&a.shape.0) {
            let (fill, line) = if on { (c.gold, c.gold_border) } else { (c.track, if resp.hovered() { c.border } else { c.track }) };
            ui.painter().rect(r, CornerRadius::same(12), fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        }
        let p = ui.painter();
        p.text(
            pos2(r.min.x + 10.0, r.center().y),
            Align2::LEFT_CENTER,
            if a.start == AnimStart::OnClick { click.to_string() } else { String::new() },
            theme::font(12.0),
            c.muted,
        );
        let icon = match a.class {
            AnimClass::Entrance => Icon::AnimEntrance,
            AnimClass::Emphasis => Icon::AnimEmphasis,
            AnimClass::Exit => Icon::AnimExit,
            _ => Icon::AnimPath,
        };
        icons::paint(p, Rect::from_center_size(pos2(r.min.x + 30.0, r.center().y), vec2(18.0, 18.0)), icon, c.icon, false);
        let mut job = LayoutJob::simple_singleline(name.clone(), theme::font(12.0), c.text);
        job.wrap = TextWrapping::truncate_at_width((r.width() - track_w - 6.0 - 44.0 - 6.0).max(12.0));
        let galley = p.layout_job(job);
        let cut = galley.elided;
        p.galley(pos2(r.min.x + 44.0, r.center().y - galley.size().y / 2.0), galley, c.text);
        let resp = if cut { resp.on_hover_text(&name) } else { resp };
        // Advanced timeline bar: drag the body to change the delay, the right edge for the duration.
        if let Some(Some(b)) = bars.get(i) {
            let col = match a.class {
                AnimClass::Entrance => Tone::Good,
                AnimClass::Emphasis => Tone::Warn,
                AnimClass::Exit => Tone::Bad,
                _ => Tone::Info,
            }
            .color(ui);
            let x0 = r.max.x - track_w - 6.0;
            let x_of = |sec: f64| x0 + (sec as f32 * pps).min(track_w);
            let mut bar = Rect::from_min_max(
                pos2(x_of(b.start), r.center().y - 5.0),
                pos2(x_of(b.start + b.span).max(x_of(b.start) + 4.0), r.center().y + 5.0),
            );
            let edge = Rect::from_min_max(pos2(bar.max.x - 3.0, bar.min.y - 3.0), pos2(bar.max.x + 4.0, bar.max.y + 3.0));
            let body_resp = ui.interact(bar, ui.scope_id().with(("anim_bar", i)), Sense::drag()).on_hover_text(animtimeline::label(b));
            body_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Unknown, true, crate::i18n::fmtp(tl!("Timing bar {}"), &[&(i + 1)])));
            let edge_resp = ui.interact(edge, ui.scope_id().with(("anim_edge", i)), Sense::drag());
            edge_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Unknown, true, crate::i18n::fmtp(tl!("Duration handle {}"), &[&(i + 1)])));
            if edge_resp.hovered() || edge_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            } else if body_resp.hovered() || body_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            // The drag offset is remembered: the pointer's press origin is gone on release.
            let dx_id = ui.scope_id().with(("anim_drag_dx", i));
            let live = ui.input(|inp| match (inp.pointer.press_origin(), inp.pointer.interact_pos()) {
                (Some(o), Some(p)) => Some(p.x - o.x),
                _ => None,
            });
            let dx = match live {
                Some(d) if body_resp.dragged() || edge_resp.dragged() => {
                    ui.data_mut(|m| m.insert_temp(dx_id, d));
                    d
                }
                _ => ui.data_mut(|m| m.get_temp::<f32>(dx_id)).unwrap_or(0.0),
            };
            if body_resp.drag_stopped() || edge_resp.drag_stopped() {
                ui.data_mut(|m| m.remove::<f32>(dx_id));
            }
            let iter_secs = f64::from(a.duration_ms) / 1000.0;
            let factor = if iter_secs > 0.0 && b.span > 0.0 { b.span / iter_secs } else { 1.0 };
            if edge_resp.dragged() || edge_resp.drag_stopped() {
                let d = animtimeline::dragged_duration(a.duration_ms, dx, pps, factor);
                bar.max.x = x_of(b.start + f64::from(d) / 1000.0 * factor).max(bar.min.x + 4.0);
                if edge_resp.drag_stopped() && d != a.duration_ms {
                    run(app, "animation.timing", json!({"index": i, "duration": d}));
                }
            } else if body_resp.dragged() || body_resp.drag_stopped() {
                let d = animtimeline::dragged_delay(a.delay_ms, dx, pps);
                let shift = (f64::from(d) - f64::from(a.delay_ms)) / 1000.0;
                let w = bar.width();
                bar.min.x = x_of((b.start + shift).max(0.0));
                bar.max.x = bar.min.x + w;
                if body_resp.drag_stopped() && d != a.delay_ms {
                    run(app, "animation.timing", json!({"index": i, "delay": d}));
                }
            }
            let p = ui.painter();
            p.rect_filled(bar, CornerRadius::same(4), col);
            if a.repeat == u32::MAX {
                p.text(pos2(bar.max.x + 2.0, bar.center().y), Align2::LEFT_CENTER, "⟳", theme::font(10.0), c.muted);
            }
        }
        if resp.clicked() {
            ui.data_mut(|m| m.insert_temp(pick_id, i));
            run(app, "edit.select", json!({"ids": [a.shape.0]}));
        }
        resp.context_menu(|ui| {
            ui.set_width(200.0);
            let names = [("trigger", tl!("Start On Click")), ("group", tl!("Start With Previous")), ("continue", tl!("Start After Previous"))];
            for ((_, v), (icon, l)) in STARTS.into_iter().zip(names) {
                if kit::menu_item(ui, kit::Pic::Named(icon), l, false).clicked() {
                    run(app, "animation.timing", json!({"index": i, "start": v}));
                    ui.close();
                }
            }
            ui.separator();
            if kit::menu_item(ui, kit::Pic::Named("outlineUp"), tl!("Move Up"), false).clicked() {
                ui.data_mut(|m| m.remove::<usize>(pick_id));
                run(app, "animation.move", json!({"index": i, "to": i.saturating_sub(1)}));
                ui.close();
            }
            if kit::menu_item(ui, kit::Pic::Named("outlineDown"), tl!("Move Down"), false).clicked() {
                ui.data_mut(|m| m.remove::<usize>(pick_id));
                run(app, "animation.move", json!({"index": i, "to": i + 1}));
                ui.close();
            }
            if kit::menu_item(ui, kit::Pic::Named("delete"), tl!("Remove"), false).clicked() {
                ui.data_mut(|m| m.remove::<usize>(pick_id));
                run(app, "animation.remove", json!({"index": i}));
                ui.close();
            }
        });
    }
    // Seconds ruler under the bars.
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let x0 = r.max.x - track_w - 6.0;
    let p = ui.painter();
    p.line_segment([pos2(x0, r.min.y + 2.0), pos2(x0 + track_w, r.min.y + 2.0)], Stroke::new(1.0, c.muted));
    let every = (seconds / 6).max(1);
    for s in (0..=seconds).step_by(every as usize) {
        let x = x0 + s as f32 * pps;
        if x > x0 + track_w + 0.5 {
            break;
        }
        p.line_segment([pos2(x, r.min.y), pos2(x, r.min.y + 5.0)], Stroke::new(1.0, c.muted));
        p.text(pos2(x, r.min.y + 6.0), Align2::CENTER_TOP, format!("{s} {}", crate::i18n::tc("seconds", "s")), theme::font(10.0), c.muted);
    }
}
