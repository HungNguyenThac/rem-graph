//! The shared vector segment of a layered store's root (design AD-2): every
//! physical chunk row of the root layer, with the epochs it was born and died
//! at, in one immutable file that every process maps read-only, so the
//! kernel holds one copy of the largest data of the store however many
//! daemons read it (see [`crate::mapped`]).
//!
//! A segment is never changed in place: it is written whole to a temporary
//! file, synced, and renamed over its name, so a mapped segment never shrinks
//! under a reader. A segment truncated by hand while mapped faults (SIGBUS)
//! the process reading the missing pages, as a model file does.
//!
//! Layout, little-endian, every array 64-byte aligned from the file start:
//!
//! ```text
//! header   256 bytes: magic, format version, dim, n rows, m embedded rows,
//!          epoch, oldest pin, rebuild stamp, path count, (offset, length) of
//!          each array, digest
//! vecs     [f32; m * dim]  first, so the writer streams them as it reads
//! norms    [f64; m]        `search::norm` of each, so scores match to the bit
//! ids      [i64; n]        chunk ids, strictly ascending
//! born     [u32; n]
//! died     [u32; n]        0 while the row is live
//! tokens   [u32; n]
//! files    [u32; n]        index into paths
//! embedded [u32; n]        row in vecs and norms, u32::MAX for none
//! paths    per path: u32 byte length, UTF-8 bytes
//! ```
//!
//! The digest is the SHA-256 of the header up to the digest followed by the
//! SHA-256 of everything after the header: a flipped bit anywhere fails it.
// ponytail: other platforms read the file into the process (see `mapped`),
// so each process holds its own copy there.

use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::mapped::FileBytes;
use crate::search::norm;

/// Bumped whenever the layout changes: a segment of another version is not
/// read, and its name differs, so it is built again.
pub const FORMAT_VERSION: u32 = 1;
const MAGIC: &[u8; 8] = b"SGVSEG01";
const HEADER_LEN: usize = 256;
const ALIGN: usize = 64;
/// Offset of the region table in the header, and of the digest after it.
const REGIONS_AT: usize = 64;
const DIGEST_AT: usize = REGIONS_AT + REGIONS * 16;
const REGIONS: usize = 9;
const NO_ROW: u32 = u32::MAX;

/// The file every builder takes before building, so one process builds and
/// the others wait and map its file.
pub const BUILD_LOCK: &str = "build.lock";

/// What a segment was built from: the identity its name and header carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentMeta {
    pub dim: u32,
    /// The root's epoch the rows were read at.
    pub epoch: i64,
    /// The lowest pin on the root when it was built: a reader pinned below
    /// it may miss rows collected before.
    pub oldest_pin: i64,
    /// The rebuild stamp of the store: another build of the index reuses
    /// chunk ids.
    pub built: i64,
}

impl SegmentMeta {
    /// `root-<epoch>-<rev16>.seg`: computable before the segment exists, so
    /// a reader knows the one file it needs and two builders write the same
    /// name. The oldest pin is not part of it: any segment of an epoch serves
    /// every reader at or above the pins it was built under.
    #[must_use]
    pub fn file_name(&self) -> String {
        let mut rev = Sha256::new();
        rev.update(FORMAT_VERSION.to_le_bytes());
        rev.update(self.dim.to_le_bytes());
        rev.update(self.built.to_le_bytes());
        rev.update(self.epoch.to_le_bytes());
        let rev = rev.finalize();
        let hex: String = rev[..8].iter().map(|b| format!("{b:02x}")).collect();
        format!("root-{}-{hex}.seg", self.epoch)
    }
}

