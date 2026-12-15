use egui::Modifiers;

use super::show::ok_cancel;
use super::{Dialog, Json, Key, SheetApp, json};

/// Draws the Find/Replace form with case, whole-cell and workbook options, requests field focus once, and runs find/replace with the current parameters.
pub(super) fn find(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog) {
    // The dialog stays open over the sheet, so Undo and Redo reach the workbook (a Replace All
    // is undone without closing it first); inside a text box they edit the typed text instead.
    // A modal message blocks workbook shortcuts; otherwise use the grid's own shortcut table.
    if app.message.is_none() && !ui.ctx().text_edit_focused() {
        let pressed = ui.input_mut(|i| {
            [(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z), (Modifiers::COMMAND, Key::Z), (Modifiers::COMMAND, Key::Y)]
                .into_iter()
                .find(|&(m, key)| i.consume_key(m, key))
        });
        if let Some((m, key)) = pressed {
            crate::ribbon::shortcut(app, key, m);
        }
    }
    ui.horizontal(|ui| {
        for tab in ["Find", "Replace"] {
            if ui.selectable_label(d.tab == tab, app.ui.language.tr(tab)).clicked() {
                d.tab = tab.into();
            }
        }
    });
    let mut what = d.values.get("what").and_then(Json::as_str).unwrap_or("").to_string();
    let mut with = d.values.get("with").and_then(Json::as_str).unwrap_or("").to_string();
    ui.horizontal(|ui| {
        let label = ui.label(app.ui.language.tr("Find what:"));
        let r = ui.add(egui::TextEdit::singleline(&mut what).desired_width(260.0)).labelled_by(label.id);
        // Like Excel, the cursor starts in "Find what" - asked for once, so clicking another field still works.
        if !d.values.contains_key("focused") {
            r.request_focus();
            d.values.insert("focused".into(), json!(true));
        }
    });
    if d.tab == "Replace" {
        ui.horizontal(|ui| {
            let label = ui.label(app.ui.language.tr("Replace with:"));
            ui.add(egui::TextEdit::singleline(&mut with).desired_width(244.0)).labelled_by(label.id);
        });
    }
    let lang = app.ui.language;
    let mut case = d.values.get("matchCase").and_then(Json::as_bool).unwrap_or(false);
    let mut whole = d.values.get("wholeCell").and_then(Json::as_bool).unwrap_or(false);
    let mut word = d.values.get("wholeWord").and_then(Json::as_bool).unwrap_or(false);
    let mut wb = d.values.get("within").and_then(Json::as_str) == Some("workbook");
    let enter_in_except = except_words(app, ui, d, &what, case);
    let mut except: Vec<String> =
        d.values.get("except").and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_str).map(str::to_owned).collect()).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut case, lang.tr("Match case"));
        ui.checkbox(&mut word, lang.tr("Whole words (Thai too)"));
        ui.checkbox(&mut whole, lang.tr("Match entire cell contents"));
        ui.checkbox(&mut wb, lang.tr("Within workbook"));
    });
    except.retain(|w| !w.is_empty());
    d.values.insert("what".into(), json!(what));
    d.values.insert("with".into(), json!(with));
    d.values.insert("matchCase".into(), json!(case));
    d.values.insert("wholeCell".into(), json!(whole));
    d.values.insert("wholeWord".into(), json!(word));
    d.values.insert("within".into(), json!(if wb { "workbook" } else { "sheet" }));
    // As in Excel, a selected range (more than one cell) limits the search on the sheet to it.
    // One selected cell, merged or not, searches the sheet, as in Excel.
    let range_selected = app.session.active().is_some_and(|doc| {
        let sel = &doc.selection;
        let one_merged = sel.ranges.len() == 1 && doc.wb.active().and_then(|sh| sh.merge_at(sel.current().start)).is_some_and(|m| m == sel.current());
        !sel.is_single_cell() && !one_merged
    });
    let within = if wb {
        "workbook"
    } else if range_selected {
        "selection"
    } else {
        "sheet"
    };
    let base = json!({"what": what, "matchCase": case, "wholeCell": whole, "wholeWord": word, "except": except, "within": within});
    ui.horizontal(|ui| {
        if d.tab == "Replace" {
            if ui.button(lang.tr("Replace All")).clicked() {
                let mut p = base.clone();
                p["with"] = json!(with);
                p["all"] = json!(true);
                match app.run("edit.replace", p) {
                    Ok(r) => {
                        let n = r["replaced"].to_string();
                        let text = match r["exceptSkipped"].as_u64() {
                            Some(k) if k > 0 => lang
                                .tr("All done. Replaced {count}, skipped {skipped} inside exception words.")
                                .replace("{count}", &r.get("places").map_or(n.clone(), |p| p.to_string()))
                                .replace("{skipped}", &k.to_string()),
                            _ => lang.tr("All done. We made {count} replacements.").replace("{count}", &n),
                        };
                        app.toast = Some((text, crate::now_ms()));
                    }
                    Err(e) => app.message = Some(("Find and Replace".into(), crate::clean_error(&e))),
                }
            }
            if ui.button(lang.tr("Replace")).clicked() {
                let mut p = base.clone();
                p["with"] = json!(with);
                p["all"] = json!(false);
                let _ = app.run("edit.replace", p);
                let _ = app.run("edit.find", base.clone());
            }
        }
        if ui.button(lang.tr("Find All")).clicked() {
            let mut p = base.clone();
            p["all"] = json!(true);
            d.result = app.run("edit.find", p).ok();
        }
        if ui.button(lang.tr("Find Next")).clicked() || (!enter_in_except && ui.input(|i| i.key_pressed(Key::Enter))) {
            if let Err(e) = app.run("edit.find", base.clone()) {
                app.message = Some(("Find and Replace".into(), crate::clean_error(&e)));
            }
            app.grid.ensure_visible = true;
        }
    });
    if let Some(r) = &d.result
        && let Some(list) = r["results"].as_array()
    {
        ui.separator();
        ui.label(app.ui.language.tr("{count} cell(s) found").replace("{count}", &list.len().to_string()));
        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
            for item in list {
                let label = format!(
                    "{}  {}  {}",
                    item["sheet"].as_str().unwrap_or(""),
                    item["cell"].as_str().unwrap_or(""),
                    item["value"].as_str().unwrap_or("")
                );
                if ui.selectable_label(false, label).clicked() {
                    if let Some(s) = item["sheet"].as_str() {
                        let _ = app.run("sheet.activate", json!({"sheet": s}));
                    }
                    let _ = app.run("selection.set", json!({"cell": item["cell"]}));
                    app.grid.ensure_visible = true;
                }
            }
        });
    }
}

