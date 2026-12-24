use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use tempfile::TempDir;

use super::*;

const SPAN: i32 = 5;

/// What Windows does with a screen that isn't connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Missing {
    /// It keeps the picture it had.
    Keeps,
    /// The same, but a picture for every screen reaches it, too.
    Follows,
    /// Once back it has the first other screen's.
    Copies,
}

const MISSING: [Missing; 3] = [Missing::Keeps, Missing::Follows, Missing::Copies];

/// A made-up Windows.
struct Fake {
    now: RefCell<Background>,
    missing: Cell<Missing>,
    /// The screens that aren't connected, with their pictures.
    gone: RefCell<BTreeMap<String, String>>,
    /// Whether it names those.
    names: Cell<bool>,
    /// It ends the process after this many changes, as a crash does.
    left: Cell<u32>,
    /// It takes changes and doesn't show them.
    deaf: Cell<bool>,
}

impl Fake {
    fn change(&self, change: impl FnOnce(&mut Background)) -> io::Result<()> {
        let Some(left) = self.left.get().checked_sub(1) else {
            return Err(io::Error::other("ended"));
        };
        self.left.set(left);
        if !self.deaf.get() {
            change(&mut self.now.borrow_mut());
        }
        Ok(())
    }
}

impl Walls for &Fake {
    fn read(&self) -> io::Result<Background> {
        let mut now = self.now.borrow().clone();
        if self.names.get() {
            let gone = self.gone.borrow();
            let named = gone.iter().map(|(id, file)| Screen {
                id: id.clone(),
                file: file.clone(),
            });
            now.detached = named.collect();
        }
        Ok(now)
    }
    fn show(&self, screen: Option<&str>, file: &str) -> io::Result<()> {
        self.change(|now| {
            (now.slides, now.spotlight) = (None, false);
            for one in &mut now.screens {
                if screen.is_none_or(|id| id == one.id) {
                    file.clone_into(&mut one.file);
                }
            }
            if screen.is_none() && self.missing.get() == Missing::Follows {
                for one in self.gone.borrow_mut().values_mut() {
                    file.clone_into(one);
                }
            }
        })
    }
    fn show_colour(&self) -> io::Result<()> {
        self.show(None, "")
    }
    fn set_position(&self, position: i32) -> io::Result<()> {
        self.change(|now| now.position = position)
    }
    fn start_slides(&self, slides: &Slides) -> io::Result<()> {
        self.change(|now| now.slides = Some(slides.clone()))
    }
}

struct Bench {
    dir: TempDir,
    fake: Fake,
}

impl Bench {
    /// Two screens with a picture of their own each, one across both.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a", "b", "mine", "focus", "game"] {
            fs::write(dir.path().join(name), "x").unwrap();
        }
        let bench = Self {
            fake: Fake {
                now: RefCell::new(Background {
                    screens: Vec::new(),
                    detached: Vec::new(),
                    position: SPAN,
                    colour: 0x00_33_22_11,
                    slides: None,
                    spotlight: false,
                    plain: false,
                }),
                missing: Cell::new(Missing::Keeps),
                gone: RefCell::new(BTreeMap::new()),
                names: Cell::new(false),
                left: Cell::new(u32::MAX),
                deaf: Cell::new(false),
            },
            dir,
        };
        bench.windows("1", "a");
        bench.windows("2", "b");
        bench
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn path(&self, name: &str) -> String {
        self.file(name).to_str().unwrap().to_owned()
    }

    fn keeper(&self) -> Keeper<&Fake> {
        Keeper::new(&self.fake, self.dir.path().join("data"))
    }

    /// The user picks it in Windows, or a screen is connected.
    fn windows(&self, id: &str, name: &str) {
        let file = self.path(name);
        let mut now = self.fake.now.borrow_mut();
        now.screens.retain(|screen| screen.id != id);
        now.screens.push(Screen {
            id: id.into(),
            file,
        });
        now.screens.sort_by(|a, b| a.id.cmp(&b.id));
    }

    fn unplug(&self, id: &str) {
        let mut now = self.fake.now.borrow_mut();
        let at = now.screens.iter().position(|one| one.id == id).unwrap();
        let screen = now.screens.remove(at);
        self.fake.gone.borrow_mut().insert(screen.id, screen.file);
    }

    fn plug(&self, id: &str) {
        let mut now = self.fake.now.borrow_mut();
        let mut file = self.fake.gone.borrow_mut().remove(id).unwrap();
        if self.fake.missing.get() == Missing::Copies {
            now.screens[0].file.clone_into(&mut file);
        }
        now.screens.push(Screen {
            id: id.into(),
            file,
        });
        now.screens.sort_by(|a, b| a.id.cmp(&b.id));
    }

    /// Every way Windows may treat a screen that isn't there.
    fn each_way() -> impl Iterator<Item = (Self, String)> {
        let ways = MISSING
            .into_iter()
            .flat_map(|way| [(way, false), (way, true)]);
        ways.map(|(missing, names)| {
            let bench = Self::new();
            bench.fake.missing.set(missing);
            bench.fake.names.set(names);
            (bench, format!("{missing:?}, named: {names}"))
        })
    }

    /// The user's slideshow, of the folder.
    fn slides(&self) -> Slides {
        Slides {
            items: vec![self.dir.path().to_str().unwrap().into()],
            shuffle: true,
            every_ms: 600_000,
        }
    }

    fn now(&self) -> Background {
        self.fake.now.borrow().clone()
    }

    /// The file names that are up.
    fn up(&self) -> Vec<String> {
        self.now()
            .screens
            .iter()
            .map(|screen| {
                Path::new(&screen.file)
                    .file_name()
                    .map(|name| name.to_str().unwrap().to_owned())
                    .unwrap_or_default()
            })
            .collect()
    }

    fn scene(&self, name: &str) {
        let shown = self.keeper().scene(&self.file(name), false).unwrap();
        assert_eq!(shown, Shown::Yes);
        assert_eq!((self.up()[0].as_str(), self.now().position), (name, FILL));
    }
}

