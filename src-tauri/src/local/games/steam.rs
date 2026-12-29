//! Steam's games on this PC, and what it is downloading, from the files it
//! keeps next to them. Steam isn't asked, and nothing is written.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use kaleo_core::outside;

use super::vdf::Group;
use super::{Game, Install, Start, Store};

/// Steam's shared runtimes, listed like games.
const RUNTIMES: u64 = 228_980;
const TOOLS: [&str; 3] = ["Proton ", "Steam Linux Runtime", "Steamworks "];

/// `StateFlags` in a game's file.
mod flags {
    pub const UPDATE_WANTED: u64 = 1 << 1;
    pub const INSTALLED: u64 = 1 << 2;
    pub const RUNS: u64 = 1 << 8;
    pub const PAUSED: u64 = 1 << 9;
    pub const STARTED: u64 = 1 << 10;
    pub const DOWNLOADS: u64 = 1 << 20;
}

/// A game's `appmanifest_<id>.acf`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub id: u64,
    pub name: String,
    folder: String,
    flags: u64,
    /// Milliseconds since 1970.
    played: Option<i64>,
    /// Bytes.
    wanted: u64,
    had: u64,
}

impl Manifest {
    pub fn read(text: &str) -> Option<Self> {
        let file = Group::read(text);
        let state = file.group("AppState")?;
        let id = state.number("appid")?;
        let name = outside::words(state.text("name")?.to_owned());
        if id == RUNTIMES || TOOLS.iter().any(|tool| name.starts_with(tool)) {
            return None;
        }
        let seconds = state
            .number("LastPlayed")
            .and_then(|at| i64::try_from(at).ok())
            .filter(|at| *at > 0);
        Some(Self {
            id,
            name,
            folder: state.text("installdir").unwrap_or_default().to_owned(),
            flags: state.number("StateFlags").unwrap_or(flags::INSTALLED),
            played: seconds.and_then(|at| at.checked_mul(1000)),
            wanted: state.number("BytesToDownload").unwrap_or(0),
            had: state.number("BytesDownloaded").unwrap_or(0),
        })
    }

    fn has(&self, flag: u64) -> bool {
        self.flags & flag != 0
    }

    /// Something is still to come.
    fn waits(&self) -> bool {
        !self.has(flags::INSTALLED)
            || self.has(flags::UPDATE_WANTED | flags::RUNS | flags::STARTED | flags::DOWNLOADS)
            || self.wanted > self.had
    }

    /// Its file says that it is coming in now. Often it only says that it
    /// was started: `running` looks further.
    fn runs(&self) -> bool {
        self.has(flags::RUNS | flags::DOWNLOADS) && !self.has(flags::PAUSED)
    }

    fn may_run(&self) -> bool {
        self.runs() || (self.has(flags::STARTED) && !self.has(flags::PAUSED))
    }

    pub fn key(&self) -> String {
        format!("steam:{}", self.id)
    }

    fn game(&self, steam: &Path, library: &Path) -> Game {
        Game {
            id: self.key(),
            name: self.name.clone(),
            store: Store::Steam,
            dir: (!self.folder.is_empty())
                .then(|| library.join("steamapps").join("common").join(&self.folder)),
            start: Start::Link(format!("steam://rungameid/{}", self.id)),
            played: self.played,
            installing: !self.has(flags::INSTALLED),
            picture: picture(steam, self.id),
            icon: None,
        }
    }

    /// As it stands at `now`: the file is only written now and then, so
    /// what came since `written` is added from `rates`.
    fn install(&self, runs: bool, written: i64, now: i64, rates: &[Rate]) -> Install {
        let since = if runs { came(rates, written, now) } else { 0 };
        Install {
            id: self.key(),
            name: self.name.clone(),
            store: Store::Steam,
            fresh: !self.has(flags::INSTALLED),
            runs,
            paused: self.has(flags::PAUSED),
            // Never full before Steam says so.
            had: (self.had + since)
                .min(self.wanted.saturating_sub(1))
                .max(self.had),
            wanted: self.wanted,
            speed: rates
                .last()
                .filter(|rate| runs && now - rate.at < FRESH)
                .map(|rate| rate.bytes),
        }
    }
}

