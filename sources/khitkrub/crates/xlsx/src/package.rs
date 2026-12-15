//! OPC package access through `craft-opc`: zip parts read against GridCraft's limits,
//! relationships with GridCraft's `Rel`, part-name resolution, and a deterministic zip writer.
//! Parts are parsed with this crate's XML reader.

use crate::IoError;
use crate::xml::{self, El};

pub use craft_opc::{normalize, resolve, split_dir};

/// Largest decompressed part accepted.
pub const MAX_PART: u64 = 512 * 1024 * 1024;
/// Largest total decompressed size read from one package.
pub const MAX_TOTAL: u64 = 1024 * 1024 * 1024;
/// Largest decompressed worksheet or shared-strings part read as a stream (row by row, never
/// held whole): Excel's whole grid of short cells fits, while a zip bomb still ends after a
/// bounded amount of inflating. Streamed bytes are counted apart from [`MAX_TOTAL`].
pub const MAX_STREAMED_PART: u64 = 16 * 1024 * 1024 * 1024;
/// Largest total of streamed parts read from one package.
pub const MAX_STREAMED_TOTAL: u64 = 32 * 1024 * 1024 * 1024;
/// Most entries accepted in the zip directory.
pub const MAX_ENTRIES: usize = 200_000;

const LIMITS: craft_opc::Limits = craft_opc::Limits::new(MAX_ENTRIES, MAX_PART, MAX_TOTAL);

pub struct Package<'a> {
    opc: craft_opc::LazyPackage<'a>,
    bytes: &'a [u8],
    /// Bytes inflated by [`Package::stream`] so far.
    streamed: u64,
    /// Normalized names of the parts that declare more than [`MAX_PART`] unpacked bytes.
    oversized: Vec<String>,
}

/// A relationship.
#[derive(Clone, Debug)]
pub struct Rel {
    pub id: String,
    /// Last path segment of the relationship type (`worksheet`, `styles`, …): the same for the
    /// transitional and strict namespaces.
    pub kind: String,
    /// Resolved part name (no leading `/`), or the raw target for external relationships.
    pub target: String,
    pub external: bool,
}

/// GridCraft's wording of a package error.
fn error(e: craft_opc::Error) -> IoError {
    use craft_opc::Error as E;
    match e {
        E::Zip(m) | E::Write(m) => IoError::Zip(m),
        E::TooManyEntries { declared, .. } => IoError::TooLarge(format!("{declared} zip entries")),
        E::PartTooLarge { part, limit } => IoError::TooLarge(format!("{part} expands to more than {limit} bytes")),
        E::PackageTooLarge { .. } => IoError::TooLarge("package expands to more than 1 GB".into()),
        E::Xml { part, error } => IoError::Xml(format!("{part}: {error}")),
        e if e.is_limit() => IoError::TooLarge(e.to_string()),
        e => IoError::Zip(e.to_string()),
    }
}

impl<'a> Package<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Package<'a>, IoError> {
        let opc = craft_opc::LazyPackage::open(bytes, &LIMITS).map_err(error)?;
        Ok(Package { opc, bytes, streamed: 0, oversized: oversized_parts(bytes) })
    }

    /// Every part's (normalized) name, sorted.
    #[cfg(test)]
    pub fn names(&self) -> Vec<String> {
        self.opc.names().into_iter().map(str::to_string).collect()
    }

    pub fn has(&self, part: &str) -> bool {
        self.opc.has(part)
    }

    /// Reads a part's bytes; `Ok(None)` when it doesn't exist.
    pub fn read(&mut self, part: &str) -> Result<Option<Vec<u8>>, IoError> {
        self.opc.read(part).map_err(error)
    }

    /// Reads a part the reader can do without (the caller warns and goes on when it fails). A read
    /// that fails partway is charged this part's whole allowance instead of ending the package's.
    pub fn read_optional_limited(&mut self, part: &str, maximum: u64) -> Result<Option<Vec<u8>>, IoError> {
        self.opc.read_optional_limited(part, maximum).map_err(error)
    }

    /// Reads a small metadata part without allowing it to expand to the general part limit.
    pub fn read_limited(&mut self, part: &str, maximum: u64) -> Result<Option<Vec<u8>>, IoError> {
        self.opc.read_limited(part, maximum).map_err(error)
    }

    /// Whether `part` declares more unpacked bytes than [`MAX_PART`], so it can only be read
    /// with [`Package::stream`].
    pub fn needs_stream(&self, part: &str) -> bool {
        self.oversized.contains(&normalize(part))
    }

    /// What [`Stream::read`] needs to inflate one of this package's parts as a stream, kept
    /// apart from the package so the reading callback may use the package (through the read
    /// context) meanwhile. Pass what it read to [`Package::charge_streamed`].
    pub fn streamer(&self) -> Stream<'a> {
        Stream { bytes: self.bytes, allowance: MAX_STREAMED_PART.min(MAX_STREAMED_TOTAL.saturating_sub(self.streamed)) }
    }

    /// Counts `bytes` inflated by a [`Stream`] against [`MAX_STREAMED_TOTAL`].
    pub fn charge_streamed(&mut self, bytes: u64) {
        self.streamed = self.streamed.saturating_add(bytes);
    }

    pub fn read_xml(&mut self, part: &str) -> Result<Option<El>, IoError> {
        match self.read(part)? {
            Some(b) => xml::parse(&b).map(Some).map_err(|e| prefix(part, e)),
            None => Ok(None),
        }
    }

    /// Relationships of a part (`xl/workbook.xml` → `xl/_rels/workbook.xml.rels`). Missing or
    /// broken rels parts give an empty list.
    pub fn rels(&mut self, part: &str) -> Result<Vec<Rel>, IoError> {
        let rels = self.opc.rels(part).map_err(error)?;
        Ok(rels
            .list
            .into_iter()
            .map(|r| {
                let kind = r.kind().to_string();
                Rel { id: r.id, kind, target: r.target, external: r.external }
            })
            .collect())
    }
}