#[test]
fn a_scene_s_goes_and_everything_is_back() {
    let bench = Bench::new();
    let before = bench.now();
    bench.scene("focus");
    bench.scene("game");
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.now(), before);
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Nothing);
    assert!(!bench.keeper().owes());
}

#[test]
fn the_slideshow_is_back() {
    let bench = Bench::new();
    let slides = bench.slides();
    bench.fake.now.borrow_mut().slides = Some(slides.clone());
    bench.scene("focus");
    assert_eq!(bench.now().slides, None);
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.now().slides, Some(slides));
}

#[test]
fn a_plain_colour_is_back() {
    let bench = Bench::new();
    for screen in &mut bench.fake.now.borrow_mut().screens {
        screen.file.clear();
    }
    let before = bench.now();
    bench.scene("focus");
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.now(), before);
}

/// Wherever the app ends, what is put back is the user's: before a change,
/// between two of them, and from one Scene to the next.
#[test]
fn a_crash_at_any_change_loses_nothing() {
    for at in 0..4 {
        let bench = Bench::new();
        let before = bench.now();
        bench.fake.left.set(at);
        for name in ["focus", "game"] {
            let _ = bench.keeper().scene(&bench.file(name), false);
        }
        bench.fake.left.set(u32::MAX);
        bench.keeper().put_back().unwrap();
        assert_eq!(bench.now(), before, "ended after {at} changes");
        assert!(!bench.keeper().owes());
    }
}

#[test]
fn one_picked_in_windows_wins_and_is_the_one_to_return_to() {
    let bench = Bench::new();
    bench.scene("focus");
    bench.windows("1", "mine");
    bench.windows("2", "mine");
    // The next Scene comes up all the same, and gives it back.
    bench.scene("game");
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.up(), ["mine", "mine"]);

    bench.scene("focus");
    bench.windows("1", "a");
    bench.windows("2", "a");
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Theirs);
    assert_eq!(bench.up(), ["a", "a"]);
}

#[test]
fn one_screen_picked_in_windows_keeps_its_own() {
    let bench = Bench::new();
    bench.scene("focus");
    bench.windows("2", "mine");
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.up(), ["a", "mine"]);
}

#[test]
fn a_position_picked_in_windows_stays() {
    let bench = Bench::new();
    bench.scene("focus");
    bench.fake.now.borrow_mut().position = 3;
    bench.keeper().put_back().unwrap();
    assert_eq!((bench.up()[0].as_str(), bench.now().position), ("a", 3));
}

/// A screen that was connected while the Scene was on has the Scene's.
#[test]
fn a_new_screen_does_not_keep_the_scene_s() {
    let bench = Bench::new();
    bench.scene("focus");
    bench.windows("3", "focus");
    bench.keeper().put_back().unwrap();
    assert_eq!(bench.up(), ["a", "b", "a"]);
}

