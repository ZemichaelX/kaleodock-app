//! Claude Code usage: how many tokens Claude Code used on this PC, from the
//! logs it keeps itself in the user's folder.
//!
//! Only the time, the size and the number of each answer are taken out of
//! them. What was written stays where it is: it is neither kept nor logged,
//! and nothing goes online.

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
/// Every time zone's days are made of whole quarters.
pub const QUARTER: i64 = 15 * MINUTE;
/// This week and the one before, and the day that began.
const KEEP: i64 = 15 * 24 * HOUR;
/// Claude's limits count in blocks of five hours.
const BLOCK: i64 = 5 * HOUR;
/// The logs are looked for again after this long.
const AGAIN: Duration = Duration::from_secs(10);

/// What an answer took. The parts read again from the cache are far more
/// than the rest and count far less, so they stand apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Took {
    pub tokens: u64,
    pub cached: u64,
}

impl Took {
    fn add(&mut self, more: Self) {
        self.tokens += more.tokens;
        self.cached += more.cached;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    /// ms since 1970.
    pub from: i64,
    pub to: i64,
    pub took: Took,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reading {
    /// Claude Code has been used on this PC.
    pub found: bool,
    /// By the quarter of an hour, ms since 1970.
    pub quarters: Vec<(i64, Took)>,
    /// The five hours going on.
    pub block: Option<Block>,
}

#[derive(Deserialize)]
struct Line {
    timestamp: String,
    #[serde(rename = "requestId", default)]
    request: Option<String>,
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    id: Option<String>,
    usage: Usage,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(rename = "input_tokens", default)]
    input: u64,
    #[serde(rename = "output_tokens", default)]
    output: u64,
    #[serde(rename = "cache_creation_input_tokens", default)]
    stored: u64,
    #[serde(rename = "cache_read_input_tokens", default)]
    cached: u64,
}

/// "2026-12-22T21:15:03.123Z" in ms since 1970.
fn time(text: &str) -> Option<i64> {
    let part = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let (hour, minute, second) = (part(11, 13)?, part(14, 16)?, part(17, 19)?);
    if !text.ends_with('Z') || !(1..=12).contains(&month) {
        return None;
    }
    // Days since 1970, with the year starting in March.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    Some((((days * 24 + hour) * 60 + minute) * 60 + second) * 1000)
}

/// An answer's number, time and size, when the line is one.
fn answer(line: &[u8]) -> Option<(u64, i64, Took)> {
    // Most lines aren't, and some are megabytes long.
    if !line.windows(7).any(|part| part == b"\"usage\"") {
        return None;
    }
    let line: Line = serde_json::from_slice(line).ok()?;
    let usage = line.message.usage;
    let at = time(&line.timestamp)?;
    let mut hasher = DefaultHasher::new();
    match line.message.id {
        Some(id) => (id, line.request).hash(&mut hasher),
        None => at.hash(&mut hasher),
    }
    Some((
        hasher.finish(),
        at,
        Took {
            tokens: usage.input + usage.output + usage.stored,
            cached: usage.cached,
        },
    ))
}

#[derive(Default)]
struct Logs {
    /// How far each log was read.
    read: HashMap<PathBuf, u64>,
    /// An answer is logged once for each of its parts, and again when a
    /// session is taken up in a new log; the largest one counts.
    answers: HashMap<u64, (i64, Took)>,
    looked: Option<Instant>,
}

impl Logs {
    /// Reads what was added to the logs in a folder since the last time.
    fn folder(&mut self, folder: &Path, oldest: SystemTime, deep: usize) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() && deep < 5 {
                self.folder(&path, oldest, deep + 1);
            } else if path.extension().is_some_and(|end| end == "jsonl")
                && meta.modified().is_ok_and(|changed| changed >= oldest)
            {
                // Windows' listing is behind for a log that is still open.
                self.log(
                    &path,
                    fs::metadata(&path).map_or(meta.len(), |now| now.len()),
                );
            }
        }
    }

    fn log(&mut self, path: &Path, long: u64) {
        let from = self.read.get(path).copied().unwrap_or(0);
        if long == from {
            return;
        }
        // A shorter one was written anew.
        let mut at = if long < from { 0 } else { from };
        let Ok(mut file) = File::open(path) else {
            return;
        };
        if file.seek(SeekFrom::Start(at)).is_err() {
            return;
        }
        let mut file = BufReader::with_capacity(64 * 1024, file);
        let mut line = Vec::new();
        loop {
            line.clear();
            match file.read_until(b'\n', &mut line) {
                // The last line may still be on its way.
                Ok(size) if size > 0 && line.ends_with(b"\n") => at += size as u64,
                _ => break,
            }
            if let Some((id, when, took)) = answer(&line) {
                let known = self.answers.entry(id).or_insert((when, took));
                known.1.tokens = known.1.tokens.max(took.tokens);
                known.1.cached = known.1.cached.max(took.cached);
            }
        }
        self.read.insert(path.to_owned(), at);
    }

    fn reading(&self, found: bool, now: i64) -> Reading {
        let mut quarters: BTreeMap<i64, Took> = BTreeMap::new();
        for (at, took) in self.answers.values() {
            quarters
                .entry(at.div_euclid(QUARTER) * QUARTER)
                .or_default()
                .add(*took);
        }
        let mut answers: Vec<_> = self.answers.values().copied().collect();
        answers.sort_unstable_by_key(|(at, _)| *at);
        Reading {
            found,
            quarters: quarters.into_iter().collect(),
            block: block(&answers, now),
        }
    }
}

