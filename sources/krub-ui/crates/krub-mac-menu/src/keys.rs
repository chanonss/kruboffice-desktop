//! Shortcuts: from their written form, and back into a window as the key press AppKit took.

use egui::{Event, Key, Modifiers, RawInput, ViewportId};

/// `Cmd+Shift+S`, `Ctrl+Cmd+V`, `Mod+Alt+.` as a key and modifiers. `Mod` is ⌘ and `Ctrl` is ⌃.
/// `None` for a key the menu can't show, and for one without ⌘ or ⌃.
pub fn parse(text: &str) -> Option<(Key, Modifiers)> {
    let mut m = Modifiers::NONE;
    let mut parts: Vec<&str> = text.split('+').collect();
    // `Cmd++` ends in two empty parts.
    if text.ends_with("++") {
        parts.truncate(parts.len().checked_sub(2)?);
        parts.push("=");
        m.shift = true;
    }
    let last = parts.pop()?;
    for part in parts {
        match part.to_ascii_lowercase().as_str() {
            "cmd" | "mod" | "command" => (m.command, m.mac_cmd) = (true, true),
            "ctrl" | "control" => m.ctrl = true,
            "alt" | "option" => m.alt = true,
            "shift" => m.shift = true,
            _ => return None,
        }
    }
    let key = match last {
        "Return" => Key::Enter,
        "Left" => Key::ArrowLeft,
        "Right" => Key::ArrowRight,
        "Up" => Key::ArrowUp,
        "Down" => Key::ArrowDown,
        _ => Key::from_name(last)?,
    };
    (code(key).is_some() && (m.command || m.ctrl)).then_some((key, m))
}

/// The shortcuts of the rows every app has (Settings, Hide, Hide Others, Minimize, Quit).
pub(crate) fn standard(text: &str) -> bool {
    parse(text).is_some_and(|k| ["Cmd+,", "Cmd+H", "Cmd+Alt+H", "Cmd+M", "Cmd+Q"].iter().any(|s| parse(s) == Some(k)))
}

/// The key's name in the W3C table AppKit's menus are set from.
pub(crate) fn code(key: Key) -> Option<&'static str> {
    use Key::*;
    Some(match key {
        A => "KeyA",
        B => "KeyB",
        C => "KeyC",
        D => "KeyD",
        E => "KeyE",
        F => "KeyF",
        G => "KeyG",
        H => "KeyH",
        I => "KeyI",
        J => "KeyJ",
        K => "KeyK",
        L => "KeyL",
        M => "KeyM",
        N => "KeyN",
        O => "KeyO",
        P => "KeyP",
        Q => "KeyQ",
        R => "KeyR",
        S => "KeyS",
        T => "KeyT",
        U => "KeyU",
        V => "KeyV",
        W => "KeyW",
        X => "KeyX",
        Y => "KeyY",
        Z => "KeyZ",
        Num0 => "Digit0",
        Num1 => "Digit1",
        Num2 => "Digit2",
        Num3 => "Digit3",
        Num4 => "Digit4",
        Num5 => "Digit5",
        Num6 => "Digit6",
        Num7 => "Digit7",
        Num8 => "Digit8",
        Num9 => "Digit9",
        Enter => "Enter",
        Equals => "Equal",
        Minus => "Minus",
        Period => "Period",
        Comma => "Comma",
        Slash => "Slash",
        Semicolon => "Semicolon",
        Quote => "Quote",
        Backtick => "Backquote",
        OpenBracket => "BracketLeft",
        CloseBracket => "BracketRight",
        ArrowLeft => "ArrowLeft",
        ArrowRight => "ArrowRight",
        ArrowUp => "ArrowUp",
        ArrowDown => "ArrowDown",
        F1 => "F1",
        F2 => "F2",
        F3 => "F3",
        _ => return None,
    })
}

/// Key presses on their way back into a window. Call [`Keys::feed`] with every window's raw input.
#[derive(Debug, Default)]
pub struct Keys {
    waiting: Vec<(ViewportId, Event)>,
    /// The key of the last shortcut the menu took, whose release is still to come: AppKit gives the
    /// menu the press only, and winit gives the window the release of every ⌘ key. The press comes
    /// with a release of its own, and on ⌘V a second one pasted the clipboard twice (2026-11-27).
    taken: Option<Key>,
}

impl Keys {
    /// Press `key` in the window `viewport`.
    pub fn press(&mut self, viewport: ViewportId, key: Key, modifiers: Modifiers) {
        self.took(key);
        for pressed in [true, false] {
            self.waiting.push((viewport, Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers }));
        }
    }

    /// The menu took `key` and the app has acted on it: only the release is dropped.
    pub fn took(&mut self, key: Key) {
        self.taken = Some(key);
    }

    /// Puts the presses waiting for this window into its input, and drops the release of a key the
    /// menu took.
    pub fn feed(&mut self, raw: &mut RawInput) {
        if let Some(key) = self.taken {
            let release =
                |e: &Event| matches!(e, Event::Key { key: k, pressed: false, modifiers, .. } if *k == key && (modifiers.command || modifiers.ctrl));
            if let Some(at) = raw.events.iter().position(release) {
                raw.events.remove(at);
                self.taken = None;
            }
        }
        // After the drop, which would take the release that belongs to a press.
        self.waiting.retain(|(viewport, event)| {
            let here = *viewport == raw.viewport_id;
            if here {
                raw.events.push(event.clone());
            }
            !here
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: Modifiers = Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE };

    #[test]
    fn shortcuts_parse_as_the_apps_write_them() {
        assert_eq!(parse("Cmd+Shift+S"), Some((Key::S, Modifiers { shift: true, ..CMD })));
        assert_eq!(parse("Mod+Alt+,"), Some((Key::Comma, Modifiers { alt: true, ..CMD })));
        assert_eq!(parse("Cmd+="), Some((Key::Equals, CMD)));
        assert_eq!(parse("Cmd+Shift+Enter"), Some((Key::Enter, Modifiers { shift: true, ..CMD })));
        assert_eq!(parse("Cmd+]"), Some((Key::CloseBracket, CMD)));
        assert_eq!(parse("Ctrl+Cmd+V"), Some((Key::V, Modifiers { ctrl: true, ..CMD })));
        for typed in ["Alt+=", "F5", "B", "Shift+F3", "Cmd+Nope", ""] {
            assert_eq!(parse(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_press_reaches_its_own_window_once_and_the_real_release_is_dropped() {
        let other = ViewportId::from_hash_of("other");
        let mut keys = Keys::default();
        keys.press(other, Key::B, CMD);
        let release = Event::Key { key: Key::B, physical_key: None, pressed: false, repeat: false, modifiers: CMD };
        let mut root = RawInput { events: vec![Event::Copy], ..Default::default() };
        keys.feed(&mut root);
        assert_eq!(root.events, [Event::Copy], "not this window's");
        let mut raw = RawInput { viewport_id: other, ..Default::default() };
        keys.feed(&mut raw);
        assert_eq!(raw.events.len(), 2);
        // The release AppKit left for the window arrives a frame later.
        let mut later = RawInput { viewport_id: other, events: vec![release.clone(), release.clone()], ..Default::default() };
        keys.feed(&mut later);
        assert_eq!(later.events, [release], "only one is the menu's");
    }
}
