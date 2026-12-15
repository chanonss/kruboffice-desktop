//! File › Options (and the Preferences dialog, which shows the same page): the shared KrubOffice
//! layout (`krub_icons::options`) with a search box over the categories, and the chosen
//! category's settings as rows in cards ([`crate::settings_rows`]), the way KhianKrub lays them
//! out (OPTS.1, owner 2026-12-07): each setting one row, its name and a one-line description on
//! the left and its control on the right, under gold-barred group headings.
//!
//! Each category is one function below, so a new setting goes into its category's function. The
//! category shown waits in the dialog's `pane` field, the search text in its `search` field.

use egui::{RichText, Ui};
use serde_json::json;

use super::{Dialog, SlideApp, theme};
use crate::settings_rows as rows;

/// The categories PhutKrub has settings for.
const PANES: [&str; 6] = ["general", "display", "proofing", "save", "language", "advanced"];

fn run(app: &mut SlideApp, id: &str, p: serde_json::Value) {
    if let Err(e) = app.run(id, p) {
        app.set_status(e);
    }
}

/// The page: categories on the left under a search box, the chosen one's settings on the right.
pub(crate) fn preferences_controls(app: &mut SlideApp, ui: &mut Ui, d: &mut Dialog) {
    let t = theme::Tokens::get(ui.ctx());
    let style = krub_icons::options::Style {
        text: t.text,
        icon: t.text,
        selected: t.selected,
        hover: t.hover,
        border: t.separator,
        regular: theme::font(14.0),
        semibold: theme::bold(14.0),
        announce: |resp, active, label| resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, label)),
    };
    let mut pane = d.fields.get("pane").cloned().unwrap_or_default();
    let mut search = d.fields.get("search").cloned().unwrap_or_default();
    krub_icons::options::page_with_search(ui, &style, &PANES, pane_label, &mut pane, &mut search, tl!("Search settings"), |ui, id, query| {
        if id == "search" {
            search_results(app, ui, d, query);
            return;
        }
        ui.label(RichText::new(pane_label(krub_icons::options::name(id))).font(theme::bold(20.0)).color(t.text));
        ui.add_space(2.0);
        pane_body(app, ui, d, id);
        ui.add_space(24.0);
    });
    d.fields.insert("pane".into(), pane);
    d.fields.insert("search".into(), search);
}

/// A category's name in the list. Units sit with the language, as in KhianKrub, so that one
/// reads "Language and Region".
fn pane_label(english: &str) -> String {
    match english {
        "Language" => tl!("Language and Region").to_string(),
        other => tl!(other).to_string(),
    }
}

fn pane_body(app: &mut SlideApp, ui: &mut Ui, d: &mut Dialog, id: &str) {
    match id {
        "display" => display(app, ui),
        "proofing" => proofing(app, ui, d),
        "save" => save(app, ui),
        "language" => language(app, ui),
        "advanced" => advanced(app, ui),
        _ => general(app, ui),
    }
}

/// The settings of every category that match `query`, under "Category › Group" headings.
fn search_results(app: &mut SlideApp, ui: &mut Ui, d: &mut Dialog, query: &str) {
    let t = theme::Tokens::get(ui.ctx());
    ui.label(RichText::new(crate::i18n::fmt(tl!("Search results for “{query}”"), &[("query", query.trim())])).font(theme::bold(20.0)).color(t.text));
    ui.add_space(2.0);
    rows::reset_search();
    for id in krub_icons::options::CATEGORIES {
        if !PANES.contains(&id) {
            continue;
        }
        rows::set_search(Some((query, &pane_label(krub_icons::options::name(id)))));
        pane_body(app, ui, d, id);
    }
    let hits = rows::search_hits();
    rows::reset_search();
    if hits == 0 {
        ui.add_space(12.0);
        ui.label(RichText::new(tl!("No settings match. Try another word.")).color(t.text_dim));
    }
    ui.add_space(24.0);
}

/// General: your name, and the font new presentations start in.
fn general(app: &mut SlideApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("User"), None, |r, app| {
        r.row(app, tl!("User name"), tl!("New comments are recorded under this name."), |ui, app| {
            ui.add(egui::TextEdit::singleline(&mut app.session.prefs.author).desired_width(240.0)).labelled_by(rows::row_name());
        });
    });
    rows::group(ui, app, tl!("New presentations"), None, |r, app| {
        r.row(
            app,
            tl!("Default font"),
            tl!("Applies to new blank presentations. Open presentations and templates keep their own fonts. A computer without this font shows a similar one."),
            |ui, app| default_font_combo(app, ui),
        );
    });
}

