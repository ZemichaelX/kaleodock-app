//! An app's jump list, as the Windows 11 taskbar shows it: the items the
//! user pinned, the app's own categories and its known ones (Recent,
//! Frequent), and the app's Tasks. Read only: nothing here writes a file,
//! the registry or Explorer.
//!
//! Recent and Frequent come from `IApplicationDocumentLists`. Pinned items,
//! the app's own categories and its Tasks have no API, so they are read
//! from the taskbar's files (see `kaleo_core::jumplist`): each file is
//! copied into memory (a few MB at most) and read there, the compound file
//! through `StgOpenStorageOnILockBytes`, each shortcut through the shell's
//! own `IShellLinkW` loaded from a memory stream. A file in a layout this
//! doesn't know gives fewer items, never wrong ones. Runs on the apps
//! thread, within a time budget; never logs what the items are.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, GetDriveTypeW, WIN32_FIND_DATAW,
};
use windows::Win32::System::Com::StructuredStorage::{
    CreateILockBytesOnHGlobal, IStorage, StgOpenStorageOnILockBytes,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    IPersistStream, STGM_READ, STGM_SHARE_EXCLUSIVE,
};
use windows::Win32::System::SystemServices::{SFGAO_FOLDER, SFGAO_STREAM};
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    ADLT_FREQUENT, ADLT_RECENT, APPDOCLISTTYPE, ApplicationDocumentLists, FOLDERID_Recent,
    IApplicationDocumentLists, ILFree, IShellItem, IShellLinkW, KF_FLAG_DEFAULT,
    SHCreateItemFromIDList, SHCreateMemStream, SHGetKnownFolderPath, SHLoadIndirectString,
    SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY, SLGP_RAWPATH, ShellLink,
};
use windows::core::{HSTRING, Interface};

use super::shell::{display_name, execute, expand, take_string};
use super::windows::property_string;
use crate::jumplist::{
    Category, ItemKind, Known, app_id_hash, custom_destinations, drive_root, is_unc, item_kind,
    last_part, looks_like_folder, pinned_streams,
};
use crate::one_read::Reads;
use crate::outside;

/// The most items shown: pinned, in each category, and tasks.
const MAX_PINNED: usize = 20;
const MAX_GROUP: u32 = 10;
const MAX_TASKS: usize = 16;
/// The largest files and streams read; real ones are a few KB.
const MAX_AUTOMATIC_BYTES: u64 = 8 << 20;
const MAX_CUSTOM_BYTES: u64 = 4 << 20;
const MAX_STREAM_BYTES: usize = 1 << 20;

/// What an app's jump list holds, top to bottom.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JumpList {
    pub pinned: Vec<JumpItem>,
    /// Recent, Frequent and the app's own categories, in the app's order.
    pub groups: Vec<JumpGroup>,
    pub tasks: Vec<JumpItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpGroup {
    pub heading: String,
    pub items: Vec<JumpItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpItem {
    pub name: String,
    pub kind: ItemKind,
    pub open: JumpOpen,
}

/// What choosing an item opens: a file, folder or `shell:` name, or a
/// program with its arguments and working directory (empty when none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpOpen {
    pub file: String,
    pub arguments: String,
    pub directory: String,
}

impl JumpOpen {
    fn key(&self) -> String {
        format!(
            "{}\n{}",
            self.file.to_lowercase(),
            self.arguments.to_lowercase()
        )
    }
}

/// Opens an item as the taskbar's jump list does. Blocks until the shell
/// has started it.
pub fn open(item: &JumpOpen) -> windows::core::Result<()> {
    let arguments = Some(item.arguments.as_str()).filter(|text| !text.is_empty());
    let directory = Some(item.directory.as_str())
        .filter(|text| !text.is_empty())
        .map(Path::new);
    execute(&item.file, arguments, directory, false)
}

/// The reads of jump lists that are going, one per app at most.
static READS: LazyLock<Reads<JumpList>> = LazyLock::new(Reads::default);

/// The jump list of the app with this `AppUserModelID`, if Windows hands
/// it over within `wait`; `None` when it doesn't, and the menu opens
/// without it. Never on the caller's thread: Windows reads the list, and a
/// recent file on a network share that no longer answers can hold that
/// read for as long as Windows waits for the share (KD-281: the read ran
/// on the apps thread, the menu never opened, and every other click on the
/// dock waited behind it). A read that is still going for this app is
/// waited on; a second one is never started beside it.
#[must_use]
pub fn read_within(app_id: &str, wait: Duration) -> Option<JumpList> {
    let id = app_id.to_owned();
    READS.read(app_id, wait, move || {
        // SAFETY: first COM call on a fresh thread that ends after the read.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        read(&id, Instant::now() + wait)
    })
}

