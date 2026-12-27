//! The bar as AppKit shows it, through muda. How the menus are kept in step (in place or built
//! again, never while one is open) follows craft-libs' `craft-window` (MIT OR Apache-2.0), which
//! KaeKrub uses; its other parts pin libraries these apps have in other versions.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::str::FromStr;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

use egui::{Key, Modifiers};
use muda::accelerator::{Accelerator, Code, Modifiers as Held};
use muda::{CheckMenuItem, Menu as Native, MenuEvent, MenuItem, PredefinedMenuItem as Standard, Submenu};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSEventType};

use crate::keys::{self, Keys};
use crate::words::{self, word};
use crate::{ABOUT, Acts, Bar, Entry, Picked, QUIT, Row, SETTINGS, UPDATES};

/// The installed menu bar.
pub struct MacMenu {
    /// The items of `shown`. muda's side of the menus must live as long as AppKit shows them.
    menu: Built,
    shown: Bar,
    /// AppKit flips the tick of a chosen row: the app's own state must be set again.
    ticks_moved: bool,
    /// Rows chosen, and whether by their shortcut.
    chosen: Receiver<(String, bool)>,
}

impl MacMenu {
    /// Makes `bar` the app's menu bar. Call it once, on the main thread, after the window system
    /// has started (eframe's app creator). `None` when AppKit refused it: the app runs without.
    pub fn install(ctx: &egui::Context, bar: Bar) -> Option<MacMenu> {
        MainThreadMarker::new()?;
        let menu = build(&bar)?;
        let (tx, chosen) = channel();
        let (tx, ctx) = (Mutex::new(tx), ctx.clone());
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            if let Ok(tx) = tx.lock() {
                let _ = tx.send((e.id.0, by_shortcut()));
            }
            // Choosing a row is not window input: nothing else wakes the app.
            ctx.request_repaint();
        }));
        Some(MacMenu { menu, shown: bar, ticks_moved: false, chosen })
    }

    /// Shows `bar`. While a menu is open the change waits for a later call: AppKit can leave a menu
    /// that changes under it stranded on the screen.
    pub fn show(&mut self, bar: Bar) {
        if !bar.window.is_empty() {
            own_window_list();
        }
        if (self.shown == bar && !self.ticks_moved) || open() {
            return;
        }
        if same_shape(&self.shown, &bar) {
            self.menu.update(&bar);
        } else if let Some(menu) = build(&bar) {
            self.menu = menu;
        }
        // A bar AppKit refused is not tried again until it changes.
        self.shown = bar;
        self.ticks_moved = false;
    }

    /// What was chosen since the last call. `keys` drops the releases of the shortcuts taken.
    pub fn picked(&mut self, keys: &mut Keys) -> Vec<Picked> {
        let mut out = Vec::new();
        while let Ok((id, pressed)) = self.chosen.try_recv() {
            self.ticks_moved = true;
            let keyed = self.menu.keyed.get(&id).copied();
            if pressed && let Some((key, ..)) = keyed {
                keys.took(key);
            }
            out.push(match keyed {
                Some((key, held, acts)) if acts == Acts::AsKey || (pressed && acts == Acts::Each) => Picked::Key(key, held),
                _ => Picked::Row(id),
            });
        }
        out
    }
}

/// Keeps AppKit's list of the open windows out of the Window menu while the app lists its own.
fn own_window_list() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    for window in NSApplication::sharedApplication(mtm).windows().iter() {
        if !window.isExcludedFromWindowsMenu() {
            window.setExcludedFromWindowsMenu(true);
        }
    }
}

/// Whether the event that chose a row is a shortcut: a key press with ⌘ or ⌃ (↩ in an open menu
/// has neither).
fn by_shortcut() -> bool {
    let event = MainThreadMarker::new().and_then(|mtm| NSApplication::sharedApplication(mtm).currentEvent());
    event.is_some_and(|e| {
        e.r#type() == NSEventType::KeyDown && e.modifierFlags().intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Control)
    })
}

/// One of the menus is open: its title is highlighted.
fn open() -> bool {
    MainThreadMarker::new().and_then(|mtm| NSApplication::sharedApplication(mtm).mainMenu()).is_some_and(|m| m.highlightedItem().is_some())
}

enum Item {
    Plain(MenuItem),
    Tick(CheckMenuItem),
}

struct Built {
    _menu: Native,
    items: HashMap<String, Item>,
    keyed: HashMap<String, (Key, Modifiers, Acts)>,
}

impl Built {
    /// Labels, ticks and greyed rows, without building the menus again.
    fn update(&self, bar: &Bar) {
        for row in bar.rows() {
            match self.items.get(&row.id) {
                Some(Item::Plain(i)) => {
                    i.set_text(label(&row.label));
                    i.set_enabled(row.enabled);
                }
                Some(Item::Tick(i)) => {
                    i.set_text(label(&row.label));
                    i.set_enabled(row.enabled);
                    i.set_checked(row.checked == Some(true));
                }
                None => {}
            }
        }
    }

    fn row(&mut self, row: &Row) -> Item {
        let parsed = row.shortcut.as_deref().and_then(keys::parse);
        if let Some((key, held)) = parsed {
            self.keyed.insert(row.id.clone(), (key, held, row.acts));
        }
        let keys = parsed.and_then(|(key, m)| accelerator(key, m));
        match row.checked {
            None => Item::Plain(MenuItem::with_id(row.id.clone(), label(&row.label), row.enabled, keys)),
            Some(on) => Item::Tick(CheckMenuItem::with_id(row.id.clone(), label(&row.label), row.enabled, on, keys)),
        }
    }

