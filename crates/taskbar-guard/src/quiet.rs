//! Windows' Do Not Disturb, switched from the Control Center and, later, by
//! Kaleo on its own. The rule for every ending (owner, 2026-12-22,
//! docs/decisions.md):
//!
//! - A switch the user makes by hand (the Control Center tile, Windows' own
//!   button or Settings) is the user's setting. It stays as they left it on
//!   quit, crash, End task and uninstall.
//! - Only a change Kaleo made on its own (a Scene, Quiet hours, Focus when a
//!   meeting starts) is put back on exit, and only if the user hasn't
//!   switched it by hand since.
//!
//! Who made the last change goes to a journal on disk *before* the change,
//! so any process (the app, the watchdog, the sign-in safety net, the
//! uninstaller) follows the same rule. A put-back restores the exact profile
//! from before Kaleo's first automatic change, not just "off": Windows has
//! more than one quiet profile, and its own first-hour quiet time is one too.
//!
//! The route is Windows' own quiet-hours setting, which Windows' Do Not
//! Disturb button uses. It is undocumented (docs/research-system-features.md),
//! so the app checks it at start-up and falls back to Kaleo-only quiet when
//! it is missing.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::atomic;
use crate::journal::{READ_WITHIN, patiently};

/// Windows' profile with Do Not Disturb off.
pub const UNRESTRICTED: &str = "Microsoft.QuietHoursProfile.Unrestricted";
/// The profile Windows' own Do Not Disturb button turns on: priority
/// notifications and alarms only.
pub const PRIORITY_ONLY: &str = "Microsoft.QuietHoursProfile.PriorityOnly";

/// A switch that Windows took, and that shows as another profile this long
/// after it, was switched back by hand. Sooner nobody could have: Windows
/// kept what it had.
const BY_HAND_AFTER: Duration = Duration::from_secs(1);

/// Every profile name Windows gives starts with this.
const PROFILE_PREFIX: &str = "Microsoft.QuietHoursProfile.";

/// Whether `profile` has the shape of a name Windows gives: the prefix,
/// then letters and digits only. Anything else (a CI runner once read back
/// four stray characters) is never kept, journaled or sent to Windows:
/// sent back, Windows refuses it, and every later switch failed with it.
#[must_use]
pub fn is_profile_name(profile: &str) -> bool {
    profile.strip_prefix(PROFILE_PREFIX).is_some_and(|rest| {
        !rest.is_empty()
            && rest.len() <= 64
            && rest.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

/// The profiles Windows has, the only names taken from its saved setting.
const PROFILES: [&str; 3] = [
    UNRESTRICTED,
    PRIORITY_ONLY,
    "Microsoft.QuietHoursProfile.AlarmsOnly",
];

/// How often a garbled name is asked for again, and how long after the
/// last answer. By then Windows has also saved a switch made just before.
const GARBLED_TRIES: u32 = 3;
pub const GARBLED_WAIT: Duration = Duration::from_secs(1);

/// The same for a put-back. It reads twice, and Quit waits two seconds for
/// all of it, so both reads together have to stay well under that.
const GARBLED_WAIT_LEAVING: Duration = Duration::from_millis(150);

/// How often a switch sends its name while Windows shows only garbage after
/// it. Windows can take a name and save a few stray characters for it (CI
/// job 160232837013); sent again, it had the name right.
const SENDS: u32 = 3;

/// The profile as Windows says it (`ask`), or as it saved it (`saved`)
/// while it only says garbage. Windows' object can keep answering with a
/// few stray characters until the setting is switched in Windows again (CI
/// run 51529172648: four reads over two and a half minutes), and until then
/// Kaleo could neither switch nor put its own change back. With no saved
/// name either, the garbage is the error. `log` hears of the first one in
/// any case, or a name that stands in would hide what Windows said, and then
/// whether what Windows saved stood in, or why it couldn't.
pub fn ask_or_saved(
    ask: impl Fn() -> Result<Vec<u16>, QuietError>,
    saved: impl FnOnce() -> Result<String, String>,
    wait: impl Fn(),
    log: impl Fn(&str),
) -> Result<String, QuietError> {
    let ask = || ask().map(name_in);
    let mut said = match ask()? {
        Ok(name) => return Ok(name),
        Err(err) => err,
    };
    log(&said.to_string());
    for _ in 0..GARBLED_TRIES {
        wait();
        said = match ask()? {
            Ok(name) => return Ok(name),
            Err(err) => err,
        };
    }
    match saved() {
        Ok(name) => {
            log(&format!(
                "what Windows saved stands in: {}",
                on_off(is_quiet(&name))
            ));
            Ok(name)
        }
        Err(why) => {
            log(&format!("what Windows saved can't stand in: {why}"));
            Err(said)
        }
    }
}

/// The profile's name in what Windows gave, UTF-16 without the NUL, or the
/// error that says what it gave instead. It may not even be text.
fn name_in(units: Vec<u16>) -> Result<String, QuietError> {
    match String::from_utf16(&units) {
        Ok(name) if is_profile_name(&name) => Ok(name),
        _ => Err(QuietError::Unreadable { units }),
    }
}

/// The profile in the bytes Windows saves its quiet-hours setting as: the
/// name stands in them as UTF-16, between bytes nobody documents. Only one
/// of [`PROFILES`], and only if no other name stands there too.
#[must_use]
pub fn saved_profile(bytes: &[u8]) -> Option<String> {
    let mut there = PROFILES
        .into_iter()
        .filter(|name| count_in(bytes, name) > 0);
    let name = there.next()?;
    (there.next().is_none() && count_in(bytes, name) == count_in(bytes, PROFILE_PREFIX))
        .then(|| name.to_owned())
}

/// Why [`saved_profile`] found no name in `bytes`, for the log: how long
/// they are and which names stand there, never the bytes themselves.
#[must_use]
pub fn why_no_name(bytes: &[u8]) -> String {
    let [off, priority, alarms] = PROFILES.map(|name| count_in(bytes, name));
    format!(
        "{} bytes with {} profile names (off {off}, priority only {priority}, alarms only {alarms})",
        bytes.len(),
        count_in(bytes, PROFILE_PREFIX),
    )
}

/// How often `text` stands in `bytes`, as UTF-16.
fn count_in(bytes: &[u8], text: &str) -> usize {
    let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    bytes
        .windows(text.len())
        .filter(|part| *part == text)
        .count()
}

/// Whether a profile is a quiet one: anything but Unrestricted (priority
/// only, alarms only, and any profile a later Windows adds).
#[must_use]
pub fn is_quiet(profile: &str) -> bool {
    profile != UNRESTRICTED
}

/// Windows' quiet-hours setting. A seam, so the rules are tested anywhere.
pub trait QuietHours {
    /// The profile now, by name.
    fn profile(&self) -> Result<String, QuietError>;
    /// Sets the profile by name.
    fn set_profile(&self, profile: &str) -> Result<(), QuietError>;
    /// Hears what the rules had to do about garbage, for the log.
    fn note(&self, _line: &str) {}
}

impl<T: QuietHours + ?Sized> QuietHours for &T {
    fn profile(&self) -> Result<String, QuietError> {
        (**self).profile()
    }
    fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
        (**self).set_profile(profile)
    }
    fn note(&self, line: &str) {
        (**self).note(line);
    }
}

#[derive(Debug, thiserror::Error)]
pub enum QuietError {
    /// The route is missing or refused the call.
    #[error("Windows' quiet-hours setting is unavailable: {0}")]
    Unavailable(String),
    /// Windows took the call but reports another profile afterwards.
    #[error("Windows kept the profile {now}, not {wanted}")]
    DidNotHold { wanted: String, now: String },
    /// The switch landed, and by the time Windows said so somebody had
    /// switched it again: Windows can take two minutes to say so.
    #[error("switched by hand to {now} before Windows had confirmed it")]
    SwitchedBack { now: String },
    /// Windows answered with a name that isn't a profile's.
    #[error("Windows gave a profile name that can't be read ({})", in_hex(units))]
    Unreadable { units: Vec<u16> },
    /// One that isn't a profile's was about to be sent to Windows.
    #[error("not a profile's name, so not sent to Windows ({})", in_hex(units))]
    NotAName { units: Vec<u16> },
    #[error("quiet journal: {0}")]
    Journal(#[source] io::Error),
    /// The journal is there but Windows won't give its bytes (another
    /// program holds it). Nothing is changed and the journal stays, so a
    /// later try still knows what is owed.
    #[error("the Do Not Disturb journal is there but can't be read")]
    JournalUnreadable,
}

/// "5 characters: 0046 0061 006c 0073 0065": the UTF-16 as Windows gave it,
/// so a log says what the garbage was. The first 32 only.
fn in_hex(units: &[u16]) -> String {
    const MOST: usize = 32;
    let hex: Vec<_> = units
        .iter()
        .take(MOST)
        .map(|unit| format!("{unit:04x}"))
        .collect();
    let (hex, count) = (hex.join(" "), units.len());
    match count {
        0 => "0 characters".to_owned(),
        1..=MOST => format!("{count} characters: {hex}"),
        _ => format!("{count} characters: {hex} and more"),
    }
}

/// Who made a change to Do Not Disturb.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// The user, by hand: the Control Center tile, or a change Windows
    /// reports that Kaleo didn't make (Windows' own button or Settings).
    /// Never put back.
    Manual,
    /// Kaleo on its own (a Scene, Quiet hours, Focus when a meeting
    /// starts). Put back on exit unless the user switched it by hand since.
    Auto,
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Manual => "manual",
            Self::Auto => "auto",
        })
    }
}