/// Whether `path` is on another computer: a UNC path, or a drive Windows
/// has as a network drive. `GetDriveTypeW` asks this PC about the drive
/// letter; it does not go to the network.
fn on_network(path: &str) -> bool {
    /// `GetDriveTypeW`: a network drive.
    const DRIVE_REMOTE: u32 = 4;
    is_unc(path)
        || drive_root(path).is_some_and(|root| {
            // SAFETY: plain call with a NUL-terminated string.
            let kind = unsafe { GetDriveTypeW(&HSTRING::from(root.as_str())) };
            kind == DRIVE_REMOTE
        })
}

/// The jump list of the app with this `AppUserModelID`. Stops loading items
/// once `deadline` passes.
fn read(app_id: &str, deadline: Instant) -> JumpList {
    let mut list = JumpList::default();
    let Some(folder) = recent_folder() else {
        list.groups.push(known(app_id, Known::Recent));
        return list;
    };
    let hash = app_id_hash(app_id);
    let automatic = folder
        .join("AutomaticDestinations")
        .join(format!("{hash}.automaticDestinations-ms"));
    list.pinned = pinned(&automatic, deadline);
    let custom = folder
        .join("CustomDestinations")
        .join(format!("{hash}.customDestinations-ms"));
    match read_capped(&custom, MAX_CUSTOM_BYTES) {
        // No list of its own: Windows shows Recent.
        None => list.groups.push(known(app_id, Known::Recent)),
        Some(bytes) => {
            let custom = custom_destinations(&bytes);
            for category in custom.categories {
                add(&mut list, app_id, category, deadline);
            }
            // Part of the file unread: Recent may be in the part not read.
            if !custom.complete && !list.groups.iter().any(|group| group.heading == "Recent") {
                list.groups.push(known(app_id, Known::Recent));
            }
        }
    }
    // A pinned item shows only under Pinned, as on the taskbar.
    let pinned: Vec<String> = list.pinned.iter().map(|item| item.open.key()).collect();
    for group in &mut list.groups {
        group
            .items
            .retain(|item| !pinned.contains(&item.open.key()));
    }
    list.groups.retain(|group| !group.items.is_empty());
    list
}

fn add(list: &mut JumpList, app_id: &str, category: Category<'_>, deadline: Instant) {
    match category {
        Category::Custom { name, links } => {
            let items: Vec<JumpItem> = links
                .into_iter()
                .take_while(|_| Instant::now() < deadline)
                .filter_map(|bytes| link_item(bytes, false))
                .take(usize::try_from(MAX_GROUP).unwrap_or(usize::MAX))
                .collect();
            list.groups.push(JumpGroup {
                heading: indirect(&name),
                items,
            });
        }
        Category::Known(which) => {
            let heading = heading(which);
            if !list.groups.iter().any(|group| group.heading == heading) {
                list.groups.push(known(app_id, which));
            }
        }
        Category::Tasks(links) => {
            let room = MAX_TASKS.saturating_sub(list.tasks.len());
            let tasks = links
                .into_iter()
                .take_while(|_| Instant::now() < deadline)
                .filter_map(|bytes| link_item(bytes, true))
                .take(room);
            list.tasks.extend(tasks);
        }
    }
}

fn heading(which: Known) -> &'static str {
    match which {
        Known::Recent => "Recent",
        Known::Frequent => "Frequent",
    }
}

/// A list Windows keeps for the app, newest or most used first.
fn known(app_id: &str, which: Known) -> JumpGroup {
    let kind = match which {
        Known::Recent => ADLT_RECENT,
        Known::Frequent => ADLT_FREQUENT,
    };
    JumpGroup {
        heading: heading(which).to_owned(),
        items: document_list(app_id, kind, MAX_GROUP),
    }
}

