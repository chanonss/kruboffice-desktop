use super::{Key, Language, Modifiers, SheetApp, Ui, json};
use crate::settings_rows as rows;
use egui::RichText;

/// The categories KhitKrub has settings for; Formulas only while a workbook is open.
const PANES: [&str; 7] = ["general", "display", "formulas", "save", "language", "accessibility", "advanced"];

/// File › Options in the shared KrubOffice layout (`krub_icons::options`) with KhianKrub's
/// settings rows (OPTS.1, owner 2026-12-07): a search box over the categories on the left, and
/// the chosen category's settings on the right, each one row (its name and a one-line description
/// on the left, its control on the right) in rounded cards under gold-barred headings.
///
/// Each category is one function below, so a new setting goes into its category's function.
/// Every change runs its command through `run_or_alert`.
pub(super) fn options(app: &mut SheetApp, ui: &mut Ui, pane: &mut String) {
    let lang = app.ui.language;
    let t = crate::theme::Tokens::get(ui.ctx());
    let style = krub_icons::options::Style {
        text: t.text,
        icon: t.text,
        selected: t.selected,
        hover: t.hover,
        border: t.separator,
        regular: crate::theme::ui_font(14.0),
        semibold: crate::theme::ui_bold(14.0),
        announce: |resp, active, label| resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, label)),
    };
    let shown = shown_panes(app);
    let search_id = egui::Id::unique("options_search");
    let mut search: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
    krub_icons::options::page_with_search(
        ui,
        &style,
        &shown,
        |name| category_name(lang, name).to_string(),
        pane,
        &mut search,
        lang.tr("Search settings"),
        |ui, id, query| {
            if id == "search" {
                search_results(app, ui, lang, query);
                return;
            }
            ui.label(RichText::new(category_name(lang, krub_icons::options::name(id))).font(crate::theme::ui_bold(20.0)).color(t.text));
            ui.add_space(2.0);
            pane_body(app, ui, lang, id);
            ui.add_space(24.0);
        },
    );
    ui.data_mut(|d| d.insert_temp(search_id, search));
}

fn shown_panes(app: &SheetApp) -> Vec<&'static str> {
    let has_workbook = app.session.active().is_some();
    PANES.into_iter().filter(|id| *id != "formulas" || has_workbook).collect()
}

fn pane_body(app: &mut SheetApp, ui: &mut Ui, lang: Language, id: &str) {
    match id {
        "display" => display(app, ui, lang),
        "formulas" => formulas(app, ui, lang),
        "save" => save(app, ui, lang),
        "language" => language(app, ui, lang),
        "accessibility" => accessibility(app, ui, lang),
        "advanced" => advanced(app, ui, lang),
        _ => general(app, ui, lang),
    }
}

/// The settings of every category that match `query`, under "Category › Group" headings.
fn search_results(app: &mut SheetApp, ui: &mut Ui, lang: Language, query: &str) {
    let t = crate::theme::Tokens::get(ui.ctx());
    let title = lang.tr("Search results for “{query}”").replace("{query}", query.trim());
    ui.label(RichText::new(title).font(crate::theme::ui_bold(20.0)).color(t.text));
    ui.add_space(2.0);
    rows::reset_search();
    for id in shown_panes(app) {
        rows::set_search(Some((query, category_name(lang, krub_icons::options::name(id)))));
        pane_body(app, ui, lang, id);
    }
    let hits = rows::search_hits();
    rows::reset_search();
    if hits == 0 {
        ui.add_space(12.0);
        ui.label(RichText::new(lang.tr("No settings match. Try another word.")).color(t.text_dim));
    }
    ui.add_space(24.0);
}

/// A category's name in the interface language.
fn category_name(lang: Language, english: &str) -> &str {
    lang.tr(match english {
        "Display" => "Options|Display",
        "Formulas" => "Options|Formulas",
        "Save" => "Options|Save",
        "Language" => "Options|Language",
        "Advanced" => "Options|Advanced",
        "Proofing" => "Options|Proofing",
        "Accessibility" => "Options|Accessibility",
        _ => "Options|General",
    })
}

