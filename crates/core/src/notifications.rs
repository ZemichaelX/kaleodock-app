//! Notifications in v1 (docs/decisions.md, docs/research-system-features.md,
//! section 3; Figma "Notification list" 463:27651 and "Toast" 463:27394).
//!
//! Two sources, one list:
//! - **Windows' own.** Read when the bell's list opens, and only with the
//!   user's notification access on. Kaleo never changes that switch, never
//!   keeps what it read once the list has closed, and shows no toast for
//!   them (Windows shows its own).
//! - **Kaleo's own**: a timer that ended, a Focus round, the File shelf, a
//!   Smart moment. Each shows as a toast from the dock's end and stays in
//!   the list until dismissed. While it is quiet (Do Not Disturb, quiet
//!   hours) a new one waits in the list without a toast.
//!
//! This file is the rule, with no Windows in it, so it is tested on any
//! OS. Nothing here leaves the PC and nothing is written to disk: Kaleo's
//! own notifications live as long as the dock runs.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::scenes::SceneId;

/// A toast shows this long, unless the pointer keeps it open (Figma's
/// progress line runs out in this time).
pub const TOAST_MS: u64 = 6000;
/// Kaleo keeps at most this many of its own notifications: the oldest go.
pub const KEPT: usize = 50;
/// At most this many of Windows' are listed.
pub const LISTED: usize = 100;

/// What a Kaleo notification is about. Its name heads its group in the
/// list and its toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Timer,
    Focus,
    Shelf,
    Moment,
    Trial,
    /// An Alarm widget's alarm that rings now. Never in the list: its
    /// toast is there while it rings and gone when it stops.
    Alarm,
}

impl Source {
    /// The words that head its group and its toast.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Timer => "Timer",
            Self::Focus => "Focus",
            Self::Shelf => "File shelf",
            Self::Moment => "Smart moments",
            Self::Trial => "Kaleo Dock",
            Self::Alarm => "Alarm",
        }
    }
}

/// One of a toast's two buttons: what it says and what the app does when
/// it is pressed (a word the sender understands, sent back to it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub label: String,
    pub id: String,
}

/// One of Kaleo's own notifications.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    /// Kaleo's own number for it, never reused while the dock runs.
    pub id: u64,
    pub source: Source,
    pub title: String,
    pub body: String,
    /// When it was posted, ms since 1970.
    pub at_ms: u64,
    /// At most two (Figma's toast has two buttons).
    pub actions: Vec<Action>,
    /// Its toast has no time of its own and no close: it stays until what
    /// it is about ends (an alarm that rings) or it is dismissed (alarms
    /// that were missed).
    pub stays: bool,
    /// Alarms that were missed, for the page to list with their times in
    /// the user's own way of writing them. Empty for every other toast.
    pub rows: Vec<Row>,
    /// A second question in the same toast ([`Store::ask_both`]), under a
    /// hairline: two things to ask at one moment are one toast, never two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<Part>,
    /// The Scene it is about ([`Store::ask_scene`]): its toast shows that
    /// Scene's icon in place of its source's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<SceneId>,
}

/// The second part of a toast that asks two things: its own title, line
/// and buttons, and whose question it is. A press on one of its buttons is
/// told as its `source`'s, so whoever asks it alone hears the answer the
/// same way when it comes in someone else's toast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub source: Source,
    pub title: String,
    pub body: String,
    /// At most two, as the toast's own.
    pub actions: Vec<Action>,
}

/// One alarm in a "missed" toast: what it is called (may be empty) and
/// when it was set for, ms since 1970.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub label: String,
    pub at_ms: u64,
}

/// An alarm that rings now, as the Alarm widgets' core gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ringing {
    /// Whose alarm it is.
    pub widget: u32,
    /// What the user called it; may be empty. For the screen, never the log.
    pub name: String,
    /// When it was set for, ms since 1970.
    pub at_ms: u64,
}

/// What an alarm's toast answers with.
pub const SNOOZE: &str = "snooze";
pub const STOP: &str = "stop";
/// What a toast's Dismiss answers with.
pub const DISMISS: &str = "dismiss";

/// A toast's second part, as short as its first is kept.
fn cut(part: Part) -> Part {
    Part {
        source: part.source,
        title: plain(&part.title, 80),
        body: plain(&part.body, 200),
        actions: part.actions.into_iter().take(2).collect(),
    }
}

/// What ran out: the Island's quick timer, a round of the Focus widget,
/// or one of its breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionKind {
    Timer,
    Focus,
    Break,
}

/// A timer, a Focus round or a break that ran out by itself, as the page
/// that saw it end tells it. Not one the user stopped, skipped or reset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub kind: SessionKind,
    /// Which timer: "quick" for the Island's own, "focus:4" for Focus
    /// widget 4's. With `ended_at_ms` it names one end, so the same end
    /// told by two pages (the Island and the widget both watch a Focus
    /// timer) gets one toast.
    pub key: String,
    /// How long it ran for, in minutes.
    pub minutes: u32,
    /// When it ran out, ms since 1970.
    pub ended_at_ms: u64,
}

/// An end told this long after it happened gets no toast: the page was
/// hidden or the PC asleep meanwhile, and "Timer done" a while later is
/// not news. The widget and the Island still show it.
pub const ENDED_FRESH_MS: u64 = 60_000;
/// Two tellings of one end may differ by this much in the time they give.
const SAME_END_MS: u64 = 2_000;
/// How many ends are remembered, to know one told again.
const ENDS_KEPT: usize = 16;

/// The words of the toast for a session that ran out: whose it is, its
/// title and its line.
#[must_use]
pub fn session_words(kind: SessionKind, minutes: u32) -> (Source, String, String) {
    let minutes = minutes.max(1);
    match kind {
        SessionKind::Timer => (
            Source::Timer,
            "Timer done".to_owned(),
            format!("{minutes} min timer."),
        ),
        SessionKind::Focus => (
            Source::Focus,
            "Focus round done".to_owned(),
            format!("{minutes} min of focus. Time for a break."),
        ),
        SessionKind::Break => (
            Source::Focus,
            "Break over".to_owned(),
            format!("{minutes} min break. The next round starts when you press Start."),
        ),
    }
}

/// One of Windows' notifications, as the listener gives it. Never stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowsNote {
    /// Windows' id, for removing it.
    pub id: u32,
    /// The app's display name.
    pub app: String,
    /// Windows' own id for the app (its `AppUserModelID`), which its icon is
    /// read by. Empty for an app without one.
    pub app_id: String,
    pub title: String,
    pub body: String,
    pub at_ms: u64,
}

/// Whether Windows lets Kaleo read its notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    /// The user's switch is on.
    Allowed,
    /// It is off (or Windows refused): the list says so, with a button to
    /// the Settings page. Kaleo's own still show.
    Denied,
}

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// What to send back to dismiss it.
    pub key: ItemKey,
    pub title: String,
    pub body: String,
    /// "now", "2 min", "1 h", "3 d".
    pub age: String,
}

/// Which notification a line is: one of Kaleo's or one of Windows'.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "from", content = "id")]
pub enum ItemKey {
    Kaleo(u64),
    Windows(u32),
}

/// An app's notifications, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// The app's name, or a Kaleo source's.
    pub app: String,
    /// One of Kaleo's sources: the page draws its Kitset icon. `None` for
    /// a Windows app.
    pub source: Option<Source>,
    pub items: Vec<Item>,
}

/// The bell's list, as the page draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListView {
    /// Whether Windows lets Kaleo read its notifications. `None` until
    /// Windows has answered the list's first read: the list then shows
    /// Kaleo's own and says nothing about access, on or off.
    pub access: Option<Access>,
    /// Do Not Disturb is on: new ones wait here without a toast.
    pub quiet: bool,
    /// Groups, the one with the newest notification first.
    pub groups: Vec<Group>,
}

/// One line of the Notifications widget (Figma 332:37556).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetRow {
    /// What to send back to clear it.
    pub key: ItemKey,
    /// The app's name, or a Kaleo source's.
    pub app: String,
    /// One of Kaleo's sources: the page draws its Kitset icon. `None` for
    /// a Windows app.
    pub source: Option<Source>,
    /// What the app's own icon is read by (`aumid:` and Windows' id for
    /// the app, in small letters, as the apps' list names it). Empty for
    /// Kaleo's own and for an app without an id: the page draws the
    /// name's first letter.
    pub app_id: String,
    pub title: String,
    pub body: String,
    /// When it was posted, ms since 1970: the page writes the time the
    /// user's way.
    pub at_ms: u64,
}

