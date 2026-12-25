//! A drop target of Kaleo's own for the windows of one of its surfaces
//! (the dock), so that a file dragged over it is told to the app.
//!
//! The web view library registers a target on the web view's windows once,
//! when the web view is made, and never looks again. On Windows that does
//! not hold for the dock: a drag over an app's icon walks up from the
//! page's window, stops at `Chrome_WidgetWin_0` (ours, on the UI thread),
//! which is registered for drops, and is answered None there, for a
//! program's own list of files and for File Explorer's kind alike (run
//! 51684211434). Nothing reaches the app, so neither the rest on an icon
//! nor the File shelf's tile could ever take a file.
//!
//! So Kaleo registers its own, and looks again at the moments its windows
//! can have changed (`Taken::look_again`): never on a timer.
//!
//! - Only windows under the surface's top window that belong to this
//!   process or to the surface's own web view's browser process (the one
//!   Kaleo started for it, named by the web view itself). A drag is over
//!   the browser's windows, and with a target only on ours above them it
//!   was still answered None (run 51692858724); the web view library puts
//!   its own on them too. A window of any other process is left alone,
//!   whoever parented it there.
//! - What sits on such a window comes off first (it is what refuses the
//!   drag) and ours goes on. On leaving, only what we registered is taken
//!   off, and only from windows that are still there.
//! - A drag that carries files is answered Copy only where the surface's
//!   page has said a dropped file is taken ([`Taken::places_are`]: the
//!   File shelf's tile in the dock) and None everywhere else, so the
//!   pointer never promises a copy over an app's icon, where a drop does
//!   nothing (KD-300). The app is told of the drag either way: a rest on
//!   an icon does not hang on the answer.
//! - One line in the log when what the windows answered changes; no path
//!   and no file name in any line, ever.
//! - Everything here runs on the UI thread: Windows calls a target on the
//!   thread that registered it. The one exception is [`warm`], which
//!   registers nothing that stays.

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use tracing::{debug, info};

use crate::drag_hold::Place;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{
    CoTaskMemFree, DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    CF_HDROP, IDropTarget, OleInitialize, OleUninitialize, RegisterDragDrop, ReleaseStgMedium,
    RevokeDragDrop,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::{
    DragQueryFileW, HDROP, IShellItemArray, SHCreateShellItemArrayFromDataObject, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, EnumChildWindows, GetClassNameW, GetWindowThreadProcessId,
    IsChild, WINDOW_EX_STYLE, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR, w};

/// What a drag of files does over the surface. Places are in the top
/// window's own pixels, as the web view library gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drag {
    /// Files came over the surface.
    Enter { paths: Vec<PathBuf>, x: i32, y: i32 },
    /// They moved, or rest.
    Over { x: i32, y: i32 },
    /// They left without a drop.
    Leave,
    /// They were dropped here.
    Drop { paths: Vec<PathBuf>, x: i32, y: i32 },
}

/// Whose a window under the surface is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    /// This process's.
    Ours,
    /// The surface's own web view's browser process's.
    WebView,
    /// Anyone else's: never touched.
    Foreign,
}

/// Whose a window of `process` is, for this process `here` and the
/// surface's web view's browser process, once it is known.
fn whose(process: u32, here: u32, web_view: Option<u32>) -> Whose {
    if process == here {
        Whose::Ours
    } else if web_view == Some(process) {
        Whose::WebView
    } else {
        Whose::Foreign
    }
}

/// The surface's windows that take a drag for Kaleo. Kept for as long as
/// the surface lives; letting it go takes Kaleo's targets off again.
pub struct Taken {
    top: HWND,
    tell: Rc<dyn Fn(Drag)>,
    /// The browser process of the surface's own web view, once the web
    /// view has said which it is.
    web_view: Cell<Option<u32>>,
    /// Where on the surface's page a dropped file is taken, as the page
    /// last said. Every target of the surface answers by it.
    places: Rc<RefCell<Vec<Place>>>,
    ours: RefCell<Vec<(HWND, IDropTarget)>>,
    said: RefCell<String>,
}

