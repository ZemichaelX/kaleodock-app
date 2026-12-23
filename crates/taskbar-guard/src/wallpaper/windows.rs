//! Windows' own wallpaper, through its documented `IDesktopWallpaper`. The
//! caller's thread has COM. Explorer answers these calls, so one can take
//! long while Explorer hangs: never on a thread the user waits for.

use std::io;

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
    SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use super::{Background, Screen, Slides, Walls};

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

    /// The connected screens. Windows also keeps ones that were connected
    /// once; those have no place on the desktop.
    fn screens(&self) -> io::Result<Vec<Screen>> {
        // SAFETY: a plain getter on a live object.
        let count = unsafe { self.0.GetMonitorDevicePathCount() }?;
        let mut screens = Vec::new();
        for index in 0..count {
            // SAFETY: an index below the count the object gave.
            let id = take(unsafe { self.0.GetMonitorDevicePathAt(index) }?);
            let name = HSTRING::from(id.as_str());
            // SAFETY: `name` outlives the call.
            let Ok(place) = (unsafe { self.0.GetMonitorRECT(&name) }) else {
                continue;
            };
            if place.right <= place.left || place.bottom <= place.top {
                continue;
            }
            // SAFETY: as above.
            let file = take(unsafe { self.0.GetWallpaper(&name) }?);
            screens.push(Screen { id, file });
        }
        if screens.is_empty() {
            return Err(io::Error::other("Windows names no screen"));
        }
        Ok(screens)
    }

    /// Windows' slideshow, while one is on.
    fn slides(&self) -> io::Result<Option<Slides>> {
        // SAFETY: a plain getter on a live object.
        let state = unsafe { self.0.GetStatus() }?;
        if state.0 & DSS_SLIDESHOW.0 == 0 {
            return Ok(None);
        }
        // SAFETY: as above.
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
        // SAFETY: a plain getter on a live object.
        let position = unsafe { self.0.GetPosition() }?;
        // SAFETY: as above.
        let colour = unsafe { self.0.GetBackgroundColor() }?;
        Ok(Background {
            screens: self.screens()?,
            position: position.0,
            colour: colour.0,
            slides: self.slides()?,
            spotlight: spotlight(),
        })
    }

    fn show(&self, screen: Option<&str>, file: &str) -> io::Result<()> {
        let screen = screen.map(HSTRING::from);
        let id = screen
            .as_ref()
            .map_or(PCWSTR::null(), |id| PCWSTR(id.as_ptr()));
        // SAFETY: both strings outlive the call; no id means every screen.
        unsafe { self.0.SetWallpaper(id, &HSTRING::from(file)) }?;
        Ok(())
    }

    fn show_colour(&self) -> io::Result<()> {
        // The object has no call for it. This one is documented: an empty
        // name removes the wallpaper.
        // SAFETY: a static, NUL-terminated string that Windows only reads.
        unsafe {
            SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(w!("").as_ptr().cast_mut().cast()),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            )
        }?;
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
        unsafe { self.0.SetSlideshow(&list) }?;
        let options = DESKTOP_SLIDESHOW_OPTIONS(if slides.shuffle {
            DSO_SHUFFLEIMAGES.0
        } else {
            0
        });
        // SAFETY: a plain setter on a live object.
        unsafe { self.0.SetSlideshowOptions(options, slides.every_ms) }?;
        Ok(())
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

/// Whether Windows Spotlight changes the wallpaper. Windows documents no way
/// to ask, so this reads the choice Settings keeps, and changes nothing. A
/// Windows that keeps it elsewhere reads as no.
fn spotlight() -> bool {
    const SPOTLIGHT: u32 = 3;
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
    read == ERROR_SUCCESS && kind == SPOTLIGHT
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
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/wallpapers");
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

    /// What Windows says it shows, from the moment of each change on: every
    /// answer that differs from the last, with its time.
    fn timings(walls: &WindowsWalls, one: &str, two: &str, folder: &Path) {
        type Step<'a> = (&'a str, Box<dyn Fn() -> io::Result<()> + 'a>);
        let id = walls.screens().unwrap()[0].id.clone();
        let own = picture("focus").to_str().unwrap().to_owned();
        let slides = Slides {
            items: vec![folder.to_str().unwrap().to_owned()],
            shuffle: false,
            every_ms: 600_000,
        };
        let steps: [Step; 7] = [
            ("one, every screen", Box::new(|| walls.show(None, one))),
            (
                "two, by its screen",
                Box::new(|| walls.show(Some(&id), two)),
            ),
            ("ours, every screen", Box::new(|| walls.show(None, &own))),
            ("a colour", Box::new(|| walls.show_colour())),
            ("one, after a colour", Box::new(|| walls.show(None, one))),
            ("a slideshow", Box::new(|| walls.start_slides(&slides))),
            ("two, after a slideshow", Box::new(|| walls.show(None, two))),
        ];
        for (what, step) in &steps {
            let start = std::time::Instant::now();
            let came = step();
            let mut said = Vec::new();
            let mut last = String::new();
            while start.elapsed().as_millis() < 4000 {
                // SAFETY: no id asks about every screen.
                let every = unsafe { walls.0.GetWallpaper(PCWSTR::null()) }.map(take);
                let now = format!("{:?} every: {every:?}", walls.read());
                if now != last {
                    said.push(format!("{} ms: {now}", start.elapsed().as_millis()));
                    last = now;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let said = format!("{what}: {came:?}\n  {}\n", said.join("\n  "));
            // Past the test's own capture, so a run that passes shows it too.
            std::io::Write::write_all(&mut io::stderr(), said.as_bytes()).unwrap();
        }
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
        let round = |what: &str| {
            let before = WindowsWalls::new().unwrap().read().unwrap();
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
            let after = WindowsWalls::new().unwrap().read().unwrap();
            println!("{what}, after ({back:?}): {after:?}");
            (before, after, back)
        };

        timings(&walls, &file("one.jpg"), &file("two.jpg"), dir.path());

        walls.show(None, &file("one.jpg")).unwrap();
        walls.set_position(3).unwrap();
        let (before, after, back) = round("a picture that fits");
        assert_eq!((after, back), (before, Back::Done));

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

        let keeper = Keeper::new(WindowsWalls::new().unwrap(), dir.path().join("data"));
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
