//! Other apps' tray icons, mirrored from the notification area Explorer
//! keeps behind the hidden taskbar (docs/tray-research.md, the owner's
//! option b). A UI Automation client reads the icons Explorer shows on the
//! taskbar (the ones the user turned on in Windows' Settings > Taskbar >
//! Other system tray icons): their tooltips, and when they come, go or
//! change. A click is UI Automation's Invoke; a right click puts the
//! focus on the icon and presses Shift+F10, which the app takes as its
//! context menu. Nothing about the taskbar changes: no showing it, no
//! settings, no registry.
//!
//! UI Automation calls into Explorer, which can hang, so every call here
//! has Windows' own two-second limits (`SetConnectionTimeout`,
//! `SetTransactionTimeout`) and the whole client lives on a thread of its
//! own (src-tauri/src/tray_icons.rs): the dock and its watchdog never wait
//! on it. Windows' events arrive on its threads and only wake that thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{ERROR_NOT_FOUND, ERROR_SUCCESS, HWND};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_ROUTINE_FLAGS, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD,
    RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationCacheRequest,
    IUIAutomationCondition, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationPropertyChangedEventHandler, IUIAutomationStructureChangedEventHandler,
    TreeScope_Descendants, TreeScope_Subtree, UIA_AutomationIdPropertyId, UIA_InvokePatternId,
    UIA_NamePropertyId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_F10, VK_SHIFT,
};
use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW};
use windows::core::{BSTR, Error, GUID, HSTRING, Interface, PCWSTR, PWSTR, Param, Result, w};

use super::apps::shell::{icon_png, take_string};
use crate::tray::Wake;
use crate::tray_pictures::{Record, known_folder, plain};

/// Windows' limit on each call into Explorer, in milliseconds.
const CALL_LIMIT_MS: u32 = 2000;

/// The icons' `AutomationId` on Windows 11's taskbar.
const ICON_ID: &str = "NotifyItemIcon";

/// Whether Windows' event came from a tray icon. The sender carries its
/// `AutomationId` (the handlers' cache request), so this asks Explorer
/// nothing.
fn from_icon(sender: Option<&IUIAutomationElement>) -> bool {
    sender.is_some_and(|sender| {
        // SAFETY: reads the value cached with the event.
        unsafe { sender.CachedAutomationId() }.is_ok_and(|id| id == ICON_ID)
    })
}

/// The structure callback. `#[implement]` generates code that trips two
/// pedantic lints (`inline(always)` and `as` pointer casts); they are
/// allowed for the generated code only.
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod structure {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use windows::Win32::System::Com::SAFEARRAY;
    use windows::Win32::UI::Accessibility::{
        IUIAutomationElement, IUIAutomationStructureChangedEventHandler,
        IUIAutomationStructureChangedEventHandler_Impl, StructureChangeType,
        StructureChangeType_ChildAdded, StructureChangeType_ChildrenReordered,
    };
    use windows::core::{Ref, Result};
    use windows_core::implement;

    use crate::tray::Wake;

    /// Something under the taskbar came, went or moved. An icon that
    /// comes is the sender of its own `ChildAdded`; one that goes is
    /// reported by its container, which can't be told apart from other
    /// containers, so those always wake. Other parts of the taskbar adding
    /// children (its own buttons, the clock) don't.
    #[implement(IUIAutomationStructureChangedEventHandler)]
    pub(super) struct Structure {
        pub(super) wake: Wake,
        pub(super) heard: Arc<AtomicU32>,
    }

    impl IUIAutomationStructureChangedEventHandler_Impl for Structure_Impl {
        fn HandleStructureChangedEvent(
            &self,
            sender: Ref<IUIAutomationElement>,
            change: StructureChangeType,
            _id: *const SAFEARRAY,
        ) -> Result<()> {
            let relevant = if change == StructureChangeType_ChildAdded {
                super::from_icon(sender.as_ref())
            } else {
                change != StructureChangeType_ChildrenReordered
            };
            if relevant {
                self.heard.fetch_add(1, Ordering::Relaxed);
                (self.wake)();
            } else {
                // What the filter drops, for the log (debug only).
                tracing::debug!(change = change.0, "tray icons: structure event ignored");
            }
            Ok(())
        }
    }
}