/// Kaleo-only quiet, while Windows' own setting is out of reach: what was
/// switched meanwhile, and by whom. Windows can take minutes to be there
/// after a slow sign-in, and a switch made until then is meant for it
/// (KD-200): read as "off, as Windows has it", the user's own "on" was
/// silently lost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QuietHere {
    /// The user's last switch.
    by_hand: Option<bool>,
    /// Kaleo's own since, while it still differs from the user's: one it
    /// has taken back is none.
    auto: Option<bool>,
}

impl QuietHere {
    /// Switches Kaleo-only quiet.
    pub fn switch(&mut self, on: bool, origin: Origin) {
        match origin {
            Origin::Manual => {
                self.by_hand = Some(on);
                self.auto = None;
            }
            Origin::Auto => {
                self.auto = (self.by_hand.unwrap_or(false) != on).then_some(on);
            }
        }
    }

    /// The switch to send now that Windows is there and has it `windows_on`.
    /// `None`: Windows' own state counts. That is so when nothing was
    /// switched or Kaleo took its own switch back, and when Windows already
    /// has what Kaleo's own switch asks for: then it is the user's, and
    /// isn't Kaleo's to take back later.
    #[must_use]
    pub fn to_send(self, windows_on: bool) -> Option<(bool, Origin)> {
        if let Some(on) = self.auto {
            return (on != windows_on).then_some((on, Origin::Auto));
        }
        self.by_hand.map(|on| (on, Origin::Manual))
    }
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// Current journal format version. Version 1 (every switch put back) reads
/// as corrupt, which leaves Windows' setting as it is: its switches were
/// all made by hand.
pub const QUIET_JOURNAL_VERSION: u32 = 2;

/// The ownership state machine: who made the last change, and what an exit
/// owes. Pure; [`QuietGuard`] keeps it on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietJournal {
    pub version: u32,
    /// Who made the last change.
    pub last: Origin,
    /// The profile from before Kaleo's first automatic change since the
    /// user last switched by hand: what an exit puts back. None after a
    /// change by hand.
    pub put_back: Option<String>,
    /// The profile the last change set (or Windows last reported).
    pub set: String,
}

impl QuietJournal {
    /// The journal after `origin` switches Windows from `before` to
    /// `target`, given the journal so far. A change by hand clears any
    /// put-back; an automatic one keeps the profile from before the first
    /// automatic change still owed, or else takes `before`.
    #[must_use]
    pub fn after_change(
        journal: Option<&Self>,
        before: &str,
        origin: Origin,
        target: &str,
    ) -> Self {
        let put_back = match origin {
            Origin::Manual => None,
            Origin::Auto => Some(
                journal
                    .and_then(|journal| journal.owed(before))
                    .unwrap_or(before)
                    .to_owned(),
            ),
        };
        Self {
            version: QUIET_JOURNAL_VERSION,
            last: origin,
            put_back,
            set: target.to_owned(),
        }
    }

    /// The journal once Windows reports `now`, if that changes it: a
    /// profile Kaleo didn't set was switched by hand (Windows' own button
    /// or Settings), so nothing is owed any more.
    #[must_use]
    pub fn after_report(&self, now: &str) -> Option<Self> {
        (self.set != now).then(|| Self {
            version: QUIET_JOURNAL_VERSION,
            last: Origin::Manual,
            put_back: None,
            set: now.to_owned(),
        })
    }

    /// What an exit puts back while Windows shows `now`: only after an
    /// automatic change that Windows still shows.
    #[must_use]
    pub fn owed(&self, now: &str) -> Option<&str> {
        if self.last == Origin::Auto && self.set == now {
            self.put_back.as_deref()
        } else {
            None
        }
    }
}

/// Result of reading the journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuietRead {
    Missing,
    Valid(QuietJournal),
    /// Read, and broken (or from an older version).
    Corrupt,
    /// There, but Windows won't give its bytes: not known to be broken.
    Unreadable,
}

impl QuietRead {
    /// Whether an exit may have to reach Windows: only after an automatic
    /// change. Without one, a put-back never calls Windows.
    #[must_use]
    pub fn may_owe(&self) -> bool {
        matches!(self, Self::Valid(journal) if journal.last == Origin::Auto)
    }
}

/// The journal file: `<data dir>\quiet-journal.json`.
#[derive(Debug, Clone)]
pub struct QuietStore {
    path: PathBuf,
}

impl QuietStore {
    #[must_use]
    pub fn in_dir(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("quiet-journal.json"),
        }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn read(&self) -> QuietRead {
        match std::fs::read(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => QuietRead::Missing,
            Err(_) => QuietRead::Unreadable,
            Ok(bytes) => match serde_json::from_slice::<QuietJournal>(&bytes) {
                Ok(journal)
                    if journal.version == QUIET_JOURNAL_VERSION
                        && is_profile_name(&journal.set)
                        && journal.put_back.as_deref().is_none_or(is_profile_name) =>
                {
                    QuietRead::Valid(journal)
                }
                _ => QuietRead::Corrupt,
            },
        }
    }

    /// Reads the journal, trying again for up to [`READ_WITHIN`] while it
    /// can't be read (KD-091). Whatever it reads last is the answer,
    /// `Unreadable` included.
    #[must_use]
    pub fn read_patiently(&self) -> QuietRead {
        patiently(
            || self.read(),
            |found| *found == QuietRead::Unreadable,
            READ_WITHIN,
        )
    }

    pub fn write(&self, journal: &QuietJournal) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(journal).map_err(io::Error::other)?;
        atomic::write(&self.path, &bytes)
    }

    /// Deletes the journal. Deleting a missing journal is fine.
    pub fn remove(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    /// Writes `journal`, or deletes the file for none.
    fn keep(&self, journal: Option<&QuietJournal>) -> io::Result<()> {
        match journal {
            Some(journal) => self.write(journal),
            None => self.remove(),
        }
    }
}

/// What an exit did. Names on and off and who made the last change, never
/// a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuietRestore {
    /// Kaleo had not changed it.
    Nothing,
    /// Kaleo's automatic change is undone: the profile from before it is
    /// back.
    Restored { on: bool },
    /// The last change was the user's, by hand: it stays.
    Kept { on: bool },
    /// The journal was unreadable (or from an older version): Windows'
    /// setting is left as it is.
    Corrupt,
}

impl fmt::Display for QuietRestore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nothing => f.write_str("nothing to put back"),
            Self::Restored { on } => {
                write!(f, "last change {}, put back: {}", Origin::Auto, on_off(*on))
            }
            Self::Kept { on } => write!(f, "last change {}, kept: {}", Origin::Manual, on_off(*on)),
            Self::Corrupt => f.write_str("journal unreadable, left as it is"),
        }
    }
}

/// What came of sending Windows a profile's name.
struct Sent {
    /// Windows' answer to the last switch.
    put: Result<(), QuietError>,
    /// When it answered.
    landed: Instant,
    /// What it showed right after.
    shown: Result<String, QuietError>,
}

/// Switches Do Not Disturb, records who did, and puts Kaleo's own changes
/// back.
#[derive(Debug)]
pub struct QuietGuard<Q> {
    hours: Q,
    journal: QuietStore,
    /// [`BY_HAND_AFTER`], but for a test.
    by_hand_after: Duration,
}

impl<Q: QuietHours> QuietGuard<Q> {
    pub fn new(hours: Q, journal: QuietStore) -> Self {
        Self {
            hours,
            journal,
            by_hand_after: BY_HAND_AFTER,
        }
    }

    /// Windows' profile now. A name without the shape Windows gives is an
    /// error, never a profile: it is not journaled or switched to.
    pub fn profile(&self) -> Result<String, QuietError> {
        name_in(self.hours.profile()?.encode_utf16().collect())
    }

