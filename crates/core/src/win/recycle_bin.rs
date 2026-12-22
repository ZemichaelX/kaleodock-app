//! The Recycle Bin, as the shell sees it: its totals
//! (`SHQueryRecycleBinW`), its items (the Recycle Bin known folder) and
//! emptying it. Nothing here touches the bin's files directly.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::EnhancedStorage::{PKEY_ItemNameDisplay, PKEY_Size};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::SystemServices::SFGAO_FOLDER;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_RecycleBinFolder, IEnumShellItems, IShellItem, IShellItem2,
    KF_FLAG_DEFAULT, SHERB_NOCONFIRMATION, SHERB_NOSOUND, SHEmptyRecycleBinW, SHGetKnownFolderItem,
    SHQUERYRBINFO, SHQueryRecycleBinW, SIGDN_FILESYSPATH,
};
use windows::core::{GUID, Interface, PCWSTR};

use crate::recycle_bin::{BinFile, kind_of, unix_ms};

/// When an item was deleted: the bin's "Date deleted" column.
const DATE_DELETED: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9b17_4b33_40ff_11d2_a27e_00c0_4fc3_0871),
    pid: 3,
};

/// The bin's size in bytes and its item count, over every drive.
#[must_use]
pub fn totals() -> Option<(u64, u64)> {
    let mut info = SHQUERYRBINFO {
        cbSize: u32::try_from(size_of::<SHQUERYRBINFO>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `info` is ours and sized as asked; a null root means every drive.
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &raw mut info) }.ok()?;
    Some((
        u64::try_from(info.i64Size).unwrap_or(0),
        u64::try_from(info.i64NumItems).unwrap_or(0),
    ))
}

/// The bin's items, at most `most` and for at most `budget`. Needs COM on
/// the calling thread. The second value is false when it stopped short.
#[must_use]
pub fn items(most: usize, budget: Duration) -> (Vec<BinFile>, bool) {
    let started = Instant::now();
    let mut files = Vec::new();
    // SAFETY: plain call; COM is set up on this thread by the caller.
    let bin: windows::core::Result<IShellItem> =
        unsafe { SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None) };
    let Ok(bin) = bin else {
        return (files, false);
    };
    // SAFETY: plain call on a live shell item.
    let list: windows::core::Result<IEnumShellItems> =
        unsafe { bin.BindToHandler(None, &BHID_EnumItems) };
    let Ok(list) = list else {
        return (files, false);
    };
    loop {
        if files.len() >= most || started.elapsed() > budget {
            return (files, false);
        }
        let mut next = [None];
        let mut fetched = 0;
        // SAFETY: one slot to fill, and a count for it.
        if unsafe { list.Next(&mut next, Some(&raw mut fetched)) }.is_err() || fetched == 0 {
            return (files, true);
        }
        if let Some(item) = next[0].take()
            && let Some(file) = read_item(&item)
        {
            files.push(file);
        }
    }
}

fn read_item(item: &IShellItem) -> Option<BinFile> {
    let item: IShellItem2 = item.cast().ok()?;
    // SAFETY: plain property reads on a live shell item.
    let name = unsafe { item.GetString(&PKEY_ItemNameDisplay) }.ok()?;
    // SAFETY: the string is the shell's, ours to read and free once.
    let text = unsafe { name.to_string() }.unwrap_or_default();
    // SAFETY: as above; freed once, after reading.
    unsafe { CoTaskMemFree(Some(name.0.cast())) };
    // SAFETY: plain property read.
    let bytes = unsafe { item.GetUInt64(&PKEY_Size) }.unwrap_or(0);
    // SAFETY: plain property read.
    let deleted = unsafe { item.GetFileTime(&DATE_DELETED) }
        .map(|time| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime))
        .map_or(0, unix_ms);
    // SAFETY: plain attribute read.
    let folder =
        unsafe { item.GetAttributes(SFGAO_FOLDER) }.is_ok_and(|found| found.contains(SFGAO_FOLDER));
    Some(BinFile {
        kind: kind_of(&stored_name(&item).unwrap_or_else(|| text.clone()), folder),
        name: text,
        bytes,
        deleted_ms: deleted,
    })
}

/// The item's file in the bin ("$RAB12CD.mp4"), which keeps the extension
/// even when Explorer hides extensions in the name it shows.
fn stored_name(item: &IShellItem2) -> Option<String> {
    // SAFETY: plain call on a live shell item.
    let path = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.ok()?;
    // SAFETY: the string is the shell's, ours to read and free once.
    let text = unsafe { path.to_string() }.ok();
    // SAFETY: as above; freed once, after reading.
    unsafe { CoTaskMemFree(Some(path.0.cast())) };
    text
}

/// Empties the bin on every drive, with Windows' own progress window for
/// a big bin. The widget asks first, so Windows doesn't ask again. Takes
/// as long as the deleting does: call it off the UI thread.
pub fn empty() -> windows::core::Result<()> {
    // SAFETY: no owner window and a null root (every drive).
    unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOSOUND) }
}
