//! The words of the rows this crate writes.
#![cfg_attr(not(target_os = "macos"), allow(dead_code, reason = "shown on macOS only"))]

/// A standard row's label, in Thai or as it is.
pub(crate) fn word(english: &'static str, in_thai: bool) -> &'static str {
    if !in_thai {
        return english;
    }
    match english {
        "Settings…" => "การตั้งค่า…",
        "Check for Updates…" => "ตรวจหาอัปเดต…",
        "Services" => "บริการ",
        "Hide Others" => "ซ่อนแอปอื่น",
        "Show All" => "แสดงทั้งหมด",
        "Minimize" => "ย่อหน้าต่าง",
        "Zoom" => "ขยายหน้าต่าง",
        "Bring All to Front" => "นำทุกหน้าต่างมาไว้หน้าสุด",
        "Window" => "หน้าต่าง",
        "Help" => "วิธีใช้",
        _ => english,
    }
}

/// About, Hide and Quit, with the app's name (in Thai too, so without a space).
pub(crate) fn about(app: &str, in_thai: bool) -> String {
    if in_thai { format!("เกี่ยวกับ{app}") } else { format!("About {app}") }
}
pub(crate) fn hide(app: &str, in_thai: bool) -> String {
    if in_thai { format!("ซ่อน{app}") } else { format!("Hide {app}") }
}
pub(crate) fn quit(app: &str, in_thai: bool) -> String {
    if in_thai { format!("ออกจาก{app}") } else { format!("Quit {app}") }
}