/// The tooltip callback, a COM object written out by hand. The windows
/// crate's generated version (`#[implement]`) takes the event's new value,
/// a `VARIANT`, by value and clears it on return; Windows then frees the
/// same string again. That double free corrupted the heap (CI: the dock
/// ended with 0xc0000374). Here the value is `ManuallyDrop`: it stays
/// Windows' to free.
mod names {
    use std::ffi::c_void;
    use std::mem::ManuallyDrop;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering, fence};

    use windows::Win32::Foundation::{E_NOINTERFACE, E_POINTER, S_OK};
    use windows::Win32::System::Com::IAgileObject;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        IUIAutomationElement, IUIAutomationPropertyChangedEventHandler, UIA_PROPERTY_ID,
    };
    use windows::core::{GUID, HRESULT, IUnknown, Interface};

    use crate::tray::Wake;

    /// `IUIAutomationPropertyChangedEventHandler`'s layout: `IUnknown`'s
    /// three, then the handler.
    #[repr(C)]
    struct Vtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        handle: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            UIA_PROPERTY_ID,
            ManuallyDrop<VARIANT>,
        ) -> HRESULT,
    }

    static VTBL: Vtbl = Vtbl {
        query_interface,
        add_ref,
        release,
        handle,
    };

    /// The object: its vtable first, as COM expects.
    #[repr(C)]
    struct Handler {
        vtbl: &'static Vtbl,
        refs: AtomicU32,
        wake: Wake,
        heard: Arc<AtomicU32>,
    }

    /// A new handler, with its one reference.
    pub(super) fn new(
        wake: Wake,
        heard: Arc<AtomicU32>,
    ) -> IUIAutomationPropertyChangedEventHandler {
        let raw = Box::into_raw(Box::new(Handler {
            vtbl: &VTBL,
            refs: AtomicU32::new(1),
            wake,
            heard,
        }));
        // SAFETY: `raw` is a live object laid out as this interface (its
        // vtable first), and its one reference passes to the result.
        unsafe { IUIAutomationPropertyChangedEventHandler::from_raw(raw.cast()) }
    }

    /// # Safety
    /// `this` is a live `Handler`.
    unsafe fn handler<'a>(this: *mut c_void) -> &'a Handler {
        // SAFETY: the caller's promise.
        unsafe { &*this.cast::<Handler>() }
    }

    unsafe extern "system" fn query_interface(
        this: *mut c_void,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> HRESULT {
        if iid.is_null() || out.is_null() {
            return E_POINTER;
        }
        // SAFETY: COM passes a valid IID.
        let iid = unsafe { *iid };
        // Agile: the handler is plain atomics and a thread-safe callback,
        // fine on whichever thread Windows calls it.
        let known = iid == IUnknown::IID
            || iid == IUIAutomationPropertyChangedEventHandler::IID
            || iid == IAgileObject::IID;
        if !known {
            // SAFETY: `out` is the caller's valid pointer.
            unsafe { out.write(std::ptr::null_mut()) };
            return E_NOINTERFACE;
        }
        // SAFETY: COM calls this on a live object.
        unsafe { add_ref(this) };
        // SAFETY: `out` is the caller's valid pointer.
        unsafe { out.write(this) };
        S_OK
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: COM calls this on a live object.
        let handler = unsafe { handler(this) };
        handler.refs.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: COM calls this on a live object, once per reference.
        let handler = unsafe { handler(this) };
        let left = handler.refs.fetch_sub(1, Ordering::Release).wrapping_sub(1);
        if left == 0 {
            fence(Ordering::Acquire);
            // SAFETY: the last reference went; the object came from
            // `Box::into_raw` in `new` and nothing else frees it.
            drop(unsafe { Box::from_raw(this.cast::<Handler>()) });
        }
        left
    }

    /// A tooltip changed: only the icons' names, not the clock's or any
    /// other part of the taskbar's. `_value` is Windows' and is left alone.
    unsafe extern "system" fn handle(
        this: *mut c_void,
        sender: *mut c_void,
        _property: UIA_PROPERTY_ID,
        _value: ManuallyDrop<VARIANT>,
    ) -> HRESULT {
        // SAFETY: COM calls this on a live object.
        let handler = unsafe { handler(this) };
        // SAFETY: Windows lends the sender for the call.
        let sender = unsafe { IUIAutomationElement::from_raw_borrowed(&sender) };
        if super::from_icon(sender) {
            handler.heard.fetch_add(1, Ordering::Relaxed);
            (handler.wake)();
        }
        S_OK
    }
}

