//! What the Windows shell knows about apps: names, icons, and starting
//! them. Every call here needs COM on the calling thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_SUCCESS, HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, HBITMAP,
    ReleaseDC,
};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Link_TargetParsingPath};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, STGM_READ,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW};
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    ASSOCF_INIT_IGNOREUNKNOWN, ASSOCF_IS_PROTOCOL, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW,
    BHID_EnumItems, FOLDERID_UserPinned, IEnumShellItems, IShellDispatch4, IShellItem, IShellItem2,
    IShellItemImageFactory, IShellLinkW, KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC,
    SHCreateItemFromIDList, SHCreateItemFromParsingName, SHELLEXECUTEINFOW, SHGetKnownFolderPath,
    SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    SIIGBF_ICONONLY, SLGP_RAWPATH, Shell, ShellExecuteExW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

use super::windows::property_string;
use crate::apps::{Identity, Launch, PinnedApp, opens_folder};
use crate::outside;
use crate::taskband::{is_packaged_aumid, packaged_aumids, pinned_id_lists};

/// The apps Windows lists in Start (the `shell:AppsFolder` folder): their
/// names, AUMIDs and programs. Built once, after the dock is on screen.
#[derive(Debug, Default)]
pub struct AppIndex {
    by_aumid: HashMap<String, IndexEntry>,
    by_exe: HashMap<String, Vec<IndexEntry>>,
}

#[derive(Debug, Clone)]
pub struct IndexEntry {
    pub name: String,
    /// The app's ID in the folder: its AUMID, or for a program without one,
    /// the ID Windows gives it from its path.
    pub app_id: String,
}

impl AppIndex {
    /// Whether the Start menu's list has been read (it is read after the
    /// first list of windows, so the dock fills in at once).
    pub fn is_built(&self) -> bool {
        !self.by_aumid.is_empty() || !self.by_exe.is_empty()
    }

    pub fn build() -> Self {
        let mut index = Self::default();
        for app in start_apps() {
            let entry = IndexEntry {
                name: app.name,
                app_id: app.app_id,
            };
            if let Some(exe) = app.exe {
                index
                    .by_exe
                    .entry(exe.to_string_lossy().to_lowercase())
                    .or_default()
                    .push(entry.clone());
            }
            index.by_aumid.insert(entry.app_id.to_lowercase(), entry);
        }
        index
    }

    /// What Start calls this app, and its ID there.
    pub fn find(&self, identity: &Identity) -> Option<&IndexEntry> {
        if let Some(entry) = identity
            .aumid
            .as_deref()
            .and_then(|aumid| self.by_aumid.get(&aumid.to_lowercase()))
        {
            return Some(entry);
        }
        let exe = identity.exe.as_deref()?.to_string_lossy().to_lowercase();
        match self.by_exe.get(&exe).map(Vec::as_slice) {
            // Several apps share a program (browser profiles, web apps):
            // only a single match is sure.
            Some([only]) => Some(only),
            _ => None,
        }
    }
}

/// Shows the desktop, or brings the windows back: what Win+D does, asked
/// of Explorer itself, so the two stay in step.
pub fn toggle_desktop() -> windows::core::Result<()> {
    // SAFETY: COM is set up on this thread; Explorer's own object.
    let shell: IShellDispatch4 = unsafe { CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER) }?;
    // SAFETY: a live interface; takes no arguments.
    unsafe { shell.ToggleDesktop() }
}

/// An app the Start menu lists: its name, its ID in `shell:AppsFolder`
/// and, for a shortcut to a program, the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartApp {
    pub name: String,
    /// Its AUMID, or for a program without one, the ID Windows gives it
    /// from its path. `shell:AppsFolder\<app_id>` starts it.
    pub app_id: String,
    pub exe: Option<PathBuf>,
}

impl StartApp {
    /// A pin for it.
    pub fn pin(self) -> PinnedApp {
        PinnedApp::listed(self.name, self.app_id, self.exe)
    }
}

/// Every app the Start menu lists (`shell:AppsFolder`), in the folder's
/// order. Needs COM on the calling thread; takes the shell some
/// milliseconds per hundred apps.
pub fn start_apps() -> Vec<StartApp> {
    list_start_apps().0
}

