//! Whether this computer writes the day or the month first in a short date, for the ambiguous
//! dates of opened CSV files (`01/12/2026`). `None` when it can't be told.

use gridcraft_engine::DayMonth;

/// The order in the short date of the system's regional format (Windows, macOS), its locale
/// (Linux) or the browser's language and time zone (web).
pub fn day_month() -> Option<DayMonth> {
    platform::day_month()
}

/// The order in a date pattern as Windows and Unicode write it (`d/M/yyyy`, `yyyy-MM-dd`,
/// `d 'de' MMM`). A pattern that starts with the year puts the month first.
#[cfg(any(windows, target_os = "macos", test))]
fn from_pattern(pattern: &str) -> Option<DayMonth> {
    let mut quoted = false;
    pattern.chars().find_map(|c| match c {
        '\'' => {
            quoted = !quoted;
            None
        }
        'd' if !quoted => Some(DayMonth::DayFirst),
        'M' | 'L' if !quoted => Some(DayMonth::MonthFirst),
        _ => None,
    })
}

/// The order a language tag's region uses, as Unicode CLDR has it: `th-TH`, `en_US.UTF-8`. The
/// regions that write the year first put the month before the day.
#[cfg(any(not(target_os = "macos"), test))]
fn from_tag(tag: &str) -> Option<DayMonth> {
    let base = tag.split(['.', '@']).next()?;
    let mut parts = base.split(['-', '_']);
    let language = parts.next()?.trim().to_ascii_lowercase();
    if !(2..=3).contains(&language.len()) {
        // "C" and "POSIX" say nothing about the region.
        return None;
    }
    let region = parts.find(|p| p.len() == 2).map(str::to_ascii_uppercase);
    let month_first = match region.as_deref() {
        Some("US" | "CA" | "PR" | "GU" | "VI" | "AS" | "MP" | "UM" | "FM" | "MH" | "PW") => true,
        Some("JP" | "KR" | "KP" | "CN" | "TW" | "HU" | "LT" | "MN") => true,
        Some(_) => language == "fil",
        None => matches!(language.as_str(), "en" | "ja" | "ko" | "zh" | "hu" | "lt" | "mn" | "fil"),
    };
    Some(if month_first { DayMonth::MonthFirst } else { DayMonth::DayFirst })
}

/// The order for a browser's language and time zone. Browsers say `en-US` wherever they were
/// installed in English, so that tag counts only in an American time zone.
#[cfg(any(target_arch = "wasm32", test))]
fn from_browser(tag: &str, zone: Option<&str>) -> Option<DayMonth> {
    let plain_english = tag.eq_ignore_ascii_case("en-US") || tag.eq_ignore_ascii_case("en");
    match zone {
        Some(zone) if plain_english && zone.contains('/') => {
            let american = ["America/", "US/", "Pacific/Honolulu", "Pacific/Guam", "Pacific/Pago_Pago", "Etc/"].iter().any(|z| zone.starts_with(z));
            Some(if american { DayMonth::MonthFirst } else { DayMonth::DayFirst })
        }
        _ => from_tag(tag),
    }
}

#[cfg(windows)]
mod platform {
    /// Settings › Time & language › Region keeps the short date here; the display language, which
    /// `sys_locale` gives, can differ from it.
    pub fn day_month() -> Option<super::DayMonth> {
        windows_registry::CURRENT_USER
            .open("Control Panel\\International")
            .and_then(|key| key.get_string("sShortDate"))
            .ok()
            .and_then(|pattern| super::from_pattern(&pattern))
            .or_else(|| super::from_tag(&sys_locale::get_locale()?))
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2_foundation::{NSDateFormatter, NSDateFormatterStyle};

    pub fn day_month() -> Option<super::DayMonth> {
        let formatter = NSDateFormatter::new();
        formatter.setDateStyle(NSDateFormatterStyle::ShortStyle);
        super::from_pattern(&formatter.dateFormat().to_string())
    }
}

#[cfg(target_arch = "wasm32")]
mod platform {
    use wasm_bindgen::JsValue;

    pub fn day_month() -> Option<super::DayMonth> {
        let tag = web_sys::window()?.navigator().language()?;
        let options = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new()).resolved_options();
        let zone = js_sys::Reflect::get(&options, &JsValue::from_str("timeZone")).ok().and_then(|z| z.as_string());
        super::from_browser(&tag, zone.as_deref())
    }
}

#[cfg(not(any(windows, target_os = "macos", target_arch = "wasm32")))]
mod platform {
    pub fn day_month() -> Option<super::DayMonth> {
        // The first one set wins, as in the C library.
        let tag = ["LC_ALL", "LC_TIME", "LANG"].iter().filter_map(|name| std::env::var(name).ok()).find(|v| !v.is_empty())?;
        super::from_tag(&tag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_patterns_tell_the_order() {
        for p in ["d/M/yyyy", "dd/MM/yy", "d/M/yyyy G", "dddd d MMM", "'M'd/M/yyyy"] {
            assert_eq!(from_pattern(p), Some(DayMonth::DayFirst), "{p}");
        }
        for p in ["M/d/yyyy", "yyyy-MM-dd", "yyyy/M/d", "yyyy 'd' MM dd"] {
            assert_eq!(from_pattern(p), Some(DayMonth::MonthFirst), "{p}");
        }
        assert_eq!(from_pattern("yyyy"), None);
        assert_eq!(from_pattern(""), None);
    }

    #[test]
    fn language_tags_tell_the_order() {
        for t in ["th", "th-TH", "th_TH.UTF-8", "en-GB", "en_TH", "de-DE@euro", "en-PH", "zh-Hant-HK"] {
            assert_eq!(from_tag(t), Some(DayMonth::DayFirst), "{t}");
        }
        for t in ["en-US", "en_US.UTF-8", "en", "ja-JP", "zh-Hans-CN", "fil-PH", "fr-CA"] {
            assert_eq!(from_tag(t), Some(DayMonth::MonthFirst), "{t}");
        }
        for t in ["C", "C.UTF-8", "POSIX", ""] {
            assert_eq!(from_tag(t), None, "{t}");
        }
    }

    #[test]
    fn an_english_browser_outside_america_is_day_first() {
        assert_eq!(from_browser("en-US", Some("Asia/Bangkok")), Some(DayMonth::DayFirst));
        assert_eq!(from_browser("en-US", Some("America/New_York")), Some(DayMonth::MonthFirst));
        assert_eq!(from_browser("en-US", Some("UTC")), Some(DayMonth::MonthFirst));
        assert_eq!(from_browser("en-US", None), Some(DayMonth::MonthFirst));
        assert_eq!(from_browser("th-TH", Some("America/New_York")), Some(DayMonth::DayFirst));
        assert_eq!(from_browser("ja", Some("Asia/Tokyo")), Some(DayMonth::MonthFirst));
    }
}
