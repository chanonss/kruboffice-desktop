//! What About ▸ Licences lists: every font, icon set, data file, model and Rust library KaeKrub ships, and the full
//! texts of their licences. The English here is the translation key; Thai is in packaging/kaekrub/th-kaekrub.tsv.
//! NOTICE and ATTRIBUTION.toml keep the per-file record; keep the three in step.

/// One listed item: its name, who made it, what KaeKrub uses it for (`""` for none) and its licence.
pub(super) struct Item {
    pub name: &'static str,
    pub author: &'static str,
    pub used_for: &'static str,
    pub licence: &'static str,
}

const fn item(name: &'static str, author: &'static str, used_for: &'static str, licence: &'static str) -> Item {
    Item { name, author, used_for, licence }
}

/// The fonts, the Thai ones first.
pub(super) const FONTS: &[Item] = &[
    item("Lomaputta (โลมาบุตร)", "wd, thaitux.info", "Thai interface font", "GPL-2+ with font exception"),
    item("Sarabun", "Cadson Demak", "Thai text written into PDFs", "OFL 1.1"),
    item("TH Sarabun New", "SIPA", "Editing PDFs set in this font", "GPL-2+ with font exception"),
    item("TH SarabunPSK", "DIP and SIPA", "Editing PDFs set in this font", "DIP & SIPA licence"),
    item("Noto Sans Thai", "The Noto Project Authors", "", "OFL 1.1"),
    item("Inter", "Rasmus Andersson", "English interface font", "OFL 1.1"),
    item("JetBrains Mono", "JetBrains", "Monospaced text", "OFL 1.1"),
    item("Dancing Script", "Pablo Impallari", "Typed signatures", "OFL 1.1"),
    item("BIZ UDPGothic, Shippori Mincho…", "", "Japanese, Chinese, Arabic, Hebrew and other fonts (craft-fonts)", "OFL 1.1"),
    item("Foxit standard-14", "PDFium Authors", "Stand-ins for standard fonts a PDF does not embed", "BSD-3-Clause"),
    item("Ubuntu Light, Hack, Noto Emoji", "", "egui's fallback fonts", "UFL 1.0 / MIT / OFL"),
];

/// The icon sets and pictures. "{n} icons" is filled with the count the app embeds.
pub(super) const ARTWORK: &[Item] = &[
    item("Tabler Icons", "Paweł Kuna", "{n} icons", "MIT"),
    item("Lucide", "Lucide Contributors (portions Feather)", "{n} icons", "ISC and MIT"),
    item("Freehand highlighter icon", "Combiler01", "", "CC0 1.0"),
    item("ก logo (Quiet Glass)", "KrubOffice", "The ก from Sarabun Bold", "MIT or Apache-2.0"),
];

/// The data files and models.
pub(super) const DATA: &[Item] = &[
    item("Ocrs OCR models", "Robert Knight", "Reads text from scanned images", "CC BY-SA 4.0"),
    item("OpenThai OCR models", "iApp Technology", "Reads Thai text from scanned images", "Apache-2.0"),
    item("ICU4X Thai word-break dictionary", "Unicode, Inc.", "Thai line breaking", "Unicode-3.0"),
    item("Adobe CMap", "Adobe", "CJK character code mapping", "BSD-3-Clause"),
    item("CGATS001 colour profile", "Clinton Ingram", "", "CC0 1.0"),
    item("Interface translations (craft-i18n)", "craft-i18n translators · Chanon Sarasuk", "", "MIT or Apache-2.0"),
];

/// The libraries worth naming, above the summary of all of them.
pub(super) const KEY_LIBRARIES: &[Item] = &[
    item("craft-libs, PdfCraft", "The ArtCraft team", "", "MIT or Apache-2.0"),
    item("egui / eframe", "Emil Ernerfeldt", "Program interface", "MIT or Apache-2.0"),
    item("hayro", "The hayro authors", "PDF rendering", "MIT or Apache-2.0"),
    item("lopdf", "", "Reading PDF structure", "MIT"),
    item("HarfRust", "", "Placing Thai vowels and tone marks", "MIT"),
    item("ocrs, rten", "Robert Knight", "OCR", "MIT or Apache-2.0"),
    item("winit, edit-session, vello", "", "Copies patched in this project (vendor)", "Apache-2.0 / MIT"),
];

/// The full licence texts: a title and the text.
pub(super) const TEXTS: &[(&str, &str)] = &[
    ("MIT", include_str!("licences/MIT.txt")),
    ("Apache-2.0", include_str!("licences/Apache-2.0.txt")),
    ("OFL 1.1", include_str!("licences/OFL-1.1.txt")),
    ("GPL-2 + font exception", concat!(include_str!("licences/TH-Sarabun-New.txt"), "\n\n", include_str!("licences/GPL-2.0.txt"))),
    ("DIP & SIPA", include_str!("licences/DIP-SIPA.txt")),
    ("CC BY-SA 4.0", include_str!("licences/CC-BY-SA-4.0.txt")),
    ("Unicode-3.0", include_str!("licences/Unicode-3.0.txt")),
    ("BSD-3-Clause", include_str!("licences/BSD-3-Clause.txt")),
    ("ISC", include_str!("licences/ISC.txt")),
    ("Zlib", include_str!("licences/Zlib.txt")),
    ("BSL-1.0", include_str!("licences/BSL-1.0.txt")),
    ("CDLA-Permissive-2.0", include_str!("licences/CDLA-Permissive-2.0.txt")),
    ("MPL-2.0", include_str!("licences/MPL-2.0.txt")),
];

