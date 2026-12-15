//! Opens a (large) workbook the way File › Open does and reports time and peak memory:
//! `cargo run --release -p gridcraft-engine --example open_big -- <file>`

#![allow(clippy::disallowed_methods)] // a native-only benchmark: wasm never runs it

use std::time::Instant;

use gridcraft_engine::Session;
use serde_json::json;

fn peak_rss_mb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()))
        .map_or(0, |kb| kb >> 10)
}

fn main() {
    let path = std::env::args().nth(1).expect("file path");
    if std::env::args().nth(2).as_deref() == Some("--split") {
        let bytes = std::fs::read(&path).expect("read");
        let t = Instant::now();
        let r = gridcraft_xlsx::read_xlsx(&bytes).map(|_| ());
        println!("read_xlsx: {:?} in {:?}, peak RSS {} MB", r.map_err(|e| e.to_string()), t.elapsed(), peak_rss_mb());
        let t = Instant::now();
        let r = gridcraft_engine::io::open_bytes(&path, &bytes).map(|_| ());
        println!("open_bytes: {:?} in {:?}, peak RSS {} MB", r.map_err(|e| e.to_string()), t.elapsed(), peak_rss_mb());
        return;
    }
    let mut s = Session::new();
    s.new_workbook();
    let t = Instant::now();
    let r = s.execute("file.open", json!({"path": path}));
    println!("file.open: {:?} in {:?}, peak RSS {} MB", r.as_ref().map(|_| "ok"), t.elapsed(), peak_rss_mb());
    if let Err(e) = r {
        println!("error: {e}");
        return;
    }
    let d = s.active().expect("doc");
    for sh in &d.wb.sheets {
        println!("sheet {}: {} cells", sh.name, sh.cells.len());
    }
}
