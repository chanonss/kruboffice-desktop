//! The document's text watermark as a VML text shape in the headers (ECMA-376 Part 4, VML:
//! `shape`, `shapetype`, `path`, `textpath`, `fill`), which is how a WordprocessingML consumer
//! draws text behind every page. The reader (`read::story::vml_watermark`) maps it back.

use wordcraft_doc::{MarkPlace, OfficialMarks, SectionProps, Watermark, WatermarkPicture};

use crate::xml::esc;

/// The shape type the watermark shape uses: two straight subpaths, the box's top and bottom
/// edges, between which the `v:textpath` text is stretched to fit the shape (`fitshape`). A single
/// path gives the text no height, and Word draws nothing.
const SHAPETYPE_ID: &str = "_x0000_t136";
const SHAPETYPE_PATH: &str = "m0,0l21600,0m0,21600l21600,21600e";

/// Does the watermark write anything: a picture whose file is in the document, or text?
pub(super) fn present(wm: &Watermark) -> bool {
    match &wm.picture {
        Some(p) => !p.media.is_empty(),
        None => text(wm).is_some(),
    }
}

/// Word's picture shape type (`o:spt` 75, a picture frame) and the `v:imagedata` washout values
/// Word writes: `gain` 30% and `blacklevel` 35%, in 65536ths.
const PICTURE_SHAPETYPE_ID: &str = "_x0000_t75";
const WASHOUT_GAIN: &str = "19661f";
const WASHOUT_BLACKLEVEL: &str = "22938f";

