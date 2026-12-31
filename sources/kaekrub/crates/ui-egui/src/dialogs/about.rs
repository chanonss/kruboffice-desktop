//! Help ▸ About: the About dialog every KrubOffice app shares (owner, 2026-11-18), ported from KhianKrub's
//! `krub-icons/src/about.rs`: a centred 640-point dialog on the glass every dialog lies on, with its title and ✕, the ก logo, the name, version and one
//! line on what KaeKrub is, a segmented control with About, Contributors, AI models and Licences, and one Close
//! button in KaeKrub's cinnabar. Licences lists every material KaeKrub ships ([`materials`]).
//!
//! No ArtCraft community links or marks: those identify PdfCraft itself, not forks (upstream's brand licence).

mod materials;

use craft::behavior::IconId;
use craft::ui::contract::Show as _;
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::{Icon, PictureSize};
use craft::ui::patterns::form_dialogs::{Credits, NameMode};
use craft::ui::primitives::IconSpec;
use craft::ui::style::StyleColor;
use egui::{Color32, FontId, RichText, Sense, Stroke, Ui, pos2, vec2};
use krub_icons::dialog_window;
use krub_icons::file_windows::Look;

use crate::PdfCraftApp;

/// KaeKrub's own version, shown in About. PdfCraft's (`pdfcraft_engine::build_info`) stays the engine's: the update
/// check and the file metadata read it.
pub(crate) const VERSION: &str = "0.1.1";
/// The short commit this build was made from (`build.rs`), when known.
const BUILD: Option<&str> = option_env!("KAEKRUB_BUILD");

/// The dialog's width, wide enough for the contributor table.
const WIDTH: f32 = 640.0;
/// KaeKrub's cinnabar, the Close button's colour.
const CINNABAR: Color32 = Color32::from_rgb(0xc0, 0x32, 0x1f);
/// The segmented control's height.
const SEGMENTED_H: f32 = 48.0;
/// The tab body's height, the same on every tab so the dialog does not jump.
const BODY_H: f32 = 340.0;

const SITE_URL: &str = "https://kruboffice.app/";
const SOURCE_URL: &str = "https://github.com/chanonss/kruboffice-desktop";
const UPSTREAM_URL: &str = "https://github.com/storytold/pdfcraft";
const REPORT_URL: &str = "https://github.com/chanonss/kruboffice-desktop/issues";

/// The tabs, in the segmented control's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AboutTab {
    #[default]
    About,
    Contributors,
    Models,
    Licences,
}

impl AboutTab {
    const ALL: [AboutTab; 4] = [AboutTab::About, AboutTab::Contributors, AboutTab::Models, AboutTab::Licences];

    fn icon(self) -> &'static str {
        match self {
            AboutTab::About => "tb-info-circle",
            AboutTab::Contributors => "tb-user",
            AboutTab::Models => "tb-robot",
            AboutTab::Licences => "tb-file-text",
        }
    }

    fn name(self) -> &'static str {
        match self {
            AboutTab::About => "About",
            AboutTab::Contributors => "Contributors",
            AboutTab::Models => "AI models",
            AboutTab::Licences => "Licences",
        }
    }
}

/// How the contributor table is sorted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    Name,
    Commits,
    Lines,
}

/// The About dialog on the dialog host. A link the user activates waits in `link` for [`PdfCraftApp::about_pass`].
pub(crate) struct AboutDialog {
    tab: AboutTab,
    credits: Credits,
    sort: Sort,
    descending: bool,
    /// The glass it lies on, and how see-through that is.
    glass: (krub_glass::Glass, f32),
    link: Option<String>,
    /// Escape was pressed: the app's keys take it before the dialog can.
    escape: bool,
}

impl AboutDialog {
    fn new(tab: AboutTab, glass: (krub_glass::Glass, f32)) -> Self {
        AboutDialog { tab, credits: crate::credits_data::credits(), sort: Sort::Commits, descending: true, glass, link: None, escape: false }
    }
}

/// Fills `{key}` placeholders in a translated string.
fn fill(s: &str, pairs: &[(&str, &str)]) -> String {
    pairs.iter().fold(s.to_string(), |acc, (k, v)| acc.replace(&format!("{{{k}}}"), v))
}

/// The version with the build: "0.1.0 (7b124e1)".
fn version() -> String {
    match BUILD {
        Some(b) => format!("{VERSION} ({b})"),
        None => VERSION.to_owned(),
    }
}

/// The platform this build runs on: "Web" (translated), or the system and processor.
fn platform() -> String {
    if cfg!(target_arch = "wasm32") {
        return tl!("Web").to_string();
    }
    let os = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    format!("{os} ({})", std::env::consts::ARCH)
}

