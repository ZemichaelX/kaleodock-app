//! What a press does with a file. Only one that a list gave has an id, and
//! none of this changes or deletes a file.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use kaleo_core::win::apps::shell;
use tauri_specta::Event;
use tracing::{info, warn};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IDataObject};
use windows::Win32::System::Ole::{
    OleFlushClipboard, OleInitialize, OleSetClipboard, OleUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    BHID_DataObject, FILEOPENDIALOGOPTIONS, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST,
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
    SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::found::{folders, known};
use super::{Which, is_program, pins};
use crate::local::com::Com;
use crate::local::cover;
use crate::local::ring;

/// The files dropped last, and when: the widget under them takes them.
static DROPPED: Mutex<(i64, Vec<PathBuf>)> = Mutex::new((0, Vec::new()));
/// How long they wait for it.
const WAIT: i64 = 5_000;
/// Larger than any screen's picture.
const PICTURE: u64 = 80_000_000;

/// The file with this id, if one of the lists has it.
fn file(id: &str) -> Option<PathBuf> {
    let path = PathBuf::from(id);
    let listed = pins::all().contains(&path)
        || [Which::Downloads, Which::Screenshots]
            .into_iter()
            .flat_map(folders)
            .any(|dir| path.parent() == Some(dir.as_path()))
        || super::recent::read()
            .list
            .iter()
            .any(|one| one.path == path);
    listed.then_some(path)
}

/// Opens it in its own app. A program among the downloads is shown in its
/// folder instead: one press must not run it.
pub fn open(id: &str) {
    let Some(path) = file(id) else { return };
    let _com = Com::enter();
    let download = known(&windows::Win32::UI::Shell::FOLDERID_Downloads)
        .is_some_and(|dir| path.starts_with(dir));
    let opened = if download && is_program(&path) {
        shell::show_in_folder(&path)
    } else {
        shell::open(&path.to_string_lossy(), path.parent(), false)
    };
    if let Err(err) = opened {
        warn!(%err, "files: not opened");
    }
}

/// Shows it selected in File Explorer.
pub fn show(id: &str) {
    let Some(path) = file(id) else { return };
    let _com = Com::enter();
    if let Err(err) = shell::show_in_folder(&path) {
        warn!(%err, "files: its folder didn't open");
    }
}

pub fn open_folder(which: Which) {
    let Some(dir) = folders(which).into_iter().next() else {
        return;
    };
    let _com = Com::enter();
    if let Err(err) = shell::open(&dir.to_string_lossy(), None, false) {
        warn!(%err, "files: the folder didn't open");
    }
}

/// Puts the file on the clipboard, as Copy in File Explorer does.
pub fn copy(id: &str) -> bool {
    let Some(path) = file(id) else { return false };
    // SAFETY: a plain call, undone below when it worked.
    let entered = unsafe { OleInitialize(None) };
    let copied = on_clipboard(&path);
    if entered.is_ok() {
        // SAFETY: entered above, on this same thread.
        unsafe { OleUninitialize() };
    }
    if let Err(err) = &copied {
        warn!(%err, "files: not copied");
    }
    copied.is_ok()
}

fn on_clipboard(path: &Path) -> windows::core::Result<()> {
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: a string that outlives the call.
    let item: IShellItem = unsafe { SHCreateItemFromParsingName(&name, None) }?;
    // SAFETY: a static id on a live item.
    let data: IDataObject = unsafe { item.BindToHandler(None, &BHID_DataObject) }?;
    // SAFETY: a live object, on a thread with OLE.
    unsafe { OleSetClipboard(&data) }?;
    // SAFETY: as above; it stays after this thread ends.
    unsafe { OleFlushClipboard() }
}

/// A smaller copy of a screenshot as a `data:` URL, its shorter side at
/// least `side`, and the size of the real one.
pub fn picture(id: &str, side: u32) -> Option<(String, u32, u32)> {
    let path = file(id)?;
    let small = path.metadata().ok()?.len() <= PICTURE;
    if !small {
        return None;
    }
    let _com = Com::enter();
    cover::of_file(&path, side.clamp(64, 400))
}

/// Files were dropped on the widgets at a place on their page.
pub fn dropped(app: &tauri::AppHandle, paths: &[PathBuf], x: f64, y: f64) {
    if paths.is_empty() {
        return;
    }
    *DROPPED.lock().unwrap_or_else(PoisonError::into_inner) = (ring::now(), paths.to_vec());
    let _ = crate::ipc::FilesDropped { x, y }.emit(app);
}

/// What was just dropped, for the widget under it.
pub fn take_dropped() -> Vec<PathBuf> {
    let (at, paths) = std::mem::take(&mut *DROPPED.lock().unwrap_or_else(PoisonError::into_inner));
    if ring::now() - at <= WAIT {
        paths
    } else {
        Vec::new()
    }
}

/// The Pinned files widget under the drop takes what was dropped.
pub fn pin_dropped() {
    let paths = take_dropped();
    if !paths.is_empty() {
        info!(files = paths.len(), "pinned files: dropped");
        pins::add(paths);
    }
}

/// Lets the user pick files in Windows' own dialog, and pins them.
pub fn pin_picked() {
    let _com = Com::enter();
    match pick(w!("Pin files"), w!("Pin"), FOS_ALLOWMULTISELECT, &[]) {
        Ok(paths) => pins::add(paths),
        // Cancel is an error to Windows.
        Err(err) => tracing::debug!(%err, "pinned files: none picked"),
    }
}

/// Lets the user pick one picture; an error when they pick none.
pub fn pick_picture() -> windows::core::Result<Option<PathBuf>> {
    let kinds = [COMDLG_FILTERSPEC {
        pszName: w!("Pictures"),
        pszSpec: w!(
            "*.png;*.jpg;*.jpeg;*.jfif;*.webp;*.bmp;*.gif;*.tif;*.tiff;*.heic;*.heif;*.avif;*.ico"
        ),
    }];
    let paths = pick(
        w!("Pick a reference image"),
        w!("Use"),
        FILEOPENDIALOGOPTIONS(0),
        &kinds,
    )?;
    Ok(paths.into_iter().next())
}

/// Lets the user pick a folder; an error when they pick none.
pub fn pick_folder() -> windows::core::Result<Option<PathBuf>> {
    let paths = pick(w!("Watch a folder"), w!("Watch"), FOS_PICKFOLDERS, &[])?;
    Ok(paths.into_iter().next())
}

fn pick(
    title: PCWSTR,
    does: PCWSTR,
    how: FILEOPENDIALOGOPTIONS,
    kinds: &[COMDLG_FILTERSPEC],
) -> windows::core::Result<Vec<PathBuf>> {
    // SAFETY: plain creation on a thread with COM.
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }?;
    let options = FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | how;
    // SAFETY: a live dialog.
    unsafe { dialog.SetOptions(options) }?;
    // SAFETY: a static string.
    unsafe { dialog.SetTitle(title) }?;
    // SAFETY: as above.
    unsafe { dialog.SetOkButtonLabel(does) }?;
    if !kinds.is_empty() {
        // SAFETY: static strings in a slice that outlives the call.
        unsafe { dialog.SetFileTypes(kinds) }?;
    }
    // SAFETY: a live dialog, with no window of ours above it.
    unsafe { dialog.Show(None) }?;
    // SAFETY: it closed with a choice.
    let items = unsafe { dialog.GetResults() }?;
    // SAFETY: a live list.
    let count = unsafe { items.GetCount() }?;
    let mut paths = Vec::new();
    for index in 0..count {
        // SAFETY: an index the list has.
        let item = unsafe { items.GetItemAt(index) }?;
        // SAFETY: a live item; the string is ours to free.
        let raw = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }?;
        // SAFETY: a string from Windows, which ends with a zero.
        let path = unsafe { raw.to_string() };
        // SAFETY: made by COM for us, freed once.
        unsafe {
            windows::Win32::System::Com::CoTaskMemFree(Some(raw.0.cast_const().cast()));
        };
        paths.extend(path.ok().map(PathBuf::from));
    }
    Ok(paths)
}

pub fn unpin(id: &str) {
    pins::remove(Path::new(id));
}