/// Why a segment file is not used.
#[derive(Debug, thiserror::Error)]
pub enum Invalid {
    #[error("cannot read the segment: {0}")]
    Io(#[from] io::Error),
    #[error("not a vector segment")]
    Magic,
    #[error("segment format {0}, expected {FORMAT_VERSION}")]
    Version(u32),
    #[error("segment of width {got}, the model's is {want}")]
    Dim { got: u32, want: u32 },
    #[error("segment of {what} {got}, expected {want}")]
    Identity {
        what: &'static str,
        got: i64,
        want: i64,
    },
    #[error("segment layout does not match its size: {0}")]
    Size(&'static str),
    #[error("segment contents are inconsistent: {0}")]
    Layout(&'static str),
    #[error("segment digest mismatch")]
    Digest,
}

impl Invalid {
    /// The check that failed, as `status --json` reports it.
    #[must_use]
    pub fn step(&self) -> &'static str {
        match self {
            Invalid::Io(_) => "io",
            Invalid::Magic => "magic",
            Invalid::Version(_) => "version",
            Invalid::Dim { .. } => "dim",
            Invalid::Identity { .. } => "identity",
            Invalid::Size(_) => "size",
            Invalid::Layout(_) => "layout",
            Invalid::Digest => "digest",
        }
    }
}

/// Where one array lies in the file.
#[derive(Debug, Clone, Copy, Default)]
struct Region {
    offset: usize,
    len: usize,
}

/// Region order in the header table.
#[derive(Clone, Copy)]
enum R {
    Vecs,
    Norms,
    Ids,
    Born,
    Died,
    Tokens,
    Files,
    Embedded,
    Paths,
}

/// Writes one segment by streaming rows into a temporary file, then renames
/// it into place ([`Self::finish`]). The embeddings go straight to the file;
/// only the per-row columns, a few bytes a row, are kept until the end.
pub struct SegmentWriter {
    /// `None` once [`Self::finish`] closed the file.
    out: Option<BufWriter<File>>,
    body: Sha256,
    written: usize,
    tmp: PathBuf,
    dest: PathBuf,
    meta: SegmentMeta,
    ids: Vec<i64>,
    born: Vec<u32>,
    died: Vec<u32>,
    tokens: Vec<u32>,
    files: Vec<u32>,
    embedded: Vec<u32>,
    norms: Vec<f64>,
    paths: Vec<String>,
    path_of: std::collections::HashMap<String, u32>,
    floats: Vec<f32>,
}

impl SegmentWriter {
    /// Start the segment `meta` names in `dir`, written to
    /// `.<name>.<pid>.tmp` there until [`Self::finish`].
    pub fn create(dir: &Path, meta: SegmentMeta) -> io::Result<Self> {
        let name = meta.file_name();
        let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)?;
        let mut out = BufWriter::with_capacity(1 << 20, file);
        out.write_all(&[0; HEADER_LEN])?;
        Ok(Self {
            out: Some(out),
            body: Sha256::new(),
            written: HEADER_LEN,
            tmp,
            dest: dir.join(name),
            meta,
            ids: Vec::new(),
            born: Vec::new(),
            died: Vec::new(),
            tokens: Vec::new(),
            files: Vec::new(),
            embedded: Vec::new(),
            norms: Vec::new(),
            paths: Vec::new(),
            path_of: std::collections::HashMap::new(),
            floats: Vec::new(),
        })
    }

    fn body(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.out
            .as_mut()
            .expect("open until finish")
            .write_all(bytes)?;
        self.body.update(bytes);
        self.written += bytes.len();
        Ok(())
    }

    fn pad(&mut self) -> io::Result<usize> {
        let to = self.written.next_multiple_of(ALIGN);
        self.body(&vec![0; to - self.written])?;
        Ok(to)
    }

    /// Add one row. `ids` must come strictly ascending; `vec` is the
    /// embedding's little-endian bytes, empty for a chunk cut without a
    /// model; `died` is `None` while the row is live.
    pub fn push(
        &mut self,
        id: i64,
        path: &str,
        token_count: u32,
        born: i64,
        died: Option<i64>,
        vec: &[u8],
    ) -> io::Result<()> {
        let bad = |what| io::Error::new(io::ErrorKind::InvalidInput, what);
        if self.ids.last().is_some_and(|last| *last >= id) {
            return Err(bad("segment rows must come in ascending id"));
        }
        let epoch = |e: i64| u32::try_from(e).ok().filter(|e| *e > 0);
        let born = epoch(born).ok_or_else(|| bad("epoch out of range"))?;
        let died = match died {
            None => 0,
            Some(died) => epoch(died).ok_or_else(|| bad("epoch out of range"))?,
        };
        let row = if vec.is_empty() {
            NO_ROW
        } else if vec.len() == self.meta.dim as usize * 4 {
            self.floats.clear();
            self.floats.extend(
                vec.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| f32::from_le_bytes(*b)),
            );
            let n = norm(&self.floats);
            self.norms.push(n);
            self.body(vec)?;
            u32::try_from(self.norms.len() - 1).map_err(|_| bad("too many rows"))?
        } else {
            return Err(bad("embedding of another width"));
        };
        let file = match self.path_of.get(path) {
            Some(file) => *file,
            None => {
                let file = u32::try_from(self.paths.len()).map_err(|_| bad("too many paths"))?;
                self.paths.push(path.to_string());
                self.path_of.insert(path.to_string(), file);
                file
            }
        };
        self.ids.push(id);
        self.born.push(born);
        self.died.push(died);
        self.tokens.push(token_count);
        self.files.push(file);
        self.embedded.push(row);
        Ok(())
    }