impl Taken {
    /// Kaleo's target on every window of this process under `top`, which
    /// is told to `tell`. The web view's own windows follow once
    /// [`Self::web_view_is`] names their process. UI thread.
    pub fn new(top: HWND, tell: impl Fn(Drag) + 'static) -> Self {
        let taken = Self {
            top,
            tell: Rc::new(tell),
            web_view: Cell::new(None),
            places: Rc::new(RefCell::new(Vec::new())),
            ours: RefCell::new(Vec::new()),
            said: RefCell::new(String::new()),
        };
        taken.look_again();
        taken
    }

    /// The browser process of the surface's own web view, as the web view
    /// itself names it: its windows under the surface take Kaleo's target
    /// from now on. UI thread.
    pub fn web_view_is(&self, process: u32) {
        self.web_view.set(Some(process));
        self.look_again();
    }

    /// Where on the surface's page a dropped file is taken, in the page's
    /// own pixels: a drag is answered Copy there and None elsewhere from
    /// now on. None before the page has said, and none again when it says
    /// there are none. UI thread.
    pub fn places_are(&self, places: Vec<Place>) {
        let mut have = self.places.borrow_mut();
        if *have != places {
            tracing::debug!(
                places = places.len(),
                "drop target: the places that take a file changed"
            );
            *have = places;
        }
    }

    /// Looks at the surface's windows again and puts Kaleo's target on
    /// each that is ours or the web view's: on a window made since, and
    /// once more on one that had it, since whatever replaced it there
    /// cannot be told from outside. For the moments the windows can have
    /// changed (the web view is built, its page has loaded, the surface
    /// is shown). UI thread.
    pub fn look_again(&self) {
        let began = Instant::now();
        // SAFETY: takes no arguments.
        let here = unsafe { GetCurrentProcessId() };
        let windows = windows_under(self.top);
        let mut ours = self.ours.borrow_mut();
        // A window that is gone took its registration with it.
        ours.retain(|(hwnd, _)| windows.iter().any(|(have, _)| have == hwnd));
        let mut answers = Vec::with_capacity(windows.len());
        for (hwnd, process) in windows {
            let of = match whose(process, here, self.web_view.get()) {
                Whose::Ours => "of ours",
                Whose::WebView => "of the web view",
                Whose::Foreign => {
                    answers.push(format!("{}: foreign, left", class_of(hwnd)));
                    continue;
                }
            };
            let at = ours.iter().position(|(have, _)| *have == hwnd);
            let target: IDropTarget = match at {
                Some(at) => ours[at].1.clone(),
                None => target::Target::new(
                    self.top,
                    Rc::downgrade(&self.tell),
                    Rc::clone(&self.places),
                )
                .into(),
            };
            // SAFETY: a window of this process or of the web view Kaleo
            // started, asked from the UI thread; Windows checks the
            // handle. Whatever is registered there comes off, which is
            // what makes room for ours.
            let was = unsafe { RevokeDragDrop(hwnd) };
            // SAFETY: as above; `target` is a live COM object, and Windows
            // keeps its own reference to it while it is registered.
            let now = unsafe { RegisterDragDrop(hwnd, &target) };
            answers.push(format!(
                "{} {of}: {}, {}",
                class_of(hwnd),
                if was.is_ok() { "taken" } else { "free" },
                match &now {
                    Ok(()) => "ours now".to_owned(),
                    Err(err) => format!("refused {:#010x}", err.code().0),
                }
            ));
            match (now.is_ok(), at) {
                (true, None) => ours.push((hwnd, target)),
                (false, Some(at)) => drop(ours.remove(at)),
                _ => {}
            }
        }
        let line = answers.join("; ");
        let ms = began.elapsed().as_millis();
        let mut said = self.said.borrow_mut();
        if *said != line {
            info!(
                windows = answers.len(),
                ours = ours.len(),
                ms,
                each = %line,
                "drop target: the surface's windows take a file drag for Kaleo"
            );
            *said = line;
        } else if ms >= SLOW_LOOK_MS {
            // The same answer as before is not said again, but a look
            // that held the UI thread is: this runs where the dock draws.
            info!(ms, "drop target: a look at the surface's windows was slow");
        }
    }
}

/// A look at a surface's windows that takes this long is said in the log
/// even when nothing changed: it runs on the UI thread.
const SLOW_LOOK_MS: u128 = 50;