/// The generated list of the Rust packages the shipped programs link (`cargo xtask about-crates`).
const CRATES: &str = include_str!("crates.txt");

/// One Rust package: name, version, licence (SPDX as its manifest gives it) and repository.
pub(super) struct Crate {
    pub name: &'static str,
    pub version: &'static str,
    pub licence: &'static str,
    pub repository: &'static str,
}

/// Every package in the generated list.
pub(super) fn crates() -> impl Iterator<Item = Crate> {
    CRATES.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).filter_map(|l| {
        let mut f = l.split('\t');
        Some(Crate { name: f.next()?, version: f.next()?, licence: f.next().unwrap_or(""), repository: f.next().unwrap_or("") })
    })
}

/// Whether a package is the ArtCraft team's own (craft-libs), which the list names as one row.
pub(super) fn is_craft(name: &str) -> bool {
    name == "craft" || name.starts_with("craft-") || name.starts_with("craft_")
}

/// The third-party packages: every package but craft-libs'.
pub(super) fn third_party() -> Vec<Crate> {
    crates().filter(|c| !is_craft(c.name)).collect()
}

/// The licence group a package counts under in the summary: "MIT or Apache-2.0" for a choice that offers both, the
/// most permissive common choice for other alternatives, the identifier for a single licence, else `None` (an
/// expression with AND or WITH, counted as "other").
pub(super) fn group(licence: &str) -> Option<&'static str> {
    let l = licence.replace('/', " OR ");
    if l.contains(" AND ") || l.contains(" WITH ") || l.contains('(') {
        return None;
    }
    let ids: Vec<&str> = l.split(" OR ").map(str::trim).filter(|s| !s.is_empty()).collect();
    let has = |id: &str| ids.contains(&id);
    if has("MIT") && has("Apache-2.0") {
        return Some("MIT or Apache-2.0");
    }
    if has("MIT") {
        return Some("MIT");
    }
    if has("Apache-2.0") {
        return Some("Apache-2.0");
    }
    match ids.as_slice() {
        [one] => KNOWN.iter().copied().find(|k| k == one),
        _ => None,
    }
}

const KNOWN: &[&str] = &["Unicode-3.0", "BSD-3-Clause", "BSD-2-Clause", "ISC", "Zlib", "BSL-1.0", "CDLA-Permissive-2.0", "MPL-2.0", "CC0-1.0"];

/// The summary: each group with its count, largest first, then the count of the others.
pub(super) fn summary(list: &[Crate]) -> (Vec<(&'static str, usize)>, usize) {
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    let mut other = 0;
    for c in list {
        match group(c.licence) {
            Some(g) => match counts.iter_mut().find(|(k, _)| *k == g) {
                Some((_, n)) => *n += 1,
                None => counts.push((g, 1)),
            },
            None => other += 1,
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    (counts, other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The (name, version) of every package in Cargo.lock.
    fn locked() -> BTreeSet<(String, String)> {
        let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock")).expect("Cargo.lock");
        let lock: toml::Table = lock.parse().expect("Cargo.lock parses");
        lock["package"]
            .as_array()
            .expect("packages")
            .iter()
            .map(|p| (p["name"].as_str().unwrap_or_default().to_owned(), p["version"].as_str().unwrap_or_default().to_owned()))
            .collect()
    }

    /// The generated lists (shipped, and every other package) cover Cargo.lock exactly: a crate added, removed or
    /// updated fails here until `cargo xtask about-crates` runs again, so About never lists a stale library.
    #[test]
    fn the_library_list_covers_cargo_lock() {
        let lock = locked();
        let shipped: BTreeSet<(String, String)> = crates().map(|c| (c.name.to_owned(), c.version.to_owned())).collect();
        let other: BTreeSet<(String, String)> = include_str!("crates-other.txt")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some((f.next()?.to_owned(), f.next()?.to_owned()))
            })
            .collect();
        assert!(shipped.len() > 100, "the list has the shipped libraries");
        assert!(shipped.is_disjoint(&other));
        let listed: BTreeSet<_> = shipped.union(&other).cloned().collect();
        let missing: Vec<_> = lock.difference(&listed).collect();
        let stale: Vec<_> = listed.difference(&lock).collect();
        assert!(missing.is_empty() && stale.is_empty(), "run `cargo xtask about-crates`: not listed {missing:?}, not in Cargo.lock {stale:?}");
    }

    #[test]
    fn every_shipped_library_has_a_licence_and_alternatives_group_together() {
        for c in crates() {
            assert!(!c.licence.is_empty(), "{} {} has no licence", c.name, c.version);
        }
        assert_eq!(group("Apache-2.0 OR MIT"), group("MIT/Apache-2.0"));
        assert_eq!(group("MIT OR Apache-2.0"), group("Zlib OR Apache-2.0 OR MIT"));
        assert_eq!(group("ISC AND (Apache-2.0 OR ISC)"), None);
        let list = third_party();
        let (groups, other) = summary(&list);
        assert_eq!(groups.iter().map(|(_, n)| n).sum::<usize>() + other, list.len(), "every library is counted once");
    }
}