/// The Notifications widget, as its faces draw it: what waited when
/// Windows was last read, with Kaleo's own as they are now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetView {
    pub access: Access,
    /// Do Not Disturb is on: new ones wait here without a toast.
    pub quiet: bool,
    /// When Do Not Disturb ends by itself, ms since 1970, where Kaleo
    /// knows (its own quiet hours). `None` when the user or Windows
    /// switched it: the line then names no time.
    pub quiet_until_ms: Option<u64>,
    /// Every notification that waits, newest first. The faces show the
    /// first few and count the rest.
    pub rows: Vec<WidgetRow>,
}

/// The bell on the tray (Figma "Tray notifications" 463:27308).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Bell {
    None,
    /// Kaleo posted this many since the list was last open, one or more:
    /// the number on the bell's badge. Windows' own are not counted: they
    /// are read only while the list is open.
    Unread(u32),
    DoNotDisturb,
}

/// Windows' notification listener, as the list uses it. The app gives the
/// notifications module one (`kaleo_core::win::notifications`); tests give
/// a fake. Every call may take a moment and is made off the UI thread.
pub trait Listener: Send + Sync {
    /// Whether the user's notification access switch is on, read each
    /// time: the user can change it in Settings at any moment.
    fn access(&self) -> Access;
    /// Windows' notifications as they are now. Empty when access is off
    /// or Windows refuses.
    fn read(&self) -> Vec<WindowsNote>;
    /// Removes one from Windows' own list, as its close button there does.
    fn remove(&self, id: u32);
    /// Removes all of them, as Windows' own "Clear all" does.
    fn clear(&self);
}

/// How long ago `at_ms` was at `now_ms`, in the list's short words.
#[must_use]
pub fn age(at_ms: u64, now_ms: u64) -> String {
    let minutes = now_ms.saturating_sub(at_ms) / 60_000;
    match minutes {
        0 => "now".to_owned(),
        1..=59 => format!("{minutes} min"),
        60..=1439 => format!("{} h", minutes / 60),
        _ => format!("{} d", minutes / 1440),
    }
}

/// Text from another app, made safe to show in one line of ours: control
/// characters become spaces, runs of space become one, and it is cut at
/// `max` characters. What an app puts in a notification is not trusted to
/// be short or plain.
#[must_use]
pub fn plain(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() || c.is_control() {
            space = !out.is_empty();
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
        if out.chars().count() >= max {
            break;
        }
    }
    out
}

/// What the toast has to do with the keyboard, for the shortcut that
/// sends the keyboard to the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKeys {
    /// No toast shows.
    None,
    /// A toast shows, and the keyboard is elsewhere.
    Shown,
    /// A toast shows and has the keyboard.
    Held,
}

impl ToastKeys {
    /// Whether the dock's shortcut sends the keyboard to the toast. A
    /// toast that shows gets the first press, so it can be answered from
    /// the keyboard; pressed again, with the keyboard on the toast, the
    /// shortcut goes on to the dock. With no toast it is the dock's, as
    /// it always was.
    #[must_use]
    pub const fn takes_shortcut(self) -> bool {
        matches!(self, Self::Shown)
    }
}

/// What the store wants done after a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Toast {
    /// Show this one (in place of any showing).
    Show(Note),
    /// Take the toast away.
    Hide,
    /// Leave the toast as it is.
    Keep,
}