/// Has Windows set its drag-and-drop up before the UI thread needs it.
///
/// The first time a program registers a drop target, Windows sets its
/// drag-and-drop up, and that is slow: in run 51752052594 the UI thread
/// did not answer for 485 ms before the dock's first show, inside
/// `RegisterDragDrop` (in `dataexchange` and `twinapi.appcore`), called
/// from the look after the page's load. Every later look is quick: two
/// of them, with four registrations between them, lie 1.2 ms apart in
/// the same run's log.
///
/// So the first registration is made here, on a thread of its own, on a
/// window nobody sees, and taken off again at once. Call it as the
/// program starts, well before a surface's window is made.
///
/// Whether this spares the UI thread rests on Windows keeping that
/// set-up for the whole program and not for each thread. That is not
/// shown yet: the `ms` of the looks in the log says, and so does the
/// stall watcher.
pub fn warm() {
    let spawned = std::thread::Builder::new()
        .name("drop-target-warm".to_owned())
        .spawn(warm_here);
    if let Err(err) = spawned {
        debug!(%err, "drop target: no thread to set Windows' drag-and-drop up early");
    }
}

/// [`warm`]'s work, on its own thread: nothing made here outlives it.
fn warm_here() {
    let began = Instant::now();
    // SAFETY: this thread's own apartment, left again below.
    if let Err(err) = unsafe { OleInitialize(None) } {
        debug!(%err, "drop target: drag-and-drop was not set up early");
        return;
    }
    // SAFETY: a popup of a class Windows has by itself, never shown.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
    };
    match window {
        Ok(window) => {
            // A target that tells nobody: `tell` is gone before it is asked.
            let tell: Rc<dyn Fn(Drag)> = Rc::new(|_| {});
            let target: IDropTarget = target::Target::new(
                window,
                Rc::downgrade(&tell),
                Rc::new(RefCell::new(Vec::new())),
            )
            .into();
            // SAFETY: our own window, on the thread that made it; `target`
            // is a live COM object.
            let registered = unsafe { RegisterDragDrop(window, &target) };
            if registered.is_ok() {
                // SAFETY: what was registered just above, on this thread.
                let _ = unsafe { RevokeDragDrop(window) };
            }
            // SAFETY: our own window, on the thread that made it.
            let _ = unsafe { DestroyWindow(window) };
            debug!(
                ms = began.elapsed().as_millis(),
                registered = registered.is_ok(),
                "drop target: Windows' drag-and-drop was set up off the UI thread"
            );
        }
        Err(err) => debug!(%err, "drop target: no window to set drag-and-drop up early"),
    }
    // SAFETY: pairs with the OleInitialize above, on the same thread.
    unsafe { OleUninitialize() };
}

impl Drop for Taken {
    fn drop(&mut self) {
        for (hwnd, _) in self.ours.borrow_mut().drain(..) {
            // SAFETY: plain handles; Windows checks both.
            if unsafe { IsChild(self.top, hwnd) }.as_bool() {
                // SAFETY: ours, registered on this thread, on a window
                // that is still there.
                let _ = unsafe { RevokeDragDrop(hwnd) };
            }
        }
    }
}

/// The windows under `top` with the process each belongs to, in the order
/// Windows lists them.
fn windows_under(top: HWND) -> Vec<(HWND, u32)> {
    unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the address of the caller's list, valid for
        // the length of the enumeration, which runs on this thread.
        let found = unsafe { &mut *(found.0 as *mut Vec<HWND>) };
        found.push(hwnd);
        BOOL(1)
    }
    let mut found: Vec<HWND> = Vec::new();
    // SAFETY: `each` matches WNDENUMPROC; `found` outlives the call.
    let _ = unsafe { EnumChildWindows(Some(top), Some(each), LPARAM(&raw mut found as isize)) };
    found
        .into_iter()
        .map(|hwnd| {
            let mut process = 0u32;
            // SAFETY: a plain handle and an out-value of ours.
            unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut process)) };
            (hwnd, process)
        })
        .collect()
}

/// A window's class, for the log: a name Windows or the browser gave it,
/// never anything of the user's.
fn class_of(hwnd: HWND) -> String {
    let mut name = [0u16; 64];
    // SAFETY: a plain handle and a buffer of ours with its length.
    let len = unsafe { GetClassNameW(hwnd, &mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(len).unwrap_or(0).min(name.len())])
}

