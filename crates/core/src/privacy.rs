//! The tray's "in use" dots (Figma "Tray privacy" 462:27378 and "Privacy
//! flyout" 462:27415): a dot for the camera, the microphone and location
//! while any app uses it, and for 3 s after. Resting on the dots lists
//! which app uses what; a click opens Windows' privacy settings.
//!
//! The hidden taskbar was the only place Windows showed this, so Kaleo
//! shows it. It reads what Windows itself records for the signed-in user
//! (`win::privacy`), when Windows says it changed: nothing is polled, and
//! nothing here changes anything in Windows.
//!
//! App names are shown, never logged: the log has counts only.

use serde::{Deserialize, Serialize};

/// What can be in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sensor {
    Camera,
    Microphone,
    Location,
}

impl Sensor {
    /// In the order the tile and the flyout show them.
    pub const ALL: [Self; 3] = [Self::Camera, Self::Microphone, Self::Location];

    /// As the flyout names it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Camera => "Camera",
            Self::Microphone => "Microphone",
            Self::Location => "Location",
        }
    }

    fn at(self) -> usize {
        match self {
            Self::Camera => 0,
            Self::Microphone => 1,
            Self::Location => 2,
        }
    }
}

/// A dot stays this long after the last app let go of its sensor.
pub const LINGER_MS: u64 = 3000;

/// One app's use of one sensor, as Windows records it: when it last
/// started and stopped (Windows' own time stamps; only whether they are
/// zero matters here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub sensor: Sensor,
    /// The app's name as the flyout shows it.
    pub app: String,
    pub started: u64,
    pub stopped: u64,
    /// Its program is running now. Asked only for a record that looks
    /// older than this run of Windows ([`looks_older`]); false where it
    /// was not asked.
    pub runs: bool,
}

/// Whether a record's start looks older than this run of Windows: only
/// such a record needs its program looked for.
#[must_use]
pub fn looks_older(started: u64, windows_started: u64) -> bool {
    started < windows_started
}

impl Record {
    /// In use now: Windows has a start for it and no stop yet, and it is
    /// not a record left open by a power cut. After one, Windows leaves
    /// the record of what was in use open for good, and it must not show
    /// a dot for ever.
    ///
    /// A record is taken for left open only when both hold: its start
    /// looks older than this run of Windows (`windows_started`, in the
    /// same time stamps), and its program is not running now. The clock
    /// alone is not believed: a PC whose clock was wrong and was then set
    /// right has true records that look older than Windows' start, and a
    /// missing dot is worse than one too many.
    #[must_use]
    pub fn in_use(&self, windows_started: u64) -> bool {
        self.started != 0
            && self.stopped == 0
            && (!looks_older(self.started, windows_started) || self.runs)
    }
}

/// When this run of Windows started, in the records' time stamps (100 ns
/// units), from the clock and the time Windows has been up at one moment.
/// It is worked out anew at every read: the clock may have been set since
/// the last one, and a start kept from an earlier clock would hide every
/// record made after the clock was set back.
#[must_use]
pub fn windows_started(clock: u64, up_ms: u64) -> u64 {
    clock.saturating_sub(up_ms.saturating_mul(10_000))
}

/// Whether a program Windows keeps a record under (its path) is among the
/// programs that run (`running`, their paths), whatever the letters' case.
/// With nothing to look at (`running` empty: the look failed) it counts as
/// running: a dot too many, not one too few.
#[must_use]
pub fn program_runs(path: &str, running: &[String]) -> bool {
    running.is_empty() || running.iter().any(|exe| exe.eq_ignore_ascii_case(path))
}

/// Whether a Store app Windows keeps a record under (its package family,
/// `Name_PublisherId`) has a program among those that run. Windows keeps a
/// package's programs in a folder named after it: the family itself for
/// the apps that come with Windows, or `Name_Version_…_PublisherId` for
/// the rest. With nothing to look at it counts as running.
#[must_use]
pub fn package_runs(family: &str, running: &[String]) -> bool {
    if running.is_empty() {
        return true;
    }
    let family = family.to_ascii_lowercase();
    let Some((name, publisher)) = family.rsplit_once('_') else {
        return running
            .iter()
            .any(|exe| exe.to_ascii_lowercase().contains(&family));
    };
    let (starts, ends) = (format!("{name}_"), format!("_{publisher}"));
    running.iter().any(|exe| {
        exe.to_ascii_lowercase().split(['\\', '/']).any(|folder| {
            folder == family
                || (folder.len() > starts.len() + ends.len()
                    && folder.starts_with(&starts)
                    && folder.ends_with(&ends))
        })
    })
}

