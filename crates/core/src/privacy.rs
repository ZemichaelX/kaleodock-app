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
}

impl Record {
    /// In use now: Windows has a start for it and no stop yet, and the
    /// start is from this run of Windows (`windows_started`, in the same
    /// time stamps). After a power cut Windows leaves the record of what
    /// was in use open for good; nothing from before a restart can still
    /// be in use, so such a record shows no dot.
    #[must_use]
    pub fn in_use(&self, windows_started: u64) -> bool {
        self.started != 0 && self.stopped == 0 && self.started >= windows_started
    }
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
