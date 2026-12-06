//! A read-only view of a whole file. On Unix it is a private read-only
//! memory map: the kernel loads the file into its page cache once, and every
//! process mapping the same file reads those same pages, so N rem-graph
//! daemons (one per project) hold one copy of the model, not N.
//!
//! The install scripts replace a model by writing a new file and renaming it
//! over the old one (a new inode), so a mapped file is never rewritten in
//! place under a running process. A model directory edited by hand must be
//! replaced the same way: a file truncated while mapped faults (SIGBUS) the
//! next process that reads the missing pages.
// ponytail: other platforms read the file into the process (no sharing); map
// it with CreateFileMapping if several Windows daemons make RAM matter.

use std::fs::File;
use std::io;
use std::ops::Deref;
use std::path::Path;

pub(crate) enum FileBytes {
    #[cfg(unix)]
    Mapped(unix::Map),
    Owned(Vec<u8>),
}

impl FileBytes {
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        #[cfg(unix)]
        {
            let len = file.metadata()?.len();
            // An empty file cannot be mapped; it is read (and then rejected
            // by validation) like any other.
            if len > 0 {
                let len = usize::try_from(len)
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "file too large"))?;
                return unix::Map::new(&file, len).map(FileBytes::Mapped);
            }
        }
        let mut bytes = Vec::new();
        io::Read::read_to_end(&mut &file, &mut bytes)?;
        Ok(FileBytes::Owned(bytes))
    }
}

impl Deref for FileBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            #[cfg(unix)]
            FileBytes::Mapped(map) => map.bytes(),
            FileBytes::Owned(bytes) => bytes,
        }
    }
}

#[cfg(unix)]
mod unix {
    use std::fs::File;
    use std::io;
    use std::os::fd::AsRawFd;

    /// A `PROT_READ`, `MAP_PRIVATE` mapping of a whole file, unmapped on drop.
    pub(crate) struct Map {
        ptr: *mut libc::c_void,
        len: usize,
    }

    // SAFETY: the mapping is read-only and owned by this value; sharing a
    // `&[u8]` view of it between threads is sound.
    unsafe impl Send for Map {}
    unsafe impl Sync for Map {}

    impl Map {
        pub(crate) fn new(file: &File, len: usize) -> io::Result<Self> {
            // SAFETY: a fresh read-only private mapping of `len` (> 0) bytes
            // of an open file; the result is checked before use.
            let ptr = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    len,
                    libc::PROT_READ,
                    libc::MAP_PRIVATE,
                    file.as_raw_fd(),
                    0,
                )
            };
            if ptr == libc::MAP_FAILED {
                return Err(io::Error::last_os_error());
            }
            Ok(Self { ptr, len })
        }

        pub(crate) fn bytes(&self) -> &[u8] {
            // SAFETY: `ptr` maps `len` readable bytes until `drop`.
            unsafe { std::slice::from_raw_parts(self.ptr.cast::<u8>(), self.len) }
        }
    }

    impl Drop for Map {
        fn drop(&mut self) {
            // SAFETY: unmaps exactly the region `new` mapped, once.
            unsafe {
                libc::munmap(self.ptr, self.len);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_a_file_and_reads_an_empty_one() {
        let dir = std::env::temp_dir().join(format!("rem-graph-mapped-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (full, empty) = (dir.join("full"), dir.join("empty"));
        std::fs::write(&full, b"abc\x00\xff").unwrap();
        std::fs::write(&empty, b"").unwrap();
        let mapped = FileBytes::open(&full).unwrap();
        assert_eq!(&*mapped, b"abc\x00\xff");
        #[cfg(unix)]
        assert!(matches!(mapped, FileBytes::Mapped(_)));
        assert_eq!(&*FileBytes::open(&empty).unwrap(), b"");
        assert!(FileBytes::open(&dir.join("missing")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