/// One sensor's line in the flyout: its name and the apps that use it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub sensor: Sensor,
    /// "Google Meet", or "Google Meet, Zoom".
    pub apps: String,
}

/// What the tile shows: a dot per row, in the sensors' order. Empty, the
/// tile is not there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub rows: Vec<Row>,
}

/// Which dots show, and until when.
#[derive(Debug, Default)]
pub struct Dots {
    /// Per sensor: the apps that use it now.
    using: [Vec<String>; 3],
    /// Per sensor: when the last app let go (ms), and which apps had it.
    let_go: [Option<(u64, Vec<String>)>; 3],
}

impl Dots {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// What Windows records now, and when this run of Windows started
    /// (in the records' time stamps). A sensor that was in use and no
    /// longer is keeps its dot for [`LINGER_MS`] from `now_ms`.
    pub fn read(&mut self, records: &[Record], windows_started: u64, now_ms: u64) {
        for sensor in Sensor::ALL {
            let mut apps: Vec<String> = records
                .iter()
                .filter(|record| record.sensor == sensor && record.in_use(windows_started))
                .map(|record| record.app.clone())
                .collect();
            apps.sort();
            apps.dedup();
            let at = sensor.at();
            if apps.is_empty() && !self.using[at].is_empty() {
                self.let_go[at] = Some((now_ms, std::mem::take(&mut self.using[at])));
            } else {
                if !apps.is_empty() {
                    self.let_go[at] = None;
                }
                self.using[at] = apps;
            }
        }
    }

    /// The dots at `now_ms`.
    #[must_use]
    pub fn view(&self, now_ms: u64) -> View {
        let rows = Sensor::ALL
            .into_iter()
            .filter_map(|sensor| {
                let at = sensor.at();
                let apps = if self.using[at].is_empty() {
                    let (since, apps) = self.let_go[at].as_ref()?;
                    (now_ms.saturating_sub(*since) < LINGER_MS).then_some(apps)?
                } else {
                    &self.using[at]
                };
                Some(Row {
                    sensor,
                    apps: apps.join(", "),
                })
            })
            .collect();
        View { rows }
    }

    /// When the view next changes by itself: the moment the first
    /// lingering dot goes. `None`: nothing lingers, and nothing is to be
    /// looked at until Windows says something changed.
    #[must_use]
    pub fn next_change_ms(&self, now_ms: u64) -> Option<u64> {
        Sensor::ALL
            .into_iter()
            .filter(|sensor| self.using[sensor.at()].is_empty())
            .filter_map(|sensor| self.let_go[sensor.at()].as_ref())
            .map(|(since, _)| since + LINGER_MS)
            .filter(|at| *at > now_ms)
            .min()
    }
}

/// A program's path from the name Windows keeps it under
/// (`C:#Program Files#App#app.exe`: `#` stands for `\`).
#[must_use]
pub fn program_path(key: &str) -> String {
    key.replace('#', "\\")
}

/// A name for a program when Windows gives none: its file's name without
/// ".exe".
#[must_use]
pub fn program_label(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file);
    stem.to_owned()
}