#[test]
fn one_picked_in_kaleo_stays() {
    let bench = Bench::new();
    let keeper = bench.keeper();
    keeper.pick(&bench.file("mine")).unwrap();
    assert_eq!(bench.up(), ["mine", "mine"]);
    assert_eq!(keeper.put_back().unwrap(), Back::Nothing);
    // Picked while a Scene is on, it is what comes after it.
    bench.scene("focus");
    keeper.pick(&bench.file("b")).unwrap();
    assert_eq!(bench.up(), ["focus", "focus"]);
    assert!(keeper.has_pick().unwrap());
    assert_eq!(keeper.put_back().unwrap(), Back::Done);
    assert_eq!(bench.up(), ["b", "b"]);
    assert!(keeper.has_pick().unwrap());
    bench.windows("1", "a");
    assert!(!keeper.has_pick().unwrap());
}

/// Picked in Windows first, then in Kaleo, with a Scene on: the last wins.
#[test]
fn the_last_pick_wins() {
    let bench = Bench::new();
    bench.scene("focus");
    bench.windows("1", "a");
    bench.windows("2", "a");
    bench.keeper().pick(&bench.file("mine")).unwrap();
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Nothing);
    assert_eq!(bench.up(), ["mine", "mine"]);
}

#[test]
fn a_scene_s_folder_turns_only_where_it_still_shows() {
    let bench = Bench::new();
    let keeper = bench.keeper();
    bench.scene("focus");
    assert_eq!(
        keeper.scene_turned(&bench.file("game")).unwrap(),
        Shown::Yes
    );
    bench.windows("2", "mine");
    let turned = keeper.scene_turned(&bench.file("focus")).unwrap();
    assert_eq!(turned, Shown::Theirs);
    assert_eq!(bench.up(), ["game", "mine"]);
    keeper.put_back().unwrap();
    assert_eq!(bench.up(), ["a", "mine"]);
}

#[test]
fn what_cannot_come_back_is_asked_about_first() {
    let bench = Bench::new();
    bench.fake.now.borrow_mut().spotlight = true;
    let before = bench.now();
    let keeper = bench.keeper();
    let focus = bench.file("focus");
    let asked = keeper.scene(&focus, false).unwrap();
    assert_eq!(asked, Shown::Asks(Trouble::Spotlight));
    assert_eq!(bench.now(), before);
    assert!(!keeper.owes());
    // Told to go on: the picture Spotlight showed is what comes back.
    assert_eq!(keeper.scene(&focus, true).unwrap(), Shown::Yes);
    let back = keeper.put_back().unwrap();
    assert_eq!(back, Back::Nearly(Trouble::Spotlight));
    assert_eq!(bench.up(), ["a", "b"]);

    fs::remove_file(bench.file("a")).unwrap();
    let asked = keeper.scene(&focus, false).unwrap();
    assert_eq!(asked, Shown::Asks(Trouble::FileGone));
}

/// On Windows Server 2025 the picture had its name when the question came,
/// and none a second later.
#[test]
fn nothing_changes_while_the_question_is_open() {
    let bench = Bench::new();
    fs::remove_file(bench.file("a")).unwrap();
    let keeper = bench.keeper();
    let focus = bench.file("focus");
    let asks = Shown::Asks(Trouble::FileGone);
    assert_eq!(keeper.scene(&focus, false).unwrap(), asks);
    bench.fake.now.borrow_mut().screens[0].file.clear();
    let before = bench.now();
    for scene in ["focus", "game", "focus"] {
        let shown = keeper.scene_unanswered(&bench.file(scene)).unwrap();
        assert_eq!(shown, asks);
    }
    assert_eq!(bench.now(), before);
    assert!(!keeper.owes());

    // The answer that it may, and its way back.
    assert_eq!(keeper.scene(&focus, true).unwrap(), Shown::Yes);
    let back = keeper.put_back().unwrap();
    assert_eq!(back, Back::Nearly(Trouble::FileGone));
    assert_eq!(bench.up(), ["b", "b"]);

    // Another picture that the user picks meanwhile needs none.
    bench.windows("1", "mine");
    assert_eq!(keeper.scene_unanswered(&focus).unwrap(), Shown::Yes);
}