/// The first part whose declared unpacked size is over [`MAX_PART`], with that size.
pub fn oversized_part(bytes: &[u8]) -> Option<(String, u64)> {
    craft_opc::declared_oversized(bytes, &LIMITS)
}

/// Normalized names of the parts declaring more than [`MAX_PART`] unpacked bytes.
fn oversized_parts(bytes: &[u8]) -> Vec<String> {
    let Ok(mut zip) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else { return Vec::new() };
    (0..zip.len())
        .filter_map(|i| {
            let entry = zip.by_index_raw(i).ok()?;
            if entry.size() > MAX_PART { Some(normalize(entry.name().ok()?.as_ref())) } else { None }
        })
        .collect()
}

/// Reads one part of a package as it is inflated: see [`Package::streamer`].
pub struct Stream<'a> {
    bytes: &'a [u8],
    allowance: u64,
}

impl Stream<'_> {
    /// Hands `part` to `f` as a reader that inflates it as it is read, for a part too large to
    /// hold whole; `None` when it doesn't exist. The reader ends with an error past the
    /// allowance ([`MAX_STREAMED_PART`], or what is left of [`MAX_STREAMED_TOTAL`]). Returns
    /// `f`'s result with the bytes inflated.
    pub fn read<T>(self, part: &str, f: impl FnOnce(&mut dyn std::io::Read) -> Result<T, IoError>) -> (Result<Option<T>, IoError>, u64) {
        let mut zip = match zip::ZipArchive::new(std::io::Cursor::new(self.bytes)) {
            Ok(z) => z,
            Err(e) => return (Err(IoError::Zip(e.to_string())), 0),
        };
        let want = normalize(part);
        let Some(index) = (0..zip.len()).find(|&i| zip.name_for_index(i).and_then(|n| n.ok()).is_some_and(|n| normalize(n.as_ref()) == want)) else {
            return (Ok(None), 0);
        };
        let entry = match zip.by_index(index) {
            Ok(e) => e,
            Err(e) => return (Err(IoError::Zip(format!("{part}: {e}"))), 0),
        };
        let mut counted = Counted { inner: std::io::Read::take(entry, self.allowance.saturating_add(1)), read: 0, limit: self.allowance };
        let out = f(&mut counted);
        if counted.read > self.allowance {
            return (Err(IoError::TooLarge(format!("{part} expands to more than {} GB, even read as a stream", self.allowance >> 30))), counted.read);
        }
        (out.map(Some), counted.read)
    }
}

/// A reader that counts what it gave out, and fails once that passes `limit`.
struct Counted<R> {
    inner: R,
    read: u64,
    limit: u64,
}

impl<R: std::io::Read> std::io::Read for Counted<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(out)?;
        self.read = self.read.saturating_add(n as u64);
        if self.read > self.limit {
            return Err(std::io::Error::other("part expands past its allowance"));
        }
        Ok(n)
    }
}

fn prefix(part: &str, e: IoError) -> IoError {
    match e {
        IoError::Xml(m) => IoError::Xml(format!("{part}: {m}")),
        o => o,
    }
}

// ---------------------------------------------------------------- writing

/// A zip package being written: every entry deflated, with one fixed timestamp.
pub struct ZipOut {
    zip: craft_opc::ZipOut,
}

impl ZipOut {
    pub fn new() -> ZipOut {
        ZipOut { zip: craft_opc::ZipOut::new() }
    }
    pub fn add(&mut self, name: &str, data: &[u8]) -> Result<(), IoError> {
        self.zip.add(name, data, craft_opc::Compression::Deflate).map_err(error)
    }
    pub fn finish(self) -> Result<Vec<u8>, IoError> {
        self.zip.finish().map_err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolving() {
        assert_eq!(resolve("xl", "worksheets/sheet1.xml"), "xl/worksheets/sheet1.xml");
        assert_eq!(resolve("xl/worksheets", "../drawings/d1.xml"), "xl/drawings/d1.xml");
        assert_eq!(resolve("xl/worksheets", "/xl/tables/t.xml"), "xl/tables/t.xml");
        assert_eq!(resolve("", "xl/workbook.xml"), "xl/workbook.xml");
        assert_eq!(resolve("a", "../../../x"), "x");
        assert_eq!(split_dir("xl/workbook.xml"), ("xl", "workbook.xml"));
        assert_eq!(split_dir("x.xml"), ("", "x.xml"));
    }
}