/// Where Steam keeps games: its own folder and those the user added.
pub fn libraries(steam: &Path) -> Vec<PathBuf> {
    let mut found = vec![steam.to_path_buf()];
    let text = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf"))
        .unwrap_or_default();
    let file = Group::read(&text);
    let Some(folders) = file.group("libraryfolders") else {
        return found;
    };
    // The first is the older form: a number and the path itself.
    let old = folders
        .texts()
        .filter(|(name, _)| name.parse::<u32>().is_ok())
        .map(|(_, path)| path);
    let new = folders.groups().filter_map(|(_, one)| one.text("path"));
    for path in old.chain(new).map(PathBuf::from) {
        let same = |known: &PathBuf| {
            known
                .to_string_lossy()
                .eq_ignore_ascii_case(&path.to_string_lossy())
        };
        if !found.iter().any(same) {
            found.push(path);
        }
    }
    found
}

/// A manifest with its library and when it was written.
struct Known {
    library: PathBuf,
    manifest: Manifest,
    written: i64,
}

fn manifests(steam: &Path) -> Vec<Known> {
    let mut found = Vec::new();
    for library in libraries(steam) {
        let Ok(files) = std::fs::read_dir(library.join("steamapps")) else {
            continue;
        };
        for file in files.flatten() {
            let name = file.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("appmanifest_")
                || !Path::new(&*name)
                    .extension()
                    .is_some_and(|end| end.eq_ignore_ascii_case("acf"))
            {
                continue;
            }
            let manifest = std::fs::read_to_string(file.path())
                .ok()
                .and_then(|text| Manifest::read(&text));
            if let Some(manifest) = manifest {
                found.push(Known {
                    library: library.clone(),
                    manifest,
                    written: file
                        .metadata()
                        .and_then(|data| data.modified())
                        .map_or(0, ms),
                });
            }
        }
    }
    found
}

pub fn games(steam: &Path) -> Vec<Game> {
    manifests(steam)
        .iter()
        .map(|known| known.manifest.game(steam, &known.library))
        .collect()
}

/// Which of `waiting` comes in now; Steam fetches one at a time. By its
/// file, by `updating` (Steam's own note of it), or while the log has a
/// speed, the one started last.
fn running(
    waiting: &[Known],
    now: i64,
    rates: &[Rate],
    updating: impl Fn(u64) -> bool,
) -> Option<u64> {
    let may: Vec<&Known> = waiting
        .iter()
        .filter(|known| known.manifest.may_run())
        .collect();
    let flows = rates
        .last()
        .is_some_and(|rate| rate.bytes > 0 && now - rate.at < FRESH);
    may.iter()
        .find(|known| known.manifest.runs())
        .or_else(|| may.iter().find(|known| updating(known.manifest.id)))
        .or_else(|| {
            may.iter()
                .max_by_key(|known| known.written)
                .filter(|_| flows)
        })
        .map(|known| known.manifest.id)
}

pub fn installs(steam: &Path, now: i64, updating: impl Fn(u64) -> bool) -> Vec<Install> {
    let waiting: Vec<_> = manifests(steam)
        .into_iter()
        .filter(|known| known.manifest.waits())
        .collect();
    let rates = if waiting.iter().any(|known| known.manifest.may_run()) {
        log(steam)
    } else {
        Vec::new()
    };
    let on = running(&waiting, now, &rates, updating);
    waiting
        .iter()
        .map(|known| {
            let runs = on == Some(known.manifest.id);
            known.manifest.install(runs, known.written, now, &rates)
        })
        .collect()
}

fn ms(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

/// The wide picture Steam shows for a game, from its own cache.
fn picture(steam: &Path, id: u64) -> Option<PathBuf> {
    let cache = steam.join("appcache").join("librarycache");
    let own = cache.join(id.to_string());
    let names = ["header.jpg", "library_header.jpg"];
    let older = cache.join(format!("{id}_header.jpg"));
    if older.is_file() {
        return Some(older);
    }
    let direct = names
        .iter()
        .map(|name| own.join(name))
        .find(|path| path.is_file());
    // Newer versions keep each picture in a folder of its own.
    direct.or_else(|| {
        std::fs::read_dir(&own)
            .ok()?
            .flatten()
            .flat_map(|folder| names.map(|name| folder.path().join(name)))
            .find(|path| path.is_file())
    })
}

/// The speed Steam noted at a time; bytes a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rate {
    at: i64,
    bytes: u64,
}

/// A speed noted longer ago than this isn't the speed now.
const FRESH: i64 = 60_000;
/// The end of the log that is read.
const TAIL: u64 = 64 * 1024;