/// An icon as the dock shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIcon {
    /// Ours, kept while Explorer keeps the icon (across tooltip changes).
    pub id: u32,
    /// Its tooltip, which is all an icon says about itself.
    pub name: String,
}

struct Known {
    id: u32,
    element: IUIAutomationElement,
    name: String,
}

/// The client. Create, use and drop it on one thread, which has COM
/// initialised (multithreaded).
pub struct TrayIcons {
    automation: IUIAutomation,
    condition: IUIAutomationCondition,
    root: Option<IUIAutomationElement>,
    icons: Vec<Known>,
    next_id: u32,
    /// The icons were dropped (Explorer restarted): the next read reports
    /// the list even if it looks the same, empty included.
    stale: bool,
    /// The events' senders come with their `AutomationId`.
    cache: IUIAutomationCacheRequest,
    structure: IUIAutomationStructureChangedEventHandler,
    property: IUIAutomationPropertyChangedEventHandler,
    structure_heard: Arc<AtomicU32>,
    property_heard: Arc<AtomicU32>,
}

/// How many events woke the thread since the last [`TrayIcons::heard`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Heard {
    /// Icons that came or went (or might have).
    pub structure: u32,
    /// Tooltips that changed.
    pub names: u32,
}

impl TrayIcons {
    /// `wake` runs, on one of Windows' threads, when an icon comes, goes
    /// or changes its tooltip: call [`TrayIcons::read`] then.
    pub fn new(wake: Wake) -> Result<Self> {
        // SAFETY: plain COM creation on a thread that initialised COM.
        let automation: IUIAutomation =
            unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }?;
        if let Ok(limits) = automation.cast::<IUIAutomation2>() {
            // SAFETY: plain setters on our own client.
            let _ = unsafe { limits.SetConnectionTimeout(CALL_LIMIT_MS) };
            // SAFETY: as above.
            let _ = unsafe { limits.SetTransactionTimeout(CALL_LIMIT_MS) };
        }
        let id = VARIANT::from(BSTR::from(ICON_ID));
        // SAFETY: a valid property id and VARIANT.
        let condition =
            unsafe { automation.CreatePropertyCondition(UIA_AutomationIdPropertyId, &id) }?;
        // SAFETY: plain factory call.
        let cache = unsafe { automation.CreateCacheRequest() }?;
        // SAFETY: a valid property id.
        unsafe { cache.AddProperty(UIA_AutomationIdPropertyId) }?;
        let structure_heard = Arc::new(AtomicU32::new(0));
        let property_heard = Arc::new(AtomicU32::new(0));
        Ok(Self {
            automation,
            condition,
            root: None,
            icons: Vec::new(),
            next_id: 1,
            stale: false,
            cache,
            structure: structure::Structure {
                wake: wake.clone(),
                heard: structure_heard.clone(),
            }
            .into(),
            property: names::new(wake, property_heard.clone()),
            structure_heard,
            property_heard,
        })
    }

    /// The events that woke the thread since the last call, for the log.
    pub fn heard(&self) -> Heard {
        Heard {
            structure: self.structure_heard.swap(0, Ordering::Relaxed),
            names: self.property_heard.swap(0, Ordering::Relaxed),
        }
    }

    /// Finds Explorer's notification area and watches it: at the start and
    /// after Explorer restarts (`TaskbarCreated`). Hidden, its icons are
    /// reachable only from the taskbar's XAML bridge window, not from the
    /// taskbar's own, so this fails until that window exists (a new
    /// Explorer makes it a moment after the taskbar): try again later.
    /// `fresh` is a new Explorer, whose icons are all new; otherwise the
    /// same Explorer is watched again and its icons keep their ids.
    pub fn bind(&mut self, fresh: bool) -> Result<()> {
        self.unbind();
        // The old Explorer's icons are gone with it.
        if fresh && !self.icons.is_empty() {
            self.icons.clear();
            self.stale = true;
        }
        // SAFETY: plain window lookups by class.
        let taskbar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }?;
        // SAFETY: as above, under the taskbar.
        let bridge = unsafe {
            FindWindowExW(
                Some(taskbar),
                None,
                w!("Windows.UI.Composition.DesktopWindowContentBridge"),
                None,
            )
        }
        .map_err(|_| Error::from(ERROR_NOT_FOUND.to_hresult()))?;
        let root = self.element(bridge)?;
        // SAFETY: our handlers stay alive in `self` until `unbind`.
        unsafe {
            self.automation.AddStructureChangedEventHandler(
                &root,
                TreeScope_Subtree,
                &self.cache,
                &self.structure,
            )
        }?;
        // SAFETY: as above.
        unsafe {
            self.automation.AddPropertyChangedEventHandlerNativeArray(
                &root,
                TreeScope_Subtree,
                &self.cache,
                &self.property,
                &[UIA_NamePropertyId],
            )
        }?;
        self.root = Some(root);
        Ok(())
    }

    fn element(&self, hwnd: HWND) -> Result<IUIAutomationElement> {
        // SAFETY: a window handle; a stale one just fails.
        unsafe { self.automation.ElementFromHandle(hwnd) }
    }

    fn unbind(&mut self) {
        if self.root.take().is_some() {
            // SAFETY: removes only our own handlers.
            let _ = unsafe { self.automation.RemoveAllEventHandlers() };
        }
    }

    /// The icons now, in Explorer's order, or `None` if nothing changed
    /// since the last read. An icon keeps its id while Explorer keeps it.
    pub fn read(&mut self) -> Result<Option<Vec<TrayIcon>>> {
        let Some(root) = &self.root else {
            return Ok(std::mem::take(&mut self.stale).then(Vec::new));
        };
        // SAFETY: a search under our root with our condition.
        let found = unsafe { root.FindAll(TreeScope_Descendants, &self.condition) }?;
        // SAFETY: plain getter.
        let count = unsafe { found.Length() }?;
        let mut icons = Vec::new();
        for at in 0..count {
            // SAFETY: `at` is below the array's length.
            let Ok(element) = (unsafe { found.GetElement(at) }) else {
                continue;
            };
            // SAFETY: plain getter; an icon that went away just fails.
            let name = unsafe { element.CurrentName() }
                .map(|name| plain(&name.to_string()))
                .unwrap_or_default();
            let id = self.id_of(&element);
            icons.push(Known { id, element, name });
        }
        let changed = std::mem::take(&mut self.stale)
            || icons.len() != self.icons.len()
            || icons
                .iter()
                .zip(&self.icons)
                .any(|(new, old)| new.id != old.id || new.name != old.name);
        self.icons = icons;
        Ok(changed.then(|| {
            self.icons
                .iter()
                .map(|icon| TrayIcon {
                    id: icon.id,
                    name: icon.name.clone(),
                })
                .collect()
        }))
    }

    /// The id an icon had, or a new one.
    fn id_of(&mut self, element: &IUIAutomationElement) -> u32 {
        for known in &self.icons {
            // SAFETY: compares two elements of this client.
            if unsafe { self.automation.CompareElements(&known.element, element) }
                .is_ok_and(windows::core::BOOL::as_bool)
            {
                return known.id;
            }
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        id
    }

    fn icon(&self, id: u32) -> Option<&IUIAutomationElement> {
        self.icons
            .iter()
            .find(|icon| icon.id == id)
            .map(|icon| &icon.element)
    }

    /// A left click: the app gets the click and may come to the front.
    pub fn click(&self, id: u32) -> Result<bool> {
        let Some(element) = self.icon(id) else {
            return Ok(false);
        };
        // SAFETY: the Invoke pattern of an element of this client.
        let invoke: IUIAutomationInvokePattern =
            unsafe { element.GetCurrentPatternAs(UIA_InvokePatternId) }?;
        // SAFETY: plain call.
        unsafe { invoke.Invoke() }?;
        Ok(true)
    }

    /// A right click: the focus on the icon, then Shift+F10, which the app
    /// gets as its context menu, and opens it with the foreground.
    pub fn open_menu(&self, id: u32) -> Result<bool> {
        let Some(element) = self.icon(id) else {
            return Ok(false);
        };
        // SAFETY: plain call on an element of this client.
        unsafe { element.SetFocus() }?;
        Ok(send_keys(&[VK_SHIFT, VK_F10]))
    }
}