/// As [`start_apps`], and whether that is all of them: false when Windows
/// failed before the end.
pub fn list_start_apps() -> (Vec<StartApp>, bool) {
    let mut apps = Vec::new();
    let Ok(folder) = parse_item::<IShellItem>("shell:AppsFolder") else {
        return (apps, false);
    };
    // SAFETY: plain COM call on a valid item.
    let Ok(items) = (unsafe { folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) })
    else {
        return (apps, false);
    };
    loop {
        let mut batch = [None];
        let mut fetched = 0u32;
        // SAFETY: `batch` and `fetched` are valid out-buffers.
        if unsafe { items.Next(&mut batch, Some(&raw mut fetched)) }.is_err() {
            return (apps, false);
        }
        let Some(item) = batch[0].take().filter(|_| fetched > 0) else {
            return (apps, true);
        };
        let Some(name) = display_name(&item, SIGDN_NORMALDISPLAY) else {
            continue;
        };
        let Ok(item2) = item.cast::<IShellItem2>() else {
            continue;
        };
        let app_id = item_string(&item2, &PKEY_AppUserModel_ID)
            .or_else(|| display_name(&item, SIGDN_PARENTRELATIVEPARSING));
        let Some(app_id) = app_id else { continue };
        let exe = item_string(&item2, &PKEY_Link_TargetParsingPath)
            .filter(|target| target.to_lowercase().ends_with(".exe"))
            .map(PathBuf::from);
        apps.push(StartApp { name, app_id, exe });
    }
}

/// Shows `path` selected in a File Explorer window ("Open file location").
pub fn show_in_folder(path: &Path) -> windows::core::Result<()> {
    let select = format!("/select,\"{}\"", path.to_string_lossy());
    execute("explorer.exe", Some(&select), None, false)
}

fn parse_item<T: Interface>(name: &str) -> windows::core::Result<T> {
    // SAFETY: `name` is a valid string for the duration of the call.
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(name), None) }
}

pub(super) fn display_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: plain COM call on a valid item.
    let text = unsafe { item.GetDisplayName(kind) }.ok()?;
    let text = take_string(text)?;
    // The others are paths and ids.
    Some(if kind == SIGDN_NORMALDISPLAY {
        outside::words(text)
    } else {
        text
    })
}

fn item_string(
    item: &IShellItem2,
    key: &windows::Win32::Foundation::PROPERTYKEY,
) -> Option<String> {
    // SAFETY: `key` is a valid property key.
    let text = unsafe { item.GetString(key) }.ok()?;
    take_string(text)
}

/// Reads and frees a string the shell allocated.
pub(crate) fn take_string(text: PWSTR) -> Option<String> {
    // SAFETY: `text` is a NUL-terminated string from the shell.
    let string = unsafe { text.to_string() }.ok();
    // SAFETY: allocated with CoTaskMemAlloc by the shell, freed once here.
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
    string.filter(|value| !value.is_empty())
}

/// Where an icon can come from, best first.
pub fn icon_sources(identity: &Identity, launch: Option<&Launch>, index: &AppIndex) -> Vec<String> {
    let mut sources = Vec::new();
    if let Some(entry) = index.find(identity) {
        sources.push(format!("shell:AppsFolder\\{}", entry.app_id));
    }
    if let Some(aumid) = &identity.aumid {
        sources.push(format!("shell:AppsFolder\\{aumid}"));
    }
    match launch {
        Some(Launch::Shortcut { path } | Launch::Exe { path }) => {
            sources.push(path.to_string_lossy().into_owned());
        }
        Some(Launch::AppsFolder { aumid }) => sources.push(format!("shell:AppsFolder\\{aumid}")),
        None => {}
    }
    if let Some(exe) = &identity.exe {
        sources.push(exe.to_string_lossy().into_owned());
    }
    sources.dedup();
    sources
}

/// The app's icon as a PNG, `px` pixels square, from the first source that
/// has one.
pub fn icon_png(sources: &[String], px: u32) -> Option<Vec<u8>> {
    sources.iter().find_map(|source| {
        let factory = parse_item::<IShellItemImageFactory>(source).ok()?;
        let side = i32::try_from(px).ok()?;
        // SAFETY: plain COM call; the bitmap is ours to delete.
        let bitmap =
            unsafe { factory.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY) }.ok()?;
        let png = bitmap_png(bitmap);
        // SAFETY: `bitmap` came from GetImage and is deleted once here.
        let _ = unsafe { DeleteObject(bitmap.into()) };
        png
    })
}

