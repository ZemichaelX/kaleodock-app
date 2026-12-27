//! Windows' own wallpaper, through its documented `IDesktopWallpaper`. The
//! caller's thread has COM. Explorer answers these calls, so one can take
//! long while Explorer hangs: never on a thread the user waits for.

use std::io;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    DESKTOP_SLIDESHOW_OPTIONS, DESKTOP_WALLPAPER_POSITION, DSO_SHUFFLEIMAGES, DSS_SLIDESHOW,
    DesktopWallpaper as DesktopWallpaperClass, IDesktopWallpaper, IShellItem, IShellItemArray,
    SHCreateItemFromParsingName, SHCreateShellItemArrayFromIDLists,
    SHCreateShellItemArrayFromShellItem, SHGetIDListFromObject, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use super::{Background, Screen, Slides, Walls, same};
use crate::steps::step;

/// How long Windows gets to take a change over. It needs about 300 ms on
/// GitHub's Windows Server 2025, and says it is done before that.
const TAKES: Duration = Duration::from_secs(2);
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// Windows' wallpaper on this thread.
#[derive(Debug)]
pub struct WindowsWalls(IDesktopWallpaper);

impl WindowsWalls {
    /// # Errors
    /// No COM on this thread, or no Explorer.
    pub fn new() -> io::Result<Self> {
        // SAFETY: a plain creation of the shell's documented object.
        let walls = unsafe { CoCreateInstance(&DesktopWallpaperClass, None, CLSCTX_ALL) }?;
        Ok(Self(walls))
    }

    /// The connected screens, and the ones that were connected once: Windows
    /// may keep those too, without a place on the desktop.
    fn screens(&self) -> io::Result<(Vec<Screen>, Vec<Screen>)> {
        // SAFETY: a plain getter on a live object.
        let count = unsafe { self.0.GetMonitorDevicePathCount() }?;
        let (mut screens, mut detached) = (Vec::new(), Vec::new());
        for index in 0..count {
            // SAFETY: an index below the count the object gave.
            let id = take(unsafe { self.0.GetMonitorDevicePathAt(index) }?);
            let name = HSTRING::from(id.as_str());
            // SAFETY: `name` outlives the call.
            let place = unsafe { self.0.GetMonitorRECT(&name) };
            let here =
                place.is_ok_and(|place| place.right > place.left && place.bottom > place.top);
            // SAFETY: as above.
            let file = unsafe { self.0.GetWallpaper(&name) }.map(take);
            if here {
                screens.push(Screen { id, file: file? });
            } else if let Ok(file) = file {
                detached.push(Screen { id, file });
            }
        }
        if screens.is_empty() {
            return Err(io::Error::other("Windows names no screen"));
        }
        Ok((screens, detached))
    }

    /// Whether a picture for every screen is on its way: Windows names it
    /// at once for all of them, and a moment later for each. With another
    /// one on each screen, or a slideshow, it names none for all.
    fn changing(&self) -> io::Result<bool> {
        // SAFETY: a plain getter on a live object; no id asks for all.
        let every = take(unsafe { self.0.GetWallpaper(PCWSTR::null()) }?);
        Ok(!every.is_empty()
            && self
                .screens()?
                .0
                .iter()
                .any(|screen| !same(&screen.file, &every)))
    }

    /// Windows' slideshow, while one is on. For a moment after one has ended
    /// Windows still says that it is on, and refuses to say which.
    fn slides(&self) -> io::Result<Option<Slides>> {
        let start = Instant::now();
        loop {
            match self.slides_now() {
                Err(_) if start.elapsed() < TAKES => std::thread::sleep(LOOK_EVERY),
                read => return read,
            }
        }
    }

    fn has_slides(&self) -> io::Result<bool> {
        // SAFETY: a plain getter on a live object.
        let state = unsafe { self.0.GetStatus() }?;
        Ok(state.0 & DSS_SLIDESHOW.0 != 0)
    }

