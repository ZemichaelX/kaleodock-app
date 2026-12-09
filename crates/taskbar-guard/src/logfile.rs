//! A size-capped log file that rotates. Logs stay on the PC: nothing here
//! sends anything anywhere.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Appends to `<dir>/<name>.log`. When the file passes `max_bytes` it becomes
/// `<name>.1.log`, the old `.1` becomes `.2`, and so on up to `keep` files.
/// Disk use is capped at roughly `max_bytes * (keep + 1)`.
#[derive(Debug)]
pub struct RotatingFile {
    dir: PathBuf,
    name: String,
    max_bytes: u64,
    keep: u32,
    file: Option<File>,
    written: u64,
}

impl RotatingFile {
    pub fn open(dir: &Path, name: &str, max_bytes: u64, keep: u32) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let mut log = Self {
            dir: dir.to_path_buf(),
            name: name.to_owned(),
            max_bytes,
            keep,
            file: None,
            written: 0,
        };
        log.reopen()?;
        Ok(log)
    }

    /// Path of the live file, for diagnostics.
    #[must_use]
    pub fn current_path(&self) -> PathBuf {
        self.numbered(0)
    }

    fn numbered(&self, index: u32) -> PathBuf {
        if index == 0 {
            self.dir.join(format!("{}.log", self.name))
        } else {
            self.dir.join(format!("{}.{index}.log", self.name))
        }
    }

    fn reopen(&mut self) -> io::Result<()> {
        let path = self.current_path();
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        self.written = file.metadata()?.len();
        self.file = Some(file);
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file = None;
        let _ = fs::remove_file(self.numbered(self.keep));
        for index in (0..self.keep).rev() {
            let from = self.numbered(index);
            if from.exists() {
                fs::rename(&from, self.numbered(index + 1))?;
            }
        }
        self.reopen()
    }
}

impl Write for RotatingFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.written >= self.max_bytes {
            self.rotate()?;
        }
        let Some(file) = self.file.as_mut() else {
            return Err(io::Error::other("log file is closed"));
        };
        let written = file.write(buf)?;
        self.written += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), File::flush)
    }
}

/// The last `max_lines` lines of the live log, for "Copy diagnostics".
pub fn tail(path: &Path, max_lines: usize) -> io::Result<String> {
    let text = fs::read_to_string(path)?;
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    Ok(lines[start..].join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_and_caps_the_number_of_files() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut log = RotatingFile::open(dir.path(), "kaleo", 10, 2)?;
        for _ in 0..10 {
            log.write_all(b"0123456789\n")?;
        }
        log.flush()?;
        let mut names: Vec<String> = fs::read_dir(dir.path())?
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["kaleo.1.log", "kaleo.2.log", "kaleo.log"]);
        Ok(())
    }

    #[test]
    fn appends_across_reopen_and_tails() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        {
            let mut log = RotatingFile::open(dir.path(), "w", 1_000, 1)?;
            log.write_all(b"one\ntwo\n")?;
        }
        let mut log = RotatingFile::open(dir.path(), "w", 1_000, 1)?;
        log.write_all(b"three\n")?;
        log.flush()?;
        assert_eq!(tail(&log.current_path(), 2)?, "two\nthree");
        Ok(())
    }
}