/// Windows had stopped naming the picture before the first Scene came.
#[test]
fn a_picture_that_is_not_named_any_more_is_asked_about() {
    let bench = Bench::new();
    let mut now = bench.now();
    now.screens.iter_mut().for_each(|one| one.file.clear());
    let colour = now.clone();

    // A colour alone, or what was given last is another and still there.
    for last in [String::new(), bench.path("a")] {
        now.name_gone(&last);
        assert_eq!(now, colour);
    }
    now.name_gone(&bench.path("gone"));
    assert_eq!(now.trouble(), Some(Trouble::FileGone));

    // One the user chose in Settings, and a slideshow, stay as they are.
    for other in [
        Background {
            plain: true,
            ..colour.clone()
        },
        Background {
            slides: Some(bench.slides()),
            ..colour
        },
    ] {
        let mut now = other.clone();
        now.name_gone(&bench.path("gone"));
        assert_eq!(now, other);
    }

    // One of two has lost its own.
    let mut now = bench.now();
    now.screens[1].file.clear();
    assert_eq!(now.trouble(), Some(Trouble::FileGone));
}

#[test]
fn a_colour_the_user_chose_needs_no_answer() {
    let bench = Bench::new();
    {
        let mut now = bench.fake.now.borrow_mut();
        now.plain = true;
        now.screens.iter_mut().for_each(|one| one.file.clear());
    }
    let keeper = bench.keeper();
    let shown = keeper.scene_unanswered(&bench.file("focus")).unwrap();
    assert_eq!(shown, Shown::Yes);
    keeper.put_back().unwrap();
    assert_eq!(bench.up(), ["", ""]);
}

/// The Scene's file may be deleted next: it never stays up.
#[test]
fn a_scene_s_never_stays_when_the_user_s_file_is_gone() {
    let bench = Bench::new();
    bench.scene("focus");
    fs::remove_file(bench.file("a")).unwrap();
    let back = bench.keeper().put_back().unwrap();
    assert_eq!(back, Back::Nearly(Trouble::FileGone));
    assert_eq!(bench.up(), ["b", "b"]);

    bench.scene("focus");
    fs::remove_file(bench.file("b")).unwrap();
    bench.keeper().put_back().unwrap();
    assert_eq!(bench.up(), ["", ""]);
}

#[test]
fn a_put_back_that_fails_is_tried_again() {
    let bench = Bench::new();
    let before = bench.now();
    bench.scene("focus");
    bench.fake.left.set(1);
    assert!(bench.keeper().put_back().is_err());
    assert!(bench.keeper().owes());
    bench.fake.left.set(u32::MAX);
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.now(), before);
}

/// What can be wrong with a file of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wrong {
    /// Another program holds it.
    Held,
    CutOff,
    /// A newer Kaleo wrote it, in a way of its own.
    Newer,
}

const WRONG: [Wrong; 3] = [Wrong::Held, Wrong::CutOff, Wrong::Newer];

/// Holds a file as another program does, until it is dropped.
struct Hold {
    #[cfg(windows)]
    _file: fs::File,
    #[cfg(not(windows))]
    path: PathBuf,
}

impl Hold {
    #[cfg(windows)]
    fn new(path: &Path) -> Self {
        use std::os::windows::fs::OpenOptionsExt;
        let file = fs::OpenOptions::new().read(true).share_mode(0).open(path);
        Self {
            _file: file.unwrap(),
        }
    }

    /// A folder in its place can't be read or written over either.
    #[cfg(not(windows))]
    fn new(path: &Path) -> Self {
        fs::rename(path, path.with_extension("away")).unwrap();
        fs::create_dir(path).unwrap();
        fs::write(path.join("x"), "x").unwrap();
        Self { path: path.into() }
    }
}

#[cfg(not(windows))]
impl Drop for Hold {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.path).unwrap();
        fs::rename(self.path.with_extension("away"), &self.path).unwrap();
    }
}

impl Bench {
    fn data(&self, name: &str) -> PathBuf {
        self.dir.path().join("data").join(name)
    }

