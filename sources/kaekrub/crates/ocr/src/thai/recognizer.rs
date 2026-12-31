//! The Thai engine as a [`Recognizer`]: where its model files are, and its readings as lines of
//! words with boxes in image pixels.

use std::path::{Path, PathBuf};

use super::img::Img;
use super::{FILES, ThaiOcr};
use crate::{Line, Models, OcrError, OcrImage, RecognizeOptions, Recognizer, Word};

/// The folder name the Thai model files live in, inside any of the folders [`Models`] searches
/// (`models/openthai/` beside the executable, `$PDFCRAFT_MODELS/openthai/`, …).
pub const DIR: &str = "openthai";

/// The languages the Thai engine reads: Thai, and English beside it.
pub const LANGUAGES: &[(&str, &str)] = &[("th+en", "Thai and English"), ("th", "Thai")];

/// Where the Thai model files are.
pub struct ThaiModels;

impl ThaiModels {
    /// Whether `dir` holds every file.
    pub fn complete(dir: &Path) -> bool {
        FILES.iter().all(|(name, _)| dir.join(name).is_file())
    }

    /// The first folder holding every file: `openthai/` in each folder [`Models::search_dirs`]
    /// lists, in that order.
    pub fn find() -> Option<PathBuf> {
        Models::search_dirs().into_iter().map(|d| d.join(DIR)).find(|d| Self::complete(d))
    }
}

/// Thai (and English) text recognition with the OpenThai models.
pub struct ThaiRecognizer {
    ocr: ThaiOcr,
    /// Loaded from bytes (the web build), not from model files.
    in_memory: bool,
}

impl ThaiRecognizer {
    /// Load the files [`ThaiModels::find`] finds.
    pub fn find() -> Result<ThaiRecognizer, OcrError> {
        let dir = ThaiModels::find().ok_or(OcrError::NoModels)?;
        let ocr = ThaiOcr::from_dir(&dir).map_err(|e| OcrError::Load(dir.display().to_string(), e.to_string()))?;
        Ok(ThaiRecognizer { ocr, in_memory: false })
    }

    /// A recogniser loaded from the files' bytes (the web build downloads them).
    pub fn from_ocr(ocr: ThaiOcr) -> ThaiRecognizer {
        ThaiRecognizer { ocr, in_memory: true }
    }

    /// Read `rgba` (`width` × `height` RGBA pixels) into lines of words.
    pub fn read_rgba(&self, rgba: &[u8], width: u32, height: u32) -> Result<Vec<Line>, OcrError> {
        let img = Img::from_rgba(width as usize, height as usize, rgba);
        let page = self.ocr.read(&img).map_err(|e| OcrError::Recognize(e.to_string()))?;
        Ok(page
            .lines
            .into_iter()
            .map(|l| Line {
                words: l
                    .words
                    .into_iter()
                    .filter(|w| !w.text.trim().is_empty())
                    .map(|w| {
                        let xs = w.quad.map(|p| p[0]);
                        let ys = w.quad.map(|p| p[1]);
                        let min = |v: [f32; 4]| v.iter().copied().fold(f32::MAX, f32::min);
                        let max = |v: [f32; 4]| v.iter().copied().fold(f32::MIN, f32::max);
                        Word::new(w.text, [min(xs), min(ys), max(xs), max(ys)], "openthai").with_confidence(l.confidence * 100.0)
                    })
                    .collect(),
            })
            .filter(|l| !l.words.is_empty())
            .collect())
    }
}

impl Recognizer for ThaiRecognizer {
    fn id(&self) -> &'static str {
        "openthai"
    }

    fn available(&self) -> bool {
        self.in_memory || ThaiModels::find().is_some()
    }

    fn languages(&self) -> Vec<(String, String)> {
        LANGUAGES.iter().map(|(c, n)| ((*c).to_string(), (*n).to_string())).collect()
    }

    fn recognize(&self, image: &OcrImage, _options: &RecognizeOptions) -> Result<Vec<Line>, OcrError> {
        self.read_rgba(image.rgba(), image.width(), image.height())
    }
}
