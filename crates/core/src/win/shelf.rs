//! The File shelf's two Windows calls (docs/file-shelf.md): carrying a
//! parked file out as a drag, and the shell's small picture of a file.
//!
//! Neither changes anything in Windows. A drag offers the file as a copy
//! or a link only, never a move, so the file stays where it is whatever
//! takes it. The picture is the one Explorer shows; none is made that the
//! shell does not already have a way to make.

use std::path::Path;

use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, SIZE};
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, IDataObject,
};
use windows::Win32::System::Ole::{
    DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, DoDragDrop, IDropSource, OleInitialize,
    OleUninitialize,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::{
    BHID_DataObject, IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName,
    SIIGBF_THUMBNAILONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
use windows::core::{HSTRING, Interface};

use super::apps::shell::bitmap_png;
use crate::shelf::{MouseButton, drag_button};

/// How a drag out of the shelf ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dragged {
    /// Something took the file, as a copy or a link.
    Taken,
    /// Let go over nothing that takes files, or Esc.
    Cancelled,
    /// The button was up before the drag could start: nothing was begun.
    NotHeld,
}

/// The drag's side of the conversation with Windows. `#[implement]`
/// generates code that trips two pedantic lints (`inline(always)` and `as`
/// pointer casts); they are allowed for the generated code only.
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod source {
    use windows::Win32::Foundation::{
        DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK,
    };
    use windows::Win32::System::Ole::{DROPEFFECT, IDropSource, IDropSource_Impl};
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    use windows::core::{BOOL, HRESULT};
    use windows_core::implement;

    /// The source of a drag with the mouse's main button: it goes on while the
    /// button is held, drops when it is let go, and stops on Esc.
    ///
    /// The button is read from the mouse itself, not from the key state
    /// Windows passes: that one is the dragging thread's own, and a thread
    /// made for the drag has never seen the button go down.
    #[implement(IDropSource)]
    pub(super) struct LeftButtonDrag;

    impl IDropSource_Impl for LeftButtonDrag_Impl {
        fn QueryContinueDrag(&self, escape: BOOL, _keys: MODIFIERKEYS_FLAGS) -> HRESULT {
            if !super::drag_button_held() {
                DRAGDROP_S_DROP
            } else if escape.as_bool() {
                DRAGDROP_S_CANCEL
            } else {
                S_OK
            }
        }

        fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
            // Windows' own pointers for copy, link and "not here".
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }
}

fn item<T: Interface>(path: &Path) -> windows::core::Result<T> {
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: `name` is a valid string for the duration of the call.
    unsafe { SHCreateItemFromParsingName(&name, None) }
}

/// Whether the button that drags is held right now: the left one, or
/// the right one where the user swapped the mouse buttons. Windows gives
/// a held button by its physical side, so the swap is asked for each
/// time.
#[must_use]
pub fn drag_button_held() -> bool {
    // SAFETY: reads one system setting; no pointers.
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let key = match drag_button(swapped) {
        MouseButton::Left => VK_LBUTTON,
        MouseButton::Right => VK_RBUTTON,
    };
    // SAFETY: reads the key's state; no pointers.
    let state = unsafe { GetAsyncKeyState(i32::from(key.0)) };
    state < 0
}

/// Carries the file at `path` out as a drag with the mouse's main button
/// (the right one where the user swapped the buttons),
/// offered as a copy or a link, until it is dropped or cancelled. The file
/// is never moved.
///
/// Call it on a thread of its own, never the UI thread: it returns only
/// when the drag ends, and the UI thread must go on answering meanwhile.
/// It starts OLE on the calling thread and ends it again, and shares
/// nothing with the UI thread.
///
/// Only give it a path the shelf itself gave (`shelf::drag_path`): this
/// function hands out whatever file it is given.
///
/// Two things guard against a drop nobody meant:
/// - If the button is no longer held when this is called, nothing is
///   begun. A drag started then would drop the file at once on whatever
///   lies under the pointer.
/// - While it runs, whether the button is still held is read from the
///   mouse itself (`GetAsyncKeyState`), since the key state Windows
///   passes is this thread's own and it has never seen the button go
///   down.
///
/// # Errors
///
/// When OLE can't be started on this thread, or the shell can't give the
/// file as something to drag (it is gone, or the path is not one the
/// shell knows).
pub fn drag_out(path: &Path) -> windows::core::Result<Dragged> {
    // SAFETY: starts OLE (and with it COM, apartment-threaded) on this
    // thread; ended below on every path after this line.
    unsafe { OleInitialize(None) }?;
    let ended = drag_with_ole(path);
    // SAFETY: matches the OleInitialize above, on the same thread.
    unsafe { OleUninitialize() };
    ended
}

/// The drag itself, on a thread where OLE is started.
fn drag_with_ole(path: &Path) -> windows::core::Result<Dragged> {
    if !drag_button_held() {
        return Ok(Dragged::NotHeld);
    }
    let file: IShellItem = item(path)?;
    // SAFETY: plain COM call on a valid item; the handler asked for is the
    // shell's own data object for it, which carries the file as CF_HDROP.
    let data: IDataObject = unsafe { file.BindToHandler(None, &BHID_DataObject) }?;
    let source: IDropSource = source::LeftButtonDrag.into();
    let mut effect = DROPEFFECT_NONE;
    // SAFETY: `data` and `source` are valid COM objects that outlive the
    // call, and `effect` outlives it too. OLE is started on this thread.
    // The call returns when the drag has ended.
    let ended = unsafe {
        DoDragDrop(
            &data,
            &source,
            DROPEFFECT_COPY | DROPEFFECT_LINK,
            &raw mut effect,
        )
    };
    if ended == DRAGDROP_S_DROP {
        Ok(if effect == DROPEFFECT_NONE {
            Dragged::Cancelled
        } else {
            Dragged::Taken
        })
    } else if ended == DRAGDROP_S_CANCEL {
        Ok(Dragged::Cancelled)
    } else {
        // S_OK is not an answer DoDragDrop gives; an error is.
        ended.ok().map(|()| Dragged::Cancelled)
    }
}

/// The shell's picture of the file at `path`, at most `px` square, as a
/// PNG: the thumbnail Explorer shows for a picture. `None` where the shell
/// has no thumbnail for it (it is then shown by its kind's icon).
///
/// Call it off the UI thread: the shell may have to make the thumbnail,
/// which can take a moment for a large picture or a slow drive. It starts
/// COM on the calling thread for the length of the call if the thread has
/// not.
#[must_use]
pub fn picture(path: &Path, px: u32) -> Option<Vec<u8>> {
    let side = i32::try_from(px).ok()?;
    // SAFETY: starts COM on this thread; undone below if this call did it.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let png = item::<IShellItemImageFactory>(path)
        .ok()
        .and_then(|factory| {
            // SAFETY: plain COM call; the bitmap is ours to delete.
            let bitmap =
                unsafe { factory.GetImage(SIZE { cx: side, cy: side }, SIIGBF_THUMBNAILONLY) }
                    .ok()?;
            let png = bitmap_png(bitmap);
            // SAFETY: `bitmap` came from GetImage and is deleted once here.
            let _ = unsafe { DeleteObject(bitmap.into()) };
            png
        });
    if com {
        // SAFETY: matches the CoInitializeEx above, on the same thread.
        unsafe { CoUninitialize() };
    }
    png
}