/// A name for a Store app when the Start menu does not list it: its
/// package's own name, without the publisher before it and the id after
/// (`Microsoft.WindowsCamera_8wekyb3d8bbwe` is "`WindowsCamera`").
#[must_use]
pub fn package_label(family: &str) -> String {
    let name = family.split('_').next().unwrap_or(family);
    name.rsplit('.').next().unwrap_or(name).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(sensor: Sensor, app: &str, started: u64, stopped: u64) -> Record {
        Record {
            sensor,
            app: app.to_owned(),
            started,
            stopped,
            runs: false,
        }
    }

    fn running(sensor: Sensor, app: &str, started: u64) -> Record {
        Record {
            runs: true,
            ..record(sensor, app, started, 0)
        }
    }

    fn sensors(view: &View) -> Vec<Sensor> {
        view.rows.iter().map(|row| row.sensor).collect()
    }

    #[test]
    fn a_dot_shows_while_an_app_uses_the_sensor() {
        let mut dots = Dots::new();
        assert!(dots.view(0).rows.is_empty());
        dots.read(
            &[
                record(Sensor::Microphone, "Google Meet", 5, 0),
                record(Sensor::Camera, "Google Meet", 5, 0),
                // Used earlier and let go: not in use.
                record(Sensor::Location, "Weather", 2, 3),
                // Never used.
                record(Sensor::Location, "Maps", 0, 0),
            ],
            0,
            1000,
        );
        let view = dots.view(1000);
        // In the order camera, microphone, location, whatever Windows' is.
        assert_eq!(sensors(&view), [Sensor::Camera, Sensor::Microphone]);
        assert_eq!(view.rows[0].apps, "Google Meet");
        assert_eq!(dots.next_change_ms(1000), None);
    }

    #[test]
    fn a_dot_stays_three_seconds_after_the_last_app_lets_go() {
        let mut dots = Dots::new();
        dots.read(&[record(Sensor::Microphone, "Zoom", 5, 0)], 0, 1000);
        dots.read(&[record(Sensor::Microphone, "Zoom", 5, 9)], 0, 4000);
        assert_eq!(sensors(&dots.view(4000)), [Sensor::Microphone]);
        // It still says who had it.
        assert_eq!(dots.view(6999).rows[0].apps, "Zoom");
        assert_eq!(dots.next_change_ms(4000), Some(7000));
        assert!(dots.view(7000).rows.is_empty());
        assert_eq!(dots.next_change_ms(7000), None);
        // Read again meanwhile with nothing new: the three seconds run
        // from when it was let go, not from the last look.
        dots.read(&[record(Sensor::Microphone, "Zoom", 5, 9)], 0, 6000);
        assert_eq!(dots.next_change_ms(6000), Some(7000));
    }

    #[test]
    fn taken_again_within_the_three_seconds_it_never_went() {
        let mut dots = Dots::new();
        dots.read(&[record(Sensor::Camera, "Teams", 5, 0)], 0, 1000);
        dots.read(&[], 0, 2000);
        dots.read(&[record(Sensor::Camera, "Zoom", 7, 0)], 0, 3000);
        assert_eq!(dots.view(3000).rows[0].apps, "Zoom");
        assert_eq!(dots.next_change_ms(3000), None);
        // And long after, still there: it is in use.
        assert_eq!(sensors(&dots.view(60_000)), [Sensor::Camera]);
    }

    #[test]
    fn a_record_left_open_from_before_windows_started_shows_no_dot() {
        let mut dots = Dots::new();
        // Windows started at 100. A power cut at 60 left Zoom's record
        // open; Teams took the camera at 140.
        dots.read(
            &[
                record(Sensor::Microphone, "Zoom", 50, 0),
                record(Sensor::Camera, "Teams", 140, 0),
            ],
            100,
            0,
        );
        assert_eq!(sensors(&dots.view(0)), [Sensor::Camera]);
        // Taken at the very moment Windows started: it counts.
        let mut dots = Dots::new();
        dots.read(&[record(Sensor::Microphone, "Zoom", 100, 0)], 100, 0);
        assert_eq!(sensors(&dots.view(0)), [Sensor::Microphone]);
    }

    #[test]
    fn a_record_that_looks_older_still_counts_while_its_program_runs() {
        // KD-095. The clock was a year ahead when Zoom took the camera,
        // or was set forward since: by the clock, the record is from
        // before Windows started. Zoom is running, so it is in use.
        let mut dots = Dots::new();
        dots.read(&[running(Sensor::Camera, "Zoom", 50)], 100, 0);
        assert_eq!(sensors(&dots.view(0)), [Sensor::Camera]);
        // The same record with Zoom not running is one a power cut left.
        let mut dots = Dots::new();
        dots.read(&[record(Sensor::Camera, "Zoom", 50, 0)], 100, 0);
        assert!(dots.view(0).rows.is_empty());
    }

    #[test]
    fn windows_start_follows_the_clock_of_each_read() {
        // 100 ns units: Windows has been up 10 minutes.
        const MINUTE: u64 = 600_000_000;
        let up_ms = 10 * 60_000;
        // KD-095: at Kaleo's start the clock was 3 hours ahead.
        let ahead = 1_000 * MINUTE + 180 * MINUTE;
        let at_start = windows_started(ahead, up_ms);
        // Windows then set it right; a minute later Teams takes the mic.
        let right = 1_000 * MINUTE + MINUTE;
        let taken = right;
        let at_read = windows_started(right, up_ms + 60_000);
        // By the start worked out once, the record is 3 hours too old.
        assert!(looks_older(taken, at_start));
        // By the start worked out at the read, it is from this run.
        assert!(!looks_older(taken, at_read));
        let mut dots = Dots::new();
        dots.read(&[record(Sensor::Microphone, "Teams", taken, 0)], at_read, 0);
        assert_eq!(sensors(&dots.view(0)), [Sensor::Microphone]);
        // A clock before Windows' own uptime never goes below zero.
        assert_eq!(windows_started(5, 60_000), 0);
    }

    #[test]
    fn a_program_is_found_among_those_that_run_whatever_the_case() {
        let list = vec![
            r"C:\Program Files\Zoom\bin\Zoom.exe".to_owned(),
            r"C:\Windows\explorer.exe".to_owned(),
        ];
        assert!(program_runs(r"c:\program files\zoom\bin\zoom.exe", &list));
        assert!(!program_runs(r"C:\Program Files\OBS\obs64.exe", &list));
        // The look failed: a dot too many, not one too few.
        assert!(program_runs(r"C:\Program Files\OBS\obs64.exe", &[]));
    }

    #[test]
    fn a_store_app_is_found_by_its_packages_folder() {
        let list = vec![
            r"C:\Program Files\WindowsApps\Microsoft.WindowsCamera_2024.2501.1.0_x64__8wekyb3d8bbwe\WindowsCamera.exe"
                .to_owned(),
            r"C:\Windows\SystemApps\Microsoft.Windows.Search_cw5n1h2txyewy\SearchHost.exe".to_owned(),
        ];
        assert!(package_runs("Microsoft.WindowsCamera_8wekyb3d8bbwe", &list));
        // An app that comes with Windows: the folder is the family itself.
        assert!(package_runs(
            "microsoft.windows.search_cw5n1h2txyewy",
            &list
        ));
        // Another publisher's app of the same name, and one not running.
        assert!(!package_runs(
            "Microsoft.WindowsCamera_abcdefgh12345",
            &list
        ));
        assert!(!package_runs("Microsoft.SkypeApp_kzf8qxf38zg5c", &list));
        // A longer name that only starts the same is another app.
        assert!(!package_runs("Microsoft.Windows_8wekyb3d8bbwe", &list));
        assert!(package_runs("Microsoft.SkypeApp_kzf8qxf38zg5c", &[]));
    }

    #[test]
    fn two_apps_on_one_sensor_are_one_dot_and_one_line() {
        let mut dots = Dots::new();
        dots.read(
            &[
                record(Sensor::Microphone, "Zoom", 5, 0),
                record(Sensor::Microphone, "Discord", 6, 0),
                record(Sensor::Microphone, "Zoom", 7, 0),
            ],
            0,
            0,
        );
        let view = dots.view(0);
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].apps, "Discord, Zoom");
        // One of them lets go: the other still has it, no linger.
        dots.read(&[record(Sensor::Microphone, "Discord", 6, 0)], 0, 10);
        assert_eq!(dots.view(10).rows[0].apps, "Discord");
        assert_eq!(dots.next_change_ms(10), None);
    }

    #[test]
    fn apps_are_named_from_what_windows_keeps_them_under() {
        let path = program_path("C:#Program Files#Google#Chrome#Application#chrome.exe");
        assert_eq!(
            path,
            r"C:\Program Files\Google\Chrome\Application\chrome.exe"
        );
        assert_eq!(program_label(&path), "chrome");
        assert_eq!(program_label(r"D:\Tools\OBS64.EXE"), "OBS64");
        assert_eq!(program_label("plain"), "plain");
        assert_eq!(
            package_label("Microsoft.WindowsCamera_8wekyb3d8bbwe"),
            "WindowsCamera"
        );
        assert_eq!(package_label("Zoom"), "Zoom");
    }
}