/// General: the font and paper new workbooks start in.
fn general(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    rows::group(ui, app, lang.tr("New workbooks"), None, |r, app| {
        r.row(
            app,
            lang.tr("Default font"),
            lang.tr("Applies to new workbooks. Open workbooks and files keep their own fonts. A computer without this font shows a similar one."),
            |ui, app| new_workbook_font(app, ui, lang),
        );
        r.row(
            app,
            lang.tr("Default paper size"),
            lang.tr("For new workbooks, added sheets and opened CSV files. Files with their own page setup keep it."),
            |ui, app| new_sheet_paper(app, ui, lang),
        );
    });
}

/// The paper new sheets start on (`options.defaultPaper`), from the sizes Page Setup offers.
/// Right to left: Reset (only when it isn't A4), then the list.
fn new_sheet_paper(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    let paper = app.session.prefs.new_sheet_paper();
    let default = gridcraft_engine::DEFAULT_PAPER;
    if paper != default && ui.button(lang.tr("Reset")).on_hover_text(lang.tr("Back to A4")).clicked() {
        app.run_or_alert("options.defaultPaper", json!({"paper": default}));
    }
    let shown = if paper.starts_with("Custom") { paper.clone() } else { lang.tr(&paper).to_string() };
    craft_ui::ComboBox::from_id_salt("backstage_default_paper")
        .width(220.0)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for name in crate::dialogs::PAPERS {
                if ui.selectable_label(name == paper, lang.tr(name)).clicked() {
                    app.run_or_alert("options.defaultPaper", json!({"paper": name}));
                }
            }
        })
        .response
        .labelled_by(rows::row_name());
}

/// The sizes the default font size box offers, as the Font Size box on the Home tab.
const DEFAULT_FONT_SIZES: [f32; 16] = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];

/// The font and size new workbooks start in (`options.defaultFont`), as Excel's General options.
/// Right to left: the size, then the font.
fn new_workbook_font(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    let (font, size) = app.session.prefs.new_workbook_font();
    let shown = |v: f32| if v.fract() == 0.0 { format!("{}", v as i32) } else { format!("{v}") };
    craft_ui::ComboBox::from_id_salt("backstage_default_font_size")
        .width(70.0)
        .selected_text(shown(size))
        .show_ui(ui, |ui| {
            for v in DEFAULT_FONT_SIZES {
                if ui.selectable_label(v == size, shown(v)).clicked() {
                    app.run_or_alert("options.defaultFont", json!({"size": v}));
                }
            }
        })
        .response
        .on_hover_text(lang.tr("Font size"));
    // Narrower in a narrow window, so the two lists stay inside the card.
    let width = if ui.ctx().content_rect().width() < 1000.0 { 150.0 } else { 220.0 };
    craft_ui::ComboBox::from_id_salt("backstage_default_font")
        .width(width)
        .selected_text(font.as_str())
        .show_ui(ui, |ui| {
            for family in crate::fonts::families() {
                if ui.selectable_label(family.eq_ignore_ascii_case(&font), family.as_str()).clicked() {
                    app.run_or_alert("options.defaultFont", json!({"name": family}));
                }
            }
        })
        .response
        .labelled_by(rows::row_name());
}

