//! Everything about the wallpapers on this PC, in one place: the library,
//! the picks, what is downloaded and the user's folder. The app asks it
//! what a Scene shows ([`Desk::up`]) and tells it what happened.

use std::io;
use std::path::{Path, PathBuf};

use taskbar_guard::atomic;

use super::copies::{self, Copies, Size};
use super::fetch::{self, Failure, Web};
use super::folder::{Every, Pictures, Turn, Turning};
use super::library::{File, Library, Shape, Wallpaper};
use super::picks::Picks;
use super::{Pick, Scene, Shown, WallpaperSettings};

/// The folder's turn, in the downloads' folder.
const TURN: &str = "turn.json";
/// The copies in the size of the screens, in a folder of their own there.
const COPIES: &str = "sized";

/// How soon a folder that is gone is looked for again: after a minute, then
/// twice as long each time, up to [`LONGEST_MS`]. A NAS is often there a
/// minute after sign-in, and one left at home costs next to nothing.
const SOON_MS: u64 = 60_000;
const LONGEST_MS: u64 = 8 * SOON_MS;

/// The user's folder, as it was when it was last read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Contents {
    /// Not read yet.
    #[default]
    Unread,
    Pictures(Pictures),
    /// Not there: taken away, or on a drive that isn't connected.
    Gone,
}

#[derive(Debug)]
pub struct Desk {
    pub library: Library,
    pub picks: Picks,
    /// What the installer brought.
    installed: PathBuf,
    /// What was downloaded, and the folder's turn.
    downloaded: PathBuf,
    contents: Contents,
    /// How many looks in a row found the folder gone.
    missed: u32,
    turn: Turn,
    /// The main screen's, as it is now: it changes with the screens.
    pub shape: Shape,
    /// The sizes of all the screens, as they are now.
    pub screens: Vec<Size>,
    pub copies: Copies,
}

impl Desk {
    /// Opens it. What a download that never ended left is deleted.
    #[must_use]
    pub fn open(
        library: Library,
        settings: WallpaperSettings,
        installed: PathBuf,
        downloaded: PathBuf,
    ) -> Self {
        fetch::tidy(&downloaded);
        let turn = std::fs::read(downloaded.join(TURN))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        Self {
            library,
            picks: Picks::new(settings),
            installed,
            copies: Copies::open(downloaded.join(COPIES)),
            downloaded,
            contents: Contents::Unread,
            missed: 0,
            turn,
            shape: Shape::default(),
            screens: Vec::new(),
        }
    }

    #[must_use]
    pub fn settings(&self) -> &WallpaperSettings {
        &self.picks.settings
    }

    /// The wallpaper's file, if it is on this PC.
    #[must_use]
    pub fn file(&self, one: &Wallpaper) -> Option<PathBuf> {
        one.on_disk(&self.installed, &self.downloaded, self.shape)
    }

    /// The small picture that stands for a wallpaper in the list. The
    /// installer brings one of each, so the list is there without a
    /// download.
    #[must_use]
    pub fn small(&self, id: &str) -> Option<PathBuf> {
        let one = self.library.find(id)?;
        Some(self.installed.join("small").join(one.small()))
    }

    /// The picture that `scene` shows now. A folder that is gone or empty,
    /// or a file deleted from the PC, gives way to the Scene's own. For the
    /// desktop there is none then: what is up stays.
    #[must_use]
    pub fn up(&self, scene: Scene) -> Option<PathBuf> {
        let shown = match self.settings().shown(&self.library, scene)? {
            Shown::Library(one) => self.file(one),
            Shown::Folder(_) => self.folder_picture(),
        };
        if scene == Scene::Desktop {
            return shown;
        }
        shown.or_else(|| self.file(self.library.own(scene)?))
    }

    /// What Windows gets for `scene`: [`Self::up`], and of a library
    /// wallpaper its copy in the size of the screens once there is one.
    #[must_use]
    pub fn for_windows(&self, scene: Scene) -> Option<PathBuf> {
        let up = self.up(scene)?;
        let sized = |one: &Wallpaper| {
            let (file, path) = self.found(one)?;
            (path == up).then(|| self.copies.of(file, &path, &self.screens))?
        };
        let sized = self.library.all().iter().find_map(sized);
        Some(sized.unwrap_or(up))
    }

