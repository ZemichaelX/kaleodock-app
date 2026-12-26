//! Picks, and the wallpapers that are on their way: one that isn't on the
//! PC becomes the Scene's when it has landed, and until then the Scene
//! keeps what it had.

use std::collections::{BTreeMap, HashMap, VecDeque};

use super::fetch::Failure;
use super::library::Library;
use super::{Pick, Scene, WallpaperSettings};

/// The user's pick for the desktop that Windows hasn't been given yet. It is
/// taken before Windows is asked, which can take a second: one picked
/// meanwhile is due again, so the last one stays (KD-444).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Due(bool);

impl Due {
    /// The user picked.
    pub fn picked(&mut self) {
        self.0 = true;
    }

    /// Whether one is due, which is Windows' now.
    #[must_use]
    pub fn take(&mut self) -> bool {
        std::mem::take(&mut self.0)
    }

    #[must_use]
    pub const fn is_due(self) -> bool {
        self.0
    }
}

/// How a wallpaper that isn't on the PC is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coming {
    /// The bytes so far.
    Bytes(u64),
    /// Its last try, until it is picked again.
    Failed(Failure),
}

#[derive(Debug, Default)]
pub struct Picks {
    pub settings: WallpaperSettings,
    coming: HashMap<String, Coming>,
    /// To download, the next one first. One at a time.
    queue: VecDeque<String>,
    /// Which Scene waits for which.
    waiting: BTreeMap<Scene, String>,
}