    /// Write the columns and the header, sync the file, rename it into
    /// place and sync the directory. Returns the segment's path.
    pub fn finish(mut self) -> io::Result<PathBuf> {
        let mut regions = [Region::default(); REGIONS];
        regions[R::Vecs as usize] = Region {
            offset: HEADER_LEN,
            len: self.written - HEADER_LEN,
        };
        let mut region = |w: &mut Self, at: R, bytes: Vec<u8>| -> io::Result<()> {
            let offset = w.pad()?;
            w.body(&bytes)?;
            regions[at as usize] = Region {
                offset,
                len: bytes.len(),
            };
            Ok(())
        };
        let le = |v: &[u32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let norms = self.norms.iter().flat_map(|x| x.to_le_bytes()).collect();
        let ids = self.ids.iter().flat_map(|x| x.to_le_bytes()).collect();
        let (born, died, tokens) = (le(&self.born), le(&self.died), le(&self.tokens));
        let (files, embedded) = (le(&self.files), le(&self.embedded));
        let mut paths = Vec::new();
        for path in &self.paths {
            let len = u32::try_from(path.len())
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path too long"))?;
            paths.extend(len.to_le_bytes());
            paths.extend(path.as_bytes());
        }
        region(&mut self, R::Norms, norms)?;
        region(&mut self, R::Ids, ids)?;
        region(&mut self, R::Born, born)?;
        region(&mut self, R::Died, died)?;
        region(&mut self, R::Tokens, tokens)?;
        region(&mut self, R::Files, files)?;
        region(&mut self, R::Embedded, embedded)?;
        region(&mut self, R::Paths, paths)?;

        let header = header(
            &self.meta,
            self.ids.len(),
            self.norms.len(),
            self.paths.len(),
            &regions,
            &self.body.clone().finalize(),
        );
        let mut file = self
            .out
            .take()
            .expect("open until finish")
            .into_inner()
            .map_err(io::IntoInnerError::into_error)?;
        io::Seek::seek(&mut file, io::SeekFrom::Start(0))?;
        file.write_all(&header)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&self.tmp, &self.dest)?;
        sync_dir(self.dest.parent().unwrap_or(Path::new(".")))?;
        Ok(self.dest.clone())
    }
}

impl Drop for SegmentWriter {
    /// A writer dropped before [`SegmentWriter::finish`] leaves no
    /// temporary file; after it, the file is already renamed away.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.tmp);
    }
}

fn header(
    meta: &SegmentMeta,
    n: usize,
    m: usize,
    paths: usize,
    regions: &[Region; REGIONS],
    body_digest: &[u8],
) -> [u8; HEADER_LEN] {
    let mut h = [0u8; HEADER_LEN];
    h[..8].copy_from_slice(MAGIC);
    h[8..12].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
    h[12..16].copy_from_slice(&meta.dim.to_le_bytes());
    h[16..24].copy_from_slice(&(n as u64).to_le_bytes());
    h[24..32].copy_from_slice(&(m as u64).to_le_bytes());
    h[32..40].copy_from_slice(&meta.epoch.to_le_bytes());
    h[40..48].copy_from_slice(&meta.oldest_pin.to_le_bytes());
    h[48..56].copy_from_slice(&meta.built.to_le_bytes());
    h[56..64].copy_from_slice(&(paths as u64).to_le_bytes());
    for (i, r) in regions.iter().enumerate() {
        let at = REGIONS_AT + i * 16;
        h[at..at + 8].copy_from_slice(&(r.offset as u64).to_le_bytes());
        h[at + 8..at + 16].copy_from_slice(&(r.len as u64).to_le_bytes());
    }
    let digest = digest(&h[..DIGEST_AT], body_digest);
    h[DIGEST_AT..DIGEST_AT + 32].copy_from_slice(&digest);
    h
}