/// A `w:r` holding the picture watermark for header part number `n`: a VML picture whose
/// `v:imagedata` is relationship `rid`, sized as the renderers draw it and centred in the margins.
pub(super) fn picture_run(pic: &WatermarkPicture, rid: &str, n: usize, page: &SectionProps) -> Option<String> {
    if pic.media.is_empty() {
        return None;
    }
    let body_w = page.page_w - page.margin_left - page.margin_right;
    let body_h = page.page_h - page.margin_top.abs() - page.margin_bottom.abs();
    let (w, h) = pic.size_in(body_w, body_h);
    let style = format!(
        "position:absolute;margin-left:0;margin-top:0;width:{w:.1}pt;height:{h:.1}pt;z-index:-251655168;\
         mso-position-horizontal:center;mso-position-horizontal-relative:margin;\
         mso-position-vertical:center;mso-position-vertical-relative:margin"
    );
    let washout = if pic.washout { format!(r#" gain="{WASHOUT_GAIN}" blacklevel="{WASHOUT_BLACKLEVEL}""#) } else { String::new() };
    Some(format!(
        concat!(
            r#"<w:r><w:rPr><w:noProof/></w:rPr><w:pict>"#,
            r#"<v:shapetype id="{st}" coordsize="21600,21600" o:spt="75" o:preferrelative="t" filled="f" stroked="f">"#,
            r#"<o:lock v:ext="edit" aspectratio="t"/></v:shapetype>"#,
            r##"<v:shape id="WordPictureWatermark{n}" type="#{st}" style="{style}" o:allowincell="f">"##,
            r#"<v:imagedata r:id="{rid}" o:title=""{washout}/></v:shape></w:pict></w:r>"#
        ),
        st = PICTURE_SHAPETYPE_ID,
        n = n,
        style = esc(&style),
        rid = esc(rid),
        washout = washout,
    ))
}

/// The watermark text as written: what the reader accepts (non-blank, at most 200 characters).
pub(super) fn text(wm: &Watermark) -> Option<String> {
    let t: String = wm.text.chars().take(200).collect();
    (!t.trim().is_empty()).then_some(t)
}

/// A `w:r` holding the watermark shape (and its shape type), for the first paragraph of header
/// part number `n`. Sized like the renderers draw it: half the page width across, or half the
/// page diagonal when diagonal; the height follows the text's length.
pub(super) fn run(wm: &Watermark, n: usize, page: &SectionProps) -> Option<String> {
    let text = text(wm)?;
    let (pw, ph) = (page.page_w.clamp(72.0, 4000.0), page.page_h.clamp(72.0, 4000.0));
    let across = if wm.diagonal { (pw * pw + ph * ph).sqrt() } else { pw };
    let width = (across * 0.5).clamp(36.0, 2000.0);
    let chars = text.chars().count().clamp(1, 200) as f32;
    // Auto: Word's `font-size:1pt` with the text stretched to the shape. A set size: the text's
    // size, the shape as tall as it and about as wide as the text (no font metrics here).
    let set = wm.size.filter(|s| s.is_finite() && *s > 0.0).map(|s| s.clamp(1.0, Watermark::MAX_SIZE));
    let (width, height) = match set {
        Some(sz) => ((sz * text_ems(&text)).clamp(12.0, 4000.0), sz),
        None => (width, (width / (0.55 * chars)).clamp(12.0, 400.0)),
    };
    let font_size = set.map_or_else(|| "1".to_string(), |s| format!("{s}"));
    // A font name can't break out of the textpath's CSS-like style.
    let font: String = wm.font.chars().filter(|c| !matches!(c, '"' | '\'' | ';' | ':')).take(100).collect();
    let font = if font.trim().is_empty() { Watermark::default().font } else { font };
    let rotation = if wm.diagonal { "rotation:315;" } else { "" };
    let style = format!(
        "position:absolute;margin-left:0;margin-top:0;width:{width:.1}pt;height:{height:.1}pt;{rotation}z-index:-251654144;\
         mso-position-horizontal:center;mso-position-horizontal-relative:margin;\
         mso-position-vertical:center;mso-position-vertical-relative:margin"
    );
    let fill = if wm.semitransparent { r#"<v:fill opacity=".5"/>"# } else { "" };
    Some(format!(
        concat!(
            r#"<w:r><w:rPr><w:noProof/></w:rPr><w:pict>"#,
            r#"<v:shapetype id="{st}" coordsize="21600,21600" o:spt="136" path="{path}">"#,
            r#"<v:path textpathok="t"/><v:textpath on="t" fitshape="t"/></v:shapetype>"#,
            r##"<v:shape id="PowerPlusWaterMarkObject{n}" type="#{st}" style="{style}" o:allowincell="f" fillcolor="#{color}" stroked="f">"##,
            r#"{fill}<v:textpath style="{tstyle}" string="{text}"/></v:shape></w:pict></w:r>"#
        ),
        st = SHAPETYPE_ID,
        path = SHAPETYPE_PATH,
        n = n,
        style = esc(&style),
        color = wm.color.hex(),
        fill = fill,
        tstyle = esc(&format!("font-family:\"{font}\";font-size:{font_size}pt")),
        text = esc(&text),
    ))
}

/// About how many ems wide `text` is, without font metrics: Word stretches the text to the shape,
/// so a set size needs a shape about as wide as the text. Thai vowel and tone marks above and
/// below take no width; Thai letters are narrower than Latin capitals.
fn text_ems(text: &str) -> f32 {
    let em = |c: char| match c {
        '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}' => 0.0,
        '\u{0E00}'..='\u{0E7F}' => 0.5,
        ' ' => 0.3,
        _ => 0.6,
    };
    text.chars().map(em).sum::<f32>().max(0.5)
}

/// The VML shape id prefix of a secrecy or urgency stamp; the reader knows its own stamps by it.
pub const OFFICIAL_MARK_ID: &str = "KrubOfficialMark";

/// The secrecy and urgency stamps for header part number `n`: each a VML text shape (bold red
/// TH Sarabun New, 32 pt) placed as the renderers place it: the secrecy class centred in the top
/// and bottom margins, the urgency class at the left margin in the top margin.
pub(super) fn official_runs(m: &OfficialMarks, n: usize, _page: &SectionProps) -> String {
    let mut out = String::new();
    for (i, (text, place)) in m.marks().into_iter().enumerate() {
        let text: String = text.chars().take(40).collect();
        let size = OfficialMarks::SIZE;
        let width = (size * text_ems(&text)).clamp(12.0, 2000.0);
        let (h_pos, v_pos, v_rel, kind) = match place {
            MarkPlace::TopLeft => ("left", "center", "top-margin-area", "Urgency"),
            MarkPlace::TopCentre => ("center", "center", "top-margin-area", "SecrecyTop"),
            MarkPlace::BottomCentre => ("center", "center", "bottom-margin-area", "SecrecyBottom"),
        };
        let style = format!(
            "position:absolute;margin-left:0;margin-top:0;width:{width:.1}pt;height:{size:.1}pt;z-index:251660288;\
             mso-position-horizontal:{h_pos};mso-position-horizontal-relative:margin;\
             mso-position-vertical:{v_pos};mso-position-vertical-relative:{v_rel}"
        );
        out.push_str(&format!(
            concat!(
                r#"<w:r><w:rPr><w:noProof/></w:rPr><w:pict>"#,
                r#"<v:shapetype id="{st}" coordsize="21600,21600" o:spt="136" path="{path}">"#,
                r#"<v:path textpathok="t"/><v:textpath on="t" fitshape="t"/></v:shapetype>"#,
                r##"<v:shape id="{prefix}{kind}{n}_{i}" type="#{st}" style="{style}" o:allowincell="f" fillcolor="#{color}" stroked="f">"##,
                r#"<v:textpath style="{tstyle}" string="{text}"/></v:shape></w:pict></w:r>"#
            ),
            st = SHAPETYPE_ID,
            path = SHAPETYPE_PATH,
            prefix = OFFICIAL_MARK_ID,
            kind = kind,
            n = n,
            i = i,
            style = esc(&style),
            color = OfficialMarks::COLOR.hex(),
            tstyle = esc(&format!("font-family:\"{}\";font-size:{size}pt;font-weight:bold", OfficialMarks::FONT)),
            text = esc(&text),
        ));
    }
    out
}