    fn found(&self, one: &Wallpaper) -> Option<(&File, PathBuf)> {
        // The list is borrowed from `one`, which is the library's own.
        let one = self.library.find(&one.id)?;
        one.found(&self.installed, &self.downloaded, self.shape)
    }

    /// The next copy to be made: of what the Scenes show first, then of
    /// everything else on this PC, so a pick in Settings has one too.
    #[must_use]
    pub fn next_copy(&self) -> Option<copies::Job> {
        let shown = |scene| match self.settings().shown(&self.library, scene) {
            Some(Shown::Library(one)) => Some(one),
            _ => self.library.own(scene),
        };
        let first = Scene::ALL.into_iter().filter_map(shown);
        first.chain(self.library.all()).find_map(|one| {
            let (file, path) = self.found(one)?;
            self.copies.job(file, &path, &self.screens)
        })
    }

    /// The copy to be made of one wallpaper, if it is on this PC without.
    #[must_use]
    pub fn copy_of(&self, id: &str) -> Option<copies::Job> {
        let (file, path) = self.found(self.library.find(id)?)?;
        self.copies.job(file, &path, &self.screens)
    }

    /// The downloads that [`Self::up`] may answer with for `scene`: each is
    /// checked before one is set, away from the desk, as that reads them
    /// whole. Not again one that is still as it was when it was found right.
    /// Never a file of the user's, nor one the installer brought.
    #[must_use]
    pub fn downloads(&self, scene: Scene) -> Vec<Download> {
        let picked = match self.settings().shown(&self.library, scene) {
            Some(Shown::Library(one)) => Some(one),
            _ => None,
        };
        let own = self.library.own(scene).filter(|own| {
            scene != Scene::Desktop && picked.is_none_or(|picked| picked.id != own.id)
        });
        picked
            .into_iter()
            .chain(own)
            .flat_map(|one| [Shape::Wide, Shape::Ultrawide].map(|shape| one.file(shape)))
            .map(|file| Download {
                file: file.clone(),
                path: self.downloaded.join(&file.file),
            })
            .filter(|download| download.path.is_file())
            .filter(|download| !self.copies.is_right(&download.file, &download.path))
            .collect()
    }

    /// A download came and was read in full on its way.
    pub fn landed(&mut self, job: &Job) {
        self.copies
            .was_right(&job.file, &job.dir.join(&job.file.file));
    }

    /// A download was read in full, and is what the list says.
    pub fn was_right(&mut self, one: &Download) {
        self.copies.was_right(&one.file, &one.path);
    }

    /// The picture that is up in the user's folder.
    #[must_use]
    pub fn folder_picture(&self) -> Option<PathBuf> {
        let Contents::Pictures(pictures) = &self.contents else {
            return None;
        };
        let up = self.turn.picture.as_ref()?;
        pictures
            .names
            .contains(up)
            .then(|| {
                Path::new(self.settings().folder.as_deref()?)
                    .join(up)
                    .into()
            })
            .flatten()
    }

    #[must_use]
    pub const fn contents(&self) -> &Contents {
        &self.contents
    }

    /// Picks for one Scene. What isn't on the PC is queued.
    pub fn pick(&mut self, scene: Scene, pick: Pick) {
        let Self {
            library,
            picks,
            installed,
            downloaded,
            shape,
            ..
        } = self;
        picks.pick(library, scene, pick, |id| {
            on_pc(library, id, installed, downloaded, *shape)
        });
    }

    /// `scene` is on: its pick is queued if it is no longer on the PC, or is
    /// there only in the shape of another screen ([`Picks::again`]). Whether
    /// there is something to download now.
    pub fn again(&mut self, scene: Scene) -> bool {
        let Self {
            library,
            picks,
            installed,
            downloaded,
            shape,
            ..
        } = self;
        picks.again(library, scene, |id| {
            library
                .find(id)
                .is_some_and(|one| one.cut(installed, downloaded, *shape).is_some())
        })
    }