/// The five hours going on: they begin with the hour of the first answer
/// after the ones before ended.
fn block(answers: &[(i64, Took)], now: i64) -> Option<Block> {
    let mut block: Option<Block> = None;
    for &(at, took) in answers {
        match &mut block {
            Some(block) if at < block.to => block.took.add(took),
            _ => {
                let from = at.div_euclid(HOUR) * HOUR;
                block = Some(Block {
                    from,
                    to: from + BLOCK,
                    took,
                });
            }
        }
    }
    block.filter(|block| now < block.to)
}

/// Where Claude Code keeps its logs.
fn folders() -> Vec<PathBuf> {
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let mut folders: Vec<PathBuf> = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    folders.extend(
        home.iter()
            .flat_map(|home| [home.join(".claude"), home.join(".config/claude")]),
    );
    let mut folders: Vec<PathBuf> = folders
        .into_iter()
        .map(|folder| folder.join("projects"))
        .collect();
    folders.sort();
    folders.dedup();
    folders.retain(|folder| folder.is_dir());
    folders
}

static LOGS: Mutex<Option<Logs>> = Mutex::new(None);

static WANTED: AtomicBool = AtomicBool::new(true);

/// Whether the widget is out. Without it nothing is kept. It doesn't wait
/// for a first reading, which lets go of it all itself then.
pub fn wanted(yes: bool) {
    WANTED.store(yes, Ordering::Relaxed);
    if !yes && let Ok(mut logs) = LOGS.try_lock() {
        *logs = None;
    }
}

pub fn read() -> Reading {
    let now = SystemTime::now();
    let ms = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0));
    let folders = folders();
    let mut kept = LOGS.lock().unwrap_or_else(PoisonError::into_inner);
    let logs = kept.get_or_insert_default();
    if logs.looked.is_none_or(|looked| looked.elapsed() >= AGAIN) {
        let oldest = now
            .checked_sub(Duration::from_millis(KEEP.unsigned_abs()))
            .unwrap_or(UNIX_EPOCH);
        for folder in &folders {
            logs.folder(folder, oldest, 0);
        }
        logs.answers.retain(|_, (at, _)| *at > ms - KEEP);
        logs.looked = Some(Instant::now());
    }
    let reading = logs.reading(!folders.is_empty(), ms);
    if !WANTED.load(Ordering::Relaxed) {
        *kept = None;
    }
    reading
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "a test that can't set itself up should stop"
)]
mod tests {
    use std::io::Write;

    use super::*;

    fn line(id: &str, at: &str, out: u64) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"{at}","requestId":"r","message":{{"id":"{id}","role":"assistant","content":[{{"text":"hi"}}],"usage":{{"input_tokens":10,"cache_creation_input_tokens":100,"cache_read_input_tokens":5000,"output_tokens":{out}}}}}}}"#
        ) + "\n"
    }

    #[test]
    fn reads_the_time() {
        assert_eq!(time("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(time("2026-12-22T21:15:03.123Z"), Some(1_797_974_103_000));
        assert_eq!(time("2024-02-29T00:00:00Z"), Some(1_709_164_800_000));
        assert_eq!(time("yesterday"), None);
    }

    #[test]
    fn counts_an_answer_once_and_follows_the_log() {
        let folder = tempfile::tempdir().unwrap();
        let inside = folder.path().join("project/subagents");
        fs::create_dir_all(&inside).unwrap();
        let path = inside.join("a.jsonl");
        let mut file = File::create(&path).unwrap();
        // Two parts of one answer, words that say "usage", and half a line.
        let half = line("c", "2026-12-22T10:20:00Z", 7);
        write!(
            file,
            "{}{}{{\"type\":\"user\",\"message\":{{\"content\":\"\\\"usage\\\"\"}}}}\n{}",
            line("a", "2026-12-22T10:00:00Z", 1),
            line("a", "2026-12-22T10:00:00Z", 40),
            &half[..60]
        )
        .unwrap();
        let mut logs = Logs::default();
        logs.folder(folder.path(), UNIX_EPOCH, 0);
        let sum = |logs: &Logs| {
            logs.answers
                .values()
                .map(|(_, took)| took.tokens)
                .sum::<u64>()
        };
        assert_eq!(sum(&logs), 150);
        write!(file, "{}", &half[60..]).unwrap();
        // The same session, taken up in another log.
        fs::write(
            inside.join("b.jsonl"),
            line("a", "2026-12-22T10:00:00Z", 40),
        )
        .unwrap();
        logs.folder(folder.path(), UNIX_EPOCH, 0);
        assert_eq!(sum(&logs), 150 + 117);
        let quarters = logs.reading(true, 0).quarters;
        assert_eq!(quarters.len(), 2);
        assert_eq!(
            quarters[0].1,
            Took {
                tokens: 150,
                cached: 5000
            }
        );
    }

    #[test]
    fn a_block_is_five_hours_from_its_first_hour() {
        let took = Took {
            tokens: 1,
            cached: 0,
        };
        let at = |hour: i64, minute: i64| hour * HOUR + minute * MINUTE;
        let answers = [
            (at(8, 40), took),
            (at(12, 59), took),
            (at(13, 5), took),
            (at(14, 0), took),
        ];
        let two = Took {
            tokens: 2,
            cached: 0,
        };
        assert_eq!(
            block(&answers, at(15, 0)),
            Some(Block {
                from: at(13, 0),
                to: at(18, 0),
                took: two
            })
        );
        assert_eq!(block(&answers, at(18, 0)), None);
        assert_eq!(block(&[], 0), None);
    }
}