    /// Sets the profile, only ever to a name with Windows' shape.
    fn put(&self, profile: &str) -> Result<(), QuietError> {
        if !is_profile_name(profile) {
            return Err(QuietError::NotAName {
                units: profile.encode_utf16().collect(),
            });
        }
        self.hours.set_profile(profile)
    }

    /// Sends `profile` and looks at what Windows shows then, and again while
    /// that is garbage, up to [`SENDS`] times: the garbage is what Windows
    /// made of this very switch.
    fn send(&self, profile: &str) -> Sent {
        let mut times = 1;
        loop {
            let put = self.put(profile);
            let landed = Instant::now();
            let shown = self.profile();
            if times == SENDS || !matches!(shown, Err(QuietError::Unreadable { .. })) {
                return Sent { put, landed, shown };
            }
            times += 1;
            self.hours.note(&format!(
                "after the switch Windows has a name that can't be read; sent again (try {times})"
            ));
        }
    }

    /// The profile now while `journal` may owe one, and whether Windows said
    /// it. While Windows says garbage and saved garbage, that is what is left
    /// of Kaleo's own last switch or put-back (a switch by hand is journaled
    /// as the user's, or saved with its name), so what Kaleo set stands in.
    fn profile_or_set(&self, journal: Option<&QuietJournal>) -> Result<(String, bool), QuietError> {
        match (self.profile(), journal) {
            (Err(QuietError::Unreadable { .. }), Some(journal)) if journal.last == Origin::Auto => {
                self.hours.note(
                    "Windows has no name that can be read; Kaleo's own last switch stands in",
                );
                Ok((journal.set.clone(), false))
            }
            (said, _) => said.map(|now| (now, true)),
        }
    }

    /// Whether Do Not Disturb is on now.
    pub fn is_on(&self) -> Result<bool, QuietError> {
        Ok(is_quiet(&self.profile()?))
    }

    /// Takes in what Windows reports: a profile Kaleo didn't set was
    /// switched by hand, so the journal says so. Returns the journal as it
    /// now stands.
    ///
    /// A journal that can't be read is an error, not "no journal": a change
    /// journaled over it would forget what Kaleo owes, and a Scene's "on"
    /// would be put down as the user's own.
    pub fn notice(&self, now: &str) -> Result<Option<QuietJournal>, QuietError> {
        let journal = match self.journal.read_patiently() {
            QuietRead::Valid(journal) => journal,
            QuietRead::Unreadable => return Err(QuietError::JournalUnreadable),
            QuietRead::Missing | QuietRead::Corrupt => return Ok(None),
        };
        match journal.after_report(now) {
            Some(changed) => {
                self.journal.write(&changed).map_err(QuietError::Journal)?;
                Ok(Some(changed))
            }
            None => Ok(Some(journal)),
        }
    }

    /// Turns Do Not Disturb on or off for `origin`. "On" is the profile an
    /// automatic change still owes if that is a quiet one (the user's own,
    /// such as alarms-only), else Windows' own priority-only. Who made the
    /// change is journaled before it; a switch Windows refuses leaves the
    /// journal as it was.
    ///
    /// When Windows already shows what is asked there is nothing to
    /// switch, but asked by hand it still changes whose it is: "Keep it
    /// on" after Kaleo's own on makes it the user's, and the exit then
    /// leaves it (KD-108). Asked by Kaleo, nothing changes: what the user
    /// set stays the user's.
    pub fn set(&self, on: bool, origin: Origin) -> Result<(), QuietError> {
        let owing = match self.journal.read_patiently() {
            QuietRead::Valid(journal) => Some(journal),
            QuietRead::Unreadable => return Err(QuietError::JournalUnreadable),
            QuietRead::Missing | QuietRead::Corrupt => None,
        };
        let (current, said) = self.profile_or_set(owing.as_ref())?;
        let journal = self.notice(&current)?;
        if said && is_quiet(&current) == on {
            if origin == Origin::Manual
                && journal
                    .as_ref()
                    .is_some_and(|journal| journal.last == Origin::Auto)
            {
                let kept = QuietJournal::after_change(journal.as_ref(), &current, origin, &current);
                self.journal.write(&kept).map_err(QuietError::Journal)?;
            }
            return Ok(());
        }
        let target = if on {
            journal
                .as_ref()
                .and_then(|journal| journal.owed(&current))
                .filter(|profile| is_quiet(profile))
                .unwrap_or(PRIORITY_ONLY)
        } else {
            UNRESTRICTED
        }
        .to_owned();
        let next = QuietJournal::after_change(journal.as_ref(), &current, origin, &target);
        self.journal.write(&next).map_err(QuietError::Journal)?;
        // What Windows shows decides, not the answer to the switch: its
        // server restarts after one, and the answer can get lost with it.
        let Sent { put, landed, shown } = self.send(&target);
        let kept = shown.as_ref().is_ok_and(|now| *now == current);
        let failure = match (shown, put) {
            (Ok(now), _) if now == target => return Ok(()),
            (Ok(now), Ok(())) if landed.elapsed() >= self.by_hand_after => {
                QuietError::SwitchedBack { now }
            }
            (Ok(now), Ok(())) => QuietError::DidNotHold {
                wanted: target,
                now,
            },
            (_, Err(err)) | (Err(err), Ok(())) => err,
        };
        // Windows still shows what it had: nothing changed, so the journal
        // is what it was.
        if kept || self.profile().is_ok_and(|now| now == current) {
            self.journal
                .keep(journal.as_ref())
                .map_err(QuietError::Journal)?;
        }
        Err(failure)
    }

    /// The exit rule: puts back the profile from before Kaleo's first
    /// automatic change if the last change was Kaleo's and Windows still
    /// shows it; anything else stays as the user has it. Only an automatic
    /// change reaches Windows. Idempotent. On an error the journal stays,
    /// so the next try still knows what is owed. A journal that can't be
    /// read (KD-091) is tried for up to [`READ_WITHIN`]; still held, Windows
    /// is left alone, the journal stays, and the watchdog, the next start
    /// or the sign-in safety net finishes. Only a journal that was read and
    /// is broken counts as damaged. While Windows has only garbage for a
    /// name, what is owed is sent all the same, and again (KD-380).
    pub fn restore(&self) -> Result<QuietRestore, QuietError> {
        let outcome = match self.journal.read_patiently() {
            QuietRead::Missing => return Ok(QuietRestore::Nothing),
            QuietRead::Unreadable => return Err(QuietError::JournalUnreadable),
            QuietRead::Corrupt => QuietRestore::Corrupt,
            QuietRead::Valid(journal) if journal.last == Origin::Manual => QuietRestore::Kept {
                on: is_quiet(&journal.set),
            },
            QuietRead::Valid(journal) => {
                let (now, said) = self.profile_or_set(Some(&journal))?;
                match journal.owed(&now) {
                    Some(back) => {
                        if back != now || !said {
                            let Sent { put, shown, .. } = self.send(back);
                            put?;
                            let after = shown?;
                            if after != back {
                                return Err(QuietError::DidNotHold {
                                    wanted: back.to_owned(),
                                    now: after,
                                });
                            }
                        }
                        QuietRestore::Restored { on: is_quiet(back) }
                    }
                    None => QuietRestore::Kept { on: is_quiet(&now) },
                }
            }
        };
        self.journal.remove().map_err(QuietError::Journal)?;
        Ok(outcome)
    }
}

/// One call to Windows' quiet-hours setting, made in a short-lived helper
/// process (`kaleo-watchdog --quiet-*`) rather than in the dock.
///
/// Windows serves the setting from a shell process. When a process that has
/// talked to it is killed (End task, a crash), that server can stop
/// answering new callers for minutes. The dock is the process most likely to
/// be killed, so it never talks to the setting itself; the helper always
/// ends normally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietCall {
    /// Puts back what an earlier run owes, then reads.
    Check,
    /// Reads the profile, and journals a switch made in Windows.
    Read,
    /// Switches Do Not Disturb for an origin, then reads.
    Set(bool, Origin),
    /// Puts back Kaleo's own change if it is owed.
    Restore,
    /// [`QuietCall::Restore`] for a dock that has ended (the watchdog's):
    /// skipped if a dock has started since, as that one owns the setting
    /// and its start-up check puts back what the ended one left.
    RestoreAfterEnd,
}