/// The menu sizes offered, in percent of the system's size.
const INTERFACE_SIZES: [u16; 9] = [75, 80, 85, 90, 95, 100, 125, 150, 175];

/// Display: how PhutKrub looks, and its ribbon.
fn display(app: &mut SlideApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Appearance"), None, |r, app| {
        r.row(app, tl!("Interface theme"), "", |ui, app| {
            let dark = app.ui.brightness == theme::Brightness::Dark;
            craft_ui::ComboBox::from_id_salt("interface_theme")
                .width(220.0)
                .selected_text(tl!(if dark { "Dark" } else { "Light" }))
                .show_ui(ui, |ui| {
                    for (on, name) in [(false, "Light"), (true, "Dark")] {
                        if ui.selectable_label(dark == on, tl!(name)).clicked() && dark != on {
                            let _ = app.run("view.dark", json!({"on": on}));
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        });
        r.row(
            app,
            tl!("Interface size"),
            tl!("Makes the ribbon, menus and dialogs larger or smaller. 100% follows your system's display scaling. Slide zoom is separate."),
            |ui, app| {
                let current = (app.ui.ui_scale * 100.0).round() as u16;
                // SIZEGUARD.1: a size too large for this screen is greyed out, and a new size is
                // on trial until the user keeps it (`SlideApp::size_trial_box`).
                let native = ui.ctx().native_pixels_per_point().unwrap_or(1.0);
                let monitor = app.screen.pixels();
                let now = ui.input(|i| i.time);
                craft_ui::ComboBox::from_id_salt("interface_size")
                    .width(220.0)
                    .selected_text(format!("{current}%"))
                    .show_ui(ui, |ui| {
                        for pct in INTERFACE_SIZES {
                            let scale = f32::from(pct) / 100.0;
                            let fits = krub_icons::ui_size::fits(scale, native, monitor);
                            let item = ui.add_enabled_ui(fits, |ui| ui.selectable_label(current == pct, format!("{pct}%"))).inner;
                            let item = item.on_disabled_hover_text(tl!("Too large for this screen"));
                            if item.clicked() && current != pct {
                                app.size_trial = Some(krub_icons::ui_size::Pending::start(app.size_trial, app.ui.ui_scale, now));
                                app.ui.ui_scale = scale;
                            }
                        }
                    })
                    .response
                    .labelled_by(rows::row_name());
            },
        );
        r.row(
            app,
            tl!("Mouse pointer"),
            tl!("Changes only the arrow. The pointers for typing text, links and resizing stay the system's."),
            |ui, app| pointer_combo(app, ui),
        );
        if app.services.load_system_ui_fonts.is_some() {
            r.row(
                app,
                tl!("Use system interface fonts"),
                tl!("Your browser may ask for access to local fonts. Font files stay on this computer."),
                |ui, app| {
                    if ui.button(tl!("Load fonts")).clicked()
                        && let Some(load) = &app.services.load_system_ui_fonts
                    {
                        load();
                    }
                },
            );
        } else if cfg!(target_arch = "wasm32") {
            r.info(app, tl!("Interface fonts"), tl!("This browser cannot load system interface fonts. Bundled interface fonts are used."));
        }
    });
    rows::group(ui, app, tl!("Ribbon"), None, |r, app| {
        r.switch(app, tl!("Show numbers on ribbon tabs"), "", app.ui.show_ribbon_tab_numbers, |app, v| app.ui.show_ribbon_tab_numbers = v);
        r.switch(app, tl!("Center the ribbon tabs"), tl!("Off: they start at the left, as in PowerPoint."), app.ui.ribbon_tabs_centered, |app, v| {
            app.ui.ribbon_tabs_centered = v
        });
        r.switch(app, tl!("Show the Draw tab"), "", app.ui.show_draw_tab, |app, v| app.ui.show_draw_tab = v);
    });
}

/// The mouse pointer's arrow, each choice shown beside its name. Right to left: the list, then
/// the chosen arrow.
fn pointer_combo(app: &mut SlideApp, ui: &mut Ui) {
    use crate::pointer::Pointer;
    let current = app.ui.pointer;
    let width = crate::pointer::picker_width(ui, 20.0, Pointer::ALL.map(|p| tl!(p.label())));
    craft_ui::ComboBox::from_id_salt("mouse_pointer")
        .width(width)
        .selected_text(tl!(current.label()))
        .show_ui(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for p in Pointer::ALL {
                let row = ui.horizontal(|ui| {
                    p.preview(ui, 20.0);
                    ui.selectable_label(current == p, tl!(p.label()))
                });
                if row.inner.clicked() {
                    app.ui.pointer = p;
                }
            }
        })
        .response
        .labelled_by(rows::row_name());
    current.preview(ui, 20.0);
}

/// The font new blank presentations are written in (`options.defaultFont`): their theme's heading
/// and body fonts. The first entry keeps each theme's own (TH Sarabun New on the web).
fn default_font_combo(app: &mut SlideApp, ui: &mut Ui) {
    let auto = if cfg!(target_arch = "wasm32") { "TH Sarabun New" } else { tl!("The theme's fonts") };
    let chosen = app.session.prefs.default_font.clone();
    let families = crate::ribbon::font_families(app);
    craft_ui::ComboBox::from_id_salt("default_font")
        .width(220.0)
        .selected_text(chosen.as_deref().unwrap_or(auto))
        .show_ui(ui, |ui| {
            if ui.selectable_label(chosen.is_none(), auto).clicked() {
                run(app, "options.defaultFont", json!({"name": "auto"}));
            }
            for f in &families {
                if ui.selectable_label(chosen.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(f)), f.as_str()).clicked() {
                    run(app, "options.defaultFont", json!({"name": f}));
                }
            }
        })
        .response
        .labelled_by(rows::row_name());
}