    fn slides_now(&self) -> io::Result<Option<Slides>> {
        if !self.has_slides()? {
            return Ok(None);
        }
        // SAFETY: a plain getter on a live object.
        let list = unsafe { self.0.GetSlideshow() }?;
        // SAFETY: a plain getter on a live list.
        let count = unsafe { list.GetCount() }?;
        let mut items = Vec::new();
        for index in 0..count {
            // SAFETY: an index below the count the list gave.
            let item = unsafe { list.GetItemAt(index) }?;
            // SAFETY: a plain getter on a live item. One that isn't on a
            // disk has no path and is left out.
            if let Ok(path) = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) } {
                items.push(take(path));
            }
        }
        let mut options = DESKTOP_SLIDESHOW_OPTIONS::default();
        let mut every_ms = 0;
        // SAFETY: both point at locals that outlive the call.
        unsafe {
            self.0
                .GetSlideshowOptions(&raw mut options, &raw mut every_ms)
        }?;
        Ok(Some(Slides {
            items,
            shuffle: options.0 & DSO_SHUFFLEIMAGES.0 != 0,
            every_ms,
        }))
    }
}

impl Walls for WindowsWalls {
    fn read(&self) -> io::Result<Background> {
        // First: one that is ending has no picture for a screen yet.
        let slides = self.slides()?;
        // Another process may have ended in the middle of a change. One that
        // never comes is as good as none.
        until(|| Ok(!self.changing()?))?;
        // SAFETY: a plain getter on a live object.
        let position = unsafe { self.0.GetPosition() }?;
        // SAFETY: as above.
        let colour = unsafe { self.0.GetBackgroundColor() }?;
        let (screens, detached) = self.screens()?;
        let kind = kind();
        let mut now = Background {
            screens,
            detached,
            position: position.0,
            colour: colour.0,
            slides,
            spotlight: kind == Some(SPOTLIGHT),
            plain: kind == Some(PLAIN),
        };
        now.name_gone(&last_given().unwrap_or_default());
        Ok(now)
    }

    fn show(&self, screen: Option<&str>, file: &str) -> io::Result<()> {
        let screen = screen.map(HSTRING::from);
        let id = screen
            .as_ref()
            .map_or(PCWSTR::null(), |id| PCWSTR(id.as_ptr()));
        // SAFETY: both strings outlive the call; no id means every screen.
        step("set", || unsafe {
            self.0.SetWallpaper(id, &HSTRING::from(file))
        })?;
        let named = step("named", || {
            until(|| Ok(!self.has_slides()? && !self.changing()?))
        });
        came(named?)
    }

    fn show_colour(&self) -> io::Result<()> {
        // The object has no call for it. This one is documented: an empty
        // name removes the wallpaper.
        // SAFETY: a static, NUL-terminated string that Windows only reads.
        step("set", || unsafe {
            SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(w!("").as_ptr().cast_mut().cast()),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            )
        })?;
        Ok(())
    }

    fn set_position(&self, position: i32) -> io::Result<()> {
        // SAFETY: a plain setter; Windows refuses a number it doesn't know.
        unsafe { self.0.SetPosition(DESKTOP_WALLPAPER_POSITION(position)) }?;
        Ok(())
    }

    fn start_slides(&self, slides: &Slides) -> io::Result<()> {
        let list = listed(&slides.items)?;
        // SAFETY: a live list, which the object keeps for itself.
        step("set", || unsafe { self.0.SetSlideshow(&list) })?;
        let options = DESKTOP_SLIDESHOW_OPTIONS(if slides.shuffle {
            DSO_SHUFFLEIMAGES.0
        } else {
            0
        });
        // SAFETY: a plain setter on a live object.
        unsafe { self.0.SetSlideshowOptions(options, slides.every_ms) }?;
        came(until(|| Ok(self.slides()?.is_some()))?)
    }
}