/// A count with thousands separators: 12345 → "12,345".
fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A Tabler icon of `name` in `color`, drawn in `rect`.
fn icon(ui: &mut Ui, rect: egui::Rect, name: &'static str, color: Color32) {
    let spec = IconSpec::svg(IconId::new(name)).color(StyleColor(color));
    // A child of its own, so drawing it leaves the parent's cursor where it was.
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    Icon::new(spec).show(&mut child);
}

impl StackDialog for AboutDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        dialog_id("help.about")
    }

    fn key(&self) -> Option<&str> {
        Some("help.about")
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<()>> {
        let look = Look { glass: self.glass.0.clone(), opacity: self.glass.1, animate: false, top: 0.0, title: crate::chrome::file::semibold(17.0) };
        let title = fill(tl!("About {app}"), &[("app", tl!("KaeKrub"))]);
        let head = dialog_window::Head { title: &title, close: tl!("Close window") };
        let modal = dialog_window::modal(ui.ctx(), egui::Id::unique("kaekrub_about"), &look, &head, |ui| {
            krub_icons::dialog::rim_card(ui, |ui| {
                ui.set_width(WIDTH);
                header(ui);
                ui.add_space(8.0);
                segmented(ui, &mut self.tab);
                egui::ScrollArea::vertical().id_salt(("kaekrub_about_body", self.tab as u8)).max_height(BODY_H).auto_shrink([false, false]).show(
                    ui,
                    |ui| {
                        ui.set_min_height(BODY_H - 8.0);
                        match self.tab {
                            AboutTab::About => self.about(ui),
                            AboutTab::Contributors => self.contributors(ui),
                            AboutTab::Models => self.models(ui),
                            AboutTab::Licences => licences(ui),
                        }
                    },
                );
                ui.add_space(8.0);
                footer(ui)
            })
        });
        (modal.inner || modal.closed || modal.outside || self.escape).then_some(DialogResult::Ok(()))
    }
}

/// The logo, the name, the version and the one-line description.
fn header(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        let mut logo = ui.new_child(egui::UiBuilder::new().max_rect(r));
        crate::brand::mark(&mut logo, tl!("KaeKrub"), PictureSize::Fill);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(format!("{} · KaeKrub", tl!("KaeKrub"))).font(FontId::proportional(20.0)).strong());
            ui.label(RichText::new(fill(tl!("Version {version}"), &[("version", &version())])).weak());
            ui.label(RichText::new(tl!("A free, open-source PDF editor that puts Thai first")).weak());
        });
    });
}

/// The segmented control: icon over label, the open tab tinted in the accent. Each slot is a button named by its
/// label for assistive technology.
fn segmented(ui: &mut Ui, tab: &mut AboutTab) {
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, SEGMENTED_H), Sense::hover());
    let visuals = ui.visuals().clone();
    let border = visuals.widgets.noninteractive.bg_stroke.color;
    let text = visuals.text_color();
    let ink = if visuals.dark_mode { Color32::from_rgb(0xf2, 0x8b, 0x7a) } else { Color32::from_rgb(0xb3, 0x26, 0x1b) };
    let n = AboutTab::ALL.len();
    let slot_w = rect.width() / n as f32;
    for (i, t) in AboutTab::ALL.into_iter().enumerate() {
        let r = egui::Rect::from_min_size(pos2(rect.left() + slot_w * i as f32, rect.top()), vec2(slot_w, rect.height()));
        let label = tl!(t.name()).to_string();
        let resp = ui.interact(r, ui.scope_id().with(("kaekrub_about_tab", i)), Sense::click());
        let on = *tab == t;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &label));
        if on {
            ui.painter().rect_filled(r.shrink(1.0), 5.0, CINNABAR.gamma_multiply(if visuals.dark_mode { 0.28 } else { 0.14 }));
        } else if resp.hovered() {
            ui.painter().rect_filled(r.shrink(1.0), 5.0, text.gamma_multiply(0.06));
        }
        let color = if on { ink } else { visuals.weak_text_color() };
        icon(ui, egui::Rect::from_center_size(pos2(r.center().x, r.top() + 15.0), vec2(18.0, 18.0)), t.icon(), color);
        let galley = ui.painter().layout_no_wrap(label, FontId::proportional(12.0), if on { ink } else { text });
        let at = pos2(r.center().x - galley.size().x / 2.0, r.bottom() - 6.0 - galley.size().y);
        ui.painter().galley(at, galley, text);
        if i > 0 {
            ui.painter().line_segment([pos2(r.left(), r.top() + 6.0), pos2(r.left(), r.bottom() - 6.0)], Stroke::new(1.0, border));
        }
        if resp.clicked() {
            *tab = t;
        }
    }
    ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    ui.add_space(8.0);
}