fn digest(head: &[u8], body_digest: &[u8]) -> [u8; 32] {
    let mut d = Sha256::new();
    d.update(head);
    d.update(body_digest);
    d.finalize().into()
}

fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// One mapped, checked segment. Its arrays are read in place.
pub struct Segment {
    bytes: FileBytes,
    path: PathBuf,
    meta: SegmentMeta,
    n: usize,
    m: usize,
    regions: [Region; REGIONS],
    paths: Vec<Box<str>>,
}

impl std::fmt::Debug for Segment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Segment")
            .field("path", &self.path)
            .field("meta", &self.meta)
            .field("rows", &self.n)
            .finish_non_exhaustive()
    }
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("8 bytes"))
}

impl Segment {
    /// Map the segment at `path` and check it, cheapest check first: magic
    /// and version, width, identity (`epoch`, `built`), sizes and layout,
    /// then the digest of the whole file. Any failure leaves it unused.
    pub fn open(path: &Path, dim: u32, epoch: i64, built: i64) -> Result<Self, Invalid> {
        let bytes = FileBytes::open(path)?;
        let b: &[u8] = &bytes;
        if b.len() < HEADER_LEN || &b[..8] != MAGIC {
            return Err(Invalid::Magic);
        }
        let version = u32_at(b, 8);
        if version != FORMAT_VERSION {
            return Err(Invalid::Version(version));
        }
        let got_dim = u32_at(b, 12);
        if got_dim != dim {
            return Err(Invalid::Dim {
                got: got_dim,
                want: dim,
            });
        }
        let meta = SegmentMeta {
            dim,
            epoch: u64_at(b, 32) as i64,
            oldest_pin: u64_at(b, 40) as i64,
            built: u64_at(b, 48) as i64,
        };
        for (what, got, want) in [("epoch", meta.epoch, epoch), ("build", meta.built, built)] {
            if got != want {
                return Err(Invalid::Identity { what, got, want });
            }
        }
        let count = |at| usize::try_from(u64_at(b, at)).map_err(|_| Invalid::Size("count"));
        let (n, m, npaths) = (count(16)?, count(24)?, count(56)?);
        let mut regions = [Region::default(); REGIONS];
        for (i, r) in regions.iter_mut().enumerate() {
            let at = REGIONS_AT + i * 16;
            *r = Region {
                offset: usize::try_from(u64_at(b, at)).map_err(|_| Invalid::Size("offset"))?,
                len: usize::try_from(u64_at(b, at + 8)).map_err(|_| Invalid::Size("length"))?,
            };
        }
        let want_len = |at: R, len: Option<usize>| -> Result<(), Invalid> {
            let r = regions[at as usize];
            let in_file = r.offset >= HEADER_LEN
                && r.offset % ALIGN == 0
                && r.offset
                    .checked_add(r.len)
                    .is_some_and(|end| end <= b.len());
            if !in_file || len.is_some_and(|len| Some(len) != Some(r.len)) {
                return Err(Invalid::Size("array"));
            }
            Ok(())
        };
        let mul = |a: usize, k: usize| a.checked_mul(k).ok_or(Invalid::Size("count"));
        want_len(R::Vecs, Some(mul(mul(m, dim as usize)?, 4)?))?;
        want_len(R::Norms, Some(mul(m, 8)?))?;
        want_len(R::Ids, Some(mul(n, 8)?))?;
        for at in [R::Born, R::Died, R::Tokens, R::Files, R::Embedded] {
            want_len(at, Some(mul(n, 4)?))?;
        }
        want_len(R::Paths, None)?;
        let paths_end = regions[R::Paths as usize].offset + regions[R::Paths as usize].len;
        if paths_end != b.len() {
            return Err(Invalid::Size("file length"));
        }
        // Read in place: the arrays must sit at their types' alignment in
        // memory (a mapping is page-aligned; a read-in copy may not be), and
        // the file is little-endian.
        if cfg!(target_endian = "big") || b.as_ptr().align_offset(8) != 0 {
            return Err(Invalid::Layout("alignment"));
        }
        let body = Sha256::digest(&b[HEADER_LEN..]);
        if digest(&b[..DIGEST_AT], &body) != b[DIGEST_AT..DIGEST_AT + 32] {
            return Err(Invalid::Digest);
        }
        let paths = decode_paths(&b[regions[R::Paths as usize].offset..paths_end], npaths)?;
        let segment = Self {
            path: path.to_path_buf(),
            meta,
            n,
            m,
            regions,
            paths,
            bytes,
        };
        segment.check_rows()?;
        Ok(segment)
    }

