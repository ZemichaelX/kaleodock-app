//! Asks Windows where the desktop's icons are, through the very code the
//! app asks with, for CI (`scripts/ci/desktop-icons.ps1`). Never shipped.
//!
//! `desktop_icons <desktop folder>` prints the answers and ends with 1 when
//! one is missing or not what Windows' own list of icons says: at first,
//! after a file came and after it went, each without being asked again.
//! `desktop_icons refused` ends with 1 unless no answer comes.

#[cfg(not(windows))]
fn main() {
    println!("desktop_icons runs on Windows only");
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    let asked = std::env::args().nth(1);
    match look::at(asked.as_deref()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(what) => {
            println!("FAIL  {what}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
mod look {
    use std::path::Path;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::{Duration, Instant};

    use kaleo_core::glass::names::Placed;
    use kaleo_core::win::desktop_icons::{Icons, Said};
    use kaleo_core::win::monitor;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, SendMessageW};
    use windows::core::{PCWSTR, w};

    /// How many items a list view holds (`LVM_GETITEMCOUNT`).
    const LIST_COUNT: u32 = 0x1004;
    const WAIT: Duration = Duration::from_secs(20);

    fn child(parent: Option<HWND>, after: Option<HWND>, class: PCWSTR) -> Option<HWND> {
        // SAFETY: plain query; the class names are static.
        unsafe { FindWindowExW(parent, after, class, PCWSTR::null()) }.ok()
    }

    /// Windows' own list on the desktop, and how many icons it holds.
    fn listed() -> Option<(HWND, usize)> {
        for class in [w!("Progman"), w!("WorkerW")] {
            let mut top = None;
            while let Some(next) = child(None, top, class) {
                top = Some(next);
                let list = child(Some(next), None, w!("SHELLDLL_DefView"))
                    .and_then(|view| child(Some(view), None, w!("SysListView32")));
                if let Some(list) = list {
                    // SAFETY: a message without pointers.
                    let count = unsafe { SendMessageW(list, LIST_COUNT, None, None) };
                    return Some((list, usize::try_from(count.0).ok()?));
                }
            }
        }
        None
    }

    fn say(said: &Said) {
        let count = said.icons.as_ref().map(Vec::len);
        println!(
            "answer count={count:?} ms={:.1}",
            said.took.as_secs_f64() * 1000.0
        );
    }

    /// Waits for an answer with `count` icons.
    fn hear(answers: &Receiver<Said>, count: usize) -> Result<Said, String> {
        hear_of(answers, &format!("{count} icons"), |icons| {
            icons.len() == count
        })
    }

    /// Waits for an answer that is `right`.
    fn hear_of(
        answers: &Receiver<Said>,
        what: &str,
        right: impl Fn(&[Placed]) -> bool,
    ) -> Result<Said, String> {
        let until = Instant::now() + WAIT;
        while let Ok(said) = answers.recv_timeout(until.saturating_duration_since(Instant::now())) {
            say(&said);
            if said.icons.as_deref().is_some_and(&right) {
                return Ok(said);
            }
        }
        Err(format!("no answer with {what} within {} s", WAIT.as_secs()))
    }

    pub fn at(asked: Option<&str>) -> Result<(), String> {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_ansi(false)
            .init();
        // As the app is: else Windows tells every place as if at 100 %.
        // SAFETY: plain call, before this process has a window.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }
            .map_err(|err| err.to_string())?;
        let (list, count) = listed().ok_or("Windows has no list of icons on this desktop")?;
        println!("Windows' own list holds {count} icons");
        println!(
            "scale list={} screen={}",
            monitor::scale_for(list),
            f64::from(monitor::primary_dpi()) / 96.0
        );
        let (tell, answers) = channel();
        let heard = Box::new(move |said| {
            let _ = tell.send(said);
        });
        let icons = Icons::start(heard).ok_or("no thread to ask on")?;
        let first = answers
            .recv_timeout(WAIT)
            .map_err(|_| "nothing was heard at all".to_owned())?;
        say(&first);
        let Some(folder) = asked.filter(|asked| *asked != "refused") else {
            return match first.icons {
                None => Ok(()),
                Some(_) => Err("an answer came, and none was expected".into()),
            };
        };
        let icons_at = first
            .icons
            .ok_or("count=None: Kaleo doesn't know where the icons are")?;
        let places: Vec<_> = icons_at.iter().map(|icon| icon.whole).collect();
        if places.len() != count || count == 0 {
            return Err(format!("{} places for {count} icons", places.len()));
        }
        for (nth, at) in places.iter().enumerate() {
            println!("place {} {} {} {}", at.left, at.top, at.right, at.bottom);
            if at.right <= at.left || at.bottom <= at.top || places[..nth].contains(at) {
                return Err("a place is empty, or two icons have the same".into());
            }
        }
        println!("PASS  a place for each icon, at the first question");
        for Placed { name, picture, .. } in &icons_at {
            println!(
                "name {} {} {} {}",
                name.left, name.top, name.right, name.bottom
            );
            println!(
                "picture {} {} {} {}",
                picture.left, picture.top, picture.right, picture.bottom
            );
        }
        // One of the check's files has a short name.
        let short = |Placed { name, whole, .. }: &Placed| name.width() * 3 < whole.width() * 2;
        if !icons_at.iter().any(short) {
            return Err("no name takes less than all its room, so none was measured".into());
        }
        println!("PASS  how much room each name takes (KD-576)");

        let file = Path::new(folder).join("Kaleo check, one more.txt");
        std::fs::write(&file, "").map_err(|err| err.to_string())?;
        let more = hear(&answers, count + 1);
        // Two letters, so nothing of its old name's room is left (KD-576).
        let renamed = file.with_file_name("K2.txt");
        std::fs::rename(&file, &renamed).map_err(|err| err.to_string())?;
        let shorts = |icons: &[Placed]| icons.iter().filter(|icon| short(icon)).count();
        let before = more
            .as_ref()
            .ok()
            .and_then(|said| said.icons.as_deref().map(shorts));
        let other = hear_of(&answers, "one more short name", |icons| {
            before.is_some_and(|before| shorts(icons) > before)
        });
        std::fs::remove_file(&renamed).map_err(|err| err.to_string())?;
        more?;
        println!("PASS  heard of a new icon without asking");
        other?;
        println!("PASS  heard of its new name (KD-576)");
        hear(&answers, count)?;
        println!("PASS  heard that it went");
        drop(icons);
        Ok(())
    }
}
