//! Drop `daemon.log` entries older than the retention window.

use std::fs::OpenOptions;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Remove the entries of `log` dated before `keep_from` (`YYYY-MM-DD`). Entries
/// are appended in time order, so everything before the first one on or after
/// that day goes, including its continuation lines. A log with no dated line is
/// left alone.
///
/// The file is rewritten in place rather than replaced: the daemon's stderr
/// holds it open in append mode and must keep writing to the same file.
// ponytail: a line appended while this rewrites is lost. Rotate to dated files
// if the log ever has to be complete.
pub(crate) fn prune_log(log: &Path, keep_from: &str) -> io::Result<()> {
    let mut file = match OpenOptions::new().read(true).write(true).open(log) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;

    let mut offset = 0;
    let mut dated = false;
    let cut = bytes
        .split_inclusive(|byte| *byte == b'\n')
        .find_map(|line| {
            let start = offset;
            offset += line.len();
            let date = line_date(line)?;
            dated = true;
            (date >= keep_from.as_bytes()).then_some(start)
        });
    let cut = match cut {
        Some(cut) => cut,
        None if dated => bytes.len(),
        None => 0,
    };
    if cut == 0 {
        return Ok(());
    }
    file.seek(SeekFrom::Start(0))?;
    file.write_all(&bytes[cut..])?;
    file.set_len((bytes.len() - cut) as u64)
}

/// The `YYYY-MM-DD` a log line starts with, past any terminal colour codes.
fn line_date(line: &[u8]) -> Option<&[u8]> {
    let mut rest = line;
    while let Some(code) = rest.strip_prefix(b"\x1b[") {
        let end = code.iter().position(u8::is_ascii_alphabetic)?;
        rest = &code[end + 1..];
    }
    let date = rest.get(..10)?;
    let shaped = date.iter().enumerate().all(|(index, byte)| match index {
        4 | 7 => *byte == b'-',
        _ => byte.is_ascii_digit(),
    });
    (shaped && rest.get(10) == Some(&b'T')).then_some(date)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_entries_older_than_the_window_are_removed() {
        let path = std::env::temp_dir().join(format!("sg-log-prune-{}", std::process::id()));
        let old = "\x1b[2m2026-11-01T10:00:00+07:00\x1b[0m old\n  its continuation\n";
        let kept = "\x1b[2m2026-11-20T00:00:00+07:00\x1b[0m kept\n  panic detail\n\
                    2026-11-27T09:00:00Z new\n";
        let read = || std::fs::read_to_string(&path).unwrap();

        std::fs::write(&path, format!("{old}{kept}")).unwrap();
        prune_log(&path, "2026-11-20").unwrap();
        assert_eq!(read(), kept);
        prune_log(&path, "2026-11-20").unwrap();
        assert_eq!(read(), kept, "nothing left to remove");

        // An append-mode writer opened before the rewrite lands after the tail.
        let mut writer = OpenOptions::new().append(true).open(&path).unwrap();
        std::fs::write(&path, format!("{old}{kept}")).unwrap();
        prune_log(&path, "2026-11-20").unwrap();
        writer.write_all(b"after\n").unwrap();
        assert_eq!(read(), format!("{kept}after\n"));

        prune_log(&path, "2027-01-01").unwrap();
        assert_eq!(read(), "", "every entry is older");
        std::fs::write(&path, "no dates here\n").unwrap();
        prune_log(&path, "2027-01-01").unwrap();
        assert_eq!(read(), "no dates here\n");

        std::fs::remove_file(&path).unwrap();
        prune_log(&path, "2027-01-01").expect("a missing log is fine");
    }
}
