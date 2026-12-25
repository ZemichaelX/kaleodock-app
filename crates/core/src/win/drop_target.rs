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
//! - Only windows of this process under the surface's top window. The
//!   browser's own windows are never touched.
//! - What sits on such a window comes off first (it is what refuses the
//!   drag) and ours goes on. On leaving, only what we registered is taken
//!   off, and only from windows that are still there.
//! - One line in the log when what the windows answered changes; no path
//!   and no file name in any line, ever.
//! - Everything here runs on the UI thread: Windows calls a target on the
//!   thread that registered it.

use std::cell::RefCell;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::rc::Rc;

use tracing::info;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{
    CoTaskMemFree, DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    CF_HDROP, IDropTarget, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::{
    DragQueryFileW, HDROP, IShellItemArray, SHCreateShellItemArrayFromDataObject, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetWindowThreadProcessId, IsChild,
};
use windows::core::BOOL;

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

/// The surface's windows that take a drag for Kaleo. Kept for as long as
/// the surface lives; letting it go takes Kaleo's targets off again.
pub struct Taken {
    top: HWND,
    tell: Rc<dyn Fn(Drag)>,
    ours: RefCell<Vec<(HWND, IDropTarget)>>,
    said: RefCell<String>,
}

impl Taken {
    /// Kaleo's target on every window of this process under `top`, which
    /// is told to `tell`. UI thread.
    pub fn new(top: HWND, tell: impl Fn(Drag) + 'static) -> Self {
        let taken = Self {
            top,
            tell: Rc::new(tell),
            ours: RefCell::new(Vec::new()),
            said: RefCell::new(String::new()),
        };
        taken.look_again();
        taken
    }

    /// Looks at the surface's windows again and puts Kaleo's target on
    /// each: on a window made since, and once more on one that had it,
    /// since whatever replaced it there cannot be told from outside. For
    /// the moments the windows can have changed (the web view is built,
    /// its page has loaded, the surface is shown). UI thread.
    pub fn look_again(&self) {
        let windows = own_windows(self.top);
        let mut ours = self.ours.borrow_mut();
        // A window that is gone took its registration with it.
        ours.retain(|(hwnd, _)| windows.contains(hwnd));
        let mut answers = Vec::with_capacity(windows.len());
        for hwnd in windows {
            let at = ours.iter().position(|(have, _)| *have == hwnd);
            let target: IDropTarget = match at {
                Some(at) => ours[at].1.clone(),
                None => target::Target::new(self.top, Rc::downgrade(&self.tell)).into(),
            };
            // SAFETY: a window of this process, on the thread that owns
            // it; Windows checks the handle. Whatever is registered there
            // comes off, which is what makes room for ours.
            let was = unsafe { RevokeDragDrop(hwnd) };
            // SAFETY: as above; `target` is a live COM object, and Windows
            // keeps its own reference to it while it is registered.
            let now = unsafe { RegisterDragDrop(hwnd, &target) };
            answers.push(format!(
                "{} {} {}",
                class_of(hwnd),
                if was.is_ok() { "taken" } else { "free" },
                match &now {
                    Ok(()) => "ours".to_owned(),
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
        let mut said = self.said.borrow_mut();
        if *said != line {
            info!(
                windows = answers.len(),
                ours = ours.len(),
                each = %line,
                "drop target: the surface's own windows take a file drag for Kaleo"
            );
            *said = line;
        }
    }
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

/// The windows under `top` that belong to this process, in the order
/// Windows lists them.
fn own_windows(top: HWND) -> Vec<HWND> {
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
    // SAFETY: takes no arguments.
    let here = unsafe { GetCurrentProcessId() };
    found.retain(|hwnd| {
        let mut process = 0u32;
        // SAFETY: a plain handle and an out-value of ours.
        unsafe { GetWindowThreadProcessId(*hwnd, Some(&raw mut process)) };
        process == here
    });
    found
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
        let files = HDROP(unsafe { medium.u.hGlobal }.0);
        // SAFETY: a list of files from the call above; the index of all
        // ones asks how many there are.
        let count = unsafe { DragQueryFileW(files, u32::MAX, None) };
        for at in 0..count {
            // SAFETY: as above; without a buffer it says the length.
            let len = unsafe { DragQueryFileW(files, at, None) } as usize;
            let mut name = vec![0u16; len + 1];
            // SAFETY: as above, with a buffer of that length and its end.
            let got = unsafe { DragQueryFileW(files, at, Some(&mut name)) } as usize;
            paths.push(PathBuf::from(OsString::from_wide(&name[..got.min(len)])));
        }
        // SAFETY: the medium from GetData above, released once.
        unsafe { ReleaseStgMedium(&raw mut medium) };
    }
    if paths.is_empty() {
        paths = shell_paths(data);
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

/// Where a drag is, in the top window's own pixels.
fn place(top: HWND, at: &POINTL) -> (i32, i32) {
    let mut point = POINT { x: at.x, y: at.y };
    // SAFETY: a plain handle and a point of ours.
    let _ = unsafe { ScreenToClient(top, &raw mut point) };
    (point.x, point.y)
}

/// The target itself. `#[implement]` generates code that trips two
/// pedantic lints (`inline(always)` and `as` pointer casts); they are
/// allowed for the generated code only.
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod target {
    use std::cell::Cell;
    use std::rc::Weak;

    use windows::Win32::Foundation::{HWND, POINTL};
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{
        DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
    };
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    use windows_core::{Ref, implement};

    use super::Drag;

    /// One window's target. A drag that carries files is answered Copy,
    /// as the web view library answered it, and told to the app; any
    /// other drag is answered None and told to nobody.
    #[implement(IDropTarget)]
    pub(super) struct Target {
        top: HWND,
        /// Weak on purpose: Windows can keep a target alive past the
        /// surface, and the app's side must not live on with it.
        tell: Weak<dyn Fn(Drag)>,
        /// The drag over this window now carries files.
        files: Cell<bool>,
    }

    impl Target {
        pub(super) fn new(top: HWND, tell: Weak<dyn Fn(Drag)>) -> Self {
            Self {
                top,
                tell,
                files: Cell::new(false),
            }
        }

        fn say(&self, drag: Drag) {
            if let Some(tell) = self.tell.upgrade() {
                tell(drag);
            }
        }

        fn answer(&self, effect: *mut DROPEFFECT) {
            if !effect.is_null() {
                // SAFETY: Windows' own out-value, checked for null.
                unsafe {
                    *effect = if self.files.get() {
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
            self.files.set(!paths.is_empty());
            if self.files.get() {
                let (x, y) = super::place(self.top, at);
                self.say(Drag::Enter { paths, x, y });
            }
            self.answer(effect);
            Ok(())
        }

        fn DragOver(
            &self,
            _keys: MODIFIERKEYS_FLAGS,
            at: &POINTL,
            effect: *mut DROPEFFECT,
        ) -> windows_core::Result<()> {
            if self.files.get() {
                let (x, y) = super::place(self.top, at);
                self.say(Drag::Over { x, y });
            }
            self.answer(effect);
            Ok(())
        }

        fn DragLeave(&self) -> windows_core::Result<()> {
            if self.files.replace(false) {
                self.say(Drag::Leave);
            }
            Ok(())
        }

        fn Drop(
            &self,
            data: Ref<'_, IDataObject>,
            _keys: MODIFIERKEYS_FLAGS,
            at: &POINTL,
            effect: *mut DROPEFFECT,
        ) -> windows_core::Result<()> {
            self.answer(effect);
            if self.files.replace(false) {
                let paths = data.as_ref().map(super::paths_of).unwrap_or_default();
                let (x, y) = super::place(self.top, at);
                self.say(Drag::Drop { paths, x, y });
            }
            Ok(())
        }
    }
}