impl Drop for TrayIcons {
    fn drop(&mut self) {
        self.unbind();
    }
}

/// Presses `keys` in order, then lets them go in reverse.
fn send_keys(keys: &[VIRTUAL_KEY]) -> bool {
    let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs: Vec<INPUT> = keys
        .iter()
        .map(|&vk| key(vk, KEYBD_EVENT_FLAGS(0)))
        .chain(keys.iter().rev().map(|&vk| key(vk, KEYEVENTF_KEYUP)))
        .collect();
    // SAFETY: valid INPUTs of the size passed.
    let sent = unsafe {
        SendInput(
            &inputs,
            i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(0),
        )
    };
    usize::try_from(sent).is_ok_and(|sent| sent == inputs.len())
}

/// Windows' records of the tray icons it has seen, each with the still
/// picture it kept, if any. Read only.
pub fn records() -> Vec<(Record, Option<Vec<u8>>)> {
    let Some(key) = Key::open(HKEY_CURRENT_USER, w!("Control Panel\\NotifyIconSettings")) else {
        return Vec::new();
    };
    let mut records = Vec::new();
    for index in 0.. {
        let mut name = [0u16; 128];
        let mut length = u32::try_from(name.len()).unwrap_or(0);
        // SAFETY: `name` holds `length` characters and outlives the call.
        let status = unsafe {
            RegEnumKeyExW(
                key.0,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &raw mut length,
                None,
                None,
                None,
                None,
            )
        };
        if status != ERROR_SUCCESS {
            break;
        }
        let Some(entry) = usize::try_from(length)
            .ok()
            .and_then(|length| name.get(..length))
            .and_then(|name| Key::open(key.0, &HSTRING::from_wide(name)))
        else {
            continue;
        };
        let record = Record {
            executable: entry.string(w!("ExecutablePath")).unwrap_or_default(),
            tooltip: entry.string(w!("InitialTooltip")).unwrap_or_default(),
            promoted: entry.dword(w!("IsPromoted")) == Some(1),
        };
        records.push((record, entry.binary(w!("IconSnapshot"))));
    }
    records
}