/// A bitmap's pixels as a PNG. The bitmap stays the caller's to delete.
pub(crate) fn bitmap_png(bitmap: HBITMAP) -> Option<Vec<u8>> {
    let (bgra, width, height) = bitmap_bgra(bitmap)?;
    encode_png(&to_rgba(bgra), width, height)
}

/// An icon's two bitmaps as a PNG: its colours and, for an icon without
/// an alpha channel of its own, its mask, whose white is see-through. Both
/// stay the caller's to delete.
pub(crate) fn icon_bitmaps_png(colour: HBITMAP, mask: HBITMAP) -> Option<Vec<u8>> {
    let (mut bgra, width, height) = bitmap_bgra(colour)?;
    if bgra.chunks_exact(4).all(|px| px[3] == 0) {
        let masked = bitmap_bgra(mask).filter(|(_, w, h)| (*w, *h) == (width, height));
        match masked {
            Some((mask, _, _)) => {
                for (px, cut) in bgra.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                    px[3] = if cut[0] == 0 { 255 } else { 0 };
                }
            }
            None => bgra.chunks_exact_mut(4).for_each(|px| px[3] = 255),
        }
    }
    encode_png(&to_rgba(bgra), width, height)
}

/// A bitmap's pixels, 32 bits each in Windows' order, top row first, with
/// its width and height. The bitmap stays the caller's to delete.
fn bitmap_bgra(bitmap: HBITMAP) -> Option<(Vec<u8>, u32, u32)> {
    if bitmap.is_invalid() {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>()).ok()?,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: a screen DC, released below.
    let dc = unsafe { GetDC(None) };
    // SAFETY: `info` is a valid header; with no buffer, this fills in the size.
    let sized = unsafe { GetDIBits(dc, bitmap, 0, 0, None, &raw mut info, DIB_RGB_COLORS) };
    let (width, height) = (info.bmiHeader.biWidth, info.bmiHeader.biHeight.abs());
    let pixels = (sized != 0 && width > 0 && height > 0).then(|| {
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB.0;
        info.bmiHeader.biHeight = -height; // top-down rows
        let mut bgra = vec![0u8; usize::try_from(width * height * 4).unwrap_or(0)];
        // SAFETY: `bgra` holds width x height 32-bit pixels.
        let rows = unsafe {
            GetDIBits(
                dc,
                bitmap,
                0,
                u32::try_from(height).unwrap_or(0),
                Some(bgra.as_mut_ptr().cast()),
                &raw mut info,
                DIB_RGB_COLORS,
            )
        };
        (rows == height).then_some(bgra)
    });
    // SAFETY: `dc` came from GetDC(None) above.
    unsafe { ReleaseDC(None, dc) };
    Some((
        pixels.flatten()?,
        u32::try_from(width).ok()?,
        u32::try_from(height).ok()?,
    ))
}

/// The shell hands icons over as premultiplied BGRA; PNG wants straight
/// RGBA. A bitmap with a colour brighter than its alpha isn't premultiplied
/// and is only reordered.
fn to_rgba(mut pixels: Vec<u8>) -> Vec<u8> {
    let premultiplied = pixels
        .chunks_exact(4)
        .all(|px| px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
    let any_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
        if !any_alpha {
            px[3] = 255;
        } else if premultiplied && px[3] != 0 && px[3] != 255 {
            let alpha = u16::from(px[3]);
            for channel in &mut px[..3] {
                *channel =
                    u8::try_from((u16::from(*channel) * 255 + alpha / 2) / alpha).unwrap_or(255);
            }
        }
    }
    pixels
}

fn encode_png(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    writer.finish().ok()?;
    Some(out)
}

/// Opens a file, a program, a shortcut or a `shell:` name, as a double-click
/// in Explorer would; `elevated` asks Windows to run it as administrator
/// (Windows asks the user first). Blocks until the shell has started it.
pub fn open(target: &str, directory: Option<&Path>, elevated: bool) -> windows::core::Result<()> {
    execute(target, None, directory, elevated)
}