    /// The cheap checks of [`Self::open`] without mapping the file or
    /// reading past its header: magic, version, width, identity, and that
    /// the file is as long as its header says. Returns the oldest pin it was
    /// built under and its size. For a report (`status`), not for a read.
    pub fn peek(path: &Path, dim: u32, epoch: i64, built: i64) -> Result<(i64, u64), Invalid> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut b = [0u8; HEADER_LEN];
        io::Read::read_exact(&mut file, &mut b).map_err(|_| Invalid::Magic)?;
        if &b[..8] != MAGIC {
            return Err(Invalid::Magic);
        }
        let version = u32_at(&b, 8);
        if version != FORMAT_VERSION {
            return Err(Invalid::Version(version));
        }
        let got = u32_at(&b, 12);
        if got != dim {
            return Err(Invalid::Dim { got, want: dim });
        }
        for (what, got, want) in [
            ("epoch", u64_at(&b, 32) as i64, epoch),
            ("build", u64_at(&b, 48) as i64, built),
        ] {
            if got != want {
                return Err(Invalid::Identity { what, got, want });
            }
        }
        let paths = REGIONS_AT + R::Paths as usize * 16;
        let end = u64_at(&b, paths).checked_add(u64_at(&b, paths + 8));
        if end != Some(len) {
            return Err(Invalid::Size("file length"));
        }
        Ok((u64_at(&b, 40) as i64, len))
    }

    /// Every index a scan follows stays in bounds and ids ascend, so a read
    /// never panics and a lookup by id is a binary search.
    fn check_rows(&self) -> Result<(), Invalid> {
        if !self.ids().is_sorted_by(|a, b| a < b) {
            return Err(Invalid::Layout("ids not ascending"));
        }
        if self.files().iter().any(|f| *f as usize >= self.paths.len()) {
            return Err(Invalid::Layout("file index"));
        }
        if self
            .embedded()
            .iter()
            .any(|e| *e != NO_ROW && *e as usize >= self.m)
        {
            return Err(Invalid::Layout("embedding row"));
        }
        Ok(())
    }

    fn array<T: Copy>(&self, at: R, count: usize) -> &[T] {
        let r = self.regions[at as usize];
        let bytes = &self.bytes[r.offset..r.offset + r.len];
        debug_assert_eq!(bytes.len(), count * size_of::<T>());
        // SAFETY: `open` checked the region lies in the file with exactly
        // `count` elements, starts 64-byte aligned from a base aligned to 8
        // (the largest alignment of the element types), and that the host is
        // little-endian like the file. Every bit pattern is a valid `T` for
        // the integer and float types read here, and the bytes live as long
        // as `self`.
        unsafe { std::slice::from_raw_parts(bytes.as_ptr().cast::<T>(), count) }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn meta(&self) -> SegmentMeta {
        self.meta
    }

    /// The file's size in bytes.
    #[must_use]
    pub fn len_bytes(&self) -> usize {
        self.bytes.len()
    }

    #[must_use]
    pub fn ids(&self) -> &[i64] {
        self.array(R::Ids, self.n)
    }

    #[must_use]
    pub fn born(&self) -> &[u32] {
        self.array(R::Born, self.n)
    }

    /// 0 while a row is live.
    #[must_use]
    pub fn died(&self) -> &[u32] {
        self.array(R::Died, self.n)
    }

    #[must_use]
    pub fn tokens(&self) -> &[u32] {
        self.array(R::Tokens, self.n)
    }

    /// Each row's file, an index into [`Self::paths`].
    #[must_use]
    pub fn files(&self) -> &[u32] {
        self.array(R::Files, self.n)
    }

    fn embedded(&self) -> &[u32] {
        self.array(R::Embedded, self.n)
    }

    #[must_use]
    pub fn paths(&self) -> &[Box<str>] {
        &self.paths
    }

    /// Row `i`'s embedding with its norm; `None` for a chunk cut without a
    /// model.
    #[must_use]
    pub fn embedding(&self, i: usize) -> Option<(&[f32], f64)> {
        let row = self.embedded()[i];
        if row == NO_ROW {
            return None;
        }
        let (row, dim) = (row as usize, self.meta.dim as usize);
        let vecs = self.array::<f32>(R::Vecs, self.m * dim);
        let norms = self.array::<f64>(R::Norms, self.m);
        Some((&vecs[row * dim..(row + 1) * dim], norms[row]))
    }
}