/// Kaleo's own notifications, and the one toast that shows.
#[derive(Debug)]
pub struct Store {
    /// Newest last.
    notes: VecDeque<Note>,
    next: u64,
    /// The newest id seen when the list was last open.
    seen: u64,
    /// The toast on screen, and those waiting behind it (oldest first).
    showing: Option<u64>,
    waiting: VecDeque<u64>,
    quiet: bool,
    /// The question whose toast shows through quiet ([`Store::ask`]).
    question: Option<u64>,
    /// The alarm whose toast shows: its widget, when it was set for, and
    /// its toast. It shows over any other, and through quiet.
    alarm: Option<(u32, u64, Note)>,
    /// The alarms that rang out unanswered, and their one toast. It shows
    /// under an alarm that rings and over any other, through quiet, and
    /// stays until it is dismissed.
    missed: Option<(Vec<Ringing>, Note)>,
    /// The sessions whose end was posted, newest last: which timer and
    /// when it ran out.
    ended: VecDeque<(String, u64)>,
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

impl Store {
    /// An empty store.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            notes: VecDeque::new(),
            next: 0,
            seen: 0,
            showing: None,
            waiting: VecDeque::new(),
            quiet: false,
            question: None,
            alarm: None,
            missed: None,
            ended: VecDeque::new(),
        }
    }

    /// A timer, a Focus round or a break ran out: its toast is posted, as
    /// `post` does. `None` when nothing is posted: the same end was told
    /// before (by another page, or by this one again after a reload), or
    /// it is told too long after it happened.
    pub fn session_ended(&mut self, session: &Session, now_ms: u64) -> Option<Toast> {
        let at = session.ended_at_ms;
        // Too late, or from a clock ahead of this one.
        if now_ms.saturating_sub(at) > ENDED_FRESH_MS || at.saturating_sub(now_ms) > SAME_END_MS {
            return None;
        }
        if self
            .ended
            .iter()
            .any(|(key, told)| *key == session.key && told.abs_diff(at) <= SAME_END_MS)
        {
            return None;
        }
        self.ended.push_back((session.key.clone(), at));
        while self.ended.len() > ENDS_KEPT {
            self.ended.pop_front();
        }
        let (source, title, body) = session_words(session.kind, session.minutes);
        Some(self.post(source, &title, &body, Vec::new(), now_ms))
    }

    /// Posts a question about what the user did this moment. As
    /// [`Store::post`], but its toast shows though it is quiet: what they
    /// did may be what turned Do Not Disturb on, and nothing happens until
    /// they answer.
    pub fn ask(
        &mut self,
        source: Source,
        title: &str,
        body: &str,
        actions: Vec<Action>,
        now_ms: u64,
    ) -> Toast {
        self.question = Some(self.next + 1);
        self.post(source, title, body, actions, now_ms)
    }

    /// As [`Store::ask`], with a second question in the same toast
    /// (`more`): what would have been two toasts at one moment is one.
    /// Listed under the first part's title.
    pub fn ask_both(
        &mut self,
        source: Source,
        title: &str,
        body: &str,
        actions: Vec<Action>,
        more: Part,
        now_ms: u64,
    ) -> Toast {
        self.question = Some(self.next + 1);
        self.post_with(
            source,
            title,
            body,
            actions,
            (Some(cut(more)), None),
            now_ms,
        )
    }

    /// As [`Store::ask`], about `scene`, whose icon the toast shows, with
    /// or without a second question (as [`Store::ask_both`]).
    pub fn ask_scene(
        &mut self,
        scene: SceneId,
        title: &str,
        body: &str,
        actions: Vec<Action>,
        more: Option<Part>,
        now_ms: u64,
    ) -> Toast {
        self.question = Some(self.next + 1);
        let with = (more.map(cut), Some(scene));
        self.post_with(Source::Trial, title, body, actions, with, now_ms)
    }

    /// Whose a press on `action` of note `id` is: the second part's, if it
    /// is one of its buttons, else the note's own.
    #[must_use]
    pub fn asked_by(&self, id: u64, action: &str) -> Option<Source> {
        let note = self.note(id)?;
        let part = note
            .more
            .as_ref()
            .filter(|part| part.actions.iter().any(|button| button.id == action));
        Some(part.map_or(note.source, |part| part.source))
    }

    /// Whether the toast of note `id` shows through quiet: a question's,
    /// and a moment's, which says that Kaleo turned Do Not Disturb on, and
    /// why.
    fn through_quiet(&self, id: u64, source: Source) -> bool {
        source == Source::Moment || self.question == Some(id)
    }

    /// Posts one of Kaleo's own. It is listed at once. Its toast shows
    /// now, or after the one showing, or not at all while it is quiet.
    pub fn post(
        &mut self,
        source: Source,
        title: &str,
        body: &str,
        actions: Vec<Action>,
        now_ms: u64,
    ) -> Toast {
        self.post_with(source, title, body, actions, (None, None), now_ms)
    }

    fn post_with(
        &mut self,
        source: Source,
        title: &str,
        body: &str,
        actions: Vec<Action>,
        (more, scene): (Option<Part>, Option<SceneId>),
        now_ms: u64,
    ) -> Toast {
        self.next += 1;
        let note = Note {
            id: self.next,
            source,
            title: plain(title, 80),
            body: plain(body, 200),
            at_ms: now_ms,
            actions: actions.into_iter().take(2).collect(),
            stays: false,
            rows: Vec::new(),
            more,
            scene,
        };
        self.notes.push_back(note.clone());
        while self.notes.len() > KEPT {
            if let Some(gone) = self.notes.pop_front() {
                self.waiting.retain(|id| *id != gone.id);
            }
        }
        if self.quiet && !self.through_quiet(note.id, source) {
            return Toast::Keep;
        }
        if self.showing.is_some() || self.held() {
            self.waiting.push_back(note.id);
            return Toast::Keep;
        }
        self.showing = Some(note.id);
        Toast::Show(note)
    }

    /// The toast's time ran out, or it was closed: the next one waiting
    /// shows, if any. The notification stays in the list.
    pub fn toast_done(&mut self) -> Toast {
        // An alarm's toast has no time to run out: it stays while it rings,
        // and missed ones until they are dismissed.
        if self.held() {
            return Toast::Keep;
        }
        self.showing = None;
        while let Some(id) = self.waiting.pop_front() {
            if let Some(note) = self.notes.iter().find(|note| note.id == id) {
                self.showing = Some(id);
                return Toast::Show(note.clone());
            }
        }
        Toast::Hide
    }

    /// Do Not Disturb went on or off. On, the toast showing goes and
    /// those waiting stay in the list only. Off, nothing comes back as a
    /// toast: what was missed is in the list. A moment's toast stays: it
    /// is the one that says Do Not Disturb went on. So does a question's.
    pub fn set_quiet(&mut self, quiet: bool) -> Toast {
        self.quiet = quiet;
        let stays = self
            .showing
            .and_then(|id| self.note(id))
            .is_some_and(|note| self.through_quiet(note.id, note.source));
        if quiet && stays {
            self.waiting.clear();
            return Toast::Keep;
        }
        if quiet && (self.showing.take().is_some() || !self.waiting.is_empty()) {
            self.waiting.clear();
            // An alarm rings through quiet, and its toast stays.
            return if self.held() {
                Toast::Keep
            } else {
                Toast::Hide
            };
        }
        Toast::Keep
    }

    /// Dismisses one of Kaleo's own, from the list or from its toast's
    /// own button.
    pub fn dismiss(&mut self, id: u64) -> Toast {
        self.notes.retain(|note| note.id != id);
        self.waiting.retain(|waiting| *waiting != id);
        if self.showing == Some(id) {
            return self.toast_done();
        }
        Toast::Keep
    }

    /// Dismisses every one of a Kaleo source's (a group's close button).
    pub fn dismiss_source(&mut self, source: Source) -> Toast {
        let gone: Vec<u64> = self
            .notes
            .iter()
            .filter(|note| note.source == source)
            .map(|note| note.id)
            .collect();
        let mut toast = Toast::Keep;
        for id in gone {
            if let Toast::Show(note) = self.dismiss(id) {
                toast = Toast::Show(note);
            } else if self.showing.is_none() && toast == Toast::Keep {
                toast = Toast::Hide;
            }
        }
        toast
    }

    /// Clear all: every one of Kaleo's own goes, and the toast with them.
    pub fn clear(&mut self) -> Toast {
        self.notes.clear();
        self.waiting.clear();
        if self.showing.take().is_some() && !self.held() {
            Toast::Hide
        } else {
            Toast::Keep
        }
    }

    /// An alarm's toast shows, ringing or missed: no other takes its place.
    fn held(&self) -> bool {
        self.alarm.is_some() || self.missed.is_some()
    }

    /// What to do with the toast after a change to the alarms, given the
    /// number of the one that showed before (`was`). A toast of the
    /// ordinary kind that an alarm's covers waits its turn again; when no
    /// alarm's shows any more, the next one waiting shows.
    fn after_alarms(&mut self, was: Option<u64>) -> Toast {
        if self.held() {
            if let Some(id) = self.showing.take() {
                self.waiting.push_front(id);
            }
        } else if self.showing.is_none() {
            while let Some(id) = self.waiting.pop_front() {
                if self.notes.iter().any(|note| note.id == id) {
                    self.showing = Some(id);
                    break;
                }
            }
        }
        match self.toast() {
            Some(note) if Some(note.id) == was => Toast::Keep,
            Some(note) => Toast::Show(note),
            None if was.is_some() => Toast::Hide,
            None => Toast::Keep,
        }
    }

    /// The alarms that ring now (the first to ring at the front), each
    /// time that changes. The front one's toast shows with Snooze and
    /// Stop: over any other toast, and through Do Not Disturb and quiet
    /// hours, because an alarm the user set must be seen and stopped. It
    /// is not in the list. When that alarm no longer rings (stopped,
    /// snoozed, or its minute is over) the next one's shows; when none
    /// does, the toast that had to wait shows again, if any.
    pub fn ringing(&mut self, alarms: &[Ringing]) -> Toast {
        let was = self.toast().map(|note| note.id);
        match alarms.first() {
            None => self.alarm = None,
            Some(front)
                if self.alarm.as_ref().is_some_and(|(widget, at_ms, _)| {
                    (*widget, *at_ms) == (front.widget, front.at_ms)
                }) => {}
            Some(front) => {
                self.next += 1;
                let title = plain(&front.name, 80);
                let note = Note {
                    id: self.next,
                    source: Source::Alarm,
                    title: if title.is_empty() {
                        Source::Alarm.name().to_owned()
                    } else {
                        title
                    },
                    body: String::new(),
                    at_ms: front.at_ms,
                    actions: vec![
                        Action {
                            label: "Snooze".to_owned(),
                            id: SNOOZE.to_owned(),
                        },
                        Action {
                            label: "Stop".to_owned(),
                            id: STOP.to_owned(),
                        },
                    ],
                    stays: true,
                    rows: Vec::new(),
                    more: None,
                    scene: None,
                };
                self.alarm = Some((front.widget, front.at_ms, note));
            }
        }
        self.after_alarms(was)
    }

    /// The alarms that rang out unanswered (during a full-screen game,
    /// or while the PC slept or was off), all of them, each time that
    /// changes. One toast for them all: "Missed alarm" with its name and
    /// time, or "2 missed alarms" with each listed, and one Dismiss. It
    /// stays until it is dismissed, makes no sound, and is not in the
    /// list.
    pub fn missed(&mut self, alarms: &[Ringing]) -> Toast {
        let was = self.toast().map(|note| note.id);
        if alarms.is_empty() {
            self.missed = None;
        } else if self.missed.as_ref().is_none_or(|(have, _)| have != alarms) {
            self.next += 1;
            let note = Note {
                id: self.next,
                source: Source::Alarm,
                title: if alarms.len() == 1 {
                    "Missed alarm".to_owned()
                } else {
                    format!("{} missed alarms", alarms.len())
                },
                body: String::new(),
                at_ms: alarms.first().map_or(0, |alarm| alarm.at_ms),
                actions: vec![Action {
                    label: "Dismiss".to_owned(),
                    id: DISMISS.to_owned(),
                }],
                stays: true,
                rows: alarms
                    .iter()
                    .map(|alarm| Row {
                        label: plain(&alarm.name, 80),
                        at_ms: alarm.at_ms,
                    })
                    .collect(),
                more: None,
                scene: None,
            };
            self.missed = Some((alarms.to_vec(), note));
        }
        self.after_alarms(was)
    }

    /// Whether `id` is the missed alarms' toast, for its Dismiss.
    #[must_use]
    pub fn is_missed(&self, id: u64) -> bool {
        self.missed.as_ref().is_some_and(|(_, note)| note.id == id)
    }

    /// The widget whose alarm's toast `id` is, for its buttons.
    #[must_use]
    pub fn alarm(&self, id: u64) -> Option<u32> {
        self.alarm
            .as_ref()
            .filter(|(_, _, note)| note.id == id)
            .map(|(widget, _, _)| *widget)
    }

    /// The toast that shows now, for a page that loads meanwhile.
    #[must_use]
    pub fn toast(&self) -> Option<Note> {
        if let Some((_, _, note)) = &self.alarm {
            return Some(note.clone());
        }
        if let Some((_, note)) = &self.missed {
            return Some(note.clone());
        }
        let id = self.showing?;
        self.note(id).cloned()
    }

    /// The list was opened: nothing is unread any more.
    pub fn opened(&mut self) {
        self.seen = self.next;
    }

    /// The bell's state.
    #[must_use]
    pub fn bell(&self) -> Bell {
        if self.quiet {
            Bell::DoNotDisturb
        } else {
            let unread = self.notes.iter().filter(|note| note.id > self.seen).count();
            match u32::try_from(unread).unwrap_or(u32::MAX) {
                0 => Bell::None,
                count => Bell::Unread(count),
            }
        }
    }

    /// One of Kaleo's own by id, for its toast's buttons.
    #[must_use]
    pub fn note(&self, id: u64) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }

    /// The list: Kaleo's own and, with access, Windows' as read just now
    /// (`windows`), grouped by app, the group with the newest first.
    ///
    /// `access` is `None` while Windows has not answered yet.
    #[must_use]
    pub fn list(
        &self,
        access: impl Into<Option<Access>>,
        windows: &[WindowsNote],
        now_ms: u64,
    ) -> ListView {
        let access = access.into();
        // (newest time, group), in the order first seen.
        let mut groups: Vec<(u64, Group)> = Vec::new();
        let mut add = |app: &str, source: Option<Source>, at_ms: u64, item: Item| {
            let found = groups
                .iter_mut()
                .find(|(_, group)| group.source == source && group.app == app);
            if let Some((newest, group)) = found {
                *newest = (*newest).max(at_ms);
                group.items.push(item);
            } else {
                groups.push((
                    at_ms,
                    Group {
                        app: app.to_owned(),
                        source,
                        items: vec![item],
                    },
                ));
            }
        };
        // Newest first within a group: both sources are walked newest first.
        let mut kaleo: Vec<&Note> = self.notes.iter().collect();
        kaleo.sort_by_key(|note| std::cmp::Reverse((note.at_ms, note.id)));
        for note in kaleo {
            add(
                note.source.name(),
                Some(note.source),
                note.at_ms,
                Item {
                    key: ItemKey::Kaleo(note.id),
                    title: note.title.clone(),
                    body: note.body.clone(),
                    age: age(note.at_ms, now_ms),
                },
            );
        }
        if access == Some(Access::Allowed) {
            let mut theirs: Vec<&WindowsNote> = windows.iter().collect();
            theirs.sort_by_key(|note| std::cmp::Reverse((note.at_ms, note.id)));
            for note in theirs.into_iter().take(LISTED) {
                let Some((app, title, body)) = words(note) else {
                    continue;
                };
                add(
                    &app,
                    None,
                    note.at_ms,
                    Item {
                        key: ItemKey::Windows(note.id),
                        title,
                        body,
                        age: age(note.at_ms, now_ms),
                    },
                );
            }
        }
        groups.sort_by_key(|(newest, _)| std::cmp::Reverse(*newest));
        ListView {
            access,
            quiet: self.quiet,
            groups: groups.into_iter().map(|(_, group)| group).collect(),
        }
    }
}