    /// The user chose a folder: `scene` shows it from now on. Another
    /// folder starts at its beginning, once it is read.
    pub fn choose_folder(&mut self, scene: Scene, path: String) {
        if self.settings().folder.as_ref() != Some(&path) {
            self.picks.settings.folder = Some(path);
            self.contents = Contents::Unread;
            self.missed = 0;
            self.turn = Turn::default();
        }
        self.pick(scene, Pick::Folder);
    }

    /// How often it turns; the picture that is up gets the whole of it.
    pub fn set_every(&mut self, every: Every, now_ms: u64) {
        self.picks.settings.every = every;
        self.turn.since_ms = now_ms;
        self.save_turn();
    }

    /// The folder was read. Its next picture comes up if it is time.
    /// `path` is the one that was read: the user may have chosen another
    /// since. One that can't be read keeps its place for when it is back.
    /// Whether that says anything new: not if it is gone as before.
    pub fn read(&mut self, path: &str, found: io::Result<Pictures>, now_ms: u64) -> bool {
        if self.settings().folder.as_deref() != Some(path) {
            return false;
        }
        let Ok(pictures) = found else {
            self.missed = self.missed.saturating_add(1);
            return std::mem::replace(&mut self.contents, Contents::Gone) != Contents::Gone;
        };
        self.missed = 0;
        let how = Turning {
            every: self.settings().every,
            shuffle: self.settings().shuffle,
        };
        if self.turn.go(&pictures.names, how, now_ms) {
            self.save_turn();
        }
        self.contents = Contents::Pictures(pictures);
        true
    }

    /// When the folder has to be read again for its next picture, from now;
    /// none while no Scene uses it or it doesn't turn. One with a single
    /// picture is looked at once each time round, and one that is gone within
    /// minutes, whether it turns or not.
    #[must_use]
    pub fn left_ms(&self, now_ms: u64) -> Option<u64> {
        let settings = self.settings();
        let used = settings.folder.is_some() && settings.picks.values().any(|p| *p == Pick::Folder);
        if !used {
            return None;
        }
        match self.contents {
            Contents::Gone => {
                let twice = 1_u64.checked_shl(self.missed.saturating_sub(1));
                Some(twice.map_or(LONGEST_MS, |twice| {
                    SOON_MS.saturating_mul(twice).min(LONGEST_MS)
                }))
            }
            _ => self.turn.left_ms(settings.every, now_ms),
        }
    }

    fn save_turn(&self) {
        // Lost only for a restart: the folder then starts over.
        if let Ok(text) = serde_json::to_vec(&self.turn) {
            let _ = std::fs::create_dir_all(&self.downloaded)
                .and_then(|()| atomic::write(&self.downloaded.join(TURN), &text));
        }
    }

    /// The next wallpaper to download.
    pub fn next_job(&mut self) -> Option<Job> {
        let id = self.picks.next_id()?;
        let file = self.library.find(&id)?.file(self.shape).clone();
        Some(Job {
            id,
            file,
            dir: self.downloaded.clone(),
        })
    }

    /// A download ended.
    pub fn ended(&mut self, id: &str, how: Result<(), Failure>) {
        self.picks.ended(&self.library, id, how);
    }
}

fn on_pc(library: &Library, id: &str, installed: &Path, downloaded: &Path, shape: Shape) -> bool {
    library
        .find(id)
        .is_some_and(|one| one.on_disk(installed, downloaded, shape).is_some())
}

/// A file in the downloads' folder under a name from the list.
#[derive(Debug)]
pub struct Download {
    pub file: File,
    path: PathBuf,
}

impl Download {
    /// Whether it still is what the list says. One that isn't is deleted,
    /// so the page has it as not downloaded.
    ///
    /// # Errors
    /// It can't be read, or not deleted. Nothing may set it then.
    pub fn check(&self) -> io::Result<bool> {
        let right = fetch::right(&self.file, &self.path)?;
        if !right {
            std::fs::remove_file(&self.path)?;
        }
        Ok(right)
    }
}