fn decode_paths(mut b: &[u8], count: usize) -> Result<Vec<Box<str>>, Invalid> {
    let mut out = Vec::with_capacity(count.min(b.len() / 4));
    for _ in 0..count {
        let len = b
            .get(..4)
            .map(|l| u32::from_le_bytes(l.try_into().expect("4 bytes")) as usize)
            .ok_or(Invalid::Layout("path table"))?;
        let s = b.get(4..4 + len).ok_or(Invalid::Layout("path table"))?;
        out.push(
            std::str::from_utf8(s)
                .map_err(|_| Invalid::Layout("path table"))?
                .into(),
        );
        b = &b[4 + len..];
    }
    if !b.is_empty() {
        return Err(Invalid::Layout("path table"));
    }
    Ok(out)
}

/// Take `dir`'s [`BUILD_LOCK`] exclusively, waiting up to `wait`. `None`
/// when another process held it all that time. Released when the file is
/// dropped.
pub fn lock_build(dir: &Path, wait: Duration) -> io::Result<Option<File>> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(BUILD_LOCK))?;
    let deadline = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
            Err(std::fs::TryLockError::Error(error)) => return Err(error),
        }
    }
}

/// Parse the root epoch out of a segment file name `root-<epoch>-<rev16>.seg`.
fn parse_epoch(name: &str) -> Option<i64> {
    let rest = name.strip_prefix("root-")?.strip_suffix(".seg")?;
    let (epoch_str, rev) = rest.split_once('-')?;
    if rev.len() != 16 || !rev.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let epoch: i64 = epoch_str.parse().ok()?;
    (epoch >= 1).then_some(epoch)
}

/// List candidate segment files in `dir` matching `(dim, built, FORMAT_VERSION)`
/// with `1 <= epoch <= max_epoch`, ordered by `epoch` descending (newest base
/// segment first). Returns an empty list if `dir` does not exist.
pub fn list_candidates(
    dir: &Path,
    dim: u32,
    max_epoch: i64,
    built: i64,
) -> io::Result<Vec<(i64, PathBuf)>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut candidates = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(epoch) = parse_epoch(name) else {
            continue;
        };
        if epoch > max_epoch {
            continue;
        }
        let expected = SegmentMeta {
            dim,
            epoch,
            oldest_pin: 0,
            built,
        }
        .file_name();
        if name == expected {
            candidates.push((epoch, entry.path()));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Ok(candidates)
}

