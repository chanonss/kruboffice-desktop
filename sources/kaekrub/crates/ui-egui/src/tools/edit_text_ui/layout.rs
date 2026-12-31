use craft::ui::fonts::{FaceBytes, FaceState, FontRef};
use craft::ui::primitives::FacesCx;

use egui::{Color32, FontFamily, FontId};

use super::{Arc, BTreeMap, LineEditor, Rect};

/// The look shown for a paragraph: the family and weight guessed from its PDF font name.
pub(super) fn source_look(base_font: &str, size: f64, color: [f64; 3], detected_bold: bool, detected_italic: bool) -> pdfcraft_engine::AddedText {
    use pdfcraft_engine::FontFamily as F;
    let name = base_font.to_ascii_lowercase();
    let family = if ["courier", "mono", "consolas", "menlo", "monaco", "lucida console"].iter().any(|s| name.contains(s)) {
        F::Courier
    } else if !name.contains("sans") && ["times", "serif", "roman", "cambria", "georgia", "palatino", "garamond"].iter().any(|s| name.contains(s)) {
        F::Times
    } else {
        F::Helvetica
    };
    pdfcraft_engine::AddedText {
        family,
        bold: detected_bold || ["bold", "black", "heavy", "semibold", "demi"].iter().any(|s| name.contains(s)),
        italic: detected_italic || ["italic", "oblique", "slanted"].iter().any(|s| name.contains(s)),
        size: (size * 10.0).round() / 10.0,
        color,
        ..Default::default()
    }
}

pub(super) fn look_of(b: &pdfcraft_engine::TextBlock) -> pdfcraft_engine::AddedText {
    source_look(&b.base_font, b.size, b.color, b.bold, b.italic)
}

pub(crate) fn editor_font(look: &pdfcraft_engine::AddedText, size: f32) -> FontId {
    let family = match (look.family, look.bold) {
        (pdfcraft_engine::FontFamily::Courier, _) => FontFamily::Monospace,
        (_, true) => FontFamily::Name("semibold".into()),
        (_, false) => FontFamily::Proportional,
    };
    FontId::new(size, family)
}