impl QuietCall {
    /// The helper's command line for this call.
    #[must_use]
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Self::Check => &["--quiet-check"],
            Self::Read => &["--quiet-read"],
            Self::Set(true, Origin::Manual) => &["--quiet-set", "on"],
            Self::Set(false, Origin::Manual) => &["--quiet-set", "off"],
            Self::Set(true, Origin::Auto) => &["--quiet-set-auto", "on"],
            Self::Set(false, Origin::Auto) => &["--quiet-set-auto", "off"],
            Self::Restore => &["--quiet-restore"],
            Self::RestoreAfterEnd => &["--quiet-restore-after-end"],
        }
    }

    /// Whether the call is a put-back (it never reads the profile after).
    #[must_use]
    pub fn is_restore(self) -> bool {
        matches!(self, Self::Restore | Self::RestoreAfterEnd)
    }

    /// How long this call waits before it asks a garbling Windows again
    /// ([`ask_or_saved`]).
    #[must_use]
    pub fn garbled_wait(self) -> Duration {
        if self.is_restore() {
            GARBLED_WAIT_LEAVING
        } else {
            GARBLED_WAIT
        }
    }

    /// The call a command line names, if any.
    #[must_use]
    pub fn from_args(args: &[&str]) -> Option<Self> {
        match args {
            ["--quiet-check"] => Some(Self::Check),
            ["--quiet-read"] => Some(Self::Read),
            ["--quiet-set", "on"] => Some(Self::Set(true, Origin::Manual)),
            ["--quiet-set", "off"] => Some(Self::Set(false, Origin::Manual)),
            ["--quiet-set-auto", "on"] => Some(Self::Set(true, Origin::Auto)),
            ["--quiet-set-auto", "off"] => Some(Self::Set(false, Origin::Auto)),
            ["--quiet-restore"] => Some(Self::Restore),
            ["--quiet-restore-after-end"] => Some(Self::RestoreAfterEnd),
            _ => None,
        }
    }
}

/// What a [`QuietCall`] found, printed by the helper as one line of JSON.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietAnswer {
    /// What the exit rule did, when there was a journal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restored: Option<QuietRestore>,
    /// Why putting back failed. The journal stays for the next try.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_error: Option<String>,
    /// Why a switch failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_error: Option<String>,
    /// The switch landed and was switched back by hand before Windows had
    /// confirmed it. Not a failure: it is the user's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub switched_back: bool,
    /// Windows' profile after the call; none when it didn't answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Why the profile couldn't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_error: Option<String>,
    /// Why a switch made in Windows couldn't be journaled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journal_error: Option<String>,
}