/// A label and value row.
fn row(ui: &mut Ui, label: &str, value: &str) {
    ui.label(RichText::new(label).weak());
    ui.label(value);
    ui.end_row();
}

impl AboutDialog {
    fn about(&mut self, ui: &mut Ui) {
        egui::Grid::new("kaekrub_about_rows").num_columns(2).min_col_width(130.0).spacing(vec2(12.0, 6.0)).show(ui, |ui| {
            row(ui, tl!("Version"), &version());
            row(ui, tl!("Platform"), &platform());
            let upstream = format!("PdfCraft {}", pdfcraft_engine::build_info::VERSION);
            row(ui, tl!("Based on"), &fill(tl!("{project} by the ArtCraft team"), &[("project", &upstream)]));
            row(ui, tl!("Adapted by"), "Chanon Sarasuk");
            row(ui, tl!("Licence"), tl!("MIT or Apache-2.0"));
        });
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let links = [
                ("kruboffice.app".to_owned(), SITE_URL),
                (tl!("KrubOffice on GitHub").to_string(), SOURCE_URL),
                (fill(tl!("Original project {project}"), &[("project", "PdfCraft")]), UPSTREAM_URL),
                (tl!("Report a problem").to_string(), REPORT_URL),
            ];
            for (label, url) in links {
                if ui.link(label).on_hover_text(url).clicked() {
                    self.link = Some(url.to_owned());
                }
            }
        });
    }

    fn contributors(&mut self, ui: &mut Ui) {
        egui::Grid::new("kaekrub_about_credits").num_columns(2).min_col_width(130.0).spacing(vec2(12.0, 6.0)).show(ui, |ui| {
            row(ui, tl!("Adapted for Thai"), "Chanon Sarasuk");
            row(ui, tl!("Original project"), &fill(tl!("The ArtCraft team and the {project} contributors"), &[("project", "PdfCraft")]));
        });
        ui.add_space(8.0);
        let list = &self.credits.contributors;
        let mut order: Vec<usize> = (0..list.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&list[a], &list[b]);
            let by = match self.sort {
                Sort::Name => a.name(NameMode::DisplayName).to_lowercase().cmp(&b.name(NameMode::DisplayName).to_lowercase()),
                Sort::Commits => a.commits.cmp(&b.commits),
                Sort::Lines => a.lines_added.cmp(&b.lines_added),
            };
            if self.descending { by.reverse() } else { by }
        });
        let width = ui.available_width();
        egui::Grid::new("kaekrub_about_contributors").num_columns(3).striped(true).min_col_width(80.0).spacing(vec2(12.0, 4.0)).show(ui, |ui| {
            for (sort, head) in [(Sort::Name, tl!("Contributor")), (Sort::Commits, tl!("Commits")), (Sort::Lines, tl!("Lines added"))] {
                let arrow = if self.sort == sort { if self.descending { " ▾" } else { " ▴" } } else { "" };
                let head = RichText::new(format!("{head}{arrow}")).weak();
                let resp = if sort == Sort::Name {
                    // The name column takes the room the two counts leave, its heading at the start edge.
                    ui.allocate_ui_with_layout(vec2(width - 240.0, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(width - 240.0);
                        ui.add(egui::Button::new(head).frame(false))
                    })
                    .inner
                } else {
                    ui.add(egui::Button::new(head).frame(false))
                };
                if resp.clicked() {
                    if self.sort == sort {
                        self.descending = !self.descending;
                    } else {
                        self.sort = sort;
                        self.descending = sort != Sort::Name;
                    }
                }
            }
            ui.end_row();
            for at in order {
                let c = &list[at];
                let name = c.name(NameMode::DisplayName).into_owned();
                match c.profile.as_deref() {
                    Some(url) => {
                        if ui.link(name).on_hover_text(url).clicked() {
                            self.link = Some(url.to_owned());
                        }
                    }
                    None => {
                        ui.label(name);
                    }
                }
                ui.label(count(c.commits));
                ui.label(count(c.lines_added));
                ui.end_row();
            }
        });
    }

    fn models(&mut self, ui: &mut Ui) {
        let models = &self.credits.models;
        if models.is_empty() {
            ui.label(RichText::new(tl!("No AI models are credited.")).weak());
            return;
        }
        let total = self.credits.share_total().max(1);
        egui::Grid::new("kaekrub_about_models").num_columns(6).striped(true).min_col_width(64.0).spacing(vec2(12.0, 4.0)).show(ui, |ui| {
            for head in [tl!("Company"), tl!("Model"), tl!("Version"), tl!("Commits"), tl!("Share"), tl!("Lines added")] {
                ui.label(RichText::new(head).weak());
            }
            ui.end_row();
            for m in models.iter() {
                ui.label(m.company.as_ref());
                ui.label(m.model.as_ref());
                ui.label(m.version.as_ref());
                ui.label(count(m.commits));
                ui.label(format!("{:.1}%", m.commits as f64 * 100.0 / total as f64));
                ui.label(count(m.lines_added));
                ui.end_row();
            }
        });
    }
}