/// Looks until it is so, or [`TAKES`] is over: whether it is.
fn until(so: impl Fn() -> io::Result<bool>) -> io::Result<bool> {
    let start = Instant::now();
    loop {
        if so()? {
            return Ok(true);
        }
        if start.elapsed() >= TAKES {
            return Ok(false);
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

fn came(yes: bool) -> io::Result<()> {
    if yes {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "Windows took the change but doesn't show it",
        ))
    }
}

/// The items as the shell wants them; ones that are gone are left out.
fn listed(items: &[String]) -> io::Result<IShellItemArray> {
    let found: Vec<IShellItem> = items
        .iter()
        .filter_map(|item| {
            // SAFETY: the string outlives the call.
            unsafe { SHCreateItemFromParsingName(&HSTRING::from(item.as_str()), None) }.ok()
        })
        .collect();
    if let [one] = found.as_slice() {
        // SAFETY: a live item.
        return Ok(unsafe { SHCreateShellItemArrayFromShellItem(one) }?);
    }
    let mut ids: Vec<*const ITEMIDLIST> = Vec::new();
    for item in &found {
        // SAFETY: a live item. What it gives is freed below.
        if let Ok(id) = unsafe { SHGetIDListFromObject(item) } {
            ids.push(id.cast_const());
        }
    }
    // SAFETY: the lists are live until they are freed below.
    let list = unsafe { SHCreateShellItemArrayFromIDLists(&ids) };
    for id in ids {
        // SAFETY: given to us by the shell above, and freed once.
        unsafe { CoTaskMemFree(Some(id.cast())) };
    }
    Ok(list?)
}

/// A colour alone, as Settings numbers it.
const PLAIN: u32 = 1;
/// Windows Spotlight.
const SPOTLIGHT: u32 = 3;

/// Which kind of background the user chose in Settings. Windows documents no
/// way to ask, so this reads what Settings keeps, and changes nothing. None
/// for a Windows that keeps it elsewhere.
fn kind() -> Option<u32> {
    let mut kind = 0_u32;
    let mut bytes = 4_u32;
    // SAFETY: `kind` and `bytes` are locals that outlive the call, and
    // `bytes` is the size of `kind`.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers"),
            w!("BackgroundType"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut kind).cast()),
            Some(&raw mut bytes),
        )
    };
    (read == ERROR_SUCCESS).then_some(kind)
}

/// The last picture Windows was given for every screen, also once its file
/// is gone. Empty for a colour alone.
fn last_given() -> io::Result<String> {
    const LONGEST: u32 = 1024;
    let mut path = [0_u16; LONGEST as usize];
    // SAFETY: `path` is a local with as much room as the call is told, and
    // Windows ends what it writes there with a NUL.
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            LONGEST,
            Some(path.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }?;
    let end = path.iter().position(|one| *one == 0).unwrap_or(0);
    Ok(String::from_utf16_lossy(
        path.get(..end).unwrap_or_default(),
    ))
}