/// [`open`], with `parameters` for a program (a jump list task's
/// arguments).
pub(super) fn execute(
    target: &str,
    parameters: Option<&str>,
    directory: Option<&Path>,
    elevated: bool,
) -> windows::core::Result<()> {
    let file = HSTRING::from(target);
    let parameters = parameters.map(HSTRING::from);
    let directory = directory.map(HSTRING::from);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: u32::try_from(std::mem::size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0),
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        hwnd: HWND::default(),
        lpVerb: if elevated {
            w!("runas")
        } else {
            PCWSTR::null()
        },
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: parameters
            .as_ref()
            .map_or(PCWSTR::null(), |text| PCWSTR(text.as_ptr())),
        lpDirectory: directory
            .as_ref()
            .map_or(PCWSTR::null(), |dir| PCWSTR(dir.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info` and the strings it points to outlive the call.
    unsafe { ShellExecuteExW(&raw mut info) }
}

/// Whether an app on this PC opens links that start with `scheme`.
#[must_use]
pub fn has_app_for(scheme: &str) -> bool {
    let scheme = HSTRING::from(scheme);
    let mut length = 0;
    // SAFETY: a string that outlives the call; with no buffer, only the
    // name's length is written.
    let found = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL | ASSOCF_INIT_IGNOREUNKNOWN,
            ASSOCSTR_FRIENDLYAPPNAME,
            &scheme,
            None,
            None,
            &raw mut length,
        )
    };
    found.is_ok() && length > 1
}

/// Starts an app the way its pin or window says, falling back to what else
/// is known about it if a shortcut has gone. `another`: it is open and
/// another window was asked for (New window, Shift or a middle click).
pub fn launch(
    launch: Option<&Launch>,
    identity: &Identity,
    another: bool,
    elevated: bool,
) -> windows::core::Result<()> {
    if another && !elevated && open_another_folder(launch, identity) {
        return Ok(());
    }
    let mut tries: Vec<(String, Option<PathBuf>)> = Vec::new();
    match launch {
        Some(Launch::Shortcut { path }) if path.exists() => {
            tries.push((path.to_string_lossy().into_owned(), None));
        }
        Some(Launch::AppsFolder { aumid }) => {
            tries.push((format!("shell:AppsFolder\\{aumid}"), None));
        }
        Some(Launch::Exe { path }) => {
            tries.push((
                path.to_string_lossy().into_owned(),
                path.parent().map(Path::to_path_buf),
            ));
        }
        _ => {}
    }
    if let Some(aumid) = &identity.aumid {
        tries.push((format!("shell:AppsFolder\\{aumid}"), None));
    }
    if let Some(exe) = &identity.exe {
        tries.push((
            exe.to_string_lossy().into_owned(),
            exe.parent().map(Path::to_path_buf),
        ));
    }
    let mut last = Err(windows::core::Error::empty());
    for (target, directory) in tries {
        last = open(&target, directory.as_deref(), elevated);
        if last.is_ok() {
            break;
        }
    }
    last
}

/// Opens another window of an app that is really a folder ([`opens_folder`]).
/// `false`: it isn't one, or that didn't work.
fn open_another_folder(launch: Option<&Launch>, identity: &Identity) -> bool {
    let Some(windows) = windows_folder() else {
        tracing::warn!("apps: Windows did not say where its folder is");
        return false;
    };
    let Some(folder) = opens_folder(launch, identity, &windows, has_arguments) else {
        return false;
    };
    let explorer = windows.join("explorer.exe");
    match execute(&explorer.to_string_lossy(), folder.with, None, false) {
        Ok(()) => {
            tracing::info!(
                folder = folder.name,
                "apps: another window, by explorer.exe"
            );
            true
        }
        Err(err) => {
            tracing::warn!(folder = folder.name, %err, "apps: explorer.exe opened no other window");
            false
        }
    }
}

/// Windows' own folder, from Windows and not from the environment.
fn windows_folder() -> Option<PathBuf> {
    let mut path = [0u16; 260];
    // SAFETY: writes at most the slice's length.
    let length = unsafe { GetSystemWindowsDirectoryW(Some(&mut path)) };
    let length = usize::try_from(length).ok()?;
    let path = path.get(..length).filter(|path| !path.is_empty())?;
    Some(PathBuf::from(String::from_utf16_lossy(path)))
}

/// The Windows taskbar's pins, in taskbar order: programs (their
/// shortcuts) and packaged apps (Store apps, and apps installed as MSIX).
/// Read from Explorer's own list, read only; if that can't be read, from
/// the pinned shortcuts folder, which has no packaged apps.
pub fn taskbar_pins() -> Vec<PinnedApp> {
    let blob = taskband_favorites();
    let lists = pinned_id_lists(&blob);
    let mut pins: Vec<(usize, PinnedApp)> = Vec::new();
    for (at, list) in &lists {
        match list_pin(list) {
            Ok(pin) => pins.push((*at, pin)),
            Err(skipped) => {
                tracing::info!(at, skipped, "apps: a taskbar pin was not read as an item");
            }
        }
    }
    // Packaged apps whose item didn't open: found by their ID in the list.
    let mut found_by_id = 0;
    for (at, readings) in packaged_aumids(&blob) {
        let known = |aumid: &str| {
            pins.iter().any(|(_, pin)| {
                pin.identity
                    .aumid
                    .as_deref()
                    .is_some_and(|known| known.eq_ignore_ascii_case(aumid))
            })
        };
        if readings.iter().any(|aumid| known(aumid)) {
            continue;
        }
        if let Some(pin) = readings.iter().find_map(|aumid| apps_folder_pin(aumid)) {
            found_by_id += 1;
            pins.push((at, pin));
        }
    }
    pins.sort_by_key(|(at, _)| *at);
    let pins: Vec<PinnedApp> = pins.into_iter().map(|(_, pin)| pin).collect();
    if !pins.is_empty() {
        let packaged = pins
            .iter()
            .filter(|pin| matches!(pin.launch, Launch::AppsFolder { .. }))
            .count();
        tracing::info!(
            listed = lists.len(),
            copied = pins.len(),
            packaged,
            found_by_id,
            "apps: taskbar pins read from Explorer's list"
        );
        return pins;
    }
    tracing::info!("apps: Explorer's pin list unreadable; using the pinned shortcuts");
    pinned_shortcuts()
}

/// Explorer's pinned list, as stored (see `kaleo_core::taskband`).
fn taskband_favorites() -> Vec<u8> {
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband");
    let mut size = 0u32;
    // SAFETY: asks for the size only; `size` outlives the call.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            w!("Favorites"),
            RRF_RT_REG_BINARY,
            None,
            None,
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS || size == 0 {
        return Vec::new();
    }
    let mut blob = vec![0u8; usize::try_from(size).unwrap_or(0)];
    // SAFETY: `blob` holds `size` bytes and outlives the call.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            w!("Favorites"),
            RRF_RT_REG_BINARY,
            None,
            Some(blob.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return Vec::new();
    }
    blob.truncate(usize::try_from(size).unwrap_or(0));
    blob
}

/// `shell:AppsFolder`, as it appears in an item's parsing path.
const APPS_FOLDER: &str = "{4234D49B-0245-4DF3-B780-3893943456E1}";

/// A pin for one item of Explorer's list: a packaged app in
/// `shell:AppsFolder`, or a shortcut in the pinned folder. Says why not
/// otherwise, for the log.
fn list_pin(list: &[u8]) -> Result<PinnedApp, &'static str> {
    // SAFETY: `list` is a well-formed ID list (checked when it was read)
    // that outlives the call; the shell copies what it keeps.
    let item: IShellItem =
        unsafe { SHCreateItemFromIDList(list.as_ptr().cast()) }.map_err(|_| "not a shell item")?;
    let path = display_name(&item, SIGDN_DESKTOPABSOLUTEPARSING).ok_or("no parsing name")?;
    let id = display_name(&item, SIGDN_PARENTRELATIVEPARSING);
    if path.to_ascii_uppercase().contains(APPS_FOLDER)
        || id.as_deref().is_some_and(is_packaged_aumid)
    {
        let aumid = id.ok_or("an app with no ID")?;
        // A program's ID in the folder is a path, not an AUMID; programs
        // are pinned as shortcuts, so this is rare.
        if aumid.contains('\\') {
            return Err("a program in the apps folder");
        }
        let name = display_name(&item, SIGDN_NORMALDISPLAY).unwrap_or_else(|| aumid.clone());
        return Ok(packaged_pin(name, aumid));
    }
    let path = Path::new(&path);
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
    {
        return shortcut_pin(path).ok_or("a shortcut with no program or ID");
    }
    Err("neither an app nor a shortcut")
}

/// A pin for a packaged app Windows knows by this ID.
fn apps_folder_pin(aumid: &str) -> Option<PinnedApp> {
    let item = parse_item::<IShellItem>(&format!("shell:AppsFolder\\{aumid}")).ok()?;
    // Windows' own spelling of the ID.
    let aumid = display_name(&item, SIGDN_PARENTRELATIVEPARSING)
        .filter(|id| id.eq_ignore_ascii_case(aumid))
        .unwrap_or_else(|| aumid.to_owned());
    let name = display_name(&item, SIGDN_NORMALDISPLAY)?;
    Some(packaged_pin(name, aumid))
}

fn packaged_pin(name: String, aumid: String) -> PinnedApp {
    PinnedApp {
        name,
        identity: Identity {
            aumid: Some(aumid.clone()),
            exe: None,
        },
        launch: Launch::AppsFolder { aumid },
    }
}

/// The pinned shortcuts folder, oldest first (its files' order is the
/// nearest thing it has to the taskbar's).
fn pinned_shortcuts() -> Vec<PinnedApp> {
    // SAFETY: plain call; the string is freed by `take_string`.
    let Ok(folder) = (unsafe { SHGetKnownFolderPath(&FOLDERID_UserPinned, KF_FLAG_DEFAULT, None) })
    else {
        return Vec::new();
    };
    let Some(folder) = take_string(folder) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(Path::new(&folder).join("TaskBar")) else {
        return Vec::new();
    };
    let mut links: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
        })
        .map(|path| {
            let created = std::fs::metadata(&path)
                .and_then(|meta| meta.created())
                .unwrap_or(std::time::UNIX_EPOCH);
            (created, path)
        })
        .collect();
    links.sort();
    links
        .into_iter()
        .filter_map(|(_, path)| shortcut_pin(&path))
        .collect()
}

/// A shortcut's file, read only, on a thread with COM.
fn shortcut(path: &Path) -> Option<IShellLinkW> {
    // SAFETY: plain COM creation on a thread with COM.
    let link: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let file: IPersistFile = link.cast().ok()?;
    // SAFETY: the path string outlives the call.
    unsafe { file.Load(&HSTRING::from(path), STGM_READ) }.ok()?;
    Some(link)
}

/// Whether a shortcut gives its program arguments. One that can't be read
/// may, so it keeps its own way.
fn has_arguments(path: &Path) -> bool {
    let Some(link) = shortcut(path) else {
        return true;
    };
    let mut arguments = [0u16; 1024];
    // SAFETY: writes at most the slice's length, with the end.
    let read = unsafe { link.GetArguments(&mut arguments) };
    read.is_err() || arguments[0] != 0
}

/// A pin for a shortcut: its program and AUMID, named like the shortcut.
pub fn shortcut_pin(path: &Path) -> Option<PinnedApp> {
    let link = shortcut(path)?;
    let mut target = vec![0u16; 1024];
    // SAFETY: `target` is a valid buffer; no find data is asked for.
    let exe = unsafe { link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32) }
        .ok()
        .map(|()| {
            let end = target.iter().position(|&c| c == 0).unwrap_or(target.len());
            String::from_utf16_lossy(&target[..end])
        })
        .filter(|exe| !exe.is_empty())
        .map(|exe| PathBuf::from(expand(&exe)));
    let aumid = link
        .cast::<IPropertyStore>()
        .ok()
        .and_then(|store| property_string(&store, &PKEY_AppUserModel_ID));
    if exe.is_none() && aumid.is_none() {
        return None;
    }
    Some(PinnedApp {
        name: path.file_stem()?.to_string_lossy().into_owned(),
        identity: Identity { aumid, exe },
        launch: Launch::Shortcut {
            path: path.to_path_buf(),
        },
    })
}

/// Expands `%SystemRoot%`-style variables in a shortcut's raw path.
pub(super) fn expand(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let name = &after[..end];
        if let Ok(value) = std::env::var(name) {
            out.push_str(&value);
        } else {
            out.push('%');
            out.push_str(name);
            out.push('%');
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}