/// The speeds at the end of Steam's download log.
fn log(steam: &Path) -> Vec<Rate> {
    use std::io::{Read, Seek, SeekFrom};

    let path = steam.join("logs").join("content_log.txt");
    let read = || -> std::io::Result<(Vec<u8>, i64)> {
        let mut file = std::fs::File::open(&path)?;
        let data = file.metadata()?;
        file.seek(SeekFrom::Start(data.len().saturating_sub(TAIL)))?;
        let mut bytes = Vec::new();
        file.take(TAIL).read_to_end(&mut bytes)?;
        Ok((bytes, ms(data.modified()?)))
    };
    read()
        .map(|(bytes, written)| rates(&String::from_utf8_lossy(&bytes), written))
        .unwrap_or_default()
}

/// Lines like `[2026-12-22 21:27:03] Current download rate: 384.112 Mbps`.
/// The times are the PC's own; the last line was written at `written`.
fn rates(log: &str, written: i64) -> Vec<Rate> {
    let last = log.lines().rev().find_map(time);
    let Some(last) = last else { return Vec::new() };
    log.lines()
        .filter_map(|line| {
            let (_, rate) = line.split_once("Current download rate: ")?;
            let mega: f64 = rate.split_whitespace().next()?.parse().ok()?;
            // Below a petabit, and not below zero.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let bytes = (mega.clamp(0.0, 1e9) * 125_000.0) as u64;
            Some(Rate {
                at: written - (last - time(line)?),
                bytes,
            })
        })
        .collect()
}

/// A log line's time in milliseconds, right against others of its log.
fn time(line: &str) -> Option<i64> {
    let stamp = line.strip_prefix('[')?.get(..19)?;
    let part = |from: usize, to: usize| stamp.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    // Days since a fixed day, counting years from March.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = year * 365 + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day;
    let seconds = part(11, 13)? * 3600 + part(14, 16)? * 60 + part(17, 19)?;
    Some((days * 86_400 + seconds) * 1000)
}