/// The items `IApplicationDocumentLists` keeps for the app.
fn document_list(app_id: &str, kind: APPDOCLISTTYPE, max: u32) -> Vec<JumpItem> {
    // SAFETY: plain COM creation on a thread with COM.
    let lists: windows::core::Result<IApplicationDocumentLists> =
        unsafe { CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER) };
    let Ok(lists) = lists else { return Vec::new() };
    // SAFETY: plain COM call with a valid string.
    if unsafe { lists.SetAppID(&HSTRING::from(app_id)) }.is_err() {
        return Vec::new();
    }
    // SAFETY: plain COM call.
    let array: windows::core::Result<IObjectArray> = unsafe { lists.GetList(kind, max) };
    let Ok(array) = array else { return Vec::new() };
    // SAFETY: plain COM call.
    let count = unsafe { array.GetCount() }.unwrap_or(0);
    (0..count)
        .filter_map(|at| {
            // SAFETY: `at` is below the array's count. Links (tasks) are
            // not shell items and are skipped.
            let item: IShellItem = unsafe { array.GetAt(at) }.ok()?;
            // The path is in the item itself. Its name and whether it is
            // a folder are questions to the file's own folder: for one on
            // a network share they are not asked, and its path answers.
            let file = display_name(&item, SIGDN_DESKTOPABSOLUTEPARSING)?;
            let (name, folder) = if on_network(&file) {
                (last_part(&file).to_owned(), looks_like_folder(&file))
            } else {
                (display_name(&item, SIGDN_NORMALDISPLAY)?, is_folder(&item))
            };
            Some(JumpItem {
                name,
                kind: item_kind(&file, "", folder, false),
                open: JumpOpen {
                    file,
                    arguments: String::new(),
                    directory: String::new(),
                },
            })
        })
        .collect()
}

fn is_folder(item: &IShellItem) -> bool {
    // SAFETY: plain COM call on a valid item.
    let flags = unsafe { item.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM) }.unwrap_or_default();
    // A zip file is both: it opens as a file.
    flags.contains(SFGAO_FOLDER) && !flags.contains(SFGAO_STREAM)
}

/// `%APPDATA%\Microsoft\Windows\Recent`, where the jump list files are.
fn recent_folder() -> Option<PathBuf> {
    // SAFETY: plain call; the string is freed by `take_string`.
    let path = unsafe { SHGetKnownFolderPath(&FOLDERID_Recent, KF_FLAG_DEFAULT, None) }.ok()?;
    take_string(path).map(PathBuf::from)
}