pub(super) fn color32(color: [f64; 3]) -> Color32 {
    Color32::from_rgb(
        (color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// The dark box behind text too pale to read on white.
pub(super) const DARK_EDITOR_FILL: Color32 = Color32::from_gray(0x26);

/// WCAG relative luminance of an sRGB colour.
pub(super) fn luminance(c: Color32) -> f32 {
    let channel = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// WCAG contrast ratio between two colours (1 to 21).
pub(super) fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The inline editor's background for text drawn in `text`: white, or a dark box when the text
/// reads better on that (white or pale text, which would vanish on white).
pub(crate) fn editor_fill(text: Color32) -> Color32 {
    if contrast(text, Color32::WHITE) >= contrast(text, DARK_EDITOR_FILL) { Color32::WHITE } else { DARK_EDITOR_FILL }
}

/// The faces of `page`'s embedded font programs that are ready to draw, by the page's font resource.
/// Whether `bytes` is a partial Thai subset: it maps at least one Thai character,
/// yet lacks some essential Thai vowels or tone marks. Editing Thai text in such a
/// subset causes missing vowels (e.g. `ิ`) and broken mark positioning because
/// OpenType GPOS cannot operate across the subset and a fallback face.
fn is_partial_thai_subset(bytes: &[u8]) -> bool {
    const THAI_MARKS: &str = "ะัาำิีึืุูเแโใไ็่้๊๋์";
    let has_thai = ('\u{0E01}'..='\u{0E4E}').any(|c| {
        let mut buf = [0u8; 4];
        pdfcraft_fonts::embedding::covers(bytes, c.encode_utf8(&mut buf))
    });
    has_thai && !pdfcraft_fonts::embedding::covers(bytes, THAI_MARKS)
}

/// One editor lays out every source run, so each run takes the face of its own resource. A face still
/// being added (or one that cannot load) is left out, and its runs use the interface family for that
/// pass. Bundled replacement selectors are menu choices, never source resource names, so they are
/// never asked for.
///
/// The key carries the program's length: resource names such as `F1` repeat across documents.
/// Word-created PDFs often split one face into several subsets: each face chains the page's other
/// subsets of the same face, so a character one subset lacks takes a sibling's glyph before the
/// interface family's.
pub(crate) fn source_faces(cx: &impl FacesCx, doc: &pdfcraft_engine::Document, page: usize) -> BTreeMap<String, FontRef> {
    let programs: Vec<_> = doc.text_editor_fonts(page).into_iter().filter(|font| !font.choice_only).collect();
    // Each program's face key, its resource and its document-face key.
    let keys: Vec<(String, &str, String)> = programs
        .iter()
        .map(|p| (pdfcraft_fonts::embedding::face_key(&p.face), p.resource.as_str(), format!("pdf-source-{}-{}", p.resource, p.bytes.len())))
        .collect();
    // KaeKrub: after the sibling subsets, Sarabun (Bold for a bold program) draws the Thai letters a subset lacks, as
    // the rewrite will write them (`pdfcraft_edit`'s Type 3 fallback takes Sarabun first for Thai), instead of the
    // interface's Thai face, which is a different design and weight.
    let thai_key = |bold: bool| -> Option<String> {
        let thai = pdfcraft_fonts::document_thai_font_styled(bold)?;
        let key = format!("kaekrub-thai-{}-{}", thai.style, thai.bytes.len());
        // Registered here so the chain can name it; until it is ready the chain skips it.
        let _ = cx.document_face(&key, || {
            let face = FaceBytes::new(Arc::from(thai.bytes), 0);
            move || Some(face)
        });
        Some(key)
    };
    let (thai_regular, thai_bold) = (thai_key(false), thai_key(true));
    let mut faces = BTreeMap::new();
    for (program, (face, resource, key)) in programs.iter().zip(&keys) {
        let mut siblings: Vec<String> = keys.iter().filter(|(f, r, _)| f == face && r != resource).map(|(.., k)| k.clone()).collect();
        let bold = program.face.to_ascii_lowercase().contains("bold");
        siblings.extend(if bold { thai_bold.clone().or_else(|| thai_regular.clone()) } else { thai_regular.clone() });
        // KaeKrub: a Word subset has no cmap of its own, and the one rebuilt from its ToUnicode is ambiguous for Thai: two
        // glyphs (a raised and a lowered tone mark) both read as U+0E48, and a vowel the subset only holds as part of a
        // cluster has no entry at all, so the editor drew "ที่" without its tone mark and "สำ" as "สา". The approved full
        // face of the same family (`text_editor_fonts` lists it as `PCApproved…`) is the same design with every letter,
        // so it shows the subset's text; the other subsets and Sarabun still follow it.
        let full = programs
            .iter()
            .zip(&keys)
            .find(|(p, (f, r, _))| f == face && r.starts_with("PCApproved") && !resource.starts_with("PCApproved") && !p.bytes.is_empty())
            .map(|(p, _)| p.bytes.as_slice())
            .or_else(|| {
                (!resource.starts_with("PCApproved") && is_partial_thai_subset(&program.bytes))
                    .then(|| pdfcraft_fonts::document_thai_font_styled(bold).or_else(pdfcraft_fonts::document_thai_font))
                    .flatten()
                    .map(|f| f.bytes)
            });
        let bytes = full.unwrap_or(program.bytes.as_slice());
        // The load runs as a job: it takes the face already made, so the program's bytes are copied once, here.
        let state = cx.document_face(key, || {
            let face = FaceBytes::new(Arc::from(bytes), 0).chain(siblings);
            move || Some(face)
        });
        if let FaceState::Ready(face) = state {
            faces.insert(program.resource.clone(), face);
        }
    }
    faces
}

pub(super) fn editor_job(
    ctx: &egui::Context,
    ed: &LineEditor,
    faces: &BTreeMap<String, FontRef>,
    text: &str,
    scale: f32,
    width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    // An unchanged PDF row already has an authoritative line break. Do not rewrap it
    // because font rounding or a fallback face measures a fraction of a pixel wider. KaeKrub: a Thai paragraph opens
    // with its rows rejoined (`TextBlock::editing_text`), so it has no row breaks of its own to keep: it wraps at its
    // width from the start, or it opens as one row running off the page.
    let own_rows = ed.source.as_ref().is_none_or(|(block, _)| text.split('\n').count() >= block.rows.len());
    job.wrap.max_width = if own_rows && text == ed.original && ed.look == ed.look0 && ed.extras == ed.extras0 { f32::INFINITY } else { width };
    if let Some((block, lines)) = &ed.source {
        let lefts: Vec<_> = block.rows.iter().filter_map(|r| r.first().and_then(|i| lines.get(*i)).map(|l| l.rect[0])).collect();
        let left_span = lefts.iter().copied().fold(f64::NEG_INFINITY, f64::max) - lefts.iter().copied().fold(f64::INFINITY, f64::min);
        let centered = block.text_rows() > 1
            && left_span > block.size * 0.5
            && block.rows.iter().filter(|row| !row.is_empty()).all(|row| {
                let rect = row
                    .iter()
                    .filter_map(|i| lines.get(*i))
                    .map(|l| l.rect)
                    .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
                rect.is_some_and(|r| ((r[0] + r[2] - block.rect[0] - block.rect[2]) / 2.0).abs() < block.size)
            });
        if centered {
            job.halign = egui::Align::Center;
        }
        // An OCR phrase is set in one size, as the engine redraws it: each word's own is a guess
        // from its box. Its words still keep their widths.
        let phrase = block.phrase_size();
        let drafted = ed.draft_rows(text).is_some();
        for (range, index) in block.edited_spans(text) {
            let Some(line) = lines.get(index) else { continue };
            let base = phrase.unwrap_or(line.size);
            let mut look = source_look(&line.base_font, base, line.color, line.bold, line.italic);
            look.size = base;
            if ed.look.family != ed.look0.family || ed.family_chosen {
                look.family = ed.look.family;
            }
            if ed.look.bold != ed.look0.bold {
                look.bold = ed.look.bold;
            }
            if ed.look.italic != ed.look0.italic {
                look.italic = ed.look.italic;
            }
            if ed.look.color != ed.look0.color {
                look.color = ed.look.color;
            }
            if ed.look.size != ed.look0.size {
                look.size = ed.look.size;
            }
            let mut font = editor_font(&look, (look.size as f32 * scale).clamp(1.0, 300.0));
            let original_face =
                ed.look.family == ed.look0.family && !ed.family_chosen && ed.look.bold == ed.look0.bold && ed.look.italic == ed.look0.italic;
            let source_face = faces.get(&line.font).filter(|_| original_face);
            let embedded = source_face.is_some();
            if let Some(face) = source_face {
                font.family = face.family();
            }
            let native_width = ctx.fonts_mut(|f| f.layout_no_wrap(line.text.clone(), font.clone(), Color32::BLACK).size().x);
            let target_width = ((line.rect[2] - line.rect[0]) * look.size / base.max(0.01)) as f32 * scale;
            // The rows of a changed paragraph are placed letter by letter, so they need no spacing of their own.
            let spacing = if original_face && !drafted {
                (target_width - native_width) / line.text.chars().count().saturating_sub(1).max(1) as f32
            } else {
                0.0
            };
            job.append(
                text.get(range).unwrap_or_default(),
                0.0,
                egui::TextFormat {
                    font_id: font,
                    extra_letter_spacing: if drafted { 0.0 } else { spacing + ed.extras.char_spacing as f32 * scale },
                    color: color32(look.color),
                    italics: look.italic && !embedded,
                    ..Default::default()
                },
            );
        }
        // KaeKrub: a first row indented in the source (a Thai paragraph's first-line indent) wraps in the width left
        // after its indent, as the rewrite sets it; placed at its source left after wrapping at the full width, it ran
        // past the paragraph's right edge. `editor_galley` then places it at the paragraph's left.
        if !centered && let Some(section) = job.sections.first_mut() {
            section.leading_space = first_row_indent(block, lines, scale);
        }
    } else {
        job.append(
            text,
            0.0,
            egui::TextFormat {
                font_id: editor_font(&ed.look, ed.size),
                color: color32(ed.look.color),
                italics: ed.look.italic,
                ..Default::default()
            },
        );
    }
    job
}

/// Align the editable galley's baselines to the source rows instead of egui's interface
/// leading. Glyphs, meshes, caret and selection receive the same transform.
pub(super) fn editor_galley(
    ctx: &egui::Context,
    ed: &LineEditor,
    faces: &BTreeMap<String, FontRef>,
    text: &str,
    scale: f32,
    width: f32,
) -> Arc<egui::Galley> {
    let mut job = editor_job(ctx, ed, faces, text, scale, width);
    let centered = job.halign == egui::Align::Center;
    job.halign = egui::Align::LEFT;
    // KaeKrub: a changed paragraph's rows are the ones Apply will write, so a justified or Thai distributed paragraph
    // breaks and spreads its rows the same while it is typed as after.
    let unchanged = text == ed.original && ed.look == ed.look0 && ed.extras == ed.extras0;
    let draft = ed.draft_rows(text).filter(|_| !unchanged);
    let source_rows = if let Some((block, _)) = draft {
        flowed_bytes(&block.editor_text, text).map(|(_, starts)| starts)
    } else if unchanged {
        ed.source
            .as_ref()
            .filter(|(block, _)| text != block.editor_text && block.rotation.abs() < 0.5)
            .and_then(|(block, _)| flowed_bytes(&block.editor_text, text).map(|(_, starts)| starts))
    } else {
        None
    };
    let mut galley = if let Some(row_starts) = source_rows {
        layout_source_rows(ctx, &job, text, &row_starts)
    } else {
        ctx.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let Some((block, lines)) = draft.or(ed.source.as_ref()) else { return galley };
    // KaeKrub (BOXWIDTH.1): the galley is drawn from the editor's left, the paragraph's box: a box dragged wider than
    // its text starts left of it.
    let origin = f64::from(ed.source_rect[0]);
    let sources = source_rows_of(block, lines);
    let Some((first_baseline, first_rect)) = sources.first().copied() else { return galley };
    let leading = if ed.extras.line_spacing > 0.0 {
        ed.extras.line_spacing * ed.look.size
    } else {
        let fallback = if block.lines.len() == 1 && !text.contains('\n') {
            block.lines.first().and_then(|i| lines.get(*i)).map_or(block.size * 1.2, |line| line.wrap_leading())
        } else {
            block.size * 1.5
        };
        sources.windows(2).map(|r| (r[0].0 - r[1].0).abs()).rfind(|v| *v > 0.0).unwrap_or(fallback)
    };
    let g = Arc::make_mut(&mut galley);
    // Which line of the text (between `\n`s) each row is on: rows aligned on their own go where
    // the rewrite will put them, in the paragraph's width.
    let mut line = 0usize;
    for (index, placed) in g.rows.iter_mut().enumerate() {
        let own = ed.look.aligns.get(line).copied().flatten();
        if placed.ends_with_newline {
            line = line.saturating_add(1);
        }
        let (last_baseline, last_rect) = sources.last().copied().unwrap_or((first_baseline, first_rect));
        let (baseline, source_rect) = sources
            .get(index)
            .copied()
            .unwrap_or((last_baseline - index.saturating_add(1).saturating_sub(sources.len()) as f64 * leading, last_rect));
        let changed_size = draft.is_none() && ed.look.size != ed.look0.size;
        let ratio = if changed_size { ed.look.size / ed.look0.size.max(0.01) } else { 1.0 };
        let ascent = (source_rect[3] - sources.get(index).map_or(last_baseline, |s| s.0)) as f32 * scale * ratio as f32;
        let descent = (sources.get(index).map_or(last_baseline, |s| s.0) - source_rect[1]) as f32 * scale * ratio as f32;
        let base_y = (block.rect[3] - baseline) as f32 * scale;
        let row = Arc::make_mut(&mut placed.row);
        placed.pos.y = base_y - ascent;
        let free = (width - row.size.x).max(0.0);
        placed.pos.x = match own {
            Some(pdfcraft_engine::TextAlign::Center) => free / 2.0,
            Some(pdfcraft_engine::TextAlign::Right) => free,
            Some(pdfcraft_engine::TextAlign::Left | pdfcraft_engine::TextAlign::Justify) => 0.0,
            None if centered => (width - row.size.x) / 2.0,
            None if index == 0 && !centered => (source_rect[0] - origin) as f32 * scale - first_row_indent(block, lines, scale),
            None => (source_rect[0] - origin) as f32 * scale,
        };
        for glyph in &mut row.glyphs {
            let dy = ascent - glyph.pos.y;
            glyph.pos.y = ascent;
            glyph.font_ascent = ascent;
            glyph.font_height = ascent + descent;
            glyph.line_height = ascent + descent;
            if !glyph.uv_rect.is_nothing() {
                for vertex in row.visuals.mesh.vertices.iter_mut().skip(glyph.first_vertex as usize).take(4) {
                    vertex.pos.y += dy;
                }
            }
        }
        row.size.y = (ascent + descent).max(1.0);
    }
    if draft.is_some() || unchanged && block.rotation.abs() < 0.5 {
        place_on_source_words(g, block, lines, text, scale, origin, draft.is_some());
    }
    let mut bounds = Rect::NOTHING;
    let mut meshes = Rect::NOTHING;
    for placed in &mut g.rows {
        let row = Arc::make_mut(&mut placed.row);
        row.visuals.mesh_bounds = row.visuals.mesh.vertices.iter().fold(Rect::NOTHING, |r, v| r.union(Rect::from_min_max(v.pos, v.pos)));
        bounds = bounds.union(Rect::from_min_size(placed.pos, row.size));
        meshes = meshes.union(row.visuals.mesh_bounds.translate(placed.pos.to_vec2()));
    }
    g.rect = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(bounds.right().max(0.0), bounds.bottom().max(0.0)));
    g.mesh_bounds = meshes;
    galley
}

/// The baseline and box of each of the paragraph's rows. KaeKrub: an empty row a person left has none on the page: it
/// takes the box of the row of text above it (or below, for the first rows), evenly between the rows around it.
fn source_rows_of(block: &pdfcraft_engine::TextBlock, lines: &[pdfcraft_engine::TextLine]) -> Vec<(f64, [f64; 4])> {
    let text: Vec<(usize, f64, [f64; 4])> = block
        .rows
        .iter()
        .enumerate()
        .filter_map(|(at, row)| {
            let first = row.first().and_then(|i| lines.get(*i))?;
            let rect = row
                .iter()
                .filter_map(|i| lines.get(*i))
                .map(|l| l.rect)
                .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
            Some((at, first.baseline()[1], rect))
        })
        .collect();
    let step = text
        .windows(2)
        .filter_map(|pair| match pair {
            [(a, upper, _), (b, lower, _)] => Some((upper - lower) / (b - a) as f64),
            _ => None,
        })
        .filter(|step| *step > 0.0)
        .reduce(f64::min)
        .unwrap_or(block.size * 1.5);
    (0..block.rows.len())
        .filter_map(|at| {
            let next = text.partition_point(|(row, ..)| *row <= at);
            let (above, below) = (next.checked_sub(1).and_then(|i| text.get(i)), text.get(next));
            let (row, baseline, rect) = *above.or(below)?;
            let step = match (above, below) {
                (Some((a, upper, _)), Some((b, lower, _))) => (upper - lower) / (b - a) as f64,
                _ => step,
            };
            let down = (at as f64 - row as f64) * step;
            Some((baseline - down, if row == at { rect } else { [rect[0], rect[1] - down, rect[0], rect[3] - down] }))
        })
        .collect()
}

/// Lay out an unchanged reflowed paragraph row-by-row at the PDF's own line breaks (`row_starts`),
/// so `place_on_source_words` can align every glyph to its source box instead of letting egui wrap
/// at stand-in font widths.
fn layout_source_rows(ctx: &egui::Context, job: &egui::text::LayoutJob, text: &str, row_starts: &[usize]) -> Arc<egui::Galley> {
    let char_bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).chain(std::iter::once(text.len())).collect();
    let total_chars = char_bytes.len().saturating_sub(1);
    let mut rows = Vec::with_capacity(row_starts.len());
    for (idx, &start_char) in row_starts.iter().enumerate() {
        let end_char = row_starts.get(idx + 1).copied().unwrap_or(total_chars).min(total_chars);
        let ends_with_newline = end_char > start_char && text[char_bytes[end_char - 1]..char_bytes[end_char]] == *"\n";
        let content_end_char = if ends_with_newline { end_char - 1 } else { end_char };
        let (byte_start, byte_end) = (char_bytes[start_char], char_bytes[content_end_char]);
        let mut row_job = egui::text::LayoutJob {
            text: job.text[byte_start..byte_end].to_owned(),
            halign: job.halign,
            justify: false,
            first_row_min_height: job.first_row_min_height,
            round_output_to_gui: job.round_output_to_gui,
            ..Default::default()
        };
        row_job.wrap.max_width = f32::INFINITY;
        let (bs, be) = (egui::text::ByteIndex(byte_start), egui::text::ByteIndex(byte_end));
        for section in &job.sections {
            let s = section.byte_range.start.max(bs);
            let e = section.byte_range.end.min(be);
            if s < e || (byte_start == byte_end && section.byte_range.start <= bs && bs <= section.byte_range.end) {
                let mut cloned = section.clone();
                cloned.byte_range = egui::text::ByteIndex(s.0 - byte_start)..egui::text::ByteIndex(e.0 - byte_start);
                if s > bs {
                    cloned.leading_space = 0.0;
                }
                row_job.sections.push(cloned);
                if byte_start == byte_end {
                    break;
                }
            }
        }
        let row_galley = ctx.fonts_mut(|fonts| fonts.layout_job(row_job));
        if let Some(mut placed) = row_galley.rows.first().cloned() {
            placed.ends_with_newline = ends_with_newline;
            rows.push(placed);
        }
    }
    let mut galley = ctx.fonts_mut(|fonts| {
        let mut base = job.clone();
        base.wrap.max_width = f32::INFINITY;
        fonts.layout_job(base)
    });
    Arc::make_mut(&mut galley).rows = rows;
    galley
}

/// While a paragraph is unchanged the page shows its own text, and the editor's galley is drawn
/// unseen: it only places the caret and the selection. Put each source word's glyphs across that
/// word's box on the page, so a click or a drag lands on the word under the pointer. The editor's
/// face is often a stand-in whose advances differ from the PDF's (a font program it can't load, or
/// an OCR layer whose every word has its own size), and stretching each run to its width still let
/// every word boundary drift, so a drag over one word selected another two words along.
///
/// A word takes its `ink` box when the run's words and boxes pair up, else the run's box spans all
/// its words. Within a word the stand-in's proportions are kept; spaces fill the gaps between
/// words. A row with a character this can't place, or with boxes out of reading order, is left as
/// laid out.
///
/// KaeKrub: `drawn` when the galley is what the person sees (a changed paragraph's rows as Apply will write them): the
/// room a spread row adds in a word goes evenly between its letters, as the page has it, and spaces typed at the end of
/// a line keep their width, so the caret follows them.
fn place_on_source_words(
    g: &mut egui::Galley,
    block: &pdfcraft_engine::TextBlock,
    lines: &[pdfcraft_engine::TextLine],
    text: &str,
    scale: f32,
    origin: f64,
    drawn: bool,
) {
    let starts: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let chars: Vec<char> = text.chars().collect();
    // KaeKrub: a Thai paragraph opens with its wraps rejoined, so it flows while typing. Its source runs
    // are placed when the editor wraps it where the page does.
    let spans: Vec<(std::ops::Range<usize>, usize)> = if text == block.editor_text {
        block.spans.clone()
    } else {
        let Some((map, row_starts)) = flowed_bytes(&block.editor_text, text) else { return };
        let mut galley_starts = vec![0usize];
        let mut at = 0usize;
        for placed in &g.rows {
            at = at.saturating_add(placed.row.glyphs.len()).saturating_add(usize::from(placed.ends_with_newline));
            galley_starts.push(at);
        }
        galley_starts.pop();
        if galley_starts != row_starts {
            return;
        }
        let byte = |at: usize| map.get(at).copied().unwrap_or(text.len());
        block.spans.iter().map(|(range, index)| (byte(range.start)..byte(range.end), *index)).collect()
    };
    let x = |user: f64| ((user - origin) * f64::from(scale)) as f32;
    // Each character's glyph advance, in the galley's character order (a newline has no glyph).
    let mut advance = vec![0.0f32; chars.len()];
    let mut at = 0usize;
    for placed in &g.rows {
        for (glyph, slot) in placed.row.glyphs.iter().zip(advance.iter_mut().skip(at)) {
            *slot = glyph.advance_width.max(0.0);
        }
        at = at.saturating_add(placed.row.glyphs.len()).saturating_add(usize::from(placed.ends_with_newline));
    }
    if at != chars.len() {
        return;
    }
    // A Thai vowel or tone mark sits on its letter and takes no room of its own.
    let on_letter = |c: &char| matches!(u32::from(*c), 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E);
    let letter: Vec<f32> = advance.iter().zip(&chars).map(|(width, c)| if on_letter(c) { 0.0 } else { *width }).collect();
    // Where each character goes: its left edge and width, in galley coordinates.
    let mut target: Vec<Option<(f32, f32)>> = vec![None; chars.len()];
    let place = |range: std::ops::Range<usize>, left: f32, right: f32, target: &mut [Option<(f32, f32)>]| {
        let natural: f32 = advance.get(range.clone()).map_or(0.0, |a| a.iter().sum());
        let count = range.len().max(1) as f32;
        let mut pos = left;
        for i in range {
            let share = if natural > 0.0 { advance.get(i).copied().unwrap_or(0.0) / natural } else { 1.0 / count };
            let width = ((right - left) * share).max(0.0);
            if let Some(slot) = target.get_mut(i) {
                *slot = Some((pos, width));
            }
            pos += width;
        }
    };
    for (range, index) in &spans {
        let Some(line) = lines.get(*index) else { continue };
        let (first, end) = (starts.partition_point(|b| *b < range.start), starts.partition_point(|b| *b < range.end));
        if drawn && place_runs(line, &chars, first..end, &letter, &x, &mut target) {
            continue;
        }
        let mut words = Vec::new();
        let mut i = first;
        while i < end {
            if chars.get(i).is_some_and(|c| c.is_whitespace()) {
                i += 1;
                continue;
            }
            let from = i;
            while i < end && chars.get(i).is_some_and(|c| !c.is_whitespace()) {
                i += 1;
            }
            words.push(from..i);
        }
        let (Some(head), Some(tail)) = (words.first().cloned(), words.last().cloned()) else { continue };
        if line.ink.len() == words.len() {
            for (word, ink) in words.iter().zip(&line.ink) {
                place(word.clone(), x(ink[0]), x(ink[2]), &mut target);
            }
        } else {
            place(head.start..tail.end, x(line.rect[0]), x(line.rect[2]), &mut target);
        }
    }
    let mut first = 0usize;
    for placed in &mut g.rows {
        let row = Arc::make_mut(&mut placed.row);
        let range = first..first.saturating_add(row.glyphs.len());
        first = range.end.saturating_add(usize::from(placed.ends_with_newline));
        let Some(mut spots) = target.get(range.clone()).map(<[_]>::to_vec) else { continue };
        let (range_start, range_end) = (range.start, range.end);
        let row_chars = chars.get(range).unwrap_or_default();
        // Spaces between two placed characters share the gap between them; at the row's ends
        // they sit against the nearest placed character.
        let mut i = 0;
        while i < spots.len() {
            if spots.get(i).is_some_and(Option::is_some) {
                i += 1;
                continue;
            }
            let from = i;
            while i < spots.len() && spots.get(i).is_some_and(Option::is_none) {
                i += 1;
            }
            if row_chars.get(from..i).is_none_or(|c| !c.iter().all(|c| c.is_whitespace())) {
                break;
            }
            let left = from.checked_sub(1).and_then(|p| spots.get(p).copied().flatten()).map(|(at, w)| at + w);
            let right = spots.get(i).copied().flatten().map(|(at, _)| at);
            let (left, right) = match (left, right) {
                (Some(l), Some(r)) => (l, r.max(l)),
                (Some(l), None) if drawn && (placed.ends_with_newline || range_end == chars.len()) => {
                    (l, l + advance.get(range_start + from..range_start + i).map_or(0.0, |a| a.iter().sum()))
                }
                (Some(l), None) => (l, l),
                (None, Some(r)) => (r, r),
                (None, None) => break,
            };
            let width = (right - left) / (i - from) as f32;
            for (k, spot) in spots.iter_mut().enumerate().take(i).skip(from) {
                *spot = Some((left + width * (k - from) as f32, width));
            }
        }
        let placed_all: Option<Vec<(f32, f32)>> = spots.into_iter().collect();
        let Some(spots) = placed_all else { continue };
        if spots.iter().any(|(at, w)| !at.is_finite() || !w.is_finite()) || spots.windows(2).any(|p| p[1].0 + 0.01 < p[0].0) {
            continue;
        }
        for (glyph, (at, width)) in row.glyphs.iter_mut().zip(spots) {
            let new_x = at - placed.pos.x;
            let dx = new_x - glyph.pos.x;
            glyph.pos.x = new_x;
            glyph.advance_width = width;
            if !glyph.uv_rect.is_nothing() {
                for vertex in row.visuals.mesh.vertices.iter_mut().skip(glyph.first_vertex as usize).take(4) {
                    vertex.pos.x += dx;
                }
            }
        }
        row.size.x = row.glyphs.iter().map(|g| g.pos.x + g.advance_width).fold(row.size.x.min(0.0), f32::max);
    }
}

/// KaeKrub: puts each letter of `line` (chars `span` of the text) where the page draws the run it is in: a spread Thai
/// row is many short runs, each with its own box. False, with nothing placed, when the runs don't read as the text.
fn place_runs(
    line: &pdfcraft_engine::TextLine,
    chars: &[char],
    span: std::ops::Range<usize>,
    advance: &[f32],
    x: &impl Fn(f64) -> f32,
    target: &mut [Option<(f32, f32)>],
) -> bool {
    let mut at = span.start;
    let mut words: Vec<(std::ops::Range<usize>, f32, f32)> = Vec::new();
    for (text, ink, _) in line.runs() {
        let mut found: Vec<std::ops::Range<usize>> = Vec::new();
        let mut open = false;
        for c in text.chars() {
            if c.is_whitespace() {
                open = false;
                continue;
            }
            while at < span.end && chars.get(at).is_some_and(|c| c.is_whitespace()) {
                at += 1;
            }
            if at >= span.end || chars.get(at) != Some(&c) {
                return false;
            }
            match found.last_mut() {
                Some(word) if open => word.end = at + 1,
                _ => found.push(at..at + 1),
            }
            (open, at) = (true, at + 1);
        }
        if found.len() == ink.len() {
            words.extend(found.into_iter().zip(ink).map(|(word, ink)| (word, x(ink[0]), x(ink[2]))));
        } else if let (Some(first), Some(last)) = (found.first(), found.last()) {
            let left = ink.iter().map(|r| r[0]).reduce(f64::min);
            let right = ink.iter().map(|r| r[2]).reduce(f64::max);
            let (Some(left), Some(right)) = (left, right) else { return false };
            words.push((first.start..last.end, x(left), x(right)));
        }
    }
    if words.is_empty() || chars.get(at..span.end).is_none_or(|rest| rest.iter().any(|c| !c.is_whitespace())) {
        return false;
    }
    for (word, left, right) in words {
        place_letters(word, left, right, advance, target);
    }
    true
}

/// KaeKrub: spreads the letters of `word` from `left` to `right`, the room over their own widths evenly between them. A
/// mark with no width stays on its letter.
fn place_letters(word: std::ops::Range<usize>, left: f32, right: f32, advance: &[f32], target: &mut [Option<(f32, f32)>]) {
    let own = |i: usize| advance.get(i).copied().unwrap_or(0.0);
    let natural: f32 = word.clone().map(own).sum();
    let letters = word.clone().filter(|i| own(*i) > 0.0).count();
    if letters == 0 {
        // Marks in a run of their own: on the letter before them.
        for i in word {
            let on = i.checked_sub(1).and_then(|p| target.get(p).copied().flatten().map(|(at, width)| at + own(p).min(width)));
            if let Some(slot) = target.get_mut(i) {
                *slot = Some((on.unwrap_or(left), 0.0));
            }
        }
        return;
    }
    let each = if letters > 1 { (right - left - natural) / (letters - 1) as f32 } else { 0.0 };
    let last = word.clone().rev().find(|i| own(*i) > 0.0);
    // A single letter takes its box. A word much wider or narrower than its letters is drawn in another face than the
    // page's: keep its proportions.
    let squeeze = if letters == 1 || each.abs() * (letters - 1) as f32 > natural * 0.3 { (right - left) / natural } else { 1.0 };
    let each = if squeeze == 1.0 { each } else { 0.0 };
    let (mut pos, mut mark) = (left, left);
    for i in word {
        let width = own(i) * squeeze;
        let placed = if width > 0.0 {
            let at = pos;
            mark = at + width;
            let width = if Some(i) == last { width } else { (width + each).max(0.0) };
            pos = at + width;
            (at, width)
        } else {
            (mark.min(pos), 0.0)
        };
        if let Some(slot) = target.get_mut(i) {
            *slot = Some(placed);
        }
    }
}

/// KaeKrub: where each byte of `editor` (a paragraph's text, one line per row) is in `text`, when `text` is
/// that text with its wraps rejoined (by nothing, a space, or by taking off a hyphen), and the character at
/// which each row starts in `text`. `None` when `text` is not that.
pub(super) fn flowed_bytes(editor: &str, text: &str) -> Option<(Vec<usize>, Vec<usize>)> {
    let mut map = vec![0usize; editor.len() + 1];
    let mut row_starts = vec![0usize];
    let flow: Vec<(usize, char)> = text.char_indices().collect();
    let rows: Vec<(usize, char)> = editor.char_indices().collect();
    let (mut e, mut t) = (0usize, 0usize);
    let at_byte = |t: usize| flow.get(t).map_or(text.len(), |(b, _)| *b);
    while let Some(&(byte, c)) = rows.get(e) {
        let width = c.len_utf8();
        let next = flow.get(t).map(|(_, c)| *c);
        if next == Some(c) && c != '\n' {
            map.get_mut(byte..byte + width)?.iter_mut().for_each(|slot| *slot = at_byte(t));
            t += 1;
        } else if c == '\n' {
            map.get_mut(byte..byte + width)?.iter_mut().for_each(|slot| *slot = at_byte(t));
            // Spaces before a line break aren't drawn, so the row has none of them.
            let spaces = flow.iter().skip(t).take_while(|(_, c)| *c == ' ').count();
            if flow.get(t + spaces).is_some_and(|(_, c)| *c == '\n') {
                t += spaces + 1;
            } else if spaces > 0 {
                t += 1;
            }
            row_starts.push(t);
        } else if c == '-' && rows.get(e + 1).is_some_and(|(_, c)| *c == '\n') {
            map.get_mut(byte..byte + width)?.iter_mut().for_each(|slot| *slot = at_byte(t));
        } else if next == Some(' ') {
            // A space at a row's edge that the page doesn't draw.
            t += 1;
            continue;
        } else {
            return None;
        }
        e += 1;
    }
    if flow.iter().skip(t).any(|(_, c)| *c != ' ') {
        return None;
    }
    if let Some(last) = map.last_mut() {
        *last = text.len();
    }
    Some((map, row_starts))
}

/// How far the paragraph's first row starts right of its left edge, in screen pixels (0 when it doesn't).
fn first_row_indent(block: &pdfcraft_engine::TextBlock, lines: &[pdfcraft_engine::TextLine], scale: f32) -> f32 {
    let left = block.rows.first().and_then(|row| row.iter().filter_map(|i| lines.get(*i)).map(|l| l.rect[0]).reduce(f64::min));
    left.map_or(0.0, |left| ((left - block.rect[0]) as f32 * scale).max(0.0))
}