    fn spoil(&self, name: &str, wrong: Wrong) -> Option<Hold> {
        let path = self.data(name);
        match wrong {
            Wrong::Held => return Some(Hold::new(&path)),
            Wrong::CutOff => {
                let bytes = fs::read(&path).unwrap();
                fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
            }
            Wrong::Newer => fs::write(&path, r#"{"version":2,"was":[]}"#).unwrap(),
        }
        None
    }
}

/// KD-094: the first Scene's picture was taken for the user's, and the
/// user's own was lost for good.
#[test]
fn a_journal_that_cannot_be_read_between_two_scenes_loses_nothing() {
    for wrong in WRONG {
        let bench = Bench::new();
        let before = bench.now();
        bench.scene("focus");
        let hold = bench.spoil(JOURNAL, wrong);
        let game = bench.file("game");
        let shown = bench.keeper().scene(&game, true).unwrap();
        assert_eq!(shown, Shown::Left, "{wrong:?}");
        assert_eq!(bench.up(), ["focus", "focus"], "{wrong:?}");
        drop(hold);
        if wrong != Wrong::Held {
            assert!(bench.data("wallpaper-journal.aside.json").exists());
        }
        // The one after it is shown again.
        bench.scene("game");
        assert_eq!(bench.keeper().put_back().unwrap(), Back::Done, "{wrong:?}");
        assert_eq!(bench.now(), before, "{wrong:?}");
        assert!(!bench.keeper().owes(), "{wrong:?}");
    }
}

/// The app ended at any point of the second Scene's change; the watchdog
/// comes next.
#[test]
fn a_journal_that_cannot_be_read_after_a_crash_loses_nothing() {
    for wrong in WRONG {
        for at in 0..3 {
            let bench = Bench::new();
            let before = bench.now();
            bench.scene("focus");
            bench.fake.left.set(at);
            let _ = bench.keeper().scene(&bench.file("game"), true);
            let hold = bench.spoil(JOURNAL, wrong);
            bench.fake.left.set(u32::MAX);
            let back = bench.keeper().put_back().unwrap();
            assert_eq!(back, Back::Done, "{wrong:?} at {at}");
            assert_eq!(bench.now(), before, "{wrong:?} at {at}");
            drop(hold);
            // One that was held is still there, and has nothing to do.
            let again = bench.keeper().put_back().unwrap();
            assert!(matches!(again, Back::Theirs | Back::Nothing));
            assert_eq!(bench.now(), before, "{wrong:?} at {at}");
            assert!(!bench.keeper().owes(), "{wrong:?} at {at}");
        }
    }
}

/// The uninstaller has one try, and deletes the folder after it.
#[test]
fn a_journal_that_cannot_be_read_at_uninstall_loses_nothing() {
    for wrong in WRONG {
        let bench = Bench::new();
        let before = bench.now();
        bench.scene("focus");
        bench.scene("game");
        let _hold = bench.spoil(JOURNAL, wrong);
        assert_eq!(bench.keeper().put_back().unwrap(), Back::Done, "{wrong:?}");
        assert_eq!(bench.now(), before, "{wrong:?}");
    }
}

/// Without the copy too, nothing says what the user had: nothing changes.
#[test]
fn with_neither_file_readable_nothing_changes() {
    for wrong in WRONG {
        let bench = Bench::new();
        let before = bench.now();
        bench.scene("focus");
        let holds = [JOURNAL, COPY].map(|name| bench.spoil(name, wrong));
        let shown = bench.keeper().scene(&bench.file("game"), true).unwrap();
        assert_eq!(shown, Shown::Left, "{wrong:?}");
        let back = bench.keeper().put_back();
        assert_eq!(bench.up(), ["focus", "focus"], "{wrong:?}");
        drop(holds);
        if wrong == Wrong::Held {
            assert!(back.is_err());
            assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
            assert_eq!(bench.now(), before);
        } else {
            assert_eq!(back.unwrap(), Back::Lost, "{wrong:?}");
            assert!(bench.data("wallpaper-before.aside.json").exists());
        }
        assert!(!bench.keeper().owes(), "{wrong:?}");
    }
}

/// A newer Kaleo's copy has more in it, and still says what goes back.
#[test]
fn a_newer_copy_is_read() {
    let bench = Bench::new();
    let before = bench.now();
    bench.scene("focus");
    let mut copy: serde_json::Value =
        serde_json::from_slice(&fs::read(bench.data(COPY)).unwrap()).unwrap();
    copy["version"] = 2.into();
    copy["before"]["more"] = "x".into();
    copy["more"] = 1.into();
    fs::write(bench.data(COPY), copy.to_string()).unwrap();
    let _ = bench.spoil(JOURNAL, Wrong::Newer);
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.now(), before);
}

#[test]
fn a_pick_waits_for_a_held_journal() {
    let bench = Bench::new();
    bench.scene("focus");
    let hold = bench.spoil(JOURNAL, Wrong::Held);
    assert!(bench.keeper().pick(&bench.file("mine")).is_err());
    assert_eq!(bench.up(), ["focus", "focus"]);
    drop(hold);
    bench.keeper().pick(&bench.file("mine")).unwrap();
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.up(), ["mine", "mine"]);
}

