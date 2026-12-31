//! Spike CLI for the Thai OCR models: read PNG pages and print their text.
//!
//! `cargo run --release -p pdfcraft-ocr --example thai_ocr -- MODEL_DIR page.png … [--json out.json]`
//! (rasterise a PDF page first with `pdfcraft-cli render file.pdf --page N --dpi 300 --out p.png`).

use std::path::PathBuf;
use std::time::Instant;

use craft_image_codecs::{ChannelLayout, SampleType};
use pdfcraft_ocr::thai::{ThaiOcr, img::Img};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().position(|a| a == "--json").map(|i| {
        let p = args.get(i + 1).cloned().unwrap_or_default();
        args.drain(i..(i + 2).min(args.len()));
        PathBuf::from(p)
    });
    let Some(dir) = args.first().cloned() else {
        eprintln!("usage: thai_ocr MODEL_DIR page.png … [--json out.json]");
        std::process::exit(2);
    };
    let t = Instant::now();
    let ocr = match ThaiOcr::from_dir(&PathBuf::from(&dir)) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    eprintln!("models loaded in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let mut out = serde_json::Map::new();
    for path in &args[1..] {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("{path}: {e}");
                continue;
            }
        };
        let decoded = match craft_image_codecs::decode(&bytes) {
            Ok(i) => i.convert(ChannelLayout::Rgba, SampleType::U8),
            Err(e) => {
                eprintln!("{path}: {e}");
                continue;
            }
        };
        let img = Img::from_rgba(decoded.width() as usize, decoded.height() as usize, decoded.data());
        if std::env::var_os("THAI_RAW").is_some() {
            for (q, text, conf) in ocr.raw_lines(&img).unwrap_or_default() {
                println!("{:.0},{:.0} {:.0},{:.0} {conf:.3} {text}", q[0][0], q[0][1], q[2][0], q[2][1]);
            }
            continue;
        }
        let t = Instant::now();
        match ocr.read(&img) {
            Ok(page) => {
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                eprintln!(
                    "{path}: {} lines, {ms:.0} ms (detect {:.0}, read {:.0}), rotation {}",
                    page.lines.len(),
                    page.det_ms,
                    page.rec_ms,
                    page.rotation
                );
                if json.is_none() {
                    println!("{}", page.text);
                }
                let name = PathBuf::from(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                out.insert(name, serde_json::json!({"text": page.text, "ms": ms, "n": page.lines.len(), "rotation": page.rotation}));
            }
            Err(e) => eprintln!("{path}: {e}"),
        }
    }
    if let Some(j) = json
        && let Err(e) = std::fs::write(&j, serde_json::Value::Object(out).to_string())
    {
        eprintln!("{}: {e}", j.display());
    }
}