/// Display: how KhitKrub looks, its ribbon, the worksheet, and this workbook's scroll bars and
/// sheet tabs.
fn display(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    rows::group(ui, app, lang.tr("Appearance"), None, |r, app| {
        r.row(app, lang.tr("Interface theme"), "", |ui, app| {
            let mode = app.ui.theme_mode();
            let current = match mode {
                "system" => "System",
                "dark" => "Dark",
                _ => "Light",
            };
            craft_ui::ComboBox::from_id_salt("backstage_theme")
                .width(220.0)
                .selected_text(lang.tr(current))
                .show_ui(ui, |ui| {
                    for (value, label) in [("system", "System"), ("light", "Light"), ("dark", "Dark")] {
                        if ui.selectable_label(mode == value, lang.tr(label)).clicked() {
                            app.run_or_alert("view.theme", json!({"mode": value}));
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        });
        r.row(
            app,
            lang.tr("Interface size"),
            lang.tr("Makes the ribbon, menus and dialogs larger or smaller. Auto follows your system's display scaling. Sheet zoom is separate."),
            |ui, app| {
                // Interface size (issue #230): in the View tab until 2026-12-06 (owner: "We don't
                // need this on the ribbon").
                let current = app.ui.interface_scale;
                let text = |v: u16| if v == 100 { lang.tr("Auto").to_string() } else { format!("{v}%") };
                // SIZEGUARD.1: a size too large for this screen is greyed out, and a new size is
                // on trial until the user keeps it (`SheetApp::size_trial_box`).
                let native = ui.ctx().native_pixels_per_point().unwrap_or(1.0);
                let monitor = app.screen.pixels();
                craft_ui::ComboBox::from_id_salt("backstage_interface_size")
                    .width(220.0)
                    .selected_text(text(current))
                    .show_ui(ui, |ui| {
                        for v in [100, 75, 90, 110, 125, 150, 175, 200] {
                            let fits = krub_icons::ui_size::fits(f32::from(v) / 100.0, native, monitor);
                            let item = ui.add_enabled_ui(fits, |ui| ui.selectable_label(v == current, text(v))).inner;
                            let item = item.on_disabled_hover_text(lang.tr("Too large for this screen"));
                            if item.clicked() {
                                app.run_or_alert("view.interfaceScale", json!({"percent": v, "confirm": true}));
                            }
                        }
                    })
                    .response
                    .labelled_by(rows::row_name());
            },
        );
        r.row(
            app,
            lang.tr("Mouse pointer"),
            lang.tr("Changes only the arrow. The pointers for typing text, links and resizing stay the system's."),
            |ui, app| pointer_combo(app, ui, lang),
        );
        if app.services.load_system_ui_fonts.is_some() {
            r.row(
                app,
                lang.tr("Use system interface fonts"),
                lang.tr("Your browser may ask for access to local fonts. Font files stay on this computer."),
                |ui, app| {
                    if ui.button(lang.tr("Load fonts")).clicked()
                        && let Some(load) = &app.services.load_system_ui_fonts
                    {
                        load();
                    }
                },
            );
        } else if cfg!(target_arch = "wasm32") {
            r.info(app, lang.tr("Interface fonts"), lang.tr("This browser cannot load system interface fonts. Bundled interface fonts are used."));
        }
    });
    rows::group(ui, app, lang.tr("Ribbon"), None, |r, app| {
        r.switch(app, lang.tr("Show numbers on ribbon tabs"), "", app.ui.show_ribbon_tab_numbers, |app, v| app.ui.show_ribbon_tab_numbers = v);
        r.switch(
            app,
            lang.tr("Center the ribbon tabs"),
            lang.tr("Off: they start at the left, as in Excel."),
            app.ui.ribbon_tabs_centered,
            |app, v| app.ui.ribbon_tabs_centered = v,
        );
        r.switch(app, lang.tr("Show the Draw tab"), "", app.ui.show_draw_tab, |app, v| app.ui.show_draw_tab = v);
        r.switch(app, lang.tr("Show the Automate tab"), "", app.ui.show_automate_tab, |app, v| app.ui.show_automate_tab = v);
    });
    rows::group(ui, app, lang.tr("Worksheet"), None, |r, app| {
        r.switch(app, lang.tr("Show formula bar"), "", app.session.prefs.formula_bar, |app, v| {
            app.run_or_alert("view.formulaBar", json!({"on": v}));
        });
        r.switch(app, lang.tr("Highlight the active cell's row"), "", app.ui.highlight_active_row, |app, v| {
            app.run_or_alert("options.highlightActiveRow", json!({"on": v}));
        });
        r.switch(
            app,
            lang.tr("Show page breaks"),
            lang.tr("After page setup, Print Preview or printing, Normal view shows where each page ends"),
            app.ui.show_page_breaks,
            |app, v| app.ui.show_page_breaks = v,
        );
    });
    // Excel's Advanced › Display options for this workbook: saved with the workbook (#3101).
    let Some((view, name)) = app.session.active().map(|d| (d.wb.view, workbook_name(&d.display_title()))) else { return };
    rows::group(ui, app, lang.tr("This workbook"), Some(&name), |r, app| {
        for (on, label, id) in [
            (view.show_horizontal_scroll, "Show horizontal scroll bar", "view.showHorizontalScrollBar"),
            (view.show_vertical_scroll, "Show vertical scroll bar", "view.showVerticalScrollBar"),
            (view.show_sheet_tabs, "Show sheet tabs", "view.showSheetTabs"),
        ] {
            r.switch(app, lang.tr(label), "", on, |app, v| {
                app.run_or_alert(id, json!({"on": v}));
            });
        }
    });
}

/// A workbook's name without its extension, for the badge after "This workbook".
fn workbook_name(title: &str) -> String {
    std::path::Path::new(title).file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or(title).to_string()
}

/// The mouse pointer's arrow, each choice shown beside its name. Right to left: the list, then
/// the chosen arrow.
fn pointer_combo(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    use crate::pointer::Pointer;
    let current = app.ui.pointer;
    let width = crate::pointer::picker_width(ui, 20.0, Pointer::ALL.map(|p| lang.tr(p.label())));
    craft_ui::ComboBox::from_id_salt("backstage_pointer")
        .width(width)
        .selected_text(lang.tr(current.label()))
        .show_ui(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for p in Pointer::ALL {
                let row = ui.horizontal(|ui| {
                    p.preview(ui, 20.0);
                    ui.selectable_label(current == p, lang.tr(p.label()))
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

/// Formulas: the active workbook's calculation settings, saved with it.
fn formulas(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    use gridcraft_engine::model::CalcMode;
    let Some((calc, name)) = app.session.active().map(|d| (d.wb.calc.clone(), workbook_name(&d.display_title()))) else { return };
    rows::group(ui, app, lang.tr("Workbook calculation"), Some(&name), |r, app| {
        r.row(app, lang.tr("Calculation"), lang.tr("Calculation settings are saved with the workbook."), |ui, app| {
            const MODES: [(CalcMode, &str, &str); 3] = [
                (CalcMode::Automatic, "automatic", "Automatic"),
                (CalcMode::AutomaticExceptTables, "automaticExceptTables", "Automatic Except for Data Tables"),
                (CalcMode::Manual, "manual", "Manual"),
            ];
            let shown = MODES.iter().find(|(m, _, _)| *m == calc.mode).map_or("", |(_, _, l)| lang.tr(l));
            craft_ui::ComboBox::from_id_salt("backstage_calc_mode")
                .width(260.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (mode, id, label) in MODES {
                        if ui.selectable_label(calc.mode == mode, lang.tr(label)).clicked() && calc.mode != mode {
                            app.run_or_alert("formulas.calculationOptions", json!({"mode": id}));
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        });
        // Maximum Iterations and Maximum Change apply only while iteration is on, as in Excel.
        // Switching iteration off greys the fields in the same frame, so an entry left in one is
        // dropped rather than committed.
        let live = std::cell::Cell::new(calc.iterative);
        let iterative = calc.iterative;
        let title = lang.tr("Enable iterative calculation");
        let desc = lang.tr("For formulas that refer to their own cell. Calculation repeats until the change is small enough.");
        r.row_named(app, title, desc, false, |ui, app| {
            let mut v = iterative;
            if rows::switch(ui, &mut v, title).changed() {
                live.set(v);
                app.run_or_alert("formulas.calculationOptions", json!({"iterative": v}));
            }
        });
        // Shown under it all the time, greyed out while iteration is off, as in Excel.
        r.indented(|r| iteration_rows(r, app, lang, &calc, live.get()));
        // TODO: add "Set precision as displayed" here once `formulas.calculationOptions` takes
        // `precisionAsDisplayed` (PR #1366); the model already stores it.
    });
}

/// Maximum Iterations and Maximum Change, live only while iterative calculation is on.
fn iteration_rows(r: &mut rows::Rows, app: &mut SheetApp, lang: Language, calc: &gridcraft_engine::model::CalcSettings, iterative: bool) {
    r.row(app, lang.tr("Maximum Iterations:").trim_end_matches([':', '：']), lang.tr("A whole number from 1 to 32767."), |ui, app| {
        ui.add_enabled_ui(iterative, |ui| {
            let id = egui::Id::unique("backstage_max_iterations");
            // Text left in the field when iteration is switched off (it loses focus) is dropped.
            let committed = crate::widgets::committed_text_labelled(ui, id, &calc.max_iterations.to_string(), Some(80.0), Some(rows::row_name()));
            if let Some(text) = committed.filter(|_| iterative) {
                match parse_max_iterations(&text) {
                    Some(n) if n != calc.max_iterations => {
                        app.run_or_alert("formulas.calculationOptions", json!({"maxIterations": n}));
                    }
                    Some(_) => {}
                    None => refuse(app, ui, "Maximum Iterations must be a whole number from 1 to 32767."),
                }
            }
        });
    });
    r.row(
        app,
        lang.tr("Maximum Change:").trim_end_matches([':', '：']),
        lang.tr("Calculation stops when no value changes by more than this."),
        |ui, app| {
            ui.add_enabled_ui(iterative, |ui| {
                let id = egui::Id::unique("backstage_max_change");
                let committed = crate::widgets::committed_text_labelled(ui, id, &calc.max_change.to_string(), Some(80.0), Some(rows::row_name()));
                if let Some(text) = committed.filter(|_| iterative) {
                    match parse_max_change(&text, lang.formula_locale()) {
                        Some(d) if d != calc.max_change => {
                            app.run_or_alert("formulas.calculationOptions", json!({"maxChange": d}));
                        }
                        Some(_) => {}
                        None => refuse(app, ui, "Maximum Change must be a number of 0 or more."),
                    }
                }
            });
        },
    );
}

/// Save: AutoSave, and where new workbooks are saved.
fn save(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    rows::group(ui, app, lang.tr("Saving"), None, |r, app| {
        r.switch(app, lang.tr("Save .xlsx workbooks automatically after every change"), "", app.ui.autosave, |app, v| {
            if v != app.ui.autosave {
                app.toggle_autosave();
            }
        });
        // Desktop only: the browser saves by downloading.
        if app.services.pick_save.is_some() {
            save_folder(r, app, lang);
        }
    });
}

/// Where a new workbook's save dialog opens (SAVEDIR.2): the folder last used, or one chosen here.
/// A workbook saved before always opens in its own folder.
fn save_folder(r: &mut rows::Rows, app: &mut SheetApp, lang: Language) {
    let saved = app.ui.save_folder.clone();
    let id = egui::Id::unique("options_save_folder");
    // Whether "always this folder" is picked though no folder is set yet.
    let picked_always = r.ctx().is_some_and(|c| c.data(|d| d.get_temp::<bool>(id)).unwrap_or(false));
    let always = saved.is_some() || picked_always;
    r.row(
        app,
        lang.tr("Where to save new files"),
        lang.tr("A file you have saved before opens the save window in its own folder, with its name."),
        |ui, app| {
            const CHOICES: [(bool, &str); 2] = [(false, "The folder last used"), (true, "Always this folder")];
            craft_ui::ComboBox::from_id_salt("options_save_folder_choice")
                .selected_text(lang.tr(CHOICES[usize::from(always)].1))
                .width(200.0)
                .show_ui(ui, |ui| {
                    for (value, label) in CHOICES {
                        if ui.selectable_label(always == value, lang.tr(label)).clicked() {
                            ui.data_mut(|d| d.insert_temp(id, value));
                            if !value && saved.is_some() {
                                app.run_or_alert("options.saveFolder", json!({"folder": "auto"}));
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
            let shown = saved.clone().unwrap_or_else(|| lang.tr("No folder chosen yet").to_string());
            r.row(app, &shown, "", |ui, app| {
                if ui.button(lang.tr("Choose Folder…")).clicked()
                    && let Some(f) = app.services.pick_folder.as_ref().and_then(|pick| pick())
                {
                    app.run_or_alert("options.saveFolder", json!({"folder": f}));
                }
            });
        });
    }
}

/// Language: the interface language.
fn language(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    rows::group(ui, app, lang.tr("Options|Language"), None, |r, app| {
        r.row(app, lang.tr("Interface language"), lang.tr("Menus and commands change; your workbooks don't."), |ui, app| {
            craft_ui::ComboBox::from_id_salt("backstage_language")
                .width(220.0)
                .selected_text(lang.name())
                .show_ui(ui, |ui| {
                    for l in crate::i18n::Language::for_picker() {
                        if ui.selectable_label(l == lang, l.name()).clicked() {
                            app.run_or_alert("app.language.set", json!({"language": l.code()}));
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        });
    });
}

/// Accessibility: motion (as KhianKrub's).
fn accessibility(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    rows::group(ui, app, lang.tr("Motion"), None, |r, app| {
        r.switch(
            app,
            lang.tr("Animations"),
            lang.tr("Glide the selection outline to the cell you move to instead of jumping there"),
            app.ui.animations,
            |app, v| {
                app.run_or_alert("view.animations", json!({"on": v}));
            },
        );
    });
}

/// Advanced: editing.
fn advanced(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    rows::group(ui, app, lang.tr("Options|Editing"), None, |r, app| {
        r.switch(app, lang.tr("Enable AutoComplete for cell values"), "", app.ui.autocomplete, |app, v| {
            app.run_or_alert("options.autoComplete", json!({"on": v}));
        });
    });
}

/// Refuses a typed setting with a message, leaving the workbook as it was. The Enter that
/// committed the field is consumed so it doesn't also dismiss the message box in this frame.
fn refuse(app: &mut SheetApp, ui: &mut Ui, text: &str) {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    app.message = Some(("KhitKrub".into(), app.ui.language.tr(text).into()));
}

/// Maximum Iterations as typed: a whole number from 1 to 32767, or `None` (Excel refuses others).
fn parse_max_iterations(text: &str) -> Option<u32> {
    let n = text.trim().parse::<u32>().ok()?;
    (1..=gridcraft_engine::model::CalcSettings::MAX_ITERATIONS).contains(&n).then_some(n)
}

/// Maximum Change as typed: a finite number of 0 or more, or `None`. The interface's decimal
/// separator is accepted as well as a dot.
fn parse_max_change(text: &str, locale: gridcraft_engine::formula::FormulaLocale) -> Option<f64> {
    let d = text.trim().replace(locale.decimal_separator(), ".").parse::<f64>().ok()?;
    (d.is_finite() && d >= 0.0).then_some(d)
}

/// The platform the app was built for, e.g. "macOS (aarch64)"; the web build reports "Web".
pub(super) fn platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        "freebsd" => "FreeBSD",
        "openbsd" => "OpenBSD",
        "netbsd" => "NetBSD",
        _ if cfg!(target_arch = "wasm32") => return "Web".into(),
        other => other,
    };
    format!("{os} ({})", std::env::consts::ARCH)
}