/// Windows says yes, and shows the Scene's all the same.
#[test]
fn a_put_back_that_is_not_seen_keeps_both_files() {
    let bench = Bench::new();
    let before = bench.now();
    bench.scene("focus");
    bench.fake.deaf.set(true);
    assert!(bench.keeper().put_back().is_err());
    assert!(bench.data(JOURNAL).exists() && bench.data(COPY).exists());
    bench.fake.deaf.set(false);
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.now(), before);
}

/// KD-121: the evening of the report. The screen that is there doesn't wait,
/// and the other one gets its own when it is back.
#[test]
fn a_screen_that_was_unplugged_gets_its_own() {
    for (bench, way) in Bench::each_way() {
        let before = bench.now();
        bench.scene("focus");
        bench.unplug("2");
        bench.keeper().screens_changed().unwrap();
        assert_eq!(bench.keeper().put_back().unwrap(), Back::Done, "{way}");
        assert_eq!((bench.up()[0].as_str(), bench.now().position), ("a", SPAN));
        assert!(bench.keeper().owes(), "{way}");
        bench.plug("2");
        assert_eq!(bench.keeper().screens_changed().unwrap(), Back::Done);
        assert_eq!(bench.now(), before, "{way}");
        assert!(!bench.keeper().owes(), "{way}");
    }
}

/// Nobody saw it go or come back: the next start puts it right.
#[test]
fn a_screen_that_came_back_while_kaleo_was_off_gets_its_own() {
    for (bench, way) in Bench::each_way() {
        let before = bench.now();
        bench.scene("focus");
        bench.scene("game");
        bench.unplug("2");
        bench.keeper().put_back().unwrap();
        bench.plug("2");
        assert_eq!(bench.keeper().put_back().unwrap(), Back::Done, "{way}");
        assert_eq!(bench.now(), before, "{way}");
        assert!(!bench.keeper().owes(), "{way}");
    }
}

/// The first own picture stays the one remembered, through every Scene
/// while the screen is away or back.
#[test]
fn a_new_scene_while_a_screen_is_away_keeps_its_own() {
    for (bench, way) in Bench::each_way() {
        let before = bench.now();
        bench.scene("focus");
        bench.unplug("2");
        bench.keeper().screens_changed().unwrap();
        bench.keeper().put_back().unwrap();
        bench.scene("game");
        bench.plug("2");
        assert_eq!(bench.keeper().screens_changed().unwrap(), Back::Nothing);
        bench.scene("focus");
        assert_eq!(bench.up(), ["focus", "focus"], "{way}");
        assert_eq!(bench.keeper().put_back().unwrap(), Back::Done, "{way}");
        assert_eq!(bench.now(), before, "{way}");
        assert!(!bench.keeper().owes(), "{way}");
    }
}

#[test]
fn one_picked_on_a_screen_that_is_back_stays() {
    for (bench, way) in Bench::each_way() {
        // Before Kaleo sees it, after an evening.
        bench.scene("focus");
        bench.unplug("2");
        bench.keeper().put_back().unwrap();
        bench.plug("2");
        bench.windows("2", "mine");
        assert_eq!(bench.keeper().put_back().unwrap(), Back::Nothing, "{way}");
        assert_eq!(bench.up(), ["a", "mine"], "{way}");
        assert!(!bench.keeper().owes(), "{way}");

        // With the Scene still on, also the other screen's own.
        bench.scene("focus");
        bench.unplug("2");
        bench.keeper().screens_changed().unwrap();
        bench.plug("2");
        bench.keeper().screens_changed().unwrap();
        bench.windows("2", "a");
        bench.keeper().put_back().unwrap();
        assert_eq!(bench.up(), ["a", "a"], "{way}");
        assert!(!bench.keeper().owes(), "{way}");
    }
}

/// Picked for the desktop in Kaleo is for every screen.
#[test]
fn one_picked_in_kaleo_reaches_a_screen_that_is_away() {
    for (bench, way) in Bench::each_way() {
        bench.scene("focus");
        bench.unplug("2");
        bench.keeper().screens_changed().unwrap();
        bench.keeper().put_back().unwrap();
        bench.keeper().pick(&bench.file("mine")).unwrap();
        bench.plug("2");
        bench.keeper().screens_changed().unwrap();
        assert_eq!(bench.up(), ["mine", "mine"], "{way}");
        assert!(bench.keeper().has_pick().unwrap(), "{way}");
        assert!(!bench.keeper().owes(), "{way}");
    }
}