/// One download, away from the desk so nothing waits for it.
#[derive(Debug)]
pub struct Job {
    /// The wallpaper's.
    pub id: String,
    pub file: File,
    dir: PathBuf,
}

impl Job {
    /// # Errors
    /// [`Failure`]; nothing is left behind then.
    pub fn run(&self, web: &mut dyn Web, progress: &mut dyn FnMut(u64)) -> Result<(), Failure> {
        fetch::fetch(web, &self.file, &self.dir, progress).map(|_| ())
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::super::fetch::{Answer, Unreached};
    use super::super::folder;
    use super::super::library::test;
    use super::*;

    const HOUR: u64 = 60 * 60_000;
    const AWAY: &str = "focus/test-2";

    struct Bench {
        dir: TempDir,
        desk: Desk,
    }

    fn open(dir: &TempDir, settings: WallpaperSettings) -> Desk {
        Desk::open(
            test::library(),
            settings,
            test::installed(),
            dir.path().join("wallpapers"),
        )
    }

    impl Bench {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            fs::create_dir(dir.path().join("mine")).unwrap();
            for name in ["a.jpg", "b.jpg", "c.jpg"] {
                fs::write(dir.path().join("mine").join(name), "x").unwrap();
            }
            let desk = open(&dir, WallpaperSettings::default());
            Self { dir, desk }
        }

        fn mine(&self) -> String {
            self.dir.path().join("mine").to_str().unwrap().to_owned()
        }

        /// What the app does when it is time to look.
        fn read(&mut self, now_ms: u64) {
            let path = self.desk.settings().folder.clone().unwrap();
            let found = folder::pictures(Path::new(&path));
            self.desk.read(&path, found, now_ms);
        }

        fn up(&self, scene: Scene) -> String {
            let path = self.desk.up(scene).unwrap();
            path.file_name().unwrap().to_str().unwrap().to_owned()
        }
    }

    /// Every picture is 5120 pixels wide.
    struct Codecs;

    impl copies::Shrink for Codecs {
        fn size(&mut self, _: &Path) -> io::Result<Size> {
            Ok((5120, 2880))
        }
        fn shrink(&mut self, from: &Path, to: &Path, _: Size) -> io::Result<()> {
            fs::copy(from, to).map(|_| ())
        }
    }

    /// Windows gets the file until its copy is there, then the copy; the
    /// Scenes' come first. A picture of the user's folder stays itself.
    #[test]
    fn each_wallpaper_on_this_pc_gets_a_copy_in_the_size_of_the_screens() {
        let mut bench = Bench::new();
        let desk = &mut bench.desk;
        assert_eq!(desk.for_windows(Scene::Focus), desk.up(Scene::Focus));
        assert_eq!(desk.for_windows(Scene::Desktop), None);
        // No screen known: the files are read in full, and no copy made.
        desk.screens = vec![(1920, 1080)];
        let mut made = 0;
        while let Some(job) = desk.next_copy() {
            desk.copies.ended(job.run(&mut Codecs)).unwrap();
            made += 1;
        }
        let on_pc = desk.library.all().iter();
        assert_eq!(made, on_pc.filter(|one| desk.file(one).is_some()).count());
        for scene in Scene::SCENES {
            let (file, copy) = (desk.up(scene).unwrap(), desk.for_windows(scene).unwrap());
            assert_ne!(copy, file);
            assert!(copy.is_file());
            assert!(desk.library.own(scene).unwrap().is_named(&copy));
        }
        // Another main screen: the files again, until there are new copies.
        desk.screens = vec![(3840, 2160)];
        assert_eq!(desk.for_windows(Scene::Focus), desk.up(Scene::Focus));

        let mine = bench.mine();
        bench.desk.choose_folder(Scene::Focus, mine);
        bench.read(0);
        bench.desk.screens = vec![(1920, 1080)];
        assert!(bench.up(Scene::Focus).starts_with('a'));
        assert_eq!(
            bench.desk.for_windows(Scene::Focus),
            bench.desk.up(Scene::Focus)
        );
        assert!(bench.desk.next_copy().is_none());
    }

    /// Hands out `0`, in place of the internet.
    struct Hands(Vec<u8>);

