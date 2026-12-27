# Vendored `epaint 0.36.2`

Patched from `epaint 0.36.2` (crates.io) for one upstream bug affecting Thai text in `egui::TextEdit` (Comments, Navigation search, Find & Replace, dialogs):

- **1-to-many OpenType cluster decomposition (`ำ`, U+0E33):** `harfrust` decomposes Thai Sara Am (`ำ`, 1 char) into two glyphs (`ํ` U+0E4D + `า` U+0E32). `epaint`'s `emit_continuation_glyphs` only handled many-to-1 clusters (`char_count > cluster_glyph_count`) and returned early when `char_count < cluster_glyph_count`, breaking the `row.glyphs.len() == char_count` invariant assumed by `Row::x_offset`, `Row::char_at`, and `egui`'s cursor/selection code. Each `ำ` shifted the visual caret 1 glyph to the left of the actual insertion point.
- **Fix:** In `src/text/text_layout.rs` and `src/text/text_layout_types.rs`, when `char_count < cluster_glyph_count`, excess shaped glyphs are folded into `Row::extra_glyphs` (preserving their relative offset and `UvRect` for `tessellate_glyphs`) and their advance widths are summed onto the host `Glyph`, preserving `row.glyphs.len() == char_count` while rendering all decomposed sub-glyphs.
