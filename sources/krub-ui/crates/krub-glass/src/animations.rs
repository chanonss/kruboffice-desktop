//! The Animation effects setting.

/// Animation effects (File › Options): on, off, or `System`, which follows the system's own
/// setting as the host reports it (Windows' Animation effects, macOS' Reduce motion, a browser's
/// `prefers-reduced-motion`). Off, nothing slides, fades or glides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Animations {
    #[default]
    System,
    On,
    Off,
}

impl Animations {
    /// In menu order.
    pub const ALL: [Animations; 3] = [Animations::System, Animations::On, Animations::Off];

    /// The value in settings files and commands.
    pub fn code(self) -> &'static str {
        match self {
            Animations::System => "system",
            Animations::On => "on",
            Animations::Off => "off",
        }
    }

    pub fn from_code(code: &str) -> Option<Animations> {
        Animations::ALL.into_iter().find(|a| a.code().eq_ignore_ascii_case(code.trim()))
    }

    /// The English label, for the app to translate.
    pub fn label(self) -> &'static str {
        match self {
            Animations::System => "Use system setting",
            Animations::On => "On",
            Animations::Off => "Off",
        }
    }

    /// Whether animation effects are on, given what the system reports (`None`: it doesn't say,
    /// and they are on).
    pub fn enabled(self, system: Option<bool>) -> bool {
        match self {
            Animations::System => system.unwrap_or(true),
            Animations::On => true,
            Animations::Off => false,
        }
    }
}

/// An unknown saved value reads as the default rather than discarding the settings file.
impl From<String> for Animations {
    fn from(s: String) -> Self {
        Animations::from_code(&s).unwrap_or_default()
    }
}

impl From<Animations> for String {
    fn from(a: Animations) -> Self {
        a.code().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_go_both_ways_and_the_system_is_followed() {
        for a in Animations::ALL {
            assert_eq!(Animations::from(String::from(a)), a);
        }
        assert_eq!(Animations::from("sideways".to_string()), Animations::System);
        assert!(!Animations::System.enabled(Some(false)) && Animations::System.enabled(None));
        assert!(Animations::On.enabled(Some(false)) && !Animations::Off.enabled(Some(true)));
    }
}