/// The files a drag carries: as a list of paths (`CF_HDROP`), or, where
/// File Explorer can't build that list (a path of 260 characters or more),
/// from the shell's items. Empty for a drag that carries no file.
fn paths_of(data: &IDataObject) -> Vec<PathBuf> {
    let list = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0.cast_unsigned(),
    };
    let mut paths = Vec::new();
    // SAFETY: a live data object, asked on the thread Windows called us
    // on; the medium it hands over is released below.
    if let Ok(mut medium) = unsafe { data.GetData(&raw const list) } {
        // SAFETY: the medium was asked for as a global handle.
        paths = list_paths(HDROP(unsafe { medium.u.hGlobal }.0));
        // SAFETY: the medium from GetData above, released once.
        unsafe { ReleaseStgMedium(&raw mut medium) };
    }
    if paths.is_empty() {
        paths = shell_paths(data);
    }
    paths
}

/// The paths in a list of files (`CF_HDROP`), in its order. Windows reads
/// the list; a path is as long as it is, not cut at 260 characters.
fn list_paths(files: HDROP) -> Vec<PathBuf> {
    // SAFETY: a list of files handed over by Windows or built as one; the
    // index of all ones asks how many there are.
    let count = unsafe { DragQueryFileW(files, u32::MAX, None) };
    let mut paths = Vec::with_capacity(count as usize);
    for at in 0..count {
        // SAFETY: as above; without a buffer it says the length.
        let len = unsafe { DragQueryFileW(files, at, None) } as usize;
        let mut name = vec![0u16; len + 1];
        // SAFETY: as above, with a buffer of that length and its end.
        let got = unsafe { DragQueryFileW(files, at, Some(&mut name)) } as usize;
        paths.push(PathBuf::from(OsString::from_wide(&name[..got.min(len)])));
    }
    paths
}

/// The paths of the shell's items in a drag; items with no place on a disk
/// (a device, a search) are left out.
fn shell_paths(data: &IDataObject) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    // SAFETY: a live data object; the array is ours to release.
    let Ok(items) = (unsafe { SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(data) })
    else {
        return paths;
    };
    // SAFETY: a COM call on the array made above.
    let count = unsafe { items.GetCount() }.unwrap_or(0);
    for at in 0..count {
        // SAFETY: as above, within the count.
        let Ok(item) = (unsafe { items.GetItemAt(at) }) else {
            continue;
        };
        // SAFETY: a COM call on the item; the name is ours to free.
        let Ok(name) = (unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }) else {
            continue;
        };
        // SAFETY: a string Windows made, ended by a zero.
        paths.push(PathBuf::from(OsString::from_wide(unsafe {
            name.as_wide()
        })));
        // SAFETY: the string from GetDisplayName, freed once.
        unsafe { CoTaskMemFree(Some(name.0.cast())) };
    }
    paths
}

/// Where a drag is, in the top window's own pixels: Windows says where
/// the window's first pixel is on the screen, and the rest is
/// `drag_hold::in_window`.
fn place(top: HWND, at: &POINTL) -> (i32, i32) {
    let mut origin = POINT { x: 0, y: 0 };
    // SAFETY: a plain handle and a point of ours.
    let _ = unsafe { ClientToScreen(top, &raw mut origin) };
    crate::drag_hold::in_window((origin.x, origin.y), (at.x, at.y))
}

