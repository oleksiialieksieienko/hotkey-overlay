//! The log on Windows: a file, because a GUI program has no console.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

/// The name of the log of the latest run.
pub const LOG: &str = "log.txt";
const OLD_LOG: &str = "log.old.txt";

/// The log does not grow past this many bytes.
const LIMIT: usize = 1024 * 1024;

/// The last line of a log that reached the limit.
const FULL: &str = "The log reached 1 MB: nothing more is logged\n";

/// The log of this run.
pub struct LogFile {
    file: File,
    /// How many bytes may still be written, with room kept for `FULL`;
    /// `None` once the log is full.
    left: Option<usize>,
}

impl LogFile {
    /// Starts a new log in `dir`, which is created if missing; the log of the
    /// previous run stays as `log.old.txt`.
    pub fn start(dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let log = dir.join(LOG);
        // Fails on the first run, and while another program holds the old log:
        // a new log matters more than the old one.
        let _ = fs::rename(&log, dir.join(OLD_LOG));
        Ok(Self {
            file: File::create(log)?,
            left: Some(LIMIT - FULL.len()),
        })
    }
}

impl Write for LogFile {
    fn write(&mut self, record: &[u8]) -> io::Result<usize> {
        // A record past the limit is dropped, not failed: logging goes on.
        if let Some(left) = self.left {
            self.left = left.checked_sub(record.len());
            match self.left {
                Some(_) => self.file.write_all(record)?,
                None => self.file.write_all(FULL.as_bytes())?,
            }
        }
        Ok(record.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_start_keeps_only_the_previous_log() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("HotkeyOverlay");
        for run in ["first\n", "second\n", "third\n"] {
            let mut log = LogFile::start(&dir).unwrap();
            log.write_all(run.as_bytes()).unwrap();
        }
        let read = |name| fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(read("log.txt"), "third\n");
        assert_eq!(read("log.old.txt"), "second\n");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    }

    #[test]
    fn the_log_stops_at_1_mib_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let mut log = LogFile::start(dir.path()).unwrap();
        let record = format!("{}\n", "x".repeat(999));
        for _ in 0..2000 {
            log.write_all(record.as_bytes()).unwrap();
        }
        let text = fs::read_to_string(dir.path().join("log.txt")).unwrap();
        assert!(text.len() <= 1_048_576, "{}", text.len());
        assert!(text.len() > 1_040_000, "{}", text.len());
        let last = text.lines().last().unwrap();
        assert_eq!(last, "The log reached 1 MB: nothing more is logged");
    }
}