/// Proofing: what changes as you type.
fn proofing(app: &mut SlideApp, ui: &mut Ui, d: &mut Dialog) {
    rows::group(ui, app, tl!("As you type"), None, |r, app| {
        r.switch(app, tl!("Replace straight quotes with smart quotes"), "", app.session.prefs.smart_quotes, |app, v| {
            app.session.prefs.smart_quotes = v
        });
        let title = tl!("AutoCorrect as you type");
        // The switch carries the row's name.
        r.row_named(app, title, tl!("Fixes common typing mistakes, and replaces the words in your AutoCorrect list."), false, |ui, app| {
            let mut v = app.session.prefs.autocorrect;
            if rows::switch(ui, &mut v, title).changed() {
                app.session.prefs.autocorrect = v;
            }
            if ui.button(tl!("AutoCorrect Options…")).clicked() {
                *d = Dialog::new("autocorrect");
            }
        });
    });
}

/// Save: where new presentations are saved, and this presentation's fonts.
fn save(app: &mut SlideApp, ui: &mut Ui) {
    // Desktop only: the browser saves by downloading.
    if app.services.pick_save.is_some() {
        rows::group(ui, app, tl!("Saving"), None, save_folder);
    }
    // The open presentation's own settings, saved with it (`file.embedFonts`), as PowerPoint's
    // "Preserve fidelity when sharing this presentation": changing them is an edit of it.
    let name = app.session.active().map(|d| d.title());
    rows::group(ui, app, tl!("This presentation"), name.as_deref(), |r, app| {
        let Some((embed, all)) = app.session.active().map(|d| (d.doc.embed_fonts, d.doc.embed_all_characters)) else {
            r.info(app, tl!("Embed fonts in the file"), tl!("Open a presentation to choose how its fonts are saved."));
            return;
        };
        let title = tl!("Embed fonts in the file");
        r.expander(
            app,
            "embed",
            title,
            tl!("People who open the presentation see its text in the fonts you used, even without them installed."),
            |ui, app| {
                let mut v = embed;
                if rows::switch(ui, &mut v, title).changed() {
                    run(app, "file.embedFonts", json!({"embed": v}));
                }
            },
            |r, app| {
                r.switch_enabled(
                    app,
                    tl!("Embed only the characters used in the presentation"),
                    tl!("Best for reducing file size. Off embeds all characters, best for editing by other people."),
                    !all,
                    embed,
                    |app, v| run(app, "file.embedFonts", json!({"allCharacters": !v})),
                );
                r.info(
                    app,
                    tl!("Fonts that can't be embedded"),
                    tl!("Fonts are embedded when the presentation is saved as a PowerPoint file. A font whose licence doesn't allow embedding is left out."),
                );
                if app.services.store_font.is_some() {
                    r.row(
                        app,
                        tl!("In the browser"),
                        tl!("In the browser, the fonts that come with DeckCraft, fonts you add with Add Font… (Home › Font list) and fonts embedded in an opened presentation can be embedded."),
                        |ui, app| {
                            if ui.button(tl!("Remove the Fonts You Added")).clicked()
                                && let Some(forget) = &app.services.forget_fonts
                            {
                                forget();
                                app.set_status(tl!("The fonts you added are removed from this browser. They stay in the font list until the page is reloaded."));
                            }
                        },
                    );
                } else if cfg!(target_arch = "wasm32") {
                    r.info(
                        app,
                        tl!("In the browser"),
                        tl!("In the browser, only the fonts that come with DeckCraft and fonts embedded in an opened presentation can be embedded."),
                    );
                }
            },
        );
    });
}