/// What the bell's list holds of Windows' notifications: only while the
/// list is open, and only what its last read found. Closing the list
/// drops it, and a read that comes back after a close is not kept.
#[derive(Debug, Default)]
pub struct OpenList {
    state: Open,
    /// How many times the list has closed. A read begun before a close
    /// is not kept after it.
    closings: u64,
}

#[derive(Debug, Default)]
enum Open {
    #[default]
    Closed,
    /// Open, and Windows has not answered the first read yet.
    Reading,
    /// Open, with whether access was on and what the last read found.
    Read(Access, Vec<WindowsNote>),
}

/// A read of Windows begun for the list ([`OpenList::begin`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListRead(u64);

/// How a read for the list ended ([`OpenList::finish`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListReadEnd {
    /// The list closed while Windows was answering: nothing was kept.
    Dropped,
    /// The list shows it. `for_widget` is a copy for a Notifications
    /// widget that is out, and `None` when none is.
    Kept {
        for_widget: Option<Vec<WindowsNote>>,
    },
}

impl OpenList {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: Open::Closed,
            closings: 0,
        }
    }

    /// A read of Windows begins for the list: it has opened, or the user
    /// acted in it. Until the first one is answered the list is reading.
    pub fn begin(&mut self) -> ListRead {
        if matches!(self.state, Open::Closed) {
            self.state = Open::Reading;
        }
        ListRead(self.closings)
    }

    /// Windows answered `read`. What it found is kept only if the list
    /// has not closed since the read began; otherwise it is dropped whole.
    ///
    /// `widget_out` says whether a Notifications widget is out. Only then,
    /// and only for a read that is kept, is a copy given back for the
    /// widget to show: with none out, nothing of Windows' outlives the
    /// list.
    pub fn finish(
        &mut self,
        read: ListRead,
        access: Access,
        windows: Vec<WindowsNote>,
        widget_out: bool,
    ) -> ListReadEnd {
        if read.0 != self.closings {
            return ListReadEnd::Dropped;
        }
        let for_widget = widget_out.then(|| windows.clone());
        self.state = Open::Read(access, windows);
        ListReadEnd::Kept { for_widget }
    }

    /// The list closed: nothing of Windows' is held any more.
    pub fn close(&mut self) {
        self.state = Open::Closed;
        self.closings += 1;
    }

    /// Whether the list is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        !matches!(self.state, Open::Closed)
    }

    /// What the list shows of Windows: whether access is on (`None`
    /// while Windows has not answered, never "off" for want of an
    /// answer) and what the last read found.
    #[must_use]
    pub fn held(&self) -> (Option<Access>, &[WindowsNote]) {
        match &self.state {
            Open::Closed | Open::Reading => (None, &[]),
            Open::Read(access, windows) => (Some(*access), windows),
        }
    }

    /// One of Windows' was dismissed: an open list no longer shows it.
    pub fn forget(&mut self, id: u32) {
        if let Open::Read(_, windows) = &mut self.state {
            windows.retain(|note| note.id != id);
        }
    }

    /// Windows' were all cleared.
    pub fn clear(&mut self) {
        if let Open::Read(_, windows) = &mut self.state {
            windows.clear();
        }
    }
}

impl Store {
    /// The Notifications widget: Kaleo's own as they are now and, with
    /// access, Windows' as they were last read (`windows`), in one list,
    /// newest first.
    #[must_use]
    pub fn widget(
        &self,
        access: Access,
        windows: &[WindowsNote],
        quiet_until_ms: Option<u64>,
    ) -> WidgetView {
        let mut rows: Vec<WidgetRow> = self
            .notes
            .iter()
            .map(|note| WidgetRow {
                key: ItemKey::Kaleo(note.id),
                app: note.source.name().to_owned(),
                source: Some(note.source),
                app_id: String::new(),
                title: note.title.clone(),
                body: note.body.clone(),
                at_ms: note.at_ms,
            })
            .collect();
        if access == Access::Allowed {
            let mut theirs: Vec<&WindowsNote> = windows.iter().collect();
            theirs.sort_by_key(|note| std::cmp::Reverse((note.at_ms, note.id)));
            for note in theirs.into_iter().take(LISTED) {
                let Some((app, title, body)) = words(note) else {
                    continue;
                };
                let id = note.app_id.trim();
                rows.push(WidgetRow {
                    key: ItemKey::Windows(note.id),
                    app,
                    source: None,
                    app_id: if id.is_empty() {
                        String::new()
                    } else {
                        format!("aumid:{}", id.to_lowercase())
                    },
                    title,
                    body,
                    at_ms: note.at_ms,
                });
            }
        }
        // Newest first; of two posted in the same millisecond, Kaleo's
        // own first, then the later one.
        rows.sort_by_key(|row| {
            let (kaleo, id) = match row.key {
                ItemKey::Kaleo(id) => (true, id),
                ItemKey::Windows(id) => (false, u64::from(id)),
            };
            std::cmp::Reverse((row.at_ms, kaleo, id))
        });
        WidgetView {
            access,
            quiet: self.quiet,
            quiet_until_ms: quiet_until_ms.filter(|_| self.quiet),
            rows,
        }
    }
}