/// A section heading that folds its rows: the title and its count.
fn section(ui: &mut Ui, id: &str, title: &str, n: usize, open: bool, body: impl FnOnce(&mut Ui)) {
    let head = RichText::new(format!("{title}  ({n})")).strong();
    egui::CollapsingHeader::new(head).id_salt(("kaekrub_about_section", id)).default_open(open).show_unindented(ui, |ui| {
        ui.separator();
        body(ui);
    });
}

/// The rows of one group: name, who and what for, licence.
fn items(ui: &mut Ui, items: &[materials::Item], counts: &[usize]) {
    for (at, it) in items.iter().enumerate() {
        let used = match counts.get(at) {
            Some(n) if !it.used_for.is_empty() => fill(tl!(it.used_for), &[("n", &n.to_string())]),
            _ if it.used_for.is_empty() => String::new(),
            _ => tl!(it.used_for).to_string(),
        };
        let who = [tl!(it.author).to_string(), used].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        listed(ui, tl!(it.name), &who, RichText::new(tl!(it.licence)).weak());
    }
}

/// One listed row in three columns as the draft sets them: name, who and what for (wrapping), licence.
fn listed(ui: &mut Ui, name: &str, who: &str, licence: RichText) {
    let width = ui.available_width();
    let (first, last) = (170.0, 150.0);
    let middle = (width - first - last - 16.0).max(80.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (w, text) in [(first, RichText::new(name)), (middle, RichText::new(who)), (last, licence)] {
            ui.allocate_ui_with_layout(vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(w);
                ui.add(egui::Label::new(text).wrap());
            });
        }
    });
}

fn licences(ui: &mut Ui) {
    ui.label(RichText::new(format!("{} · {}", tl!("KaeKrub"), tl!("MIT or Apache-2.0"))).strong());
    ui.label(
        RichText::new("Copyright (c) 2026 ArtCraft Team and the PdfCraft contributors. Modifications copyright (c) 2026 Chanon Sarasuk.")
            .small()
            .weak(),
    );
    ui.add_space(6.0);
    section(ui, "fonts", tl!("Fonts"), materials::FONTS.len(), true, |ui| items(ui, materials::FONTS, &[]));
    let icons = [crate::icons_tabler::ICONS.len(), crate::icons::ICONS.len()];
    section(ui, "art", tl!("Icons and artwork"), materials::ARTWORK.len(), true, |ui| items(ui, materials::ARTWORK, &icons));
    section(ui, "data", tl!("Data and models"), materials::DATA.len(), true, |ui| items(ui, materials::DATA, &[]));
    let all = materials::third_party();
    section(ui, "libraries", tl!("Program libraries"), all.len(), true, |ui| {
        items(ui, materials::KEY_LIBRARIES, &[]);
        ui.add_space(4.0);
        let (groups, other) = materials::summary(&all);
        let mut parts: Vec<String> = groups.iter().map(|(g, n)| format!("{} {n}", tl!(g))).collect();
        if other > 0 {
            parts.push(format!("{} {other}", tl!("other")));
        }
        ui.label(RichText::new(format!("{} {}", tl!("By licence:"), parts.join(" · "))).small().weak());
        let title = fill(tl!("Show all {n}"), &[("n", &all.len().to_string())]);
        egui::CollapsingHeader::new(title).id_salt("kaekrub_about_all_crates").default_open(false).show(ui, |ui| {
            let row_h = ui.text_style_height(&egui::TextStyle::Body) + 3.0;
            egui::Grid::new("kaekrub_about_crates_head").num_columns(3).min_col_width(150.0).show(ui, |ui| {
                ui.label(RichText::new(tl!("Name")).weak());
                ui.label(RichText::new(tl!("Version")).weak());
                ui.label(RichText::new(tl!("Licence")).weak());
                ui.end_row();
            });
            egui::ScrollArea::vertical().id_salt("kaekrub_about_crates").min_scrolled_height(220.0).max_height(240.0).show_rows(
                ui,
                row_h,
                all.len(),
                |ui, range| {
                    egui::Grid::new("kaekrub_about_crates_rows").num_columns(3).min_col_width(150.0).start_row(range.start).show(ui, |ui| {
                        for c in &all[range] {
                            if c.repository.is_empty() {
                                ui.label(c.name);
                            } else {
                                ui.hyperlink_to(c.name, c.repository);
                            }
                            ui.label(c.version);
                            ui.label(RichText::new(c.licence).small());
                            ui.end_row();
                        }
                    });
                },
            );
        });
    });
    ui.add_space(4.0);
    egui::CollapsingHeader::new(RichText::new(tl!("Full licence texts")).strong()).id_salt("kaekrub_about_texts").default_open(false).show(
        ui,
        |ui| {
            for (title, text) in materials::TEXTS {
                egui::CollapsingHeader::new(*title).id_salt(("kaekrub_about_text", *title)).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt(("kaekrub_about_text_body", *title)).min_scrolled_height(180.0).max_height(200.0).show(
                        ui,
                        |ui| {
                            ui.label(RichText::new(*text).monospace().small());
                        },
                    );
                });
            }
        },
    );
    ui.add_space(8.0);
    ui.label(
        RichText::new(tl!("Fonts and the other open-source parts are listed in the NOTICE and ATTRIBUTION files that come with the program.")).weak(),
    );
}