/// A whole file, if it is there and no larger than `cap`. Opened for
/// reading only, sharing with the taskbar, which may be writing it.
fn read_capped(path: &Path, cap: u64) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > cap {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(cap.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    (u64::try_from(bytes.len()).ok()? <= cap).then_some(bytes)
}

/// The pinned items of an automatic destinations file, in pinned order.
fn pinned(path: &Path, deadline: Instant) -> Vec<JumpItem> {
    let Some(bytes) = read_capped(path, MAX_AUTOMATIC_BYTES) else {
        return Vec::new();
    };
    let Some(storage) = open_storage(&bytes) else {
        return Vec::new();
    };
    let Some(dest_list) = stream_bytes(&storage, "DestList") else {
        return Vec::new();
    };
    pinned_streams(&dest_list)
        .iter()
        .take(MAX_PINNED)
        .take_while(|_| Instant::now() < deadline)
        .filter_map(|name| stream_bytes(&storage, name))
        .filter_map(|link| link_item(&link, false))
        .collect()
}

/// A compound file read from memory: a copy, so the taskbar's own file is
/// never opened as one.
fn open_storage(bytes: &[u8]) -> Option<IStorage> {
    let len = u32::try_from(bytes.len()).ok()?;
    // SAFETY: plain call; the memory is freed when the object goes.
    let memory = unsafe { CreateILockBytesOnHGlobal(None, true) }.ok()?;
    let mut written = 0u32;
    // SAFETY: `bytes` holds `len` bytes and `written` is a valid
    // out-pointer; both outlive the call.
    unsafe { memory.WriteAt(0, bytes.as_ptr().cast(), len, Some(&raw mut written)) }.ok()?;
    if written != len {
        return None;
    }
    // SAFETY: plain call on our own copy, read only.
    unsafe {
        StgOpenStorageOnILockBytes(&memory, None, STGM_READ | STGM_SHARE_EXCLUSIVE, None, None)
    }
    .ok()
}

/// A stream of the compound file, up to [`MAX_STREAM_BYTES`].
fn stream_bytes(storage: &IStorage, name: &str) -> Option<Vec<u8>> {
    // SAFETY: plain COM call; the name outlives it.
    let stream = unsafe {
        storage.OpenStream(
            &HSTRING::from(name),
            None,
            STGM_READ | STGM_SHARE_EXCLUSIVE,
            0,
        )
    }
    .ok()?;
    let mut out = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    let size = u32::try_from(chunk.len()).ok()?;
    loop {
        let mut read = 0u32;
        // SAFETY: `chunk` holds `size` bytes and `read` is a valid
        // out-pointer; both outlive the call.
        let status = unsafe { stream.Read(chunk.as_mut_ptr().cast(), size, Some(&raw mut read)) };
        if status.is_err() {
            return None;
        }
        let read = usize::try_from(read).ok()?.min(chunk.len());
        if read == 0 {
            return Some(out);
        }
        out.extend_from_slice(&chunk[..read]);
        if out.len() > MAX_STREAM_BYTES {
            return None;
        }
    }
}

/// A serialized shortcut, loaded by the shell from memory.
fn load_link(bytes: &[u8]) -> Option<IShellLinkW> {
    // SAFETY: the stream copies `bytes`.
    let stream = unsafe { SHCreateMemStream(Some(bytes)) }?;
    // SAFETY: plain COM creation on a thread with COM.
    let link: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let persist: IPersistStream = link.cast().ok()?;
    // SAFETY: plain COM call; the stream outlives it.
    unsafe { persist.Load(&stream) }.ok()?;
    Some(link)
}

/// A NUL-terminated string the shell wrote into `buffer`.
fn buffer_string(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// The item a shortcut stands for: its name, what it opens and its kind.
/// A task needs a title (separators have none).
fn link_item(bytes: &[u8], task: bool) -> Option<JumpItem> {
    let link = load_link(bytes)?;
    let title = link
        .cast::<IPropertyStore>()
        .ok()
        .and_then(|store| property_string(&store, &PKEY_Title))
        .map(|title| indirect(&title))
        .filter(|title| !title.trim().is_empty());
    if task && title.is_none() {
        return None;
    }
    let mut find = WIN32_FIND_DATAW::default();
    let mut buffer = vec![0u16; 2048];
    // SAFETY: `buffer` and `find` are valid buffers that outlive the call.
    let path = unsafe { link.GetPath(&mut buffer, &raw mut find, SLGP_RAWPATH.0 as u32) }
        .ok()
        .map(|()| expand(&buffer_string(&buffer)))
        .filter(|path| !path.is_empty());
    buffer.fill(0);
    // SAFETY: `buffer` is a valid buffer that outlives the call.
    let arguments = unsafe { link.GetArguments(&mut buffer) }
        .map(|()| buffer_string(&buffer))
        .unwrap_or_default();
    buffer.fill(0);
    // SAFETY: as above.
    let directory = unsafe { link.GetWorkingDirectory(&mut buffer) }
        .map(|()| expand(&buffer_string(&buffer)))
        .unwrap_or_default();
    // A shortcut to something on a network share: nothing is asked about
    // its target, and what the shortcut itself keeps answers (KD-281).
    let remote = path.as_deref().is_some_and(on_network);
    let item = if remote { None } else { link_target(&link) };
    let file = path.or_else(|| {
        item.as_ref()
            .and_then(|item| display_name(item, SIGDN_DESKTOPABSOLUTEPARSING))
    })?;
    // A target known only by its ID list may be on a share too.
    let item = item.filter(|_| !on_network(&file));
    let folder = find.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0
        || item.as_ref().is_some_and(is_folder);
    let name = title
        .or_else(|| {
            item.as_ref()
                .and_then(|item| display_name(item, SIGDN_NORMALDISPLAY))
        })
        .or_else(|| {
            Path::new(&file)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })?;
    Some(JumpItem {
        name: outside::words(name),
        kind: item_kind(&file, &arguments, folder, task),
        open: JumpOpen {
            file,
            arguments,
            directory,
        },
    })
}

/// The shell item a shortcut's ID list points at, if it has one.
fn link_target(link: &IShellLinkW) -> Option<IShellItem> {
    // SAFETY: plain COM call; the list is ours to free.
    let list = unsafe { link.GetIDList() }.ok()?;
    if list.is_null() {
        return None;
    }
    // SAFETY: `list` is a valid ID list from the shortcut; the item copies it.
    let item = unsafe { SHCreateItemFromIDList::<IShellItem>(list) }.ok();
    // SAFETY: allocated by GetIDList, freed once here.
    unsafe { ILFree(Some(list)) };
    item
}

/// A name the app gave as a resource reference ("@file.dll,-101"), read.
fn indirect(text: &str) -> String {
    if !text.starts_with('@') {
        return text.to_owned();
    }
    let mut buffer = vec![0u16; 512];
    // SAFETY: `buffer` is a valid buffer that outlives the call.
    match unsafe { SHLoadIndirectString(&HSTRING::from(text), &mut buffer, None) } {
        Ok(()) => buffer_string(&buffer),
        Err(_) => text.to_owned(),
    }
}