/// It never comes back: every put-back ends, the uninstaller's too, and
/// changes nothing that is right.
#[test]
fn a_screen_that_never_comes_back_holds_up_nothing() {
    for (bench, way) in Bench::each_way() {
        bench.scene("focus");
        bench.unplug("2");
        fs::remove_file(bench.file("b")).unwrap();
        bench.keeper().put_back().unwrap();
        let kept = fs::read(bench.data(JOURNAL)).unwrap();
        // Not one change to Windows is allowed from here.
        bench.fake.left.set(0);
        for _ in 0..40 {
            assert_eq!(bench.keeper().put_back().unwrap(), Back::Nothing, "{way}");
            let changed = bench.keeper().screens_changed().unwrap();
            assert_eq!(changed, Back::Nothing, "{way}");
        }
        assert_eq!(fs::read(bench.data(JOURNAL)).unwrap(), kept, "{way}");
        bench.fake.left.set(u32::MAX);
        // Its file is gone, and no Scene asks about that.
        let shown = bench.keeper().scene(&bench.file("game"), false).unwrap();
        assert_eq!(shown, Shown::Yes, "{way}");
        assert_eq!(bench.keeper().put_back().unwrap(), Back::Done, "{way}");
        assert_eq!(bench.up(), ["a"], "{way}");
    }
}

/// A journal a Kaleo before this wrote has none of the new fields.
#[test]
fn an_older_journal_is_read() {
    let bench = Bench::new();
    let before = bench.now();
    bench.scene("focus");
    for name in [JOURNAL, COPY] {
        let mut old: serde_json::Value =
            serde_json::from_slice(&fs::read(bench.data(name)).unwrap()).unwrap();
        for new in ["back", "others", "away"] {
            old.as_object_mut().unwrap().remove(new).unwrap();
        }
        let screens = old["before"].as_object_mut().unwrap();
        screens.remove("detached").unwrap();
        fs::write(bench.data(name), old.to_string()).unwrap();
    }
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Done);
    assert_eq!(bench.now(), before);
}

/// What the evening's screen may have in the end.
struct May {
    /// These, or with none any but a Scene's: Windows had it from the user
    /// and lost it without a word to Kaleo.
    these: BTreeSet<String>,
    /// The same, when a Scene last came up on it: what Kaleo wrote down.
    known: BTreeSet<String>,
    /// The user picked it since.
    picked: bool,
}

/// Evenings by dice: Scenes, Alt+0, quits, crashes after any change, three
/// screens that go and come back, and pictures the user picks. In the end
/// everything is plugged in and Kaleo starts once more.
#[test]
fn no_evening_loses_a_picture() {
    let evenings = std::env::var("KALEO_EVENINGS").map_or(40, |many| many.parse().unwrap());
    for (at, missing) in MISSING.into_iter().enumerate() {
        for names in [false, true] {
            for seed in 0..evenings {
                let dice =
                    (seed * 6 + at as u64 * 2 + u64::from(names)).wrapping_mul(2_654_435_761);
                evening(missing, names, dice);
            }
        }
    }
}