/// The exception words card of Find and Replace (REPLEX.1): Thai has no spaces between words, so
/// replacing ข้า would also change ข้าพเจ้า and ข้าว. Places inside these words are skipped. Chips
/// remove a word, the field adds one (Enter, or a pasted list), and on the Replace tab the words of
/// the sheet that contain Find what are offered with one click. Returns whether Enter was pressed
/// in the field (so it doesn't also run Find Next).
fn except_words(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, what: &str, case: bool) -> bool {
    let lang = app.ui.language;
    let replace = d.tab == "Replace";
    let mut except: Vec<String> =
        d.values.get("except").and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_str).map(str::to_owned).collect()).unwrap_or_default();
    let mut input = d.values.get("exceptInput").and_then(Json::as_str).unwrap_or("").to_string();
    let mut enter = false;
    let title = if replace { "Don't replace inside these words (exceptions)" } else { "Don't find inside these words (exceptions)" };
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.label(lang.tr(title));
        ui.horizontal_wrapped(|ui| {
            let mut remove = None;
            for (k, w) in except.iter().enumerate() {
                let chip = egui::Button::new(format!("{w}  ×")).small().corner_radius(10.0).fill(ui.visuals().selection.bg_fill.gamma_multiply(0.35));
                if ui.add(chip).on_hover_text(lang.tr("Remove")).clicked() {
                    remove = Some(k);
                }
            }
            if let Some(k) = remove {
                except.remove(k);
            }
            let r = ui.add(egui::TextEdit::singleline(&mut input).hint_text(lang.tr("Type a word and press Enter…")).desired_width(170.0));
            let entered = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if entered || input.contains([',', ';', '\n']) {
                enter = entered;
                for w in krub_thai_find::parse_list(&input) {
                    if !except.contains(&w) && except.len() < krub_thai_find::MAX_EXCEPT {
                        except.push(w);
                    }
                }
                input.clear();
                if entered {
                    r.request_focus();
                }
            }
        });
        if !except.is_empty() && !what.is_empty() {
            ui.label(egui::RichText::new(lang.tr("Matches of “{text}” inside these words are skipped.").replace("{text}", what)).small().weak());
        }
        if replace && !what.trim().is_empty() && !what.contains(['*', '?']) {
            // Read again when the search or the workbook changes, not every frame.
            let rev = app.session.active().map_or(0, |doc| doc.revision);
            let key = json!([what, case, rev]);
            if d.values.get("suggestKey") != Some(&key) {
                let list = app.run("edit.findContainingWords", json!({"what": what, "matchCase": case, "limit": 6})).ok().map(|v| v["words"].clone());
                d.values.insert("suggest".into(), list.unwrap_or(json!([])));
                d.values.insert("suggestKey".into(), key);
            }
            let list: Vec<(String, u64)> = d
                .values
                .get("suggest")
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(|w| Some((w["word"].as_str()?.to_string(), w["count"].as_u64().unwrap_or(0)))).collect())
                .unwrap_or_default();
            if !list.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(lang.tr("Words in the sheet that contain “{text}”").replace("{text}", what)).small());
                let mut add = None;
                egui::Grid::new("find_except_suggest").num_columns(3).spacing([12.0, 2.0]).show(ui, |ui| {
                    for (w, n) in &list {
                        ui.label(w.as_str());
                        ui.label(egui::RichText::new(lang.tr("{count} places").replace("{count}", &n.to_string())).small().weak());
                        if except.contains(w) {
                            ui.label(egui::RichText::new(lang.tr("Excepted")).small().color(egui::Color32::from_rgb(0x2D, 0x7A, 0x3E)));
                        } else if ui.small_button(format!("+ {}", lang.tr("Except"))).clicked() {
                            add = Some(w.clone());
                        }
                        ui.end_row();
                    }
                });
                if let Some(w) = add {
                    except.push(w);
                }
            }
        }
    });
    d.values.insert("except".into(), json!(except));
    d.values.insert("exceptInput".into(), json!(input));
    enter
}