impl Picks {
    #[must_use]
    pub fn new(settings: WallpaperSettings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// The user picked for `scene`; `here` says whether a wallpaper is on
    /// the PC. What isn't there is queued ([`Self::next_id`]).
    pub fn pick(
        &mut self,
        library: &Library,
        scene: Scene,
        pick: Pick,
        here: impl FnOnce(&str) -> bool,
    ) {
        // The newest pick counts, whatever was on its way for the Scene.
        self.waiting.remove(&scene);
        match pick {
            Pick::Library(id) if library.find(&id).is_none() => {}
            Pick::Library(id) if !here(&id) => {
                if !matches!(self.coming.get(&id), Some(Coming::Bytes(_))) {
                    self.coming.insert(id.clone(), Coming::Bytes(0));
                    self.queue.push_back(id.clone());
                }
                self.waiting.insert(scene, id);
            }
            pick => self.settings.pick(library, scene, pick),
        }
    }

    /// `scene` is on, and its pick may be gone from the PC: an uninstall
    /// takes the downloads and keeps the settings, and a damaged one is
    /// deleted. It is queued once more. Whether it was: not if it is here or
    /// already on its way, nor if the Scene waits for a newer pick, nor if it
    /// failed since the app started. A failed one is the user's to try again.
    pub fn again(
        &mut self,
        library: &Library,
        scene: Scene,
        here: impl FnOnce(&str) -> bool,
    ) -> bool {
        let Some(Pick::Library(id)) = self.settings.picks.get(&scene).cloned() else {
            return false;
        };
        let tried = matches!(self.coming.get(&id), Some(Coming::Failed(_)));
        if tried || self.waiting.contains_key(&scene) || library.find(&id).is_none() || here(&id) {
            return false;
        }
        self.pick(library, scene, Pick::Library(id), |_| false);
        true
    }

    /// The next one to download. One no Scene waits for any more is let go.
    pub fn next_id(&mut self) -> Option<String> {
        while let Some(id) = self.queue.pop_front() {
            if self.waiting.values().any(|waits| *waits == id) {
                return Some(id);
            }
            self.coming.remove(&id);
        }
        None
    }

    pub fn progress(&mut self, id: &str, bytes: u64) {
        self.coming.insert(id.to_owned(), Coming::Bytes(bytes));
    }

    /// A download ended. The Scenes that wait for it show it now; after a
    /// failure they keep what they had.
    pub fn ended(&mut self, library: &Library, id: &str, how: Result<(), Failure>) {
        let mut scenes = Vec::new();
        self.waiting.retain(|scene, waits| {
            let its = waits == id;
            if its {
                scenes.push(*scene);
            }
            !its
        });
        match how {
            Ok(()) => {
                self.coming.remove(id);
                for scene in scenes {
                    self.settings
                        .pick(library, scene, Pick::Library(id.to_owned()));
                }
            }
            Err(why) => {
                self.coming.insert(id.to_owned(), Coming::Failed(why));
            }
        }
    }

    #[must_use]
    pub fn coming(&self, id: &str) -> Option<Coming> {
        self.coming.get(id).copied()
    }

    /// What `scene` waits for.
    #[must_use]
    pub fn waits_for(&self, scene: Scene) -> Option<&str> {
        self.waiting.get(&scene).map(String::as_str)
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;
    use crate::wallpapers::Shown;
    use crate::wallpapers::library::test;

    const A: &str = "focus/test-2";
    const B: &str = "night/test-2";

    fn pick(picks: &mut Picks, library: &Library, scene: Scene, id: &str, here: bool) {
        picks.pick(library, scene, Pick::Library(id.into()), |_| here);
    }

    fn shown(picks: &Picks, library: &Library, scene: Scene) -> String {
        match picks.settings.shown(library, scene) {
            Some(Shown::Library(one)) => one.id.clone(),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn a_pick_that_comes_while_windows_is_busy_is_still_due() {
        let mut due = Due::default();
        assert!(!due.take());
        due.picked();
        // Windows is given the first; the user has picked the second.
        assert!(due.take());
        due.picked();
        assert!(due.is_due());
        assert!(due.take());
        assert!(!due.take());
    }

    #[test]
    fn one_on_the_pc_is_up_at_once() {
        let (mut picks, library) = (Picks::default(), test::library());
        pick(&mut picks, &library, Scene::Focus, A, true);
        assert_eq!(shown(&picks, &library, Scene::Focus), A);
        assert_eq!(picks.next_id(), None);
    }

    #[test]
    fn one_that_is_not_is_up_when_it_lands() {
        let (mut picks, library) = (Picks::default(), test::library());
        let own = shown(&picks, &library, Scene::Focus);
        pick(&mut picks, &library, Scene::Focus, A, false);
        pick(&mut picks, &library, Scene::Code, A, false);
        assert_eq!(shown(&picks, &library, Scene::Focus), own);
        assert_eq!(picks.waits_for(Scene::Focus), Some(A));
        assert_eq!(picks.next_id().as_deref(), Some(A));
        assert_eq!(picks.next_id(), None, "asked for once");
        picks.progress(A, 7);
        assert_eq!(picks.coming(A), Some(Coming::Bytes(7)));
        picks.ended(&library, A, Ok(()));
        assert_eq!(shown(&picks, &library, Scene::Focus), A);
        assert_eq!(shown(&picks, &library, Scene::Code), A);
        assert_eq!(picks.coming(A), None);
        assert_eq!(picks.waits_for(Scene::Focus), None);
    }

    #[test]
    fn a_failure_keeps_what_was_there_and_can_be_tried_again() {
        let (mut picks, library) = (Picks::default(), test::library());
        let own = shown(&picks, &library, Scene::Focus);
        pick(&mut picks, &library, Scene::Focus, A, false);
        picks.next_id();
        picks.ended(&library, A, Err(Failure::Offline));
        assert_eq!(shown(&picks, &library, Scene::Focus), own);
        assert_eq!(picks.coming(A), Some(Coming::Failed(Failure::Offline)));
        assert_eq!(picks.next_id(), None, "not by itself");
        pick(&mut picks, &library, Scene::Focus, A, false);
        assert_eq!(picks.coming(A), Some(Coming::Bytes(0)));
        assert_eq!(picks.next_id().as_deref(), Some(A));
    }

    #[test]
    fn a_pick_that_is_gone_from_the_pc_comes_again() {
        let library = test::library();
        let mut kept = WallpaperSettings::default();
        kept.pick(&library, Scene::Focus, Pick::Library(A.into()));
        let mut picks = Picks::new(kept.clone());
        assert!(!picks.again(&library, Scene::Focus, |_| true), "it is here");
        assert!(!picks.again(&library, Scene::Game, |_| false), "no pick");
        assert!(picks.again(&library, Scene::Focus, |_| false));
        assert_eq!(picks.settings, kept, "still the pick meanwhile");
        assert!(
            !picks.again(&library, Scene::Focus, |_| false),
            "on its way"
        );
        assert_eq!(picks.next_id().as_deref(), Some(A));
        assert_eq!(picks.next_id(), None);
        // With no connection: once more at the next start, not at every Scene.
        picks.ended(&library, A, Err(Failure::Offline));
        assert_eq!(picks.settings, kept, "a failure keeps the pick");
        assert!(!picks.again(&library, Scene::Focus, |_| false), "tried");
        let mut picks = Picks::new(kept.clone());
        assert!(picks.again(&library, Scene::Focus, |_| false));
        assert_eq!(picks.next_id().as_deref(), Some(A));
        picks.ended(&library, A, Ok(()));
        assert_eq!(shown(&picks, &library, Scene::Focus), A);
        // A newer pick on its way is the one that counts.
        pick(&mut picks, &library, Scene::Focus, B, false);
        assert!(!picks.again(&library, Scene::Focus, |_| false));
        assert_eq!(picks.waits_for(Scene::Focus), Some(B));
    }

    #[test]
    fn a_newer_pick_wins_over_one_on_its_way() {
        let (mut picks, library) = (Picks::default(), test::library());
        let game = library.own(Scene::Game).unwrap().id.clone();
        pick(&mut picks, &library, Scene::Focus, A, false);
        assert_eq!(picks.next_id().as_deref(), Some(A));
        pick(&mut picks, &library, Scene::Focus, &game, true);
        picks.ended(&library, A, Ok(()));
        assert_eq!(shown(&picks, &library, Scene::Focus), game);
        // One still in the queue isn't downloaded for nobody.
        pick(&mut picks, &library, Scene::Focus, B, false);
        picks.pick(&library, Scene::Focus, Pick::Folder, |_| true);
        assert_eq!(picks.next_id(), None);
        assert_eq!(picks.coming(B), None);
    }

    #[test]
    fn what_is_not_in_the_library_is_not_picked() {
        let (mut picks, library) = (Picks::default(), test::library());
        pick(&mut picks, &library, Scene::Focus, "../else", false);
        assert_eq!(picks.next_id(), None);
        assert!(picks.settings.picks.is_empty());
    }
}