/// Remove from `dir` every segment but `keep` (`None`: every one) and every
/// temporary file. Only for a caller holding the [`BUILD_LOCK`]: a builder
/// writes its temporary file under it, so any one found then was left by a
/// process that died. A removed segment another process maps stays readable
/// to it until it unmaps.
pub fn remove_others(dir: &Path, keep: Option<&Path>) -> io::Result<usize> {
    let mut removed = 0;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let segment = name.starts_with("root-") && name.ends_with(".seg");
        let tmp = name.starts_with(".root-") && name.ends_with(".tmp");
        if (segment || tmp) && keep.is_none_or(|keep| keep != entry.path()) {
            match std::fs::remove_file(entry.path()) {
                Ok(()) => removed += 1,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIM: u32 = 4;
    const META: SegmentMeta = SegmentMeta {
        dim: DIM,
        epoch: 7,
        oldest_pin: 3,
        built: 1234,
    };

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn dir(tag: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("rem-graph-seg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn bytes(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    /// Rows: (id, path, tokens, born, died, vec).
    fn write(dir: &Path) -> PathBuf {
        let mut w = SegmentWriter::create(dir, META).unwrap();
        w.push(3, "a.rs", 5, 1, None, &bytes(&[1.0, 2.0, 3.0, 4.0]))
            .unwrap();
        w.push(8, "b.rs", 6, 2, Some(5), &[]).unwrap();
        w.push(9, "a.rs", 7, 4, None, &bytes(&[0.5, -1.0, 0.0, 2.0]))
            .unwrap();
        w.finish().unwrap()
    }

    #[test]
    fn a_written_segment_reads_back_every_column() {
        let d = dir("roundtrip");
        let path = write(&d.0);
        assert_eq!(path, d.0.join(META.file_name()));
        assert!(META.file_name().starts_with("root-7-"));
        let s = Segment::open(&path, DIM, 7, 1234).unwrap();
        assert_eq!(s.meta(), META);
        assert_eq!(s.ids(), [3, 8, 9]);
        assert_eq!(s.born(), [1, 2, 4]);
        assert_eq!(s.died(), [0, 5, 0]);
        assert_eq!(s.tokens(), [5, 6, 7]);
        assert_eq!(s.files(), [0, 1, 0]);
        assert_eq!(&*s.paths()[1], "b.rs");
        let (v, n) = s.embedding(2).unwrap();
        assert_eq!(v, [0.5, -1.0, 0.0, 2.0]);
        assert_eq!(n.to_bits(), norm(&[0.5, -1.0, 0.0, 2.0]).to_bits());
        assert!(s.embedding(1).is_none());
        // Nothing but the segment is left in the directory.
        let names: Vec<_> = std::fs::read_dir(&d.0)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    #[test]
    fn an_empty_segment_is_a_file_that_maps() {
        let d = dir("empty");
        let path = SegmentWriter::create(&d.0, META).unwrap().finish().unwrap();
        let s = Segment::open(&path, DIM, 7, 1234).unwrap();
        assert!(s.ids().is_empty() && s.paths().is_empty());
        assert!(s.len_bytes() >= HEADER_LEN);
    }

    /// Design 3.7: every check fails closed, and names the step.
    #[test]
    fn a_segment_that_fails_a_check_is_refused() {
        let d = dir("refused");
        let path = write(&d.0);
        let step =
            |p: &Path, dim, epoch, built| Segment::open(p, dim, epoch, built).unwrap_err().step();
        assert_eq!(step(&path, 8, 7, 1234), "dim");
        assert_eq!(step(&path, DIM, 8, 1234), "identity");
        assert_eq!(step(&path, DIM, 7, 99), "identity");
        assert_eq!(step(&d.0.join("missing.seg"), DIM, 7, 1234), "io");
        let original = std::fs::read(&path).unwrap();
        let variant = |name: &str, edit: &dyn Fn(&mut Vec<u8>)| {
            let mut b = original.clone();
            edit(&mut b);
            let p = d.0.join(name);
            std::fs::write(&p, b).unwrap();
            p
        };
        let cut = variant("cut.seg", &|b| b.truncate(b.len() - 3));
        assert_eq!(step(&cut, DIM, 7, 1234), "size");
        let flipped = variant("flip.seg", &|b| b[HEADER_LEN + 5] ^= 1);
        assert_eq!(step(&flipped, DIM, 7, 1234), "digest");
        let pin = variant("pin.seg", &|b| b[40] ^= 1);
        assert_eq!(step(&pin, DIM, 7, 1234), "digest");
        let magic = variant("magic.seg", &|b| b[0] = b'X');
        assert_eq!(step(&magic, DIM, 7, 1234), "magic");
        let version = variant("version.seg", &|b| b[8] = 9);
        assert_eq!(step(&version, DIM, 7, 1234), "version");
        let empty = variant("empty.seg", &|b| b.clear());
        assert_eq!(step(&empty, DIM, 7, 1234), "magic");
        // The header-only check agrees on what it reads, and misses a
        // flipped body bit only the digest finds.
        let peek = |p: &Path, dim| Segment::peek(p, dim, 7, 1234).map_err(|e| e.step());
        let size = original.len() as u64;
        assert_eq!(peek(&path, DIM), Ok((3, size)));
        assert_eq!(peek(&path, 8), Err("dim"));
        assert_eq!(peek(&cut, DIM), Err("size"));
        assert_eq!(peek(&magic, DIM), Err("magic"));
        assert_eq!(peek(&empty, DIM), Err("magic"));
        assert_eq!(peek(&flipped, DIM), Ok((3, size)));
    }

    #[test]
    fn a_writer_refuses_rows_out_of_order_or_of_another_width() {
        let d = dir("push");
        let mut w = SegmentWriter::create(&d.0, META).unwrap();
        w.push(5, "a.rs", 1, 1, None, &[]).unwrap();
        assert!(w.push(5, "a.rs", 1, 1, None, &[]).is_err());
        assert!(w.push(6, "a.rs", 1, 1, None, &[0; 3]).is_err());
        assert!(w.push(6, "a.rs", 1, 0, None, &[]).is_err());
        drop(w);
        // A writer dropped unfinished leaves nothing behind.
        assert_eq!(std::fs::read_dir(&d.0).unwrap().count(), 0);
    }

    #[test]
    fn cleaning_keeps_one_segment_and_drops_temporary_files() {
        let d = dir("clean");
        let keep = write(&d.0);
        for name in [
            "root-1-00.seg",
            ".root-9-aa.seg.42.tmp",
            "build.lock",
            "other",
        ] {
            std::fs::write(d.0.join(name), b"x").unwrap();
        }
        let _lock = lock_build(&d.0, Duration::ZERO).unwrap().unwrap();
        assert_eq!(remove_others(&d.0, Some(&keep)).unwrap(), 2);
        let mut names: Vec<_> = std::fs::read_dir(&d.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["build.lock", "other", META.file_name().as_str()]);
        assert_eq!(remove_others(&d.0, None).unwrap(), 1);
    }

    #[test]
    fn the_build_lock_is_held_by_one_holder_at_a_time() {
        let d = dir("lock");
        let held = lock_build(&d.0, Duration::ZERO).unwrap();
        assert!(held.is_some());
        let started = Instant::now();
        assert!(
            lock_build(&d.0, Duration::from_millis(120))
                .unwrap()
                .is_none()
        );
        assert!(started.elapsed() >= Duration::from_millis(120));
        drop(held);
        assert!(lock_build(&d.0, Duration::ZERO).unwrap().is_some());
    }

    #[test]
    fn list_candidates_orders_matching_segments_descending_and_ignores_others() {
        let d = dir("candidates");
        let missing = d.0.join("does-not-exist");
        assert!(list_candidates(&missing, DIM, 10, 1234).unwrap().is_empty());

        let meta = |dim, epoch, built| SegmentMeta {
            dim,
            epoch,
            oldest_pin: 1,
            built,
        };
        let p2 = SegmentWriter::create(&d.0, meta(DIM, 2, 1234))
            .unwrap()
            .finish()
            .unwrap();
        let p7 = SegmentWriter::create(&d.0, meta(DIM, 7, 1234))
            .unwrap()
            .finish()
            .unwrap();
        // Above max_epoch, wrong built, wrong dim, and junk names are ignored.
        let _p9 = SegmentWriter::create(&d.0, meta(DIM, 9, 1234))
            .unwrap()
            .finish()
            .unwrap();
        let _other_build = SegmentWriter::create(&d.0, meta(DIM, 5, 9999))
            .unwrap()
            .finish()
            .unwrap();
        let _other_dim = SegmentWriter::create(&d.0, meta(DIM + 1, 6, 1234))
            .unwrap()
            .finish()
            .unwrap();
        std::fs::write(d.0.join(".root-4-0123456789abcdef.seg.1.tmp"), b"x").unwrap();
        std::fs::write(d.0.join("root-3-0000000000000000.seg"), b"x").unwrap();
        std::fs::write(d.0.join(BUILD_LOCK), b"").unwrap();

        let found = list_candidates(&d.0, DIM, 7, 1234).unwrap();
        assert_eq!(found, vec![(7, p7), (2, p2)]);
    }
}