/// One of Windows' notifications as it is shown: the app's name, the
/// title and the body, as plain text of a set length. `None` for one with
/// no words at all, which is not listed.
fn words(note: &WindowsNote) -> Option<(String, String, String)> {
    let title = plain(&note.title, 80);
    if title.is_empty() && note.body.trim().is_empty() {
        return None;
    }
    let app = plain(&note.app, 40);
    Some((
        if app.is_empty() {
            "Windows".to_owned()
        } else {
            app
        },
        title,
        plain(&note.body, 200),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000;

    fn post(store: &mut Store, title: &str, at: u64) -> Toast {
        store.post(Source::Timer, title, "4 min timer.", Vec::new(), at)
    }

    fn shown(toast: &Toast) -> Option<&str> {
        match toast {
            Toast::Show(note) => Some(note.title.as_str()),
            _ => None,
        }
    }

    #[test]
    fn the_list_is_reading_never_denied_until_windows_answers() {
        // KD-045: asked again while Windows was still answering the first
        // read, the list said access was off.
        let mut open = OpenList::new();
        assert_eq!(open.held(), (None, &[][..]));
        let read = open.begin();
        assert!(open.is_open());
        assert_eq!(open.held(), (None, &[][..]), "reading, not denied");
        let mut store = Store::default();
        post(&mut store, "Tea is ready", NOW);
        let (access, theirs) = open.held();
        let view = store.list(access, theirs, NOW);
        assert_eq!(view.access, None);
        assert_eq!(view.groups.len(), 1, "Kaleo's own show meanwhile");

        let theirs = vec![windows(1, "Slack", "Maya", 1)];
        assert_eq!(
            open.finish(read, Access::Allowed, theirs, false),
            ListReadEnd::Kept { for_widget: None }
        );
        let (access, theirs) = open.held();
        assert_eq!(access, Some(Access::Allowed));
        assert_eq!(theirs.len(), 1);
        // A later read that is still on its way leaves what is shown.
        let again = open.begin();
        assert_eq!(open.held().0, Some(Access::Allowed));
        open.finish(again, Access::Denied, Vec::new(), false);
        assert_eq!(open.held(), (Some(Access::Denied), &[][..]));
    }

    #[test]
    fn a_read_that_comes_back_after_the_list_closed_is_dropped() {
        // KD-046: Windows' text stayed in memory after the list closed.
        let mut open = OpenList::new();
        let read = open.begin();
        open.close();
        let theirs = vec![windows(1, "Slack", "Maya", 1)];
        // Dropped whole: not for the list, and not for a widget either,
        // even one that is out.
        assert_eq!(
            open.finish(read, Access::Allowed, theirs, true),
            ListReadEnd::Dropped
        );
        assert!(!open.is_open());
        assert_eq!(open.held(), (None, &[][..]));

        // Closed and opened again before the first read came back: the
        // old read is still dropped, the new one kept.
        let old = open.begin();
        open.close();
        let new = open.begin();
        let stale = vec![windows(2, "Slack", "Old", 1)];
        assert_eq!(
            open.finish(old, Access::Allowed, stale, false),
            ListReadEnd::Dropped
        );
        assert_eq!(open.held(), (None, &[][..]));
        let fresh = vec![windows(3, "Slack", "New", 2)];
        open.finish(new, Access::Allowed, fresh, false);
        assert_eq!(open.held().1[0].id, 3);

        // Closing drops what a kept read found.
        open.close();
        assert_eq!(open.held(), (None, &[][..]));
    }

    #[test]
    fn the_list_s_read_is_copied_for_the_widget_only_while_one_is_out() {
        // KD-046: the list's read was copied for the Notifications widget
        // with none out, and stayed in memory after the list closed.
        let mut open = OpenList::new();
        let theirs = vec![windows(1, "Slack", "Maya", 1)];
        let read = open.begin();
        assert_eq!(
            open.finish(read, Access::Allowed, theirs.clone(), false),
            ListReadEnd::Kept { for_widget: None },
            "no widget out: no copy"
        );
        let read = open.begin();
        assert_eq!(
            open.finish(read, Access::Allowed, theirs.clone(), true),
            ListReadEnd::Kept {
                for_widget: Some(theirs)
            }
        );
    }

    #[test]
    fn an_open_list_forgets_what_was_dismissed_or_cleared() {
        let mut open = OpenList::new();
        let read = open.begin();
        let theirs = vec![windows(1, "Slack", "Maya", 1), windows(2, "Mail", "Hi", 2)];
        open.finish(read, Access::Allowed, theirs, false);
        open.forget(1);
        assert_eq!(open.held().1.len(), 1);
        assert_eq!(open.held().1[0].id, 2);
        open.clear();
        assert_eq!(open.held(), (Some(Access::Allowed), &[][..]));
    }

    #[test]
    fn ages_read_as_the_list_writes_them() {
        assert_eq!(age(NOW, NOW), "now");
        assert_eq!(age(NOW - 59_000, NOW), "now");
        assert_eq!(age(NOW - 2 * 60_000, NOW), "2 min");
        assert_eq!(age(NOW - 59 * 60_000, NOW), "59 min");
        assert_eq!(age(NOW - 60 * 60_000, NOW), "1 h");
        assert_eq!(age(NOW - 23 * 3_600_000, NOW), "23 h");
        assert_eq!(age(NOW - 3 * 86_400_000, NOW), "3 d");
        // A clock that went back never shows a negative age.
        assert_eq!(age(NOW + 5000, NOW), "now");
    }

    #[test]
    fn other_apps_text_is_made_one_plain_line() {
        assert_eq!(plain("  Maya in\n#launch\t ", 80), "Maya in #launch");
        assert_eq!(plain("a\u{0007}b\u{200B}c", 80), "a b\u{200B}c");
        assert_eq!(plain("abcdefgh", 5), "abcde");
        assert_eq!(plain("   ", 80), "");
    }

    #[test]
    fn a_toast_shows_at_once_and_the_next_waits_its_turn() {
        let mut store = Store::default();
        assert_eq!(
            shown(&post(&mut store, "Tea is ready", NOW)),
            Some("Tea is ready")
        );
        // A second one while the first shows: it waits.
        assert_eq!(post(&mut store, "Eggs are ready", NOW + 1000), Toast::Keep);
        // The first one's time runs out: the second shows.
        assert_eq!(shown(&store.toast_done()), Some("Eggs are ready"));
        // Then none.
        assert_eq!(store.toast_done(), Toast::Hide);
        // Both are still in the list.
        let list = store.list(Access::Denied, &[], NOW + 2000);
        assert_eq!(list.groups.len(), 1);
        assert_eq!(list.groups[0].items.len(), 2);
        assert_eq!(list.groups[0].items[0].title, "Eggs are ready");
    }

    #[test]
    fn quiet_holds_toasts_and_keeps_them_in_the_list() {
        let mut store = Store::default();
        post(&mut store, "Tea is ready", NOW);
        post(&mut store, "Eggs are ready", NOW);
        // Do Not Disturb goes on: the toast goes, and the one waiting
        // never shows.
        assert_eq!(store.set_quiet(true), Toast::Hide);
        assert_eq!(store.bell(), Bell::DoNotDisturb);
        assert_eq!(post(&mut store, "Rice is ready", NOW), Toast::Keep);
        // Off again: nothing comes back as a toast.
        assert_eq!(store.set_quiet(false), Toast::Keep);
        assert_eq!(store.toast_done(), Toast::Hide);
        let list = store.list(Access::Denied, &[], NOW);
        assert_eq!(list.groups[0].items.len(), 3);
        // And the next one shows as usual.
        assert_eq!(
            shown(&post(&mut store, "Bread is ready", NOW)),
            Some("Bread is ready")
        );
    }

    fn button(id: &str) -> Action {
        Action {
            label: id.to_owned(),
            id: id.to_owned(),
        }
    }

    /// Two questions at one moment (a Scene's keys and its wallpaper) are
    /// one toast: the second part rides in the first one's note.
    #[test]
    fn two_questions_are_one_toast_and_each_answer_goes_to_who_asked() {
        let mut store = Store::default();
        store.set_quiet(true);
        let more = Part {
            source: Source::Shelf,
            title: "Keep  this\nwallpaper?".to_owned(),
            body: "It came with the Scene.".to_owned(),
            actions: vec![button("keep"), button("change"), button("third")],
        };
        let toast = store.ask_both(
            Source::Trial,
            "Alt+0 goes back to your desktop.",
            "",
            vec![button("back"), button("keys-off")],
            more,
            NOW,
        );
        // One toast, through quiet as any question, with both parts.
        assert_eq!(shown(&toast), Some("Alt+0 goes back to your desktop."));
        let id = 1;
        let part = store.note(id).and_then(|note| note.more.clone());
        // The same limits as the first part: plain text, two buttons.
        assert_eq!(
            part.as_ref().map(|part| part.title.as_str()),
            Some("Keep this wallpaper?")
        );
        assert_eq!(part.map(|part| part.actions.len()), Some(2));
        // Each press is told as its own asker's.
        assert_eq!(store.asked_by(id, "back"), Some(Source::Trial));
        assert_eq!(store.asked_by(id, "keys-off"), Some(Source::Trial));
        assert_eq!(store.asked_by(id, "keep"), Some(Source::Shelf));
        assert_eq!(store.asked_by(id, "change"), Some(Source::Shelf));
        // One nobody offered is the note's own, as before; no note, nobody.
        assert_eq!(store.asked_by(id, "third"), Some(Source::Trial));
        assert_eq!(store.asked_by(id + 1, "back"), None);
        // Listed once, and nothing else waits behind it.
        assert_eq!(store.toast_done(), Toast::Hide);
    }

    /// The orchestrator, 25 Dec: a toast about a Scene showed the license
    /// key's icon.
    #[test]
    fn a_question_about_a_scene_says_which() {
        let mut store = Store::default();
        store.set_quiet(true);
        let title = "Game turned on by itself";
        let toast = store.ask_scene(SceneId::Game, title, "", Vec::new(), None, NOW);
        assert_eq!(shown(&toast), Some(title));
        let scene = |store: &Store, id| store.note(id).and_then(|note| note.scene);
        assert_eq!(scene(&store, 1), Some(SceneId::Game));
        // The next one is about nothing of the kind.
        store.ask(Source::Trial, "Change it?", "", Vec::new(), NOW);
        assert_eq!(scene(&store, 2), None);
    }

    #[test]
    fn a_plain_note_has_no_second_part_and_says_so_in_no_json() {
        let mut store = Store::default();
        let toast = store.post(Source::Timer, "Tea is ready", "", Vec::new(), NOW);
        assert_eq!(shown(&toast), Some("Tea is ready"));
        let note = store.note(1).cloned();
        assert_eq!(note.as_ref().map(|note| note.more.is_none()), Some(true));
        let json = note
            .as_ref()
            .and_then(|note| serde_json::to_string(note).ok())
            .unwrap_or_default();
        assert!(
            json.contains("Tea is ready") && !json.contains("more"),
            "{json}"
        );
        assert_eq!(serde_json::from_str::<Note>(&json).ok(), note);
    }

    #[test]
    fn a_question_shows_though_do_not_disturb_is_on() {
        let ask = |store: &mut Store| store.ask(Source::Trial, "Change it?", "", Vec::new(), NOW);
        // A Scene turned Do Not Disturb on as it asked: whichever comes
        // first, the question is seen.
        let mut store = Store::default();
        assert_eq!(shown(&ask(&mut store)), Some("Change it?"));
        assert_eq!(store.set_quiet(true), Toast::Keep);
        let mut store = Store::default();
        store.set_quiet(true);
        assert_eq!(shown(&ask(&mut store)), Some("Change it?"));
        // Only the question: the next from the same source waits.
        assert_eq!(store.toast_done(), Toast::Hide);
        let next = store.post(Source::Trial, "Your trial", "", Vec::new(), NOW);
        assert_eq!(next, Toast::Keep);
    }

    #[test]
    fn a_moments_toast_shows_though_do_not_disturb_is_on() {
        let moment =
            |store: &mut Store| store.post(Source::Moment, "Focus is on", "", Vec::new(), NOW);
        // Kaleo turned Do Not Disturb on for a meeting and says so: the
        // toast shows whichever of the two Windows tells of first.
        let mut store = Store::default();
        assert_eq!(shown(&moment(&mut store)), Some("Focus is on"));
        assert_eq!(store.set_quiet(true), Toast::Keep);
        assert_eq!(
            store.toast().map(|note| note.title),
            Some("Focus is on".to_owned())
        );
        let mut store = Store::default();
        assert_eq!(store.set_quiet(true), Toast::Keep);
        assert_eq!(shown(&moment(&mut store)), Some("Focus is on"));
        // Anything else still waits in the list while it is quiet, and
        // does not show when the moment's toast is done.
        assert_eq!(post(&mut store, "Tea is ready", NOW), Toast::Keep);
        assert_eq!(store.toast_done(), Toast::Hide);
        assert_eq!(
            store
                .list(Access::Denied, &[], NOW)
                .groups
                .iter()
                .map(|group| group.items.len())
                .sum::<usize>(),
            2
        );
    }

    #[test]
    fn the_bell_is_unread_until_the_list_opens() {
        let mut store = Store::default();
        assert_eq!(store.bell(), Bell::None);
        post(&mut store, "Tea is ready", NOW);
        assert_eq!(store.bell(), Bell::Unread(1));
        post(&mut store, "Toast is ready", NOW);
        assert_eq!(store.bell(), Bell::Unread(2));
        store.opened();
        assert_eq!(store.bell(), Bell::None);
        post(&mut store, "Eggs are ready", NOW);
        assert_eq!(store.bell(), Bell::Unread(1));
        // Dismissing what was unread leaves nothing unread.
        let id = store.list(Access::Denied, &[], NOW).groups[0].items[0].key;
        if let ItemKey::Kaleo(id) = id {
            store.dismiss(id);
        }
        assert_eq!(store.bell(), Bell::None);
    }

    #[test]
    fn dismissing_the_one_that_shows_brings_the_next() {
        let mut store = Store::default();
        assert_eq!(
            shown(&post(&mut store, "Tea is ready", NOW)),
            Some("Tea is ready")
        );
        let first = store.next;
        post(&mut store, "Eggs are ready", NOW);
        assert_eq!(shown(&store.dismiss(first)), Some("Eggs are ready"));
        assert!(store.note(first).is_none());
        // Dismissing one that only waits changes nothing on screen.
        post(&mut store, "Rice is ready", NOW);
        let waiting = store.next;
        assert_eq!(store.dismiss(waiting), Toast::Keep);
        assert_eq!(store.toast_done(), Toast::Hide);
    }

    #[test]
    fn clear_all_and_a_groups_close_take_the_toast_with_them() {
        let mut store = Store::default();
        post(&mut store, "Tea is ready", NOW);
        store.post(Source::Focus, "Break time", "5 min.", Vec::new(), NOW);
        // Closing Timer's group: its toast goes and Focus's shows.
        assert_eq!(
            shown(&store.dismiss_source(Source::Timer)),
            Some("Break time")
        );
        assert_eq!(store.clear(), Toast::Hide);
        assert!(store.list(Access::Denied, &[], NOW).groups.is_empty());
        assert_eq!(store.clear(), Toast::Keep);
    }

    #[test]
    fn a_toast_has_two_buttons_at_most() {
        let mut store = Store::default();
        let actions = ["Start again", "Dismiss", "More"]
            .into_iter()
            .map(|label| Action {
                label: label.to_owned(),
                id: label.to_lowercase(),
            })
            .collect();
        store.post(Source::Timer, "Tea", "", actions, NOW);
        assert_eq!(store.note(1).map(|note| note.actions.len()), Some(2));
    }

    #[test]
    fn only_the_newest_fifty_of_kaleos_own_are_kept() {
        let mut store = Store::default();
        store.set_quiet(true);
        for at in 0..60u64 {
            post(&mut store, &format!("Timer {at}"), NOW + at);
        }
        let list = store.list(Access::Denied, &[], NOW + 100);
        assert_eq!(list.groups[0].items.len(), KEPT);
        assert_eq!(list.groups[0].items[0].title, "Timer 59");
        assert_eq!(list.groups[0].items[KEPT - 1].title, "Timer 10");
    }

    fn windows(id: u32, app: &str, title: &str, minutes_ago: u64) -> WindowsNote {
        WindowsNote {
            id,
            app: app.to_owned(),
            app_id: format!("Vendor.{app}"),
            title: title.to_owned(),
            body: "Body.".to_owned(),
            at_ms: NOW - minutes_ago * 60_000,
        }
    }

    #[test]
    fn windows_notifications_join_the_list_only_with_access() {
        let mut store = Store::default();
        store.set_quiet(true);
        post(&mut store, "Tea is ready", NOW - 10 * 60_000);
        let theirs = [
            windows(7, "Slack", "Daniel in #design", 18),
            windows(8, "Slack", "Maya in #launch", 2),
            windows(9, "Windows Update", "Restart needed", 60),
        ];
        // Access off: Kaleo's own only, and the view says access is off.
        let denied = store.list(Access::Denied, &theirs, NOW);
        assert_eq!(denied.access, Some(Access::Denied));
        assert_eq!(denied.groups.len(), 1);
        // Access on: grouped by app, the group with the newest first, and
        // newest first inside a group.
        let allowed = store.list(Access::Allowed, &theirs, NOW);
        let apps: Vec<&str> = allowed
            .groups
            .iter()
            .map(|group| group.app.as_str())
            .collect();
        assert_eq!(apps, ["Slack", "Timer", "Windows Update"]);
        let slack = &allowed.groups[0];
        assert_eq!(slack.source, None);
        assert_eq!(slack.items[0].title, "Maya in #launch");
        assert_eq!(slack.items[0].age, "2 min");
        assert_eq!(slack.items[0].key, ItemKey::Windows(8));
        assert_eq!(slack.items[1].age, "18 min");
        assert_eq!(allowed.groups[1].source, Some(Source::Timer));
        assert_eq!(allowed.groups[2].items[0].age, "1 h");
        assert!(allowed.quiet);
    }

    #[test]
    fn an_app_named_like_a_kaleo_source_is_still_its_own_group() {
        let mut store = Store::default();
        store.set_quiet(true);
        post(&mut store, "Tea is ready", NOW);
        let list = store.list(Access::Allowed, &[windows(1, "Timer", "Theirs", 1)], NOW);
        assert_eq!(list.groups.len(), 2);
    }

    #[test]
    fn empty_and_unnamed_windows_notifications_are_handled() {
        let store = Store::default();
        let theirs = [
            WindowsNote {
                id: 1,
                app: "  ".to_owned(),
                app_id: String::new(),
                title: "Hello".to_owned(),
                body: String::new(),
                at_ms: NOW,
            },
            WindowsNote {
                id: 2,
                app: "Quiet app".to_owned(),
                app_id: String::new(),
                title: " ".to_owned(),
                body: "\n".to_owned(),
                at_ms: NOW,
            },
        ];
        let list = store.list(Access::Allowed, &theirs, NOW);
        assert_eq!(list.groups.len(), 1);
        assert_eq!(list.groups[0].app, "Windows");
    }

    /// The note a toast shows; one with no number if none shows (the
    /// store's own numbers start at 1).
    fn note_of(toast: Toast) -> Note {
        match toast {
            Toast::Show(note) => note,
            _ => Note {
                id: 0,
                source: Source::Trial,
                title: String::new(),
                body: String::new(),
                at_ms: 0,
                actions: Vec::new(),
                stays: false,
                rows: Vec::new(),
                more: None,
                scene: None,
            },
        }
    }

    fn ring(widget: u32, name: &str, at_ms: u64) -> Ringing {
        Ringing {
            widget,
            name: name.to_owned(),
            at_ms,
        }
    }

    #[test]
    fn an_alarm_shows_through_quiet_with_snooze_and_stop_and_is_not_listed() {
        let mut store = Store::new();
        store.set_quiet(true);
        let note = note_of(store.ringing(&[ring(7, "Stand-up", 1_000)]));
        assert_ne!(note.id, 0, "an alarm must show through quiet");
        assert_eq!(note.source, Source::Alarm);
        assert_eq!(note.title, "Stand-up");
        assert_eq!(note.at_ms, 1_000);
        assert!(note.stays);
        let labels: Vec<&str> = note
            .actions
            .iter()
            .map(|action| action.label.as_str())
            .collect();
        assert_eq!(labels, ["Snooze", "Stop"]);
        assert_eq!(store.alarm(note.id), Some(7));
        assert_eq!(store.alarm(note.id + 1), None);
        assert_eq!(store.toast(), Some(note.clone()));
        // Not in the list, and no time of its own to run out.
        let list = store.list(Access::Denied, &[], 2_000);
        assert!(list.groups.is_empty());
        assert_eq!(store.toast_done(), Toast::Keep);
        // Turning quiet on or off leaves it.
        assert_eq!(store.set_quiet(false), Toast::Keep);
        assert_eq!(store.set_quiet(true), Toast::Keep);
        // The same alarm said again changes nothing.
        assert_eq!(store.ringing(&[ring(7, "Stand-up", 1_000)]), Toast::Keep);
        // It stops: the toast goes.
        assert_eq!(store.ringing(&[]), Toast::Hide);
        assert_eq!(store.toast(), None);
        assert_eq!(store.ringing(&[]), Toast::Keep);
    }

    #[test]
    fn an_alarm_without_a_name_is_called_alarm() {
        let mut store = Store::new();
        let note = note_of(store.ringing(&[ring(1, " ", 5)]));
        assert_ne!(note.id, 0, "it must show");
        assert_eq!(note.title, "Alarm");
    }

    #[test]
    fn stopping_one_alarm_shows_the_next_that_still_rings() {
        let mut store = Store::new();
        let first = note_of(store.ringing(&[ring(1, "Tea", 10), ring(2, "Bus", 20)]));
        assert_ne!(first.id, 0, "the first must show");
        assert_eq!(store.alarm(first.id), Some(1));
        // The first is stopped; the second still rings.
        let second = note_of(store.ringing(&[ring(2, "Bus", 20)]));
        assert_ne!(second.id, 0, "the second must show");
        assert_eq!(second.title, "Bus");
        assert_eq!(store.alarm(second.id), Some(2));
        // The first one's buttons answer for nothing any more.
        assert_eq!(store.alarm(first.id), None);
        // The same widget's next ring is a new toast.
        let again = note_of(store.ringing(&[ring(2, "Bus", 620)]));
        assert_ne!(again.id, 0, "a new ring must show");
        assert_ne!(again.id, second.id);
    }

    #[test]
    fn a_toast_that_was_showing_waits_for_the_alarm_and_comes_back() {
        let mut store = Store::new();
        let timer = note_of(store.post(Source::Timer, "Tea is ready", "", Vec::new(), 1));
        assert_ne!(timer.id, 0, "it must show");
        let alarm = note_of(store.ringing(&[ring(3, "", 2)]));
        assert_ne!(alarm.id, 0, "the alarm must show over it");
        assert_eq!(alarm.source, Source::Alarm);
        // One posted meanwhile waits too.
        assert_eq!(
            store.post(Source::Focus, "Round done", "", Vec::new(), 3),
            Toast::Keep
        );
        // The alarm stops: the one that was showing is back, then the other.
        assert_eq!(store.ringing(&[]), Toast::Show(timer));
        let next = note_of(store.toast_done());
        assert_ne!(next.id, 0, "the next must show");
        assert_eq!(next.title, "Round done");
        assert_eq!(store.toast_done(), Toast::Hide);
    }

    #[test]
    fn clearing_the_list_leaves_an_alarm_s_toast() {
        let mut store = Store::new();
        store.post(Source::Timer, "Tea is ready", "", Vec::new(), 1);
        let alarm = note_of(store.ringing(&[ring(3, "", 2)]));
        assert_ne!(alarm.id, 0, "the alarm must show");
        assert_eq!(store.clear(), Toast::Keep);
        assert_eq!(store.toast(), Some(alarm.clone()));
        // Dismissing by its number does nothing: it is stopped, not dismissed.
        assert_eq!(store.dismiss(alarm.id), Toast::Keep);
        assert_eq!(store.toast(), Some(alarm));
        assert_eq!(store.ringing(&[]), Toast::Hide);
    }

    #[test]
    fn the_dock_s_shortcut_goes_to_a_toast_first_and_then_on_to_the_dock() {
        // No toast: the dock's, as ever.
        assert!(!ToastKeys::None.takes_shortcut());
        // A toast shows: the first press is the toast's.
        assert!(ToastKeys::Shown.takes_shortcut());
        // Pressed again with the keyboard on the toast: on to the dock.
        assert!(!ToastKeys::Held.takes_shortcut());
    }

    #[test]
    fn two_missed_alarms_are_one_toast_and_one_dismiss_clears_both() {
        let mut store = Store::new();
        store.set_quiet(true);
        let one = note_of(store.missed(&[ring(1, "Tea", 10)]));
        assert_eq!(one.title, "Missed alarm");
        assert!(one.stays);
        assert_eq!(
            one.rows,
            vec![Row {
                label: "Tea".to_owned(),
                at_ms: 10
            }]
        );
        let labels: Vec<&str> = one
            .actions
            .iter()
            .map(|action| action.label.as_str())
            .collect();
        assert_eq!(labels, ["Dismiss"]);
        assert!(store.is_missed(one.id));
        // A second is missed: still one toast, for both.
        let both = note_of(store.missed(&[ring(1, "Tea", 10), ring(2, "", 20)]));
        assert_eq!(both.title, "2 missed alarms");
        assert_eq!(both.rows.len(), 2);
        assert!(!store.is_missed(one.id));
        assert!(store.is_missed(both.id));
        // It has no time to run out, and the same list said again changes nothing.
        assert_eq!(store.toast_done(), Toast::Keep);
        assert_eq!(
            store.missed(&[ring(1, "Tea", 10), ring(2, "", 20)]),
            Toast::Keep
        );
        // Not in the list.
        assert!(store.list(Access::Denied, &[], 30).groups.is_empty());
        // Dismissed: the Alarm widgets' core has none missed any more.
        assert_eq!(store.missed(&[]), Toast::Hide);
        assert_eq!(store.toast(), None);
    }

    #[test]
    fn an_alarm_that_rings_shows_over_the_missed_ones_which_come_back() {
        let mut store = Store::new();
        let timer = note_of(store.post(Source::Timer, "Tea is ready", "", Vec::new(), 1));
        let missed = note_of(store.missed(&[ring(1, "Bus", 10)]));
        assert_ne!(missed.id, 0, "the missed one must show over the timer's");
        let rings = note_of(store.ringing(&[ring(2, "Stand-up", 20)]));
        assert_eq!(rings.title, "Stand-up");
        // Stopped: the missed one is back, and stays.
        assert_eq!(store.ringing(&[]), Toast::Show(missed));
        // Dismissed: the timer's, which waited all along.
        assert_eq!(store.missed(&[]), Toast::Show(timer));
    }

    #[test]
    fn the_widget_is_one_list_newest_first_with_kaleos_own_among_windows() {
        let mut store = Store::default();
        post(&mut store, "Timer done", NOW - 5 * 60_000);
        let theirs = [
            windows(7, "Steam", "Download finished", 40),
            windows(9, "Discord", "Daniel Okoye", 1),
            windows(8, "Notion", "Weekly review", 20),
        ];
        let view = store.widget(Access::Allowed, &theirs, None);
        let titles: Vec<&str> = view.rows.iter().map(|row| row.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Daniel Okoye",
                "Timer done",
                "Weekly review",
                "Download finished"
            ]
        );
        // A Windows app's icon is read by its id, as the apps' list names
        // it; Kaleo's own has its source and no id.
        assert_eq!(view.rows[0].app, "Discord");
        assert_eq!(view.rows[0].app_id, "aumid:vendor.discord");
        assert_eq!(view.rows[0].source, None);
        assert_eq!(view.rows[0].key, ItemKey::Windows(9));
        assert_eq!(view.rows[1].source, Some(Source::Timer));
        assert_eq!(view.rows[1].app_id, "");
        assert_eq!(view.rows[1].at_ms, NOW - 5 * 60_000);
    }

    #[test]
    fn the_widget_shows_none_of_windows_with_access_off() {
        let mut store = Store::default();
        post(&mut store, "Timer done", NOW);
        let theirs = [windows(7, "Steam", "Download finished", 40)];
        let view = store.widget(Access::Denied, &theirs, None);
        assert_eq!(view.access, Access::Denied);
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].key, ItemKey::Kaleo(1));
    }

    #[test]
    fn the_widget_lists_what_the_bells_list_lists() {
        // The same rule for both: no words at all is not listed, an app
        // without a name is "Windows", and an app without an id has none.
        let store = Store::default();
        let theirs = [
            WindowsNote {
                id: 1,
                app: "  ".to_owned(),
                app_id: " ".to_owned(),
                title: "Hello".to_owned(),
                body: String::new(),
                at_ms: NOW,
            },
            WindowsNote {
                id: 2,
                app: "Quiet app".to_owned(),
                app_id: "Quiet.App".to_owned(),
                title: " ".to_owned(),
                body: "\n".to_owned(),
                at_ms: NOW,
            },
        ];
        let view = store.widget(Access::Allowed, &theirs, None);
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].app, "Windows");
        assert_eq!(view.rows[0].app_id, "");
    }

    #[test]
    fn the_widgets_quiet_line_has_an_end_only_while_quiet() {
        let mut store = Store::default();
        let until = Some(NOW + 3_600_000);
        assert_eq!(
            store.widget(Access::Allowed, &[], until).quiet_until_ms,
            None
        );
        let _ = store.set_quiet(true);
        let view = store.widget(Access::Allowed, &[], until);
        assert!(view.quiet);
        assert_eq!(view.quiet_until_ms, until);
        assert_eq!(
            store.widget(Access::Allowed, &[], None).quiet_until_ms,
            None
        );
    }

    fn session(kind: SessionKind, key: &str, minutes: u32, ended_at_ms: u64) -> Session {
        Session {
            kind,
            key: key.to_owned(),
            minutes,
            ended_at_ms,
        }
    }

    #[test]
    fn a_timer_that_runs_out_gets_one_toast_however_many_pages_tell_it() {
        let mut store = Store::default();
        let end = session(SessionKind::Timer, "quick", 4, NOW);
        let toast = store.session_ended(&end, NOW + 30);
        assert_eq!(toast.as_ref().and_then(shown), Some("Timer done"));
        // The same end again, from another page or after a reload, and a
        // second telling that puts it a second later.
        assert_eq!(store.session_ended(&end, NOW + 400), None);
        let again = session(SessionKind::Timer, "quick", 4, NOW + 1_000);
        assert_eq!(store.session_ended(&again, NOW + 1_200), None);
        assert_eq!(
            store.list(Access::Denied, &[], NOW).groups[0].items.len(),
            1
        );
        // The next end of the same timer is a new one.
        let next = session(SessionKind::Timer, "quick", 4, NOW + 240_000);
        assert!(store.session_ended(&next, NOW + 240_010).is_some());
    }

    #[test]
    fn two_timers_that_end_together_each_get_theirs() {
        let mut store = Store::default();
        assert!(
            store
                .session_ended(&session(SessionKind::Focus, "focus:4", 25, NOW), NOW)
                .is_some()
        );
        assert!(
            store
                .session_ended(&session(SessionKind::Focus, "focus:7", 25, NOW), NOW)
                .is_some()
        );
    }

    #[test]
    fn an_end_told_too_late_or_from_the_future_gets_no_toast() {
        let mut store = Store::default();
        let end = session(SessionKind::Focus, "focus:4", 25, NOW);
        assert_eq!(store.session_ended(&end, NOW + ENDED_FRESH_MS + 1), None);
        let ahead = session(SessionKind::Focus, "focus:4", 25, NOW + 10_000);
        assert_eq!(store.session_ended(&ahead, NOW), None);
        // Neither was remembered as posted: told in time, it is.
        assert!(store.session_ended(&end, NOW + ENDED_FRESH_MS).is_some());
    }

    #[test]
    fn a_session_that_ends_while_it_is_quiet_waits_in_the_list() {
        let mut store = Store::default();
        let _ = store.set_quiet(true);
        let toast = store.session_ended(&session(SessionKind::Break, "focus:4", 5, NOW), NOW);
        assert_eq!(toast, Some(Toast::Keep));
        let list = store.list(Access::Denied, &[], NOW);
        assert_eq!(list.groups[0].items[0].title, "Break over");
        assert_eq!(list.groups[0].source, Some(Source::Focus));
    }

    #[test]
    fn the_words_say_what_ran_out_and_for_how_long() {
        assert_eq!(
            session_words(SessionKind::Timer, 4),
            (
                Source::Timer,
                "Timer done".to_owned(),
                "4 min timer.".to_owned()
            )
        );
        assert_eq!(
            session_words(SessionKind::Focus, 25),
            (
                Source::Focus,
                "Focus round done".to_owned(),
                "25 min of focus. Time for a break.".to_owned()
            )
        );
        assert_eq!(
            session_words(SessionKind::Break, 5),
            (
                Source::Focus,
                "Break over".to_owned(),
                "5 min break. The next round starts when you press Start.".to_owned()
            )
        );
        // A timer of under a minute still says a minute.
        assert_eq!(session_words(SessionKind::Timer, 0).2, "1 min timer.");
    }
}