    impl Web for Hands {
        fn get(
            &mut self,
            _: &str,
            take: &mut dyn FnMut(&[u8]) -> bool,
        ) -> Result<Answer, Unreached> {
            take(&self.0);
            Ok(Answer {
                status: 200,
                location: None,
            })
        }
    }

    #[test]
    fn every_scene_has_a_picture_from_the_start() {
        let bench = Bench::new();
        assert_eq!(bench.desk.up(Scene::Desktop), None);
        for scene in Scene::SCENES {
            let own = bench.desk.library.own(scene).unwrap();
            assert_eq!(bench.up(scene), own.file(Shape::Wide).file);
        }
    }

    /// The set "Windows classics" was in test builds only. Whoever saved one
    /// of it gets the desktop's or the Scene's own, and nothing downloads.
    #[test]
    fn a_saved_wallpaper_that_left_the_library_gives_way_without_a_download() {
        let dir = tempfile::tempdir().unwrap();
        let saved: WallpaperSettings = serde_json::from_str(
            r#"{"picks":{"desktop":{"library":"classics/01"},"focus":{"library":"classics/02"},
                "night":{"library":"classics/03"}},"folder":null,"every":"day","shuffle":false}"#,
        )
        .unwrap();
        let mut desk = open(&dir, saved);
        for scene in [Scene::Desktop, Scene::Focus, Scene::Night] {
            let own = desk.library.own(scene).unwrap();
            assert_eq!(desk.up(scene), desk.file(own), "{scene:?}");
            assert!(desk.up(scene).unwrap().is_file(), "{scene:?}");
            assert_eq!(desk.picks.waits_for(scene), None);
            assert!(desk.downloads(scene).is_empty());
        }
        assert!(desk.next_job().is_none());
        // Picked again all the same, by an old page say: nothing happens.
        desk.pick(Scene::Focus, Pick::Library("classics/02".into()));
        assert!(desk.next_job().is_none());
    }

    #[test]
    fn each_wallpaper_has_a_small_picture() {
        let bench = Bench::new();
        for one in bench.desk.library.all() {
            assert!(bench.desk.small(&one.id).unwrap().is_file(), "{}", one.id);
        }
        assert_eq!(bench.desk.small("../small/focus-test-2"), None);
    }

    /// A wrong file never reaches the Scene.
    #[test]
    fn a_wrong_download_leaves_the_scene_as_it_was() {
        let mut bench = Bench::new();
        let own = bench.up(Scene::Focus);
        bench.desk.pick(Scene::Focus, Pick::Library(AWAY.into()));
        let job = bench.desk.next_job().unwrap();
        let bytes = usize::try_from(job.file.bytes).unwrap();
        let how = job.run(&mut Hands(vec![0; bytes]), &mut |_| ());
        assert_eq!(how, Err(Failure::Wrong));
        bench.desk.ended(AWAY, how);
        assert_eq!(bench.up(Scene::Focus), own);
        let one = bench.desk.library.find(AWAY).unwrap();
        assert!(bench.desk.file(one).is_none());
    }

    /// A bench whose list has `picture` as [`AWAY`] in both shapes, the
    /// ultrawide one downloaded and shown by Focus. Also that file's path.
    fn downloaded(picture: &[u8]) -> (Bench, PathBuf) {
        let mut bench = Bench::new();
        bench.desk.shape = Shape::Ultrawide;
        let mut list: serde_json::Value = serde_json::from_str(test::LIST).unwrap();
        let mut name = String::new();
        for one in list["wallpapers"].as_array_mut().unwrap() {
            if one["id"] == AWAY {
                for shape in ["16:9", "21:9"] {
                    let jpg = &mut one["variants"][shape]["jpg"];
                    jpg["bytes"] = picture.len().into();
                    jpg["sha256"] = fetch::hash(picture).into();
                    name = jpg["file"].as_str().unwrap().into();
                }
            }
        }
        bench.desk.library = Library::parse(&list.to_string()).unwrap();
        bench.desk.pick(Scene::Focus, Pick::Library(AWAY.into()));
        let how = bench
            .desk
            .next_job()
            .unwrap()
            .run(&mut Hands(picture.to_vec()), &mut |_| ());
        assert_eq!(how, Ok(()));
        bench.desk.ended(AWAY, how);
        assert_eq!(bench.up(Scene::Focus), name);
        let path = bench.dir.path().join("wallpapers").join(name);
        (bench, path)
    }

    /// Another main screen (KD-222): the pick is downloaded in its shape when
    /// its Scene is on, and the one that is here shows until then. Both are
    /// here after that, so going back and forth downloads nothing.
    #[test]
    fn another_main_screen_gets_its_own_cut() {
        let picture = [7; 100];
        let (mut bench, _) = downloaded(&picture);
        let ultrawide = bench.up(Scene::Focus);
        assert!(!bench.desk.again(Scene::Focus), "it is here");

        bench.desk.shape = Shape::Wide;
        assert_eq!(bench.up(Scene::Focus), ultrawide, "better than none");
        assert!(!bench.desk.again(Scene::Game), "its own isn't downloaded");
        assert!(bench.desk.again(Scene::Focus));
        let job = bench.desk.next_job().unwrap();
        let wide = job.file.file.clone();
        assert_ne!(wide, ultrawide);
        assert_eq!(bench.up(Scene::Focus), ultrawide, "until it lands");
        let how = job.run(&mut Hands(picture.to_vec()), &mut |_| ());
        assert_eq!(how, Ok(()));
        bench.desk.ended(AWAY, how);

        for (shape, name) in [
            (Shape::Wide, &wide),
            (Shape::Ultrawide, &ultrawide),
            (Shape::Wide, &wide),
        ] {
            bench.desk.shape = shape;
            assert_eq!(bench.up(Scene::Focus), *name);
            assert!(!bench.desk.again(Scene::Focus));
        }
        let one = bench.desk.library.find(AWAY).unwrap();
        for name in [&wide, &ultrawide] {
            assert!(one.is_named(Path::new(name)));
        }
        assert!(!one.is_named(Path::new("mine.jpg")));
    }

    /// Without a connection the other shape stays up, and it isn't tried at
    /// every Scene.
    #[test]
    fn another_shape_that_does_not_come_leaves_the_one_that_is_here() {
        let (mut bench, _) = downloaded(&[7; 100]);
        let ultrawide = bench.up(Scene::Focus);
        bench.desk.shape = Shape::Wide;
        assert!(bench.desk.again(Scene::Focus));
        assert_eq!(bench.desk.next_job().unwrap().id, AWAY);
        bench.desk.ended(AWAY, Err(Failure::Offline));
        assert_eq!(bench.up(Scene::Focus), ultrawide);
        assert!(!bench.desk.again(Scene::Focus));
        assert!(bench.desk.next_job().is_none());
    }

    /// Read in full once: as it comes, or before it is first set. Not at
    /// each change (KD-444), but again once it was changed.
    #[test]
    fn a_download_is_read_in_full_once() {
        let (mut bench, path) = downloaded(&[7; 100]);
        assert_eq!(bench.desk.downloads(Scene::Focus).len(), 1);
        let one = bench.desk.library.find(AWAY).unwrap();
        let job = Job {
            id: AWAY.into(),
            file: one.file(Shape::Ultrawide).clone(),
            dir: bench.dir.path().join("wallpapers"),
        };
        bench.desk.landed(&job);
        assert!(bench.desk.downloads(Scene::Focus).is_empty());
        // As a run finds it that knows nothing of it yet.
        bench.desk.copies = Copies::open(bench.dir.path().join("none"));
        let found = bench.desk.downloads(Scene::Focus);
        assert_eq!(found.len(), 1);
        assert!(found[0].check().unwrap());
        bench.desk.was_right(&found[0]);
        assert!(bench.desk.downloads(Scene::Focus).is_empty());
        fs::write(&path, [8; 101]).unwrap();
        assert_eq!(checked(&bench.desk, Scene::Focus), [false]);
    }

    fn checked(desk: &Desk, scene: Scene) -> Vec<bool> {
        let downloads = desk.downloads(scene);
        downloads.iter().map(|one| one.check().unwrap()).collect()
    }

    /// One that is on the PC is picked without a download, also after a
    /// restart.
    #[test]
    fn a_download_is_made_once() {
        let (bench, _) = downloaded(&[7; 100]);
        let mut again = open(&bench.dir, bench.desk.settings().clone());
        again.library = bench.desk.library.clone();
        again.pick(Scene::Code, Pick::Library(AWAY.into()));
        assert!(again.next_job().is_none());
        assert_eq!(again.up(Scene::Code), again.up(Scene::Focus));
        assert_eq!(checked(&again, Scene::Code), [true]);
        assert_eq!(again.up(Scene::Code), again.up(Scene::Focus));
    }

    /// Changed on the disk since: as long as before, shorter, or empty.
    #[test]
    fn a_download_that_is_another_file_now_is_deleted_and_can_come_again() {
        for changed in [&[8; 100][..], &[7; 99], &[]] {
            let (mut bench, path) = downloaded(&[7; 100]);
            fs::write(&path, changed).unwrap();
            assert_eq!(checked(&bench.desk, Scene::Focus), [false]);
            assert!(!path.exists());
            let desk = &mut bench.desk;
            assert!(desk.file(desk.library.find(AWAY).unwrap()).is_none());
            let own = desk.library.own(Scene::Focus).unwrap();
            assert_eq!(desk.up(Scene::Focus), desk.file(own));
            assert!(checked(desk, Scene::Focus).is_empty());
            desk.pick(Scene::Focus, Pick::Library(AWAY.into()));
            assert_eq!(desk.next_job().unwrap().id, AWAY);
        }
    }

    /// The user's folder and the installer's are never looked at, also with
    /// a file of the same name.
    #[test]
    fn only_the_downloads_folder_is_checked() {
        let (mut bench, path) = downloaded(&[7; 100]);
        let mine = Path::new(&bench.mine()).join(path.file_name().unwrap());
        fs::write(&mine, "x").unwrap();
        let folder = bench.mine();
        bench.desk.choose_folder(Scene::Focus, folder.clone());
        bench.desk.choose_folder(Scene::Desktop, folder);
        bench.read(0);
        for scene in Scene::ALL {
            assert!(checked(&bench.desk, scene).is_empty(), "{scene:?}");
        }
        assert!(mine.exists() && path.exists());
    }

    #[test]
    fn a_folder_turns_and_keeps_its_place_over_a_restart() {
        let mut bench = Bench::new();
        let mine = bench.mine();
        assert_eq!(bench.desk.left_ms(0), None);
        bench.desk.choose_folder(Scene::Desktop, mine);
        bench.desk.set_every(Every::Hour, HOUR);
        bench.read(HOUR);
        assert_eq!(bench.up(Scene::Desktop), "a.jpg");
        assert_eq!(bench.desk.left_ms(HOUR), Some(HOUR));
        bench.read(2 * HOUR);
        assert_eq!(bench.up(Scene::Desktop), "b.jpg");

        bench.desk = open(&bench.dir, bench.desk.settings().clone());
        bench.read(2 * HOUR + 1);
        assert_eq!(bench.up(Scene::Desktop), "b.jpg");
        assert_eq!(bench.desk.left_ms(2 * HOUR + 1), Some(HOUR - 1));
    }

    #[test]
    fn a_folder_nobody_shows_does_not_turn() {
        let mut bench = Bench::new();
        let mine = bench.mine();
        bench.desk.choose_folder(Scene::Chill, mine);
        bench.desk.set_every(Every::HalfHour, 0);
        assert!(bench.desk.left_ms(0).is_some());
        let own = bench.desk.library.own(Scene::Chill).unwrap().id.clone();
        bench.desk.pick(Scene::Chill, Pick::Library(own));
        assert_eq!(bench.desk.left_ms(0), None);
        assert!(bench.desk.settings().folder.is_some(), "it is remembered");
    }

    /// A drive that comes and goes: the Scene's own meanwhile, and the same
    /// picture once it is back.
    #[test]
    fn a_folder_that_is_gone_gives_way_and_comes_back() {
        let mut bench = Bench::new();
        let (mine, away) = (bench.mine(), bench.dir.path().join("away"));
        let own = bench.up(Scene::Night);
        bench.desk.choose_folder(Scene::Night, mine.clone());
        bench.desk.set_every(Every::Hour, 0);
        bench.read(0);
        fs::rename(&mine, &away).unwrap();
        bench.read(5 * HOUR);
        assert_eq!(bench.desk.contents(), &Contents::Gone);
        assert_eq!(bench.up(Scene::Night), own);
        fs::rename(&away, &mine).unwrap();
        bench.read(6 * HOUR);
        assert_eq!(bench.up(Scene::Night), "b.jpg");
        assert_eq!(bench.desk.left_ms(6 * HOUR), Some(HOUR));
    }

    /// A NAS that isn't connected yet at sign-in (KD-221): it is looked for
    /// again within minutes, also when its pictures never turn.
    #[test]
    fn a_folder_that_is_gone_is_looked_for_again_within_minutes() {
        const MINUTE: u64 = 60_000;
        for every in [Every::Never, Every::HalfHour, Every::Hour, Every::Day] {
            let mut bench = Bench::new();
            let (mine, away) = (bench.mine(), bench.dir.path().join("away"));
            bench.desk.choose_folder(Scene::Night, mine.clone());
            bench.desk.set_every(every, 0);
            bench.read(0);
            let settings = bench.desk.settings().clone();
            fs::rename(&mine, &away).unwrap();

            // The next sign-in.
            bench.desk = open(&bench.dir, settings);
            let look = |bench: &mut Bench| {
                let found = folder::pictures(Path::new(&mine));
                let news = bench.desk.read(&mine, found, 0);
                (news, bench.desk.left_ms(0).map(|left| left / MINUTE))
            };
            assert_eq!(look(&mut bench), (true, Some(1)), "{every:?}");
            for minutes in [2, 4, 8, 8, 8] {
                assert_eq!(look(&mut bench), (false, Some(minutes)), "{every:?}");
            }
            // A week later still.
            bench.desk.missed = u32::MAX;
            assert_eq!(look(&mut bench), (false, Some(8)), "{every:?}");

            fs::rename(&away, &mine).unwrap();
            assert!(look(&mut bench).0);
            assert_eq!(bench.up(Scene::Night), "a.jpg");
            assert_eq!(bench.desk.left_ms(0), every.ms(), "as it turns again");
            fs::rename(&mine, &away).unwrap();
            assert_eq!(look(&mut bench), (true, Some(1)), "{every:?}");
        }
    }

    #[test]
    fn an_empty_folder_gives_way_and_is_no_hurry() {
        let mut bench = Bench::new();
        let own = bench.up(Scene::Night);
        let empty = bench.dir.path().join("empty");
        fs::create_dir(&empty).unwrap();
        bench
            .desk
            .choose_folder(Scene::Night, empty.to_str().unwrap().into());
        bench.desk.set_every(Every::Hour, 0);
        bench.read(9 * HOUR);
        assert_eq!(bench.up(Scene::Night), own);
        assert_eq!(bench.desk.left_ms(9 * HOUR), Some(HOUR));
    }

    /// Reading a slow folder may end after the user chose another.
    #[test]
    fn an_answer_about_another_folder_is_dropped() {
        let mut bench = Bench::new();
        let mine = bench.mine();
        bench.desk.choose_folder(Scene::Desktop, mine);
        let slow = Pictures {
            names: vec!["z.jpg".into()],
            online: 0,
        };
        bench.desk.read("elsewhere", Ok(slow), 0);
        assert_eq!(bench.desk.contents(), &Contents::Unread);
    }

    #[test]
    fn a_new_wait_starts_at_the_whole_of_it() {
        let mut bench = Bench::new();
        let mine = bench.mine();
        bench.desk.choose_folder(Scene::Desktop, mine);
        bench.read(0);
        bench.desk.set_every(Every::HalfHour, 9 * HOUR);
        bench.read(9 * HOUR);
        assert_eq!(bench.up(Scene::Desktop), "a.jpg");
    }
}