/// Where a new presentation's save dialog opens (SAVEDIR.2): the folder last used, or one chosen
/// here. A presentation saved before always opens in its own folder.
fn save_folder(r: &mut rows::Rows, app: &mut SlideApp) {
    let saved = app.session.prefs.save_folder.clone();
    let id = egui::Id::unique("options_save_folder");
    // Whether "always this folder" is picked though no folder is set yet.
    let picked_always = r.ctx().is_some_and(|c| c.data(|d| d.get_temp::<bool>(id)).unwrap_or(false));
    let always = saved.is_some() || picked_always;
    r.row(
        app,
        tl!("Where to save new files"),
        tl!("A file you have saved before opens the save window in its own folder, with its name."),
        |ui, app| {
            const CHOICES: [(bool, &str); 2] = [(false, "The folder last used"), (true, "Always this folder")];
            craft_ui::ComboBox::from_id_salt("options_save_folder_choice")
                .selected_text(tl!(CHOICES[usize::from(always)].1))
                .width(200.0)
                .show_ui(ui, |ui| {
                    for (value, label) in CHOICES {
                        if ui.selectable_label(always == value, tl!(label)).clicked() {
                            ui.data_mut(|d| d.insert_temp(id, value));
                            if !value && saved.is_some() {
                                run(app, "options.saveFolder", json!({"folder": "auto"}));
                            }
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        },
    );
    if always {
        r.indented(|r| {
            let shown = saved.clone().unwrap_or_else(|| tl!("No folder chosen yet").to_string());
            r.row(app, &shown, "", |ui, app| {
                if ui.button(tl!("Choose Folder…")).clicked() {
                    app.pick_save_folder();
                }
            });
        });
    }
}

/// Language and Region: the interface language, and the units sizes are shown in.
fn language(app: &mut SlideApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Language"), None, |r, app| {
        r.row(app, tl!("Interface language"), tl!("Menus and commands change; your presentations don't."), |ui, app| {
            let current = crate::i18n::Lang::from_pref(&app.ui.language);
            craft_ui::ComboBox::from_id_salt("interface_language")
                .width(220.0)
                .selected_text(current.name())
                .show_ui(ui, |ui| {
                    for info in crate::i18n::LANGUAGES.iter() {
                        if ui.selectable_label(current.code() == info.code, info.name).clicked() {
                            let _ = app.run("ui.language", json!({"value": info.code}));
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        });
    });
    rows::group(ui, app, tl!("Region and units"), None, |r, app| {
        // PowerPoint takes the unit from the system's measurement setting; DeckCraft asks here,
        // centimetres until the user picks inches (UNITS.1).
        r.row(app, tl!("Measurement units"), tl!("For sizes and positions in dialogs and on the ruler."), |ui, app| {
            use deckcraft_geom::Unit;
            const UNITS: [(Unit, &str); 2] = [(Unit::Inches, "Inches"), (Unit::Centimeters, "Centimeters")];
            let units = app.session.prefs.units;
            let shown = UNITS.iter().find(|(u, _)| *u == units).map_or("", |(_, n)| tl!(n));
            craft_ui::ComboBox::from_id_salt("measurement_units")
                .width(220.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (u, name) in UNITS {
                        if ui.selectable_label(units == u, tl!(name)).clicked() {
                            app.session.prefs.units = u;
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        });
    });
}

/// Advanced: moving objects.
fn advanced(app: &mut SlideApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Editing"), None, |r, app| {
        r.switch(
            app,
            tl!("Show smart guides"),
            tl!("Lines that show when a moved object lines up with the slide or with other objects."),
            app.session.prefs.smart_guides,
            |app, v| app.session.prefs.smart_guides = v,
        );
        r.switch(app, tl!("Snap objects to grid"), "", app.session.prefs.snap_to_grid, |app, v| app.session.prefs.snap_to_grid = v);
    });
}