/// The target itself. `#[implement]` generates code that trips two
/// pedantic lints (`inline(always)` and `as` pointer casts); they are
/// allowed for the generated code only.
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod target {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::{Rc, Weak};

    use windows::Win32::Foundation::{HWND, POINTL};
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{
        DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
    };
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    use windows_core::{Ref, implement};

    use super::{Drag, Place};

    /// One window's target. A drag that carries files is answered Copy,
    /// as the web view library answered it, and told to the app; any
    /// other drag is answered None and told to nobody.
    #[implement(IDropTarget)]
    pub(super) struct Target {
        top: HWND,
        /// Weak on purpose: Windows can keep a target alive past the
        /// surface, and the app's side must not live on with it.
        tell: Weak<dyn Fn(Drag)>,
        /// The files the drag over this window carries, read once as it
        /// came in: a drop hands these on and asks the drag nothing more,
        /// so nothing can hold Windows up inside the drop.
        paths: RefCell<Vec<PathBuf>>,
        /// Where a dropped file is taken, shared with the surface.
        places: Rc<RefCell<Vec<Place>>>,
    }

    impl Target {
        pub(super) fn new(
            top: HWND,
            tell: Weak<dyn Fn(Drag)>,
            places: Rc<RefCell<Vec<Place>>>,
        ) -> Self {
            Self {
                top,
                tell,
                paths: RefCell::new(Vec::new()),
                places,
            }
        }

        fn say(&self, drag: Drag) {
            if let Some(tell) = self.tell.upgrade() {
                tell(drag);
            }
        }

        fn carries(&self) -> bool {
            !self.paths.borrow().is_empty()
        }

        /// Whether files let go at `at` (the page's pixels) are taken.
        fn taken(&self, at: (i32, i32)) -> bool {
            self.carries() && crate::drag_hold::taken_at(&self.places.borrow(), at)
        }

        /// Copy where a drop would be taken, None everywhere else.
        fn answer(effect: *mut DROPEFFECT, taken: bool) {
            if !effect.is_null() {
                // SAFETY: Windows' own out-value, checked for null.
                unsafe {
                    *effect = if taken {
                        DROPEFFECT_COPY
                    } else {
                        DROPEFFECT_NONE
                    };
                }
            }
        }
    }

    impl IDropTarget_Impl for Target_Impl {
        fn DragEnter(
            &self,
            data: Ref<'_, IDataObject>,
            _keys: MODIFIERKEYS_FLAGS,
            at: &POINTL,
            effect: *mut DROPEFFECT,
        ) -> windows_core::Result<()> {
            let paths = data.as_ref().map(super::paths_of).unwrap_or_default();
            // That Windows asked at all, and how many files there were:
            // never which. Without it a drag nobody was told of can't be
            // told from one that never came.
            tracing::debug!(
                files = paths.len(),
                "drop target: a drag came over one of the surface's windows"
            );
            self.paths.borrow_mut().clone_from(&paths);
            let (x, y) = super::place(self.top, at);
            if !paths.is_empty() {
                self.say(Drag::Enter { paths, x, y });
            }
            Target::answer(effect, self.taken((x, y)));
            Ok(())
        }

        fn DragOver(
            &self,
            _keys: MODIFIERKEYS_FLAGS,
            at: &POINTL,
            effect: *mut DROPEFFECT,
        ) -> windows_core::Result<()> {
            let (x, y) = super::place(self.top, at);
            if self.carries() {
                self.say(Drag::Over { x, y });
            }
            Target::answer(effect, self.taken((x, y)));
            Ok(())
        }

        fn DragLeave(&self) -> windows_core::Result<()> {
            let had = std::mem::take(&mut *self.paths.borrow_mut());
            if !had.is_empty() {
                self.say(Drag::Leave);
            }
            Ok(())
        }

        fn Drop(
            &self,
            _data: Ref<'_, IDataObject>,
            _keys: MODIFIERKEYS_FLAGS,
            at: &POINTL,
            effect: *mut DROPEFFECT,
        ) -> windows_core::Result<()> {
            let (x, y) = super::place(self.top, at);
            let taken = self.taken((x, y));
            Target::answer(effect, taken);
            // The paths read as the drag came in: nothing is asked of the
            // drag here, and nothing is done with the files. They are
            // handed on and Windows gets its answer at once.
            let paths = std::mem::take(&mut *self.paths.borrow_mut());
            if !paths.is_empty() {
                // Windows hands a drop over only where the last answer
                // was not None; one that came all the same, where nothing
                // takes a file, is a drag that ended.
                self.say(if taken {
                    Drag::Drop { paths, x, y }
                } else {
                    Drag::Leave
                });
            }
            Ok(())
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test may stop at the first surprise")]
mod tests {
    use std::path::{Path, PathBuf};

    use windows::Win32::Foundation::{GlobalFree, HGLOBAL, POINT};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, IDataObject};
    use windows::Win32::System::Memory::{
        GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    use windows::Win32::UI::Shell::{
        BHID_DataObject, DROPFILES, HDROP, IShellItem, SHCreateItemFromParsingName,
    };
    use windows::core::{BOOL, HSTRING};

    use super::{Whose, list_paths, paths_of, whose};

    /// A list of files as a drag carries it: Windows' header, then each
    /// path ended by a zero, then one zero more.
    fn list_of(paths: &[&str]) -> HGLOBAL {
        let head = size_of::<DROPFILES>();
        let mut names: Vec<u16> = Vec::new();
        for path in paths {
            names.extend(path.encode_utf16());
            names.push(0);
        }
        names.push(0);
        let header = DROPFILES {
            pFiles: u32::try_from(head).unwrap(),
            pt: POINT { x: 0, y: 0 },
            fNC: BOOL(0),
            fWide: BOOL(1),
        };
        // SAFETY: plain values; the block is freed by the test.
        let block =
            unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, head + names.len() * 2) }.unwrap();
        // SAFETY: the block made above; unlocked below.
        let at = unsafe { GlobalLock(block) }.cast::<u8>();
        // SAFETY: the header fits at the start of the block, which is at
        // least its size; unaligned, since a block promises no more.
        unsafe { at.cast::<DROPFILES>().write_unaligned(header) };
        // SAFETY: the header's end is inside the block, which was made
        // for the header and the names together.
        let after = unsafe { at.add(head) };
        // SAFETY: the names fit from there to the block's end, and the
        // two do not overlap.
        unsafe {
            std::ptr::copy_nonoverlapping(names.as_ptr().cast::<u8>(), after, names.len() * 2);
        }
        // SAFETY: matches the lock above.
        let _ = unsafe { GlobalUnlock(block) };
        block
    }

    fn read(paths: &[&str]) -> Vec<PathBuf> {
        let block = list_of(paths);
        let read = list_paths(HDROP(block.0));
        // SAFETY: the block from `list_of`, freed once.
        let _ = unsafe { GlobalFree(Some(block)) };
        read
    }

    #[test]
    fn a_list_of_files_is_read_path_by_path_in_its_order() {
        let long = format!(r"C:\deep\{}\note.txt", "folder".repeat(50));
        let paths = [r"C:\Users\Zoë\Über uns.txt", r"D:\a folder", long.as_str()];
        let read = read(&paths);
        assert_eq!(read, paths.map(PathBuf::from).to_vec());
        // Longer than the 260 characters old programs stop at.
        assert!(read[2].as_os_str().len() > 300);
    }

    #[test]
    fn only_our_own_windows_and_our_web_view_s_are_taken() {
        // This process is 100; the dock's web view runs in 200.
        assert_eq!(whose(100, 100, Some(200)), Whose::Ours);
        assert_eq!(whose(200, 100, Some(200)), Whose::WebView);
        // Another program's window, even under ours, is left alone.
        assert_eq!(whose(300, 100, Some(200)), Whose::Foreign);
        // Until the web view has said which process is its own, its
        // windows are nobody we know.
        assert_eq!(whose(200, 100, None), Whose::Foreign);
        assert_eq!(whose(100, 100, None), Whose::Ours);
    }

    #[test]
    fn a_list_with_nothing_in_it_gives_no_paths() {
        assert!(read(&[]).is_empty());
    }

    #[test]
    fn the_shell_s_own_data_object_for_a_file_gives_that_file() {
        // What a drag out of File Explorer carries (`shelf::drag_out`
        // hands out the same).
        // SAFETY: starts COM on this test's thread; never ended, the
        // thread ends with the test.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let file = std::env::temp_dir().join(format!("kaleo-drop-{}.txt", std::process::id()));
        std::fs::write(&file, "dropped").unwrap();
        let name = HSTRING::from(file.as_os_str());
        // SAFETY: a path that exists; Windows checks it.
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(&name, None) }.unwrap();
        // SAFETY: a plain COM call on the item made above.
        let data: IDataObject = unsafe { item.BindToHandler(None, &BHID_DataObject) }.unwrap();
        let read = paths_of(&data);
        let same = |a: &Path, b: &Path| {
            std::fs::canonicalize(a).unwrap() == std::fs::canonicalize(b).unwrap()
        };
        assert_eq!(read.len(), 1);
        assert!(same(&read[0], &file));
        drop(data);
        let _ = std::fs::remove_file(&file);
    }
}