/// What the Go To dialog lists: the named ranges of every sheet, then the references gone to
/// before, newest first.
pub(super) fn go_to_entries(app: &SheetApp) -> Vec<String> {
    app.session
        .active()
        .map(|doc| {
            let mut v = gridcraft_engine::cmd::edit::go_to_names(&doc.wb, doc.wb.active_sheet());
            v.extend(doc.go_to_recent.iter().cloned());
            v
        })
        .unwrap_or_default()
}

/// Draws a virtualized name/reference list and editable reference field, links to Go To Special, and confirms with `edit.goTo`.
pub(super) fn go_to(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool) {
    let lang = app.ui.language;
    let entries: Vec<String> =
        d.result.as_ref().and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_str).map(str::to_owned).collect()).unwrap_or_default();
    let current = d.values.get("reference").and_then(Json::as_str).unwrap_or("").to_string();
    // A workbook can hold thousands of names: only the rows in view are laid out.
    let row_height = ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y;
    egui::ScrollArea::vertical().max_height(160.0).auto_shrink([false, true]).show_rows(ui, row_height, entries.len(), |ui, rows| {
        for n in entries.get(rows).unwrap_or_default() {
            let resp = ui.selectable_label(current == *n, n);
            if resp.clicked() || resp.double_clicked() {
                d.values.insert("reference".into(), json!(n));
            }
            if resp.double_clicked() {
                *confirm = true;
            }
        }
    });
    let mut r = d.values.get("reference").and_then(Json::as_str).unwrap_or("").to_string();
    ui.horizontal(|ui| {
        let label = ui.label(lang.tr("Reference:"));
        ui.text_edit_singleline(&mut r).labelled_by(label.id).request_focus();
    });
    d.values.insert("reference".into(), json!(r.clone()));
    if ui.button("Special…").clicked() {
        app.open_dialog("goToSpecial", json!({}));
        return;
    }
    let mut open = true;
    ok_cancel(ui, confirm, &mut open);
    if *confirm {
        app.run_or_alert("edit.goTo", json!({"reference": r, "record": true}));
        app.grid.ensure_visible = true;
    }
    if !open {
        *confirm = true;
    }
}