/// A string the shell gave us, freed.
fn take(text: PWSTR) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: a NUL-terminated string the shell allocated for us.
    let owned = String::from_utf16_lossy(unsafe { text.as_wide() });
    // SAFETY: ours to free, once.
    unsafe { CoTaskMemFree(Some(text.as_ptr().cast())) };
    owned
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use std::path::{Path, PathBuf};

    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    use super::super::{Back, FILL, Keeper, Shown};
    use super::*;

    fn picture(name: &str) -> PathBuf {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/src/wallpapers/test");
        let mut files: Vec<_> = std::fs::read_dir(folder.canonicalize().unwrap())
            .unwrap()
            .map(|file| file.unwrap().path())
            .filter(|file| file.extension().is_some_and(|kind| kind == "jpg"))
            .collect();
        files.sort();
        let at = usize::from(name == "game");
        // Without the \\?\ that canonicalize puts in front.
        PathBuf::from(files[at].to_str().unwrap().trim_start_matches(r"\\?\"))
    }

    /// Not a test: the process that `windows_gives_back_what_it_had` starts,
    /// which ends as soon as Windows has taken its change.
    #[test]
    fn shows_one_and_ends() {
        let Some(file) = std::env::var_os("KALEO_SHOW_AND_END") else {
            return;
        };
        // SAFETY: this thread's first COM call.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let walls = WindowsWalls::new().unwrap();
        // SAFETY: the string outlives the call; no id means every screen.
        unsafe { walls.0.SetWallpaper(PCWSTR::null(), &HSTRING::from(&file)) }.unwrap();
        std::process::exit(0);
    }

    /// The real thing, one kind of background after the other. It changes
    /// this PC's wallpaper, so it only runs on GitHub's.
    #[test]
    fn windows_gives_back_what_it_had() {
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            return;
        }
        // SAFETY: this thread's first COM call.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let walls = WindowsWalls::new().unwrap();
        let first = walls.read().unwrap();
        println!("this PC: {first:?}");
        let dir = tempfile::tempdir().unwrap();
        for name in ["one.jpg", "two.jpg"] {
            std::fs::copy(picture("focus"), dir.path().join(name)).unwrap();
        }
        let file = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
        let slides = |items: Vec<String>| Slides {
            items,
            shuffle: true,
            every_ms: 600_000,
        };
        // What a screen shows that isn't there is the journal's to know.
        let read = || {
            let mut now = WindowsWalls::new().unwrap().read().unwrap();
            println!("not connected: {:?}", std::mem::take(&mut now.detached));
            now
        };
        let round = |what: &str| {
            let before = read();
            println!("{what}: {before:?}");
            let keeper = Keeper::new(WindowsWalls::new().unwrap(), dir.path().join("data"));
            for scene in ["focus", "game"] {
                assert_eq!(
                    keeper.scene(&picture(scene), true).unwrap(),
                    Shown::Yes,
                    "{what}"
                );
            }
            let back = keeper.put_back().unwrap();
            let after = read();
            println!("{what}, after ({back:?}): {after:?}");
            (before, after, back)
        };

        walls.show(None, &file("one.jpg")).unwrap();
        walls.set_position(3).unwrap();
        let (before, after, back) = round("a picture that fits");
        assert_eq!((after, back), (before, Back::Done));

        // A crash right after a change: what is read then still holds later.
        walls.show(None, &file("one.jpg")).unwrap();
        let ended = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "wallpaper::windows::tests::shows_one_and_ends"])
            .env("KALEO_SHOW_AND_END", file("two.jpg"))
            .status()
            .unwrap();
        assert!(ended.success());
        let read = walls.read().unwrap();
        std::thread::sleep(TAKES);
        assert_eq!(walls.read().unwrap(), read);
        assert_eq!(read.screens[0].file, file("two.jpg"));

        walls.show_colour().unwrap();
        let (before, after, _) = round("a colour");
        assert!(before.screens.iter().all(|screen| screen.file.is_empty()));
        assert_eq!(after.screens, before.screens);

        for items in [
            vec![dir.path().to_str().unwrap().to_owned()],
            vec![file("one.jpg"), file("two.jpg")],
        ] {
            walls.start_slides(&slides(items)).unwrap();
            let (before, after, back) = round("a slideshow");
            assert!(before.slides.is_some());
            assert_eq!((after.slides, back), (before.slides, Back::Done));
        }

        // One that the user turns on while a Scene is on: nothing ends it.
        let keeper = Keeper::new(WindowsWalls::new().unwrap(), dir.path().join("data"));
        walls.show(None, &file("one.jpg")).unwrap();
        assert_eq!(keeper.scene(&picture("focus"), true).unwrap(), Shown::Yes);
        let theirs = slides(vec![dir.path().to_str().unwrap().to_owned()]);
        walls.start_slides(&theirs).unwrap();
        let before = walls.read().unwrap().slides;
        println!("a slideshow in a Scene: {before:?}");
        assert!(before.is_some());
        assert_eq!(keeper.put_back().unwrap(), Back::Theirs);
        assert_eq!(walls.read().unwrap().slides, before);

        keeper.pick(Path::new(&file("two.jpg"))).unwrap();
        assert!(keeper.has_pick().unwrap());
        assert_eq!(walls.read().unwrap().position, FILL);

        // As this PC was.
        match first.screens.first() {
            Some(screen) if !screen.file.is_empty() => {
                walls.show(None, &screen.file).unwrap();
            }
            _ => walls.show_colour().unwrap(),
        }
        walls.set_position(first.position).unwrap();
    }
}