/// The copyright line and the Close button in KaeKrub's cinnabar; `true` when Close was clicked.
fn footer(ui: &mut Ui) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new("© 2026 ArtCraft · PdfCraft · Chanon Sarasuk").small().weak());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close =
                egui::Button::new(RichText::new(tl!("Close")).color(Color32::WHITE)).fill(CINNABAR).corner_radius(14.0).min_size(vec2(84.0, 28.0));
            let resp = ui.add(close);
            // A thin ring so the button reads on a dark theme too.
            ui.painter().rect_stroke(resp.rect, 14.0, Stroke::new(1.0, CINNABAR.gamma_multiply(0.8)), egui::StrokeKind::Inside);
            resp.clicked()
        })
        .inner
    })
    .inner
}

impl PdfCraftApp {
    /// Opens the About window on `tab` (Help ▸ About, `help.about`).
    pub(crate) fn open_about(&mut self, tab: AboutTab) {
        let glass = (self.glass.clone(), self.glass_opacity);
        crate::dialogs::host::open(self, AboutDialog::new(tab, glass));
    }

    pub(crate) fn about_open(&mut self) -> bool {
        self.dialogs.get_mut::<AboutDialog>().is_some()
    }

    /// Escape closes the About window.
    pub(crate) fn escape_about(&mut self) {
        if let Some(dialog) = self.dialogs.get_mut::<AboutDialog>() {
            dialog.escape = true;
        }
    }

    /// Opens the link the user activated in the About window, the way the `help.*` link commands do.
    pub(crate) fn about_pass(&mut self, _ctx: &egui::Context) {
        let Some(url) = self.dialogs.get_mut::<AboutDialog>().and_then(|d| d.link.take()) else {
            return;
        };
        self.open_url(&url);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_links_only_to_krub_office_and_the_original_source() {
        // A fork may not suggest the ArtCraft team supports it (upstream's brand licence): no community links.
        for url in [SITE_URL, SOURCE_URL, UPSTREAM_URL, REPORT_URL] {
            assert!(url.contains("kruboffice") || url == UPSTREAM_URL, "{url}");
        }
    }

    #[test]
    fn counts_and_placeholders_read_right() {
        assert_eq!(count(1234567), "1,234,567");
        assert_eq!(count(12), "12");
        assert_eq!(fill("About {app}", &[("app", "แก้ครับ")]), "About แก้ครับ");
        assert!(version().starts_with(VERSION));
    }

    /// Every tab draws, and the open tab is what a command asked for.
    #[test]
    fn every_tab_draws() {
        let ctx = egui::Context::default();
        crate::icons::register();
        for tab in AboutTab::ALL {
            let mut dialog = AboutDialog::new(tab, (krub_glass::Glass::new(None), 0.5));
            let stack = DialogStack::default();
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                assert!(dialog.show(ui, &stack).is_none(), "{tab:?} stays open");
            });
            out.textures_delta.clear();
            assert_eq!(dialog.tab, tab);
        }
    }
}
