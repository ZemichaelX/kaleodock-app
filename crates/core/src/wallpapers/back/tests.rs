use std::cell::{Cell, RefCell};
use std::fs;

use tempfile::TempDir;

use super::*;

const SPAN: i32 = 5;

/// A made-up Windows.
struct Fake {
    now: RefCell<Background>,
    /// It ends the process after this many changes, as a crash does.
    left: Cell<u32>,
}

impl Fake {
    fn change(&self, change: impl FnOnce(&mut Background)) -> io::Result<()> {
        let Some(left) = self.left.get().checked_sub(1) else {
            return Err(io::Error::other("ended"));
        };
        self.left.set(left);
        change(&mut self.now.borrow_mut());
        Ok(())
    }
}

impl Walls for &Fake {
    fn read(&self) -> io::Result<Background> {
        Ok(self.now.borrow().clone())
    }
    fn show(&self, screen: Option<&str>, file: &str) -> io::Result<()> {
        self.change(|now| {
            (now.slides, now.spotlight) = (None, false);
            for one in &mut now.screens {
                if screen.is_none_or(|id| id == one.id) {
                    file.clone_into(&mut one.file);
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
                    position: SPAN,
                    colour: 0x00_33_22_11,
                    slides: None,
                    spotlight: false,
                }),
                left: Cell::new(u32::MAX),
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
    let slides = Slides {
        items: vec![bench.dir.path().to_str().unwrap().into()],
        shuffle: true,
        every_ms: 600_000,
    };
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

#[test]
fn a_journal_that_cannot_be_read_changes_nothing() {
    let bench = Bench::new();
    bench.scene("focus");
    fs::write(bench.dir.path().join("data").join(JOURNAL), "{").unwrap();
    assert_eq!(bench.keeper().put_back().unwrap(), Back::Lost);
    assert_eq!(bench.up(), ["focus", "focus"]);
    assert!(!bench.keeper().owes());
}