/// The bytes that came from `from` to `to`, by the speeds noted.
fn came(rates: &[Rate], from: i64, to: i64) -> u64 {
    let mut sum = 0;
    for (index, rate) in rates.iter().enumerate() {
        // A speed counts until the next one, or a minute if none follows.
        let end = rates
            .get(index + 1)
            .map_or(rate.at + FRESH, |next| next.at)
            .min(to);
        let span = u64::try_from(end - rate.at.max(from)).unwrap_or(0);
        sum += rate.bytes * span / 1000;
    }
    sum
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test may fail here")]
mod tests {
    use super::*;

    fn acf(id: u64, name: &str, flags: u64, more: &str) -> String {
        format!(
            "\"AppState\"\n{{\n\"appid\" \"{id}\"\n\"name\" \"{name}\"\n\"StateFlags\" \"{flags}\"\n\"installdir\" \"{name}\"\n{more}\n}}"
        )
    }

    fn steam() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for folder in [
            "steamapps",
            "logs",
            "other/steamapps",
            "appcache/librarycache/20/ab12",
        ] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        let other = dir.path().join("other");
        let write = |name: &str, text: String| std::fs::write(dir.path().join(name), text).unwrap();
        // As Steam writes a path: each backslash twice.
        let quoted = |path: &Path| path.display().to_string().replace('\\', "\\\\");
        write(
            "steamapps/libraryfolders.vdf",
            format!(
                "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} \"contentstatsid\" \"-55\" }}",
                quoted(dir.path()),
                quoted(&other)
            ),
        );
        write(
            "steamapps/appmanifest_10.acf",
            acf(10, "Skyward Drift", 4, "\"LastPlayed\" \"1800000000\""),
        );
        write(
            "other/steamapps/appmanifest_20.acf",
            acf(
                20,
                "Northbound",
                0x0010_0506,
                "\"BytesToDownload\" \"3400\" \"BytesDownloaded\" \"2100\"",
            ),
        );
        write(
            "steamapps/appmanifest_228980.acf",
            acf(228_980, "Steamworks Common Redistributables", 4, ""),
        );
        write(
            "appcache/librarycache/20/ab12/library_header.jpg",
            "x".into(),
        );
        dir
    }

    #[test]
    fn games_come_from_every_library_and_tools_do_not() {
        let dir = steam();
        let mut games = games(dir.path());
        games.sort_by(|a, b| a.id.cmp(&b.id));
        let names: Vec<_> = games.iter().map(|game| game.name.as_str()).collect();
        assert_eq!(names, ["Skyward Drift", "Northbound"]);
        let first = games.first().unwrap();
        let second = games.last().unwrap();
        assert_eq!(first.played, Some(1_800_000_000_000));
        assert_eq!(first.start, Start::Link("steam://rungameid/10".into()));
        assert!(!first.installing);
        assert!(
            second
                .dir
                .as_ref()
                .unwrap()
                .starts_with(dir.path().join("other"))
        );
        assert!(
            second
                .picture
                .as_ref()
                .unwrap()
                .ends_with("library_header.jpg")
        );
        assert_eq!(second.played, None);
    }

    #[test]
    fn only_what_is_still_to_come_is_in_the_queue() {
        let dir = steam();
        let queue = installs(dir.path(), 0, |_| false);
        assert_eq!(queue.len(), 1);
        let one = queue.first().unwrap();
        assert_eq!(
            (one.id.as_str(), one.had, one.wanted),
            ("steam:20", 2100, 3400)
        );
        assert!(one.runs && !one.fresh && !one.paused);
        assert_eq!(one.speed, None);
    }

    #[test]
    fn a_paused_or_new_game_says_so() {
        let read = |flags| Manifest::read(&acf(1, "Ember Run", flags, "")).unwrap();
        let paused = read(0x202).install(false, 0, 0, &[]);
        assert!(paused.paused && !paused.runs && paused.fresh);
        assert!(read(6).waits());
        assert!(!read(4).waits());
        assert!(!read(4 | 1 << 8 | 1 << 9).may_run());
        assert_eq!(Manifest::read("\"AppState\" { \"appid\" \"1\" }"), None);
    }

    #[test]
    fn what_came_since_the_file_was_written_is_added() {
        let log = "[2026-12-22 23:59:50] Current download rate: 80.000 Mbps\n[2026-12-23 00:00:00] AppID 20 update changed\n[2026-12-23 00:00:10] Current download rate: 8.000 Mbps\n";
        let rates = rates(log, 100_000);
        let expected = [(80_000, 10_000_000), (100_000, 1_000_000)];
        assert_eq!(rates, expected.map(|(at, bytes)| Rate { at, bytes }));
        // Ten seconds at 10 MB/s, then five at 1.
        assert_eq!(came(&rates, 90_000, 105_000), 105_000_000);
        // It doesn't go on for ever.
        assert_eq!(came(&rates, 100_000, 900_000), 60_000_000);
        assert_eq!(came(&[], 0, 900_000), 0);
        let one = Manifest::read(&acf(
            20,
            "Northbound",
            0x0010_0506,
            "\"BytesToDownload\" \"110000000\" \"BytesDownloaded\" \"1000000\"",
        ))
        .unwrap();
        let at = |now| one.install(true, 90_000, now, &rates);
        assert_eq!(at(105_000).had, 106_000_000);
        assert_eq!(at(105_000).speed, Some(1_000_000));
        // Never done before Steam says so, and no old speed.
        assert_eq!(at(500_000).had, 109_999_999);
        assert_eq!(at(500_000).speed, None);
    }

    #[test]
    fn a_download_its_file_only_calls_started_is_found() {
        let known = |id, flags, written| Known {
            library: PathBuf::new(),
            manifest: Manifest::read(&acf(id, "Game", flags, "")).unwrap(),
            written,
        };
        let waiting = [
            known(1, 0x402, 10),
            known(2, 0x402, 20),
            known(3, 0x602, 30),
            known(4, 2, 40),
        ];
        let rate = |bytes| [Rate { at: 0, bytes }];
        let none = |_| false;
        // Nothing comes in: nothing runs.
        assert_eq!(running(&waiting, 1_000, &[], none), None);
        assert_eq!(running(&waiting, 1_000, &rate(0), none), None);
        assert_eq!(running(&waiting, 1_000, &rate(9), none), Some(2));
        assert_eq!(running(&waiting, 90_000, &rate(9), none), None);
        // Steam's own note goes first, but not for a paused one.
        assert_eq!(running(&waiting, 0, &rate(9), |id| id == 1), Some(1));
        assert_eq!(running(&waiting, 0, &[], |id| id == 3), None);
        let sure = [known(1, 0x402, 10), known(5, 0x0010_0002, 5)];
        assert_eq!(running(&sure, 0, &rate(9), |id| id == 1), Some(5));
    }

    #[test]
    fn a_log_without_times_or_speeds_is_no_speed() {
        assert!(rates("", 0).is_empty());
        assert!(rates("Current download rate: 8 Mbps", 0).is_empty());
        assert!(rates("[2026-12-22 23:59:50] Current download rate: fast", 0).is_empty());
    }
}