impl QuietAnswer {
    /// Runs `call` in a helper (`exe`, the watchdog) and waits up to `wait`
    /// for its answer. A helper that takes longer is left to finish on its
    /// own and is never stopped: a switch it is still making must land, or
    /// be put back, so the user's setting is never left half done.
    pub fn ask(exe: &Path, call: QuietCall, wait: Duration) -> Result<Self, String> {
        let child = Command::new(exe)
            .args(call.args())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("no helper: {err}"))?;
        let (done, answered) = mpsc::channel();
        std::thread::Builder::new()
            .name("quiet-helper".into())
            .spawn(move || {
                let _ = done.send(child.wait_with_output());
            })
            .map_err(|err| format!("no thread to wait on the helper: {err}"))?;
        let output = answered
            .recv_timeout(wait)
            .map_err(|_| format!("no answer in {} s", wait.as_secs()))?
            .map_err(|err| format!("the helper failed: {err}"))?;
        let text = String::from_utf8_lossy(&output.stdout);
        serde_json::from_str(text.trim()).map_err(|err| {
            format!(
                "the helper ended ({}) without an answer: {err}",
                output.status
            )
        })
    }

    /// Makes the call.
    pub fn of<Q: QuietHours>(guard: &QuietGuard<Q>, call: QuietCall) -> Self {
        let mut answer = Self::default();
        if call == QuietCall::Check || call.is_restore() {
            match guard.restore() {
                Ok(QuietRestore::Nothing) => {}
                Ok(done) => answer.restored = Some(done),
                Err(err) => answer.restore_error = Some(err.to_string()),
            }
        }
        if let QuietCall::Set(on, origin) = call {
            match guard.set(on, origin) {
                Ok(()) => {}
                Err(QuietError::SwitchedBack { .. }) => answer.switched_back = true,
                Err(err) => answer.set_error = Some(err.to_string()),
            }
        }
        if !call.is_restore() {
            answer.read_into(guard);
        }
        if call == QuietCall::Read
            && let Some(profile) = &answer.profile
            && let Err(err) = guard.notice(profile)
        {
            answer.journal_error = Some(err.to_string());
        }
        answer
    }

    /// Only reads, journaling nothing: a read made while another call may
    /// be changing the setting.
    pub fn read<Q: QuietHours>(guard: &QuietGuard<Q>) -> Self {
        let mut answer = Self::default();
        answer.read_into(guard);
        answer
    }

    fn read_into<Q: QuietHours>(&mut self, guard: &QuietGuard<Q>) {
        match guard.profile() {
            Ok(profile) => self.profile = Some(profile),
            Err(err) => self.read_error = Some(err.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    const ALARMS_ONLY: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";
    use Origin::{Auto, Manual};

    /// Windows' setting, in memory.
    struct FakeHours {
        profile: RefCell<String>,
        sets: Cell<u32>,
        broken: Cell<bool>,
        /// Windows ignores sets.
        stuck: Cell<bool>,
        /// Windows does what it is told, but its answer gets lost.
        lost: Cell<bool>,
    }

    impl FakeHours {
        fn new(profile: &str) -> Self {
            Self {
                profile: RefCell::new(profile.to_owned()),
                sets: Cell::new(0),
                broken: Cell::new(false),
                stuck: Cell::new(false),
                lost: Cell::new(false),
            }
        }
        fn now(&self) -> String {
            self.profile.borrow().clone()
        }
        /// The user changes it in Windows (its own button or Settings).
        fn user_sets(&self, profile: &str) {
            *self.profile.borrow_mut() = profile.to_owned();
        }
    }

    impl QuietHours for FakeHours {
        fn profile(&self) -> Result<String, QuietError> {
            if self.broken.get() {
                return Err(QuietError::Unavailable("gone".to_owned()));
            }
            Ok(self.now())
        }
        fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
            if self.broken.get() {
                return Err(QuietError::Unavailable("gone".to_owned()));
            }
            self.sets.set(self.sets.get() + 1);
            if !self.stuck.get() {
                *self.profile.borrow_mut() = profile.to_owned();
            }
            if self.lost.get() {
                return Err(QuietError::Unavailable("the call failed".to_owned()));
            }
            Ok(())
        }
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn store() -> io::Result<(tempfile::TempDir, QuietStore)> {
        let dir = tempfile::tempdir()?;
        let store = QuietStore::in_dir(dir.path());
        Ok((dir, store))
    }

    fn auto(put_back: &str, set: &str) -> QuietJournal {
        QuietJournal {
            version: QUIET_JOURNAL_VERSION,
            last: Auto,
            put_back: Some(put_back.to_owned()),
            set: set.to_owned(),
        }
    }

    fn manual(set: &str) -> QuietJournal {
        QuietJournal {
            version: QUIET_JOURNAL_VERSION,
            last: Manual,
            put_back: None,
            set: set.to_owned(),
        }
    }

    #[test]
    fn the_state_machine_owes_only_kaleos_own_change_windows_still_shows() {
        let first = QuietJournal::after_change(None, UNRESTRICTED, Auto, PRIORITY_ONLY);
        assert_eq!(first, auto(UNRESTRICTED, PRIORITY_ONLY));
        assert_eq!(first.owed(PRIORITY_ONLY), Some(UNRESTRICTED));
        // Windows shows something else: switched by hand since.
        assert_eq!(first.owed(ALARMS_ONLY), None);
        // A second automatic change keeps the profile from before the first.
        let second = QuietJournal::after_change(Some(&first), PRIORITY_ONLY, Auto, UNRESTRICTED);
        assert_eq!(second, auto(UNRESTRICTED, UNRESTRICTED));
        // A change by hand clears it, and the next automatic change owes
        // the user's hand-picked profile.
        let by_hand = QuietJournal::after_change(Some(&first), PRIORITY_ONLY, Manual, ALARMS_ONLY);
        assert_eq!(by_hand, manual(ALARMS_ONLY));
        assert_eq!(by_hand.owed(ALARMS_ONLY), None);
        let after = QuietJournal::after_change(Some(&by_hand), ALARMS_ONLY, Auto, UNRESTRICTED);
        assert_eq!(after.owed(UNRESTRICTED), Some(ALARMS_ONLY));
        // A report of what Kaleo set changes nothing; anything else is a
        // switch by hand.
        assert_eq!(first.after_report(PRIORITY_ONLY), None);
        assert_eq!(first.after_report(UNRESTRICTED), Some(manual(UNRESTRICTED)));
    }

    /// KD-200.
    #[test]
    fn a_switch_made_out_of_reach_is_sent_with_its_origin() {
        for on in [true, false] {
            for windows_on in [true, false] {
                let mut here = QuietHere::default();
                here.switch(!on, Origin::Manual);
                here.switch(on, Origin::Manual);
                assert_eq!(
                    here.to_send(windows_on),
                    Some((on, Origin::Manual)),
                    "by hand it is always sent, so the journal says whose it is"
                );
            }
        }
        // A Scene's, or a Smart moment's.
        let mut here = QuietHere::default();
        here.switch(true, Origin::Auto);
        assert_eq!(here.to_send(false), Some((true, Origin::Auto)));
        assert_eq!(here.to_send(true), None, "on already: the user's");
        // Off by hand in it: the user's word, whatever Windows has.
        here.switch(false, Origin::Manual);
        assert_eq!(here.to_send(false), Some((false, Origin::Manual)));
        assert_eq!(here.to_send(true), Some((false, Origin::Manual)));
    }

    #[test]
    fn with_nothing_switched_windows_own_state_counts() {
        for windows_on in [true, false] {
            let mut here = QuietHere::default();
            assert_eq!(here.to_send(windows_on), None);
            // A Scene came and went before Windows was there.
            here.switch(true, Origin::Auto);
            here.switch(false, Origin::Auto);
            assert_eq!(here.to_send(windows_on), None);
        }
        // The user had switched it on before that Scene.
        let mut here = QuietHere::default();
        here.switch(true, Origin::Manual);
        here.switch(true, Origin::Auto);
        assert_eq!(here.to_send(false), Some((true, Origin::Manual)));
    }

    /// Sent, it is journaled as any other switch: the exit leaves the
    /// user's, and takes back a Scene's.
    #[test]
    fn sent_later_it_follows_the_exit_rule() -> TestResult {
        for (origin, after) in [
            (Origin::Manual, PRIORITY_ONLY),
            (Origin::Auto, UNRESTRICTED),
        ] {
            let (_dir, journal) = store()?;
            let windows = FakeHours::new(UNRESTRICTED);
            let guard = QuietGuard::new(&windows, journal);
            let mut here = QuietHere::default();
            here.switch(true, origin);
            let (on, origin) = here.to_send(guard.is_on()?).ok_or("nothing to send")?;
            guard.set(on, origin)?;
            assert!(guard.is_on()?);
            guard.restore()?;
            assert_eq!(windows.now(), after);
        }
        Ok(())
    }

    #[test]
    fn manual_on_then_exit_puts_nothing_back() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Manual)?;
        assert_eq!(hours.now(), PRIORITY_ONLY);
        assert_eq!(journal.read(), QuietRead::Valid(manual(PRIORITY_ONLY)));
        assert!(!journal.read().may_owe());
        let sets = hours.sets.get();
        // Quit, or the watchdog after a crash or End task.
        assert_eq!(guard.restore()?, QuietRestore::Kept { on: true });
        assert_eq!(hours.now(), PRIORITY_ONLY);
        assert_eq!(hours.sets.get(), sets);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn a_manual_exit_never_reaches_windows() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Manual)?;
        hours.broken.set(true);
        assert_eq!(guard.restore()?, QuietRestore::Kept { on: true });
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn auto_on_then_exit_puts_the_setting_from_before_back() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        assert_eq!(hours.now(), PRIORITY_ONLY);
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(UNRESTRICTED, PRIORITY_ONLY))
        );
        assert!(journal.read().may_owe());
        // A crash here; the watchdog restores.
        let restore = QuietGuard::new(&hours, journal.clone()).restore()?;
        assert_eq!(restore, QuietRestore::Restored { on: false });
        assert_eq!(hours.now(), UNRESTRICTED);
        assert_eq!(journal.read(), QuietRead::Missing);
        // Idempotent.
        assert_eq!(guard.restore()?, QuietRestore::Nothing);
        Ok(())
    }

    #[test]
    fn auto_on_then_a_manual_switch_puts_nothing_back() -> TestResult {
        for last in [false, true] {
            let (_dir, journal) = store()?;
            let hours = FakeHours::new(UNRESTRICTED);
            let guard = QuietGuard::new(&hours, journal.clone());
            guard.set(true, Auto)?;
            guard.set(false, Manual)?;
            if last {
                guard.set(true, Manual)?;
            }
            assert_eq!(guard.restore()?, QuietRestore::Kept { on: last });
            assert_eq!(hours.now(), if last { PRIORITY_ONLY } else { UNRESTRICTED });
            assert_eq!(journal.read(), QuietRead::Missing);
        }
        Ok(())
    }

    /// KD-108: "Keep it on" in a moment's toast asks for on while Kaleo's
    /// own on already shows. Windows has nothing to switch, but the change
    /// is the user's from then on, and Quit must leave it.
    #[test]
    fn kaleos_own_on_kept_by_hand_stays_on_at_exit() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        let sets = hours.sets.get();
        guard.set(true, Manual)?;
        assert_eq!(
            hours.sets.get(),
            sets,
            "Windows already shows it: nothing is switched"
        );
        assert_eq!(journal.read(), QuietRead::Valid(manual(PRIORITY_ONLY)));
        assert_eq!(guard.restore()?, QuietRestore::Kept { on: true });
        assert_eq!(hours.now(), PRIORITY_ONLY);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    /// The same for off: Kaleo's own off (a Scene ending early) that the
    /// user then asks for by hand is the user's.
    #[test]
    fn kaleos_own_off_kept_by_hand_is_not_put_back() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(PRIORITY_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(false, Auto)?;
        guard.set(false, Manual)?;
        assert_eq!(guard.restore()?, QuietRestore::Kept { on: false });
        assert_eq!(hours.now(), UNRESTRICTED);
        Ok(())
    }

    /// Kaleo asking for what the user already set changes nothing: it
    /// stays the user's, and no journal is made for it.
    #[test]
    fn kaleo_asking_for_what_already_shows_takes_nothing_over() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Manual)?;
        guard.set(true, Auto)?;
        assert_eq!(journal.read(), QuietRead::Valid(manual(PRIORITY_ONLY)));
        assert_eq!(guard.restore()?, QuietRestore::Kept { on: true });
        // With no journal at all, a by-hand ask for what shows makes none.
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(PRIORITY_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Manual)?;
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn auto_then_a_switch_in_windows_puts_nothing_back() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        hours.user_sets(ALARMS_ONLY);
        let sets = hours.sets.get();
        // Unseen by the dock: Windows shows another profile at exit.
        assert_eq!(guard.restore()?, QuietRestore::Kept { on: true });
        assert_eq!(hours.now(), ALARMS_ONLY);
        assert_eq!(hours.sets.get(), sets);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn a_switch_in_windows_back_to_kaleos_profile_is_still_the_users() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        // Off then on again in Windows; the dock reads each switch.
        hours.user_sets(UNRESTRICTED);
        let read = QuietAnswer::of(&guard, QuietCall::Read);
        assert_eq!(read.journal_error, None);
        assert_eq!(journal.read(), QuietRead::Valid(manual(UNRESTRICTED)));
        hours.user_sets(PRIORITY_ONLY);
        QuietAnswer::of(&guard, QuietCall::Read);
        assert_eq!(guard.restore()?, QuietRestore::Kept { on: true });
        assert_eq!(hours.now(), PRIORITY_ONLY);
        Ok(())
    }

    #[test]
    fn the_exact_profile_comes_back_not_just_off() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(ALARMS_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(false, Auto)?;
        assert_eq!(hours.now(), UNRESTRICTED);
        assert_eq!(guard.restore()?, QuietRestore::Restored { on: true });
        assert_eq!(hours.now(), ALARMS_ONLY);
        Ok(())
    }

    #[test]
    fn on_again_is_the_users_own_quiet_profile() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(ALARMS_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(false, Auto)?;
        guard.set(true, Auto)?;
        assert_eq!(hours.now(), ALARMS_ONLY);
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(ALARMS_ONLY, ALARMS_ONLY))
        );
        let sets = hours.sets.get();
        assert_eq!(guard.restore()?, QuietRestore::Restored { on: true });
        assert_eq!(hours.sets.get(), sets, "nothing left to switch");
        Ok(())
    }

    #[test]
    fn after_a_manual_switch_the_next_auto_change_owes_the_users_profile() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        hours.user_sets(ALARMS_ONLY);
        guard.set(false, Auto)?;
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(ALARMS_ONLY, UNRESTRICTED))
        );
        guard.restore()?;
        assert_eq!(hours.now(), ALARMS_ONLY);
        Ok(())
    }

    #[test]
    fn only_names_with_windows_shape_are_profiles() {
        assert!(is_profile_name(UNRESTRICTED));
        assert!(is_profile_name(PRIORITY_ONLY));
        assert!(is_profile_name(ALARMS_ONLY));
        assert!(!is_profile_name("\u{3f2d}\u{36db}\u{29e2}\u{2ab6}"));
        assert!(!is_profile_name("Microsoft.QuietHoursProfile."));
        assert!(!is_profile_name(
            "Microsoft.QuietHoursProfile.Priority Only"
        ));
        assert!(!is_profile_name(""));
    }

    #[test]
    fn a_garbled_read_is_never_journaled_or_sent_back() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        // By hand: garbage after Kaleo's own switch is Kaleo's to mend (below).
        guard.set(true, Manual)?;
        let before = journal.read();
        // Windows answers a read with stray characters.
        hours.user_sets("\u{3f2d}\u{36db}\u{29e2}\u{2ab6}");
        assert!(matches!(
            guard.profile(),
            Err(QuietError::Unreadable { units }) if units == [0x3f2d, 0x36db, 0x29e2, 0x2ab6]
        ));
        let sets = hours.sets.get();
        assert!(guard.set(false, Manual).is_err());
        assert!(guard.set(false, Auto).is_err());
        assert_eq!(journal.read(), before);
        assert_eq!(guard.restore()?, QuietRestore::Kept { on: true });
        assert_eq!(hours.sets.get(), sets);
        // Windows reads right again: the switch and the exit work as before.
        hours.user_sets(PRIORITY_ONLY);
        guard.set(false, Manual)?;
        assert_eq!(hours.now(), UNRESTRICTED);
        Ok(())
    }

    /// Bytes shaped like the ones Windows saves: the name as UTF-16 in the
    /// middle, at an odd place.
    fn blob(names: &[&str]) -> Vec<u8> {
        let mut bytes = vec![0x02, 0, 0, 0, 0x43, 0x42, 0x01, 0, 0xc2, 0x0a, 0x28];
        for name in names {
            bytes.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
            bytes.extend([0xca, 0x28, 0xd0]);
        }
        bytes
    }

    #[test]
    fn the_saved_setting_names_its_profile() {
        for name in PROFILES {
            assert_eq!(saved_profile(&blob(&[name])).as_deref(), Some(name));
        }
        // Nothing, cut short, a name Kaleo doesn't know, or two of them: no
        // guess.
        let whole = blob(&[PRIORITY_ONLY]);
        assert_eq!(saved_profile(&[]), None);
        assert_eq!(saved_profile(&blob(&[])), None);
        assert_eq!(saved_profile(&whole[..whole.len() - 6]), None);
        assert_eq!(
            saved_profile(&blob(&["Microsoft.QuietHoursProfile.Later"])),
            None
        );
        assert_eq!(saved_profile(&blob(&[UNRESTRICTED, PRIORITY_ONLY])), None);
        assert_eq!(
            saved_profile(&blob(&[UNRESTRICTED, "Microsoft.QuietHoursProfile.Later"])),
            None
        );
    }

    #[test]
    fn the_saved_name_stands_in_only_while_windows_says_garbage() -> TestResult {
        let units = |text: &str| -> Vec<u16> { text.encode_utf16().collect() };
        let ask = |answers: &[&str], saved: Option<&str>| {
            let answers = RefCell::new(answers.to_vec());
            let waits = Cell::new(0);
            let told = RefCell::new(Vec::new());
            let said = ask_or_saved(
                || {
                    let mut answers = answers.borrow_mut();
                    Ok(units(if answers.len() > 1 {
                        answers.remove(0)
                    } else {
                        answers[0]
                    }))
                },
                || saved.map(str::to_owned).ok_or("nothing there".to_owned()),
                || waits.set(waits.get() + 1),
                |line| told.borrow_mut().push(line.to_owned()),
            );
            // The log hears of garbage once, also when a name stood in.
            let told = told.into_inner();
            let garbage = told.iter().filter(|line| line.contains("can't be read"));
            assert_eq!(garbage.count(), usize::from(waits.get() > 0));
            said.map(|said| (said, waits.get()))
        };
        let stray = "\u{3f2d}\u{36db}\u{29e2}\u{2ab6}\u{11}";
        // Windows' own word counts, at once or on a later try.
        assert_eq!(
            ask(&[PRIORITY_ONLY], Some(UNRESTRICTED))?,
            (PRIORITY_ONLY.to_owned(), 0)
        );
        assert_eq!(
            ask(&[stray, stray, stray, PRIORITY_ONLY], Some(UNRESTRICTED))?,
            (PRIORITY_ONLY.to_owned(), 3)
        );
        // It keeps saying garbage: what it saved.
        assert_eq!(
            ask(&[stray], Some(PRIORITY_ONLY))?,
            (PRIORITY_ONLY.to_owned(), 3)
        );
        // Neither: an error that says what it was.
        assert_eq!(
            ask(&[stray], None).map_err(|err| err.to_string()),
            Err(
                "Windows gave a profile name that can't be read (5 characters: 3f2d 36db 29e2 2ab6 0011)"
                    .to_owned()
            )
        );
        // Not even text (half of a pair), and a long one.
        let said = |units: &[u16]| {
            ask_or_saved(|| Ok(units.to_vec()), || Err(String::new()), || (), |_| ())
                .map_err(|err| err.to_string())
        };
        assert_eq!(
            said(&[0xd800, 0x41]),
            Err(
                "Windows gave a profile name that can't be read (2 characters: d800 0041)"
                    .to_owned()
            )
        );
        assert_eq!(
            said(&[0x41; 40]),
            Err(format!(
                "Windows gave a profile name that can't be read (40 characters:{} and more)",
                " 0041".repeat(32)
            ))
        );
        // Out of reach is no garbage: no waiting, nothing saved is read.
        let away = ask_or_saved(
            || Err(QuietError::Unavailable("away".to_owned())),
            || Ok(UNRESTRICTED.to_owned()),
            || (),
            |_| (),
        );
        assert!(matches!(away, Err(QuietError::Unavailable(_))));
        Ok(())
    }

    #[test]
    fn the_log_says_whether_the_saved_name_stood_in() {
        let told = |saved: Result<String, String>| {
            let told = RefCell::new(Vec::new());
            let _ = ask_or_saved(
                || Ok(vec![0x3f2d]),
                || saved,
                || (),
                |line| told.borrow_mut().push(line.to_owned()),
            );
            told.into_inner().split_off(1)
        };
        assert_eq!(
            told(Ok(PRIORITY_ONLY.to_owned())),
            ["what Windows saved stands in: on"]
        );
        assert_eq!(
            told(Ok(UNRESTRICTED.to_owned())),
            ["what Windows saved stands in: off"]
        );
        assert_eq!(
            told(Err(why_no_name(&blob(&[UNRESTRICTED, PRIORITY_ONLY])))),
            [
                "what Windows saved can't stand in: 177 bytes with 2 profile names (off 1, priority only 1, alarms only 0)"
            ]
        );
        assert_eq!(
            why_no_name(&[]),
            "0 bytes with 0 profile names (off 0, priority only 0, alarms only 0)"
        );
    }

    /// Windows takes a switch, saves it, and says garbage for it.
    struct Garbling {
        saved: FakeHours,
        wait: Duration,
        waited: Cell<Duration>,
    }

    impl QuietHours for Garbling {
        fn profile(&self) -> Result<String, QuietError> {
            ask_or_saved(
                || Ok(vec![0x3f2d, 0x36db]),
                || Ok(self.saved.now()),
                || self.waited.set(self.waited.get() + self.wait),
                |_| (),
            )
        }
        fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
            self.saved.set_profile(profile)
        }
    }

    #[test]
    fn a_put_back_while_windows_garbles_stays_under_quit_s_two_seconds() -> TestResult {
        for call in [QuietCall::Restore, QuietCall::RestoreAfterEnd] {
            let (_dir, journal) = store()?;
            journal.write(&auto(UNRESTRICTED, PRIORITY_ONLY))?;
            let hours = Garbling {
                saved: FakeHours::new(PRIORITY_ONLY),
                wait: call.garbled_wait(),
                waited: Cell::new(Duration::ZERO),
            };
            let answer = QuietAnswer::of(&QuietGuard::new(&hours, journal.clone()), call);
            assert_eq!(answer.restored, Some(QuietRestore::Restored { on: false }));
            assert_eq!(hours.saved.now(), UNRESTRICTED);
            assert_eq!(journal.read(), QuietRead::Missing);
            // The rest of the two seconds is for Windows' own answers.
            let waited = hours.waited.get();
            assert!(waited <= Duration::from_secs(1), "{call:?}: {waited:?}");
        }
        // With no exit waiting, Windows gets its time.
        assert_eq!(QuietCall::Read.garbled_wait(), GARBLED_WAIT);
        Ok(())
    }

    /// Windows takes a name and has only garbage for it, saved too, until it
    /// was sent `right_after` times (KD-380, CI job 160232837013).
    struct Mangling {
        real: FakeHours,
        right_after: u32,
        garbage: Cell<bool>,
        told: Cell<u32>,
    }

    impl Mangling {
        fn new(profile: &str, right_after: u32) -> Self {
            Self {
                real: FakeHours::new(profile),
                right_after,
                garbage: Cell::new(false),
                told: Cell::new(0),
            }
        }
    }

    impl QuietHours for Mangling {
        fn profile(&self) -> Result<String, QuietError> {
            if self.garbage.get() {
                return Err(QuietError::Unreadable {
                    units: vec![0xa92d, 0xa7fa, 0x8df6, 0xe442, 0x5],
                });
            }
            self.real.profile()
        }
        fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
            self.real.set_profile(profile)?;
            self.garbage.set(self.real.sets.get() < self.right_after);
            Ok(())
        }
        fn note(&self, _line: &str) {
            self.told.set(self.told.get() + 1);
        }
    }

    #[test]
    fn a_put_back_windows_makes_garbage_of_is_sent_again() -> TestResult {
        for call in [
            QuietCall::RestoreAfterEnd,
            QuietCall::Restore,
            QuietCall::Check,
        ] {
            let (_dir, journal) = store()?;
            journal.write(&auto(UNRESTRICTED, PRIORITY_ONLY))?;
            let hours = Mangling::new(PRIORITY_ONLY, 3);
            let answer = QuietAnswer::of(&QuietGuard::new(&hours, journal.clone()), call);
            assert_eq!(answer.restored, Some(QuietRestore::Restored { on: false }));
            assert_eq!(hours.profile()?, UNRESTRICTED);
            assert_eq!((hours.real.sets.get(), hours.told.get()), (3, 2));
            assert_eq!(journal.read(), QuietRead::Missing);
        }
        Ok(())
    }

    #[test]
    fn sent_three_times_in_vain_the_journal_stays_and_the_next_try_sends_it_again() -> TestResult {
        let (_dir, journal) = store()?;
        journal.write(&auto(UNRESTRICTED, PRIORITY_ONLY))?;
        let hours = Mangling::new(PRIORITY_ONLY, 5);
        let guard = QuietGuard::new(&hours, journal.clone());
        assert!(matches!(
            guard.restore(),
            Err(QuietError::Unreadable { .. })
        ));
        assert_eq!(hours.real.sets.get(), SENDS);
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(UNRESTRICTED, PRIORITY_ONLY))
        );
        // The next start finds only garbage, and still knows what is owed.
        assert_eq!(guard.restore()?, QuietRestore::Restored { on: false });
        assert_eq!(hours.profile()?, UNRESTRICTED);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn garbage_is_never_taken_for_the_put_back_even_when_kaleo_set_what_it_owes() -> TestResult {
        let (_dir, journal) = store()?;
        journal.write(&auto(UNRESTRICTED, UNRESTRICTED))?;
        let hours = Mangling::new(PRIORITY_ONLY, 0);
        hours.garbage.set(true);
        let guard = QuietGuard::new(&hours, journal.clone());
        assert_eq!(guard.restore()?, QuietRestore::Restored { on: false });
        assert_eq!(hours.profile()?, UNRESTRICTED);
        Ok(())
    }

    #[test]
    fn with_nothing_owed_garbage_is_left_alone() -> TestResult {
        // No journal, and a switch by hand: nothing here is Kaleo's to send.
        for by_hand in [None, Some(manual(PRIORITY_ONLY))] {
            let (_dir, journal) = store()?;
            journal.keep(by_hand.as_ref())?;
            let hours = Mangling::new(PRIORITY_ONLY, 0);
            hours.garbage.set(true);
            let guard = QuietGuard::new(&hours, journal);
            assert!(guard.set(true, Auto).is_err());
            guard.restore()?;
            assert_eq!(hours.real.sets.get(), 0);
        }
        Ok(())
    }

    #[test]
    fn a_switch_windows_makes_garbage_of_is_sent_again() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = Mangling::new(UNRESTRICTED, 2);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        assert_eq!(hours.profile()?, PRIORITY_ONLY);
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(UNRESTRICTED, PRIORITY_ONLY))
        );
        // Garbage later on: Kaleo's own off goes out, and the exit still
        // owes the user's own.
        hours.garbage.set(true);
        guard.set(false, Auto)?;
        assert_eq!(hours.profile()?, UNRESTRICTED);
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(UNRESTRICTED, UNRESTRICTED))
        );
        assert_eq!(guard.restore()?, QuietRestore::Restored { on: false });
        Ok(())
    }

    #[test]
    fn a_journal_holding_a_garbled_name_is_corrupt() -> TestResult {
        let (_dir, journal) = store()?;
        let mut bad = auto(UNRESTRICTED, PRIORITY_ONLY);
        bad.put_back = Some("\u{3f2d}\u{36db}".to_owned());
        journal.write(&bad)?;
        assert_eq!(journal.read(), QuietRead::Corrupt);
        let hours = FakeHours::new(PRIORITY_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        guard.set(false, Auto)?;
        guard.set(true, Auto)?;
        assert_eq!(hours.now(), PRIORITY_ONLY);
        Ok(())
    }

    #[test]
    fn nothing_is_journaled_when_nothing_changes() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(PRIORITY_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        guard.set(true, Manual)?;
        assert_eq!(hours.sets.get(), 0);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn a_failed_restore_keeps_the_journal() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        hours.broken.set(true);
        assert!(guard.restore().is_err());
        assert!(journal.read().may_owe());
        hours.broken.set(false);
        hours.stuck.set(true);
        assert!(matches!(
            guard.restore(),
            Err(QuietError::DidNotHold { .. })
        ));
        assert!(journal.read().may_owe());
        hours.stuck.set(false);
        guard.restore()?;
        assert_eq!(hours.now(), UNRESTRICTED);
        Ok(())
    }

    #[test]
    fn a_switch_windows_refuses_leaves_the_journal_as_it_was() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        hours.stuck.set(true);
        // A switch by hand that never lands takes nothing away from the
        // put-back Kaleo owes.
        assert!(matches!(
            guard.set(false, Manual),
            Err(QuietError::DidNotHold { .. })
        ));
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(UNRESTRICTED, PRIORITY_ONLY))
        );
        hours.stuck.set(false);
        guard.restore()?;
        // With no journal before, none after.
        hours.stuck.set(true);
        assert!(guard.set(true, Auto).is_err());
        assert_eq!(journal.read(), QuietRead::Missing);
        assert_eq!(guard.restore()?, QuietRestore::Nothing);
        Ok(())
    }

    #[test]
    fn a_corrupt_or_old_journal_leaves_windows_alone() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(PRIORITY_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        for bytes in [
            b"{not json".as_slice(),
            // Version 1: every switch was the tile's, by hand.
            br#"{"version":1,"original":"Microsoft.QuietHoursProfile.Unrestricted","set":"Microsoft.QuietHoursProfile.PriorityOnly"}"#,
        ] {
            std::fs::write(journal.path(), bytes)?;
            assert!(!journal.read().may_owe());
            assert_eq!(guard.restore()?, QuietRestore::Corrupt);
            assert_eq!(hours.now(), PRIORITY_ONLY);
            assert_eq!(hours.sets.get(), 0);
            assert_eq!(journal.read(), QuietRead::Missing);
        }
        Ok(())
    }

    /// The journal, held the way another program can hold it: it is
    /// there and can't be read, and reading it is an error, never
    /// "missing". [`Held::free`] lets go in one step, so a reader trying
    /// again never finds the place empty between the two.
    struct Held {
        /// Windows: the file itself, open and shared with nobody.
        #[cfg(windows)]
        handle: std::fs::File,
        /// Elsewhere: where the file waits while a link that points at
        /// itself stands in its place (reading it fails, as too many
        /// links); the file is renamed back over it, which is one step.
        #[cfg(not(windows))]
        aside: PathBuf,
        #[cfg(not(windows))]
        path: PathBuf,
    }

    impl Held {
        #[cfg_attr(
            windows,
            expect(
                clippy::unnecessary_wraps,
                reason = "letting go can fail elsewhere, where it is a rename"
            )
        )]
        fn free(self) -> io::Result<()> {
            #[cfg(windows)]
            {
                drop(self.handle);
                Ok(())
            }
            #[cfg(not(windows))]
            std::fs::rename(&self.aside, &self.path)
        }
    }

    fn hold(journal: &QuietStore) -> io::Result<Held> {
        let path = journal.path().to_owned();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let handle = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)?;
            Ok(Held { handle })
        }
        #[cfg(not(windows))]
        {
            let aside = path.with_extension("aside");
            std::fs::rename(&path, &aside)?;
            std::os::unix::fs::symlink(&path, &path)?;
            Ok(Held { aside, path })
        }
    }

    /// The journal's place holds something, readable or not.
    fn there(journal: &QuietStore) -> bool {
        std::fs::symlink_metadata(journal.path()).is_ok()
    }

    #[test]
    fn a_journal_held_at_quit_leaves_windows_and_the_journal_alone() -> TestResult {
        // KD-091: a Scene turned it on; the journal is held as Kaleo quits.
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        let sets = hours.sets.get();
        let held = hold(&journal)?;
        let begun = std::time::Instant::now();
        assert!(matches!(
            guard.restore(),
            Err(QuietError::JournalUnreadable)
        ));
        assert!(
            begun.elapsed() >= READ_WITHIN,
            "tried again for a second first"
        );
        assert_eq!(journal.read(), QuietRead::Unreadable);
        assert_eq!(
            (hours.now(), hours.sets.get()),
            (PRIORITY_ONLY.to_owned(), sets)
        );
        assert!(there(&journal), "the journal stays for the next try");
        // Once it is free, the next try (the watchdog, the next start, the
        // sign-in safety net) puts back what was owed.
        held.free()?;
        assert_eq!(guard.restore()?, QuietRestore::Restored { on: false });
        assert_eq!(hours.now(), UNRESTRICTED);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn a_journal_held_during_a_scene_is_never_written_over() -> TestResult {
        // KD-091: with the journal held, a Scene's switch would otherwise
        // start a new journal and put its "on" down as the user's own.
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        let sets = hours.sets.get();
        let held = hold(&journal)?;
        for on in [false, true] {
            assert!(matches!(
                guard.set(on, Auto),
                Err(QuietError::JournalUnreadable)
            ));
        }
        assert!(matches!(
            guard.notice(PRIORITY_ONLY),
            Err(QuietError::JournalUnreadable)
        ));
        assert_eq!(
            (hours.now(), hours.sets.get()),
            (PRIORITY_ONLY.to_owned(), sets)
        );
        held.free()?;
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(UNRESTRICTED, PRIORITY_ONLY))
        );
        Ok(())
    }

    #[test]
    fn a_patient_read_takes_the_quiet_journal_once_it_is_free() -> TestResult {
        let (_dir, journal) = store()?;
        journal.write(&auto(UNRESTRICTED, PRIORITY_ONLY))?;
        let held = hold(&journal)?;
        let freeing = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            held.free()
        });
        assert_eq!(
            journal.read_patiently(),
            QuietRead::Valid(auto(UNRESTRICTED, PRIORITY_ONLY))
        );
        freeing
            .join()
            .map_err(|_| "the freeing thread panicked")??;
        Ok(())
    }

    #[test]
    fn a_call_round_trips_its_command_line() {
        for call in [
            QuietCall::Check,
            QuietCall::Read,
            QuietCall::Set(true, Manual),
            QuietCall::Set(false, Manual),
            QuietCall::Set(true, Auto),
            QuietCall::Set(false, Auto),
            QuietCall::Restore,
            QuietCall::RestoreAfterEnd,
        ] {
            assert_eq!(QuietCall::from_args(call.args()), Some(call));
        }
        assert_eq!(QuietCall::from_args(&["--quiet-set", "maybe"]), None);
        assert_eq!(QuietCall::from_args(&["--quiet-read", "extra"]), None);
    }

    #[test]
    fn a_check_puts_back_then_reads() -> TestResult {
        let (_dir, journal) = store()?;
        journal.write(&auto(UNRESTRICTED, PRIORITY_ONLY))?;
        let guard = QuietGuard::new(FakeHours::new(PRIORITY_ONLY), journal.clone());
        let answer = QuietAnswer::of(&guard, QuietCall::Check);
        assert_eq!(answer.profile.as_deref(), Some(UNRESTRICTED));
        assert_eq!(answer.restored, Some(QuietRestore::Restored { on: false }));
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn a_read_never_puts_back() -> TestResult {
        let (_dir, journal) = store()?;
        journal.write(&auto(UNRESTRICTED, PRIORITY_ONLY))?;
        let guard = QuietGuard::new(FakeHours::new(PRIORITY_ONLY), journal.clone());
        let answer = QuietAnswer::of(&guard, QuietCall::Read);
        assert_eq!(answer.profile.as_deref(), Some(PRIORITY_ONLY));
        assert_eq!(answer.restored, None);
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(UNRESTRICTED, PRIORITY_ONLY))
        );
        Ok(())
    }

    #[test]
    fn a_read_without_the_turn_journals_nothing() -> TestResult {
        let (_dir, journal) = store()?;
        journal.write(&auto(UNRESTRICTED, PRIORITY_ONLY))?;
        let guard = QuietGuard::new(FakeHours::new(ALARMS_ONLY), journal.clone());
        let answer = QuietAnswer::read(&guard);
        assert_eq!(answer.profile.as_deref(), Some(ALARMS_ONLY));
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(UNRESTRICTED, PRIORITY_ONLY))
        );
        Ok(())
    }

    #[test]
    fn a_set_switches_and_reads_back() -> TestResult {
        let (_dir, journal) = store()?;
        let guard = QuietGuard::new(FakeHours::new(UNRESTRICTED), journal);
        let answer = QuietAnswer::of(&guard, QuietCall::Set(true, Manual));
        assert_eq!(answer.profile.as_deref(), Some(PRIORITY_ONLY));
        assert_eq!(answer.set_error, None);
        Ok(())
    }

    #[test]
    fn a_switch_whose_answer_got_lost_is_what_windows_shows() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        hours.lost.set(true);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true, Auto)?;
        assert_eq!(
            journal.read(),
            QuietRead::Valid(auto(UNRESTRICTED, PRIORITY_ONLY)),
            "still owed at the exit"
        );
        // One that didn't land is an error, and nothing is owed for it.
        hours.lost.set(false);
        guard.restore()?;
        hours.lost.set(true);
        hours.stuck.set(true);
        assert!(guard.set(true, Auto).is_err());
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn switched_back_before_windows_confirmed_is_the_users_and_no_failure() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let mut guard = QuietGuard::new(&hours, journal.clone());
        // By the time Windows answers it is off again.
        hours.stuck.set(true);
        guard.by_hand_after = Duration::ZERO;
        let answer = QuietAnswer::of(&guard, QuietCall::Set(true, Auto));
        assert!(answer.switched_back);
        assert_eq!(answer.set_error, None);
        assert_eq!(answer.profile.as_deref(), Some(UNRESTRICTED));
        assert_eq!(journal.read(), QuietRead::Missing, "nothing is owed");
        let sent = serde_json::to_string(&answer)?;
        assert_eq!(serde_json::from_str::<QuietAnswer>(&sent)?, answer);
        // At once it was nobody: Windows kept what it had.
        guard.by_hand_after = BY_HAND_AFTER;
        let answer = QuietAnswer::of(&guard, QuietCall::Set(true, Auto));
        assert!(!answer.switched_back);
        assert!(answer.set_error.is_some());
        assert!(!serde_json::to_string(&answer)?.contains("switched_back"));
        Ok(())
    }

    #[test]
    fn a_missing_route_says_why_and_survives_the_trip() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        hours.broken.set(true);
        let guard = QuietGuard::new(hours, journal);
        let answer = QuietAnswer::of(&guard, QuietCall::Set(true, Auto));
        assert!(answer.set_error.is_some());
        assert_eq!(answer.profile, None);
        assert!(answer.read_error.is_some());
        let line = serde_json::to_string(&answer)?;
        assert_eq!(serde_json::from_str::<QuietAnswer>(&line)?, answer);
        Ok(())
    }

    #[test]
    fn what_an_exit_did_survives_the_trip_and_names_no_profile() -> TestResult {
        let answer = QuietAnswer {
            restored: Some(QuietRestore::Kept { on: true }),
            ..QuietAnswer::default()
        };
        let line = serde_json::to_string(&answer)?;
        assert_eq!(serde_json::from_str::<QuietAnswer>(&line)?, answer);
        assert_eq!(
            QuietRestore::Restored { on: false }.to_string(),
            "last change auto, put back: off"
        );
        assert_eq!(
            QuietRestore::Kept { on: true }.to_string(),
            "last change manual, kept: on"
        );
        Ok(())
    }

    #[test]
    fn a_restore_does_not_read() -> TestResult {
        let (_dir, journal) = store()?;
        let guard = QuietGuard::new(FakeHours::new(UNRESTRICTED), journal);
        assert_eq!(
            QuietAnswer::of(&guard, QuietCall::Restore),
            QuietAnswer::default()
        );
        Ok(())
    }

    #[test]
    fn a_missing_helper_is_an_error_not_a_wait() {
        let missing = Path::new("no-such-kaleo-helper-anywhere");
        let asked = QuietAnswer::ask(missing, QuietCall::Read, Duration::from_secs(5));
        assert!(asked.is_err_and(|err| err.starts_with("no helper")));
    }
}