#[expect(clippy::too_many_lines, reason = "one evening, told in order")]
fn evening(missing: Missing, names: bool, seed: u64) {
    let bench = Bench::new();
    fs::write(bench.file("c"), "x").unwrap();
    fs::write(bench.file("night"), "x").unwrap();
    bench.windows("3", "c");
    bench.fake.missing.set(missing);
    bench.fake.names.set(names);
    let mut dice = seed | 1;
    let mut roll = |sides: u64| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        (dice >> 20) % sides
    };
    let mut may: BTreeMap<String, May> = [("1", "a"), ("2", "b"), ("3", "c")]
        .into_iter()
        .map(|(id, file)| {
            let these = BTreeSet::from([bench.path(file)]);
            let (known, picked) = (these.clone(), false);
            let may = May {
                these,
                known,
                picked,
            };
            (id.to_owned(), may)
        })
        .collect();
    let mut told = vec![format!("{missing:?} named {names} seed {seed}:")];
    // Kaleo runs, and a Scene has the wallpaper.
    let (mut runs, mut scene) = (true, false);
    let steps = 4 + roll(12);
    for step in 0..steps {
        let id = (1 + roll(3)).to_string();
        let here = bench.now().has(&id);
        match roll(9) {
            0..=2 if runs => {
                let name = ["focus", "game", "night"][usize::try_from(roll(3)).unwrap()];
                if roll(4) == 0 {
                    let at = u32::try_from(roll(4)).unwrap();
                    bench.fake.left.set(at);
                    runs = false;
                    told.push(format!("{name} ended after {at}"));
                } else {
                    told.push(name.to_owned());
                }
                let there = bench.now();
                for (_, one) in may.iter_mut().filter(|(id, _)| !scene || there.has(id)) {
                    one.known.clone_from(&one.these);
                }
                let _ = bench.keeper().scene(&bench.file(name), true);
            }
            3 if runs => {
                let at = if roll(3) == 0 { roll(4) } else { 99 };
                bench.fake.left.set(u32::try_from(at).unwrap());
                let _ = bench.keeper().put_back();
                runs = at == 99;
                told.push(format!("Alt+0 ended after {at}"));
            }
            4 => {
                told.push("starts again".into());
                bench.fake.left.set(u32::MAX);
                bench.keeper().put_back().unwrap();
                runs = true;
            }
            5 if here => {
                // Ended in the middle of a change, Kaleo knows of no pick
                // until the watchdog was there.
                if bench.fake.left.get() < 90 {
                    bench.fake.left.set(u32::MAX);
                    bench.keeper().put_back().unwrap();
                }
                let name = format!("own{step}");
                fs::write(bench.file(&name), "x").unwrap();
                bench.windows(&id, &name);
                told.push(format!("{name} on {id}"));
                let one = may.get_mut(&id).unwrap();
                // Kaleo may have seen the pick before this one.
                if !one.known.is_empty() {
                    one.known.append(&mut one.these);
                }
                one.these = BTreeSet::from([bench.path(&name)]);
                one.picked = true;
                // With Kaleo closed, Windows' copy of it on a screen that
                // comes back looks like a pick for both: it stays.
                if !runs && missing == Missing::Copies {
                    let there = bench.now();
                    for (_, one) in may.iter_mut().filter(|(id, _)| !there.has(id)) {
                        if !one.these.is_empty() {
                            one.these.insert(bench.path(&name));
                        }
                    }
                }
            }
            6 | 7 if here && bench.now().screens.len() > 1 => {
                told.push(format!("{id} goes"));
                let owed = bench.keeper().owes();
                bench.unplug(&id);
                let one = may.get_mut(&id).unwrap();
                if missing != Missing::Keeps {
                    if !owed || !scene {
                        // Windows' own doing, with nothing of Kaleo's up.
                        one.these.clear();
                    } else if one.picked && !(names && runs) {
                        // Windows forgets it, and nobody has told Kaleo.
                        if one.known.is_empty() {
                            one.these.clear();
                        }
                        one.these.extend(one.known.clone());
                    }
                }
                if runs {
                    bench.keeper().screens_changed().unwrap();
                }
            }
            6..=8 if !here => {
                told.push(format!("{id} is back"));
                bench.plug(&id);
                if runs {
                    bench.keeper().screens_changed().unwrap();
                }
            }
            _ => {}
        }
        let journal = bench.keeper().journal().unwrap();
        let on = journal.is_some_and(|journal| !journal.waits());
        if scene && !on {
            // It went: the screens that are there have their own by now.
            for screen in bench.now().screens {
                let these = &may[&screen.id].these;
                let own = these.is_empty() || these.contains(&screen.file);
                assert!(own, "{}\n{screen:?} so soon", told.join("; "));
            }
        }
        scene = on;
        if bench.fake.left.get() < 100 && runs {
            bench.fake.left.set(u32::MAX);
        }
    }
    bench.fake.left.set(u32::MAX);
    bench.keeper().put_back().unwrap();
    for id in ["1", "2", "3"] {
        if !bench.now().has(id) {
            told.push(format!("{id} is back"));
            bench.plug(id);
            bench.keeper().screens_changed().unwrap();
        }
    }
    bench.keeper().put_back().unwrap();
    let told = told.join("; ");
    assert!(!bench.keeper().owes(), "{told}");
    for screen in bench.now().screens {
        let one = &may[&screen.id];
        let name = Path::new(&screen.file).file_name().unwrap();
        // It went before the first Scene and Windows never named it, so
        // Kaleo can't know of it. (By Windows' own documents it does.)
        let unheard = one.these.is_empty() && missing == Missing::Follows && !names;
        assert!(
            unheard
                || !["focus", "game", "night"]
                    .iter()
                    .any(|scene| name == *scene),
            "{told}\n{} kept a Scene's",
            screen.id
        );
        assert!(
            one.these.is_empty() || one.these.contains(&screen.file),
            "{told}\n{} has {name:?}, not one of {:?}",
            screen.id,
            one.these
        );
    }
}