/// The program's own icon, `px` square, when Windows kept no picture.
pub fn program_icon(executable: &str, px: u32) -> Option<Vec<u8>> {
    let path = match known_folder(executable) {
        Some((id, rest)) => {
            let id = GUID::try_from(id).ok()?;
            // SAFETY: plain call; the string is freed by `take_string`.
            let folder =
                unsafe { SHGetKnownFolderPath(&raw const id, KF_FLAG_DEFAULT, None) }.ok()?;
            let folder = take_string(folder)?;
            format!("{folder}\\{rest}")
        }
        None => executable.to_owned(),
    };
    icon_png(&[path], px)
}

/// An open registry key, closed when dropped.
struct Key(HKEY);

impl Key {
    fn open(parent: HKEY, path: impl Param<PCWSTR>) -> Option<Self> {
        let mut key = HKEY::default();
        // SAFETY: `key` outlives the call; read access only.
        let status = unsafe { RegOpenKeyExW(parent, path, None, KEY_READ, &raw mut key) };
        (status == ERROR_SUCCESS).then_some(Self(key))
    }

    /// A value's bytes, of the kinds `flags` allows.
    fn value(&self, name: PCWSTR, flags: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
        let mut size = 0u32;
        // SAFETY: asks for the size only; `size` outlives the call.
        let status =
            unsafe { RegGetValueW(self.0, None, name, flags, None, None, Some(&raw mut size)) };
        if status != ERROR_SUCCESS || size == 0 || size > MAX_VALUE {
            return None;
        }
        let mut bytes = vec![0u8; usize::try_from(size).ok()?];
        // SAFETY: `bytes` holds `size` bytes and outlives the call.
        let status = unsafe {
            RegGetValueW(
                self.0,
                None,
                name,
                flags,
                None,
                Some(bytes.as_mut_ptr().cast()),
                Some(&raw mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        bytes.truncate(usize::try_from(size).ok()?);
        Some(bytes)
    }

    fn string(&self, name: PCWSTR) -> Option<String> {
        let bytes = self.value(name, RRF_RT_REG_SZ)?;
        let wide: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|&unit| unit != 0)
            .collect();
        Some(String::from_utf16_lossy(&wide))
    }

    fn dword(&self, name: PCWSTR) -> Option<u32> {
        let bytes = self.value(name, RRF_RT_REG_DWORD)?;
        Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))
    }

    fn binary(&self, name: PCWSTR) -> Option<Vec<u8>> {
        self.value(name, RRF_RT_REG_BINARY)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: opened by `Key::open` and closed once here.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// The most a value may hold before we stop reading it (pictures are a
/// few kilobytes).
const MAX_VALUE: u32 = 256 * 1024;