    fn fill(&mut self, menu: &Submenu, entries: &[Entry]) -> muda::Result<()> {
        for entry in entries {
            match entry {
                Entry::Line => menu.append(&Standard::separator())?,
                Entry::Sub(title, inner) => {
                    let sub = Submenu::new(label(title), !inner.is_empty());
                    self.fill(&sub, inner)?;
                    menu.append(&sub)?;
                }
                Entry::Row(row) => {
                    let item = self.row(row);
                    match &item {
                        Item::Plain(i) => menu.append(i)?,
                        Item::Tick(i) => menu.append(i)?,
                    }
                    self.items.insert(row.id.clone(), item);
                }
            }
        }
        Ok(())
    }
}

/// Builds the menus and makes them the app's. `None` on an error, or a panic, in muda or AppKit: no
/// menu is worth a crash.
fn build(bar: &Bar) -> Option<Built> {
    catch_unwind(AssertUnwindSafe(|| try_build(bar).ok())).ok().flatten()
}

fn try_build(bar: &Bar) -> muda::Result<Built> {
    let menu = Native::new();
    let mut built = Built { _menu: menu.clone(), items: HashMap::new(), keyed: HashMap::new() };
    let say = |english| Some(word(english, bar.thai));
    // Not through `Row::shortcut`, which keeps these keys for these rows.
    let own = |id, text: String, keys: Option<&str>| Entry::Row(Row { shortcut: keys.map(str::to_owned), ..Row::new(id, text).as_row() });

    let app = Submenu::new(&bar.app, true);
    let mut top = vec![own(ABOUT, words::about(&bar.app, bar.thai), None)];
    if bar.updates {
        top.push(own(UPDATES, word("Check for Updates…", bar.thai).into(), None));
    }
    top.extend([Entry::Line, own(SETTINGS, word("Settings…", bar.thai).into(), Some("Cmd+,")), Entry::Line]);
    built.fill(&app, &top)?;
    app.append(&Standard::services(say("Services")))?;
    app.append(&Standard::separator())?;
    app.append(&Standard::hide(Some(&words::hide(&bar.app, bar.thai))))?;
    app.append(&Standard::hide_others(say("Hide Others")))?;
    app.append(&Standard::show_all(say("Show All")))?;
    // Our own Quit: AppKit's ends the app without asking about unsaved work.
    built.fill(&app, &[Entry::Line, own(QUIT, words::quit(&bar.app, bar.thai), Some("Cmd+Q"))])?;
    menu.append(&app)?;

    for m in &bar.menus {
        let sub = Submenu::new(label(&m.title), true);
        built.fill(&sub, &m.entries)?;
        menu.append(&sub)?;
    }

    let window = Submenu::new(word("Window", bar.thai), true);
    window.append(&Standard::minimize(say("Minimize")))?;
    window.append(&Standard::maximize(say("Zoom")))?;
    window.append(&Standard::separator())?;
    window.append(&Standard::bring_all_to_front(say("Bring All to Front")))?;
    if !bar.window.is_empty() {
        window.append(&Standard::separator())?;
        built.fill(&window, &bar.window)?;
    }
    menu.append(&window)?;

    let help = Submenu::new(word("Help", bar.thai), true);
    built.fill(&help, &bar.help)?;
    menu.append(&help)?;

    menu.init_for_nsapp();
    // After the bar is the app's: muda looks for these menus in it. AppKit adds its list of windows
    // to the one and its search field to the other.
    // macOS also adds Fill, Center and Move & Resize to the Window menu it knows, which its window
    // shortcuts (fn ⌃ and an arrow) go through.
    window.set_as_windows_menu_for_nsapp();
    help.set_as_help_menu_for_nsapp();
    Ok(built)
}

/// Whether going from `a` to `b` only changes labels, ticks and greyed rows.
fn same_shape(a: &Bar, b: &Bar) -> bool {
    fn same(a: &[Entry], b: &[Entry]) -> bool {
        a.len() == b.len()
            && a.iter().zip(b).all(|(a, b)| match (a, b) {
                (Entry::Line, Entry::Line) => true,
                (Entry::Sub(t, x), Entry::Sub(u, y)) => t == u && same(x, y),
                (Entry::Row(x), Entry::Row(y)) => {
                    x.id == y.id && x.shortcut == y.shortcut && x.acts == y.acts && x.checked.is_some() == y.checked.is_some()
                }
                _ => false,
            })
    }
    (&a.app, a.thai, a.updates, a.menus.len()) == (&b.app, b.thai, b.updates, b.menus.len())
        && a.menus.iter().zip(&b.menus).all(|(a, b)| a.title == b.title && same(&a.entries, &b.entries))
        && same(&a.window, &b.window)
        && same(&a.help, &b.help)
}

/// `&` marks a mnemonic in muda's labels.
fn label(text: &str) -> String {
    text.replace('&', "&&")
}

fn accelerator(key: Key, m: Modifiers) -> Option<Accelerator> {
    let mut held = Held::empty();
    for (on, flag) in [(m.command, Held::META), (m.ctrl, Held::CONTROL), (m.alt, Held::ALT), (m.shift, Held::SHIFT)] {
        held.set(flag, on);
    }
    Some(Accelerator::new(held, Code::from_str(keys::code(key)?).ok()?))
}
