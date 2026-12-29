//! `kaleo-watchdog --stack <pid> <tid>`: the call stack of one of the app's
//! threads, for the app's hang detector (`kaleo_core::win::hang`). Printed on
//! stdout, one frame per line, innermost first.
//!
//! Out of process on purpose: walking a thread's stack from inside its own
//! process can deadlock on a lock the frozen thread holds (the loader's, the
//! heap's). Here the thread is suspended only to copy its registers and its
//! stack, a millisecond or so, and is resumed before anything is looked up;
//! the walk then reads the copy. The app resumes the thread itself if this
//! process ends without saying it did.

use std::cell::RefCell;
use std::ffi::c_void;
use std::io::Write;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::ExitCode;
use std::time::Instant;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::Debug::{
    ADDRESS64, AddrModeFlat, CONTEXT, CONTEXT_FULL_AMD64, GetThreadContext, IMAGEHLP_MODULEW64,
    ReadProcessMemory, STACKFRAME64, SYMBOL_INFOW, SYMOPT_DEFERRED_LOADS,
    SYMOPT_FAIL_CRITICAL_ERRORS, SYMOPT_NO_PROMPTS, SYMOPT_UNDNAME, StackWalk64, SymFromAddrW,
    SymFunctionTableAccess64, SymGetModuleBase64, SymGetModuleInfoW64, SymInitializeW,
    SymSetOptions,
};
use windows::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQueryEx};
use windows::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_AMD64;
use windows::Win32::System::Threading::{
    OpenProcess, OpenThread, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ, ResumeThread,
    SuspendThread, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION, THREAD_SUSPEND_RESUME,
};
use windows::core::{BOOL, PCWSTR};

/// Frames past this are left out: the cause of a hang is near the top.
const MAX_FRAMES: usize = 48;
/// The most stack copied. A UI thread's stack in use is far smaller.
const MAX_STACK_BYTES: u64 = 1024 * 1024;
/// Room for a symbol's name.
const MAX_NAME: usize = 512;

/// The thread's registers. `GetThreadContext` needs them 16-byte aligned.
#[repr(C, align(16))]
struct Registers(CONTEXT);

/// The copy of the thread's stack the walk reads: where it was, its bytes.
struct StackCopy {
    at: u64,
    bytes: Vec<u8>,
}

thread_local! {
    static COPY: RefCell<Option<StackCopy>> = const { RefCell::new(None) };
}

pub fn print(pid: u32, tid: u32) -> ExitCode {
    match walk(pid, tid) {
        Ok(lines) => {
            let mut out = std::io::stdout().lock();
            for line in lines {
                let _ = writeln!(out, "{line}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            let _ = writeln!(std::io::stdout(), "stack: {err}");
            ExitCode::FAILURE
        }
    }
}

fn open_process(pid: u32) -> windows::core::Result<OwnedHandle> {
    // SAFETY: plain call; the handle is owned right below.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) }?;
    // SAFETY: a fresh handle that nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) })
}

fn open_thread(tid: u32) -> windows::core::Result<OwnedHandle> {
    let access = THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION;
    // SAFETY: plain call; the handle is owned right below.
    let handle = unsafe { OpenThread(access, false, tid) }?;
    // SAFETY: a fresh handle that nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) })
}

fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

/// The thread, suspended until this is dropped.
struct Suspended<'a>(&'a OwnedHandle);

impl<'a> Suspended<'a> {
    fn new(thread: &'a OwnedHandle) -> Option<Self> {
        // SAFETY: plain call on an open thread handle.
        let count = unsafe { SuspendThread(raw(thread)) };
        (count != u32::MAX).then_some(Self(thread))
    }
}

impl Drop for Suspended<'_> {
    fn drop(&mut self) {
        // SAFETY: matches the SuspendThread that made this value, once.
        let _ = unsafe { ResumeThread(raw(self.0)) };
    }
}

fn walk(pid: u32, tid: u32) -> Result<Vec<String>, String> {
    let process = open_process(pid).map_err(|err| format!("can't open the app: {err}"))?;
    let thread = open_thread(tid).map_err(|err| format!("can't open its thread: {err}"))?;
    // SAFETY: plain call.
    unsafe {
        SymSetOptions(
            SYMOPT_UNDNAME
                | SYMOPT_DEFERRED_LOADS
                | SYMOPT_FAIL_CRITICAL_ERRORS
                | SYMOPT_NO_PROMPTS,
        )
    };
    // SAFETY: `process` stays open for the whole walk. No search path given:
    // dbghelp uses `_NT_SYMBOL_PATH` (CI points it at the build's symbols)
    // and the symbol file path each module names.
    unsafe { SymInitializeW(raw(&process), PCWSTR::null(), true) }
        .map_err(|err| format!("no symbol handler: {err}"))?;

    let begun = Instant::now();
    let (mut registers, copy) = {
        let _suspended = Suspended::new(&thread).ok_or("can't suspend the thread")?;
        copy_thread(&process, &thread)?
    };
    let suspended_us = begun.elapsed().as_micros();
    COPY.set(Some(copy));

    let mut frame = STACKFRAME64 {
        AddrPC: flat(registers.0.Rip),
        AddrFrame: flat(registers.0.Rbp),
        AddrStack: flat(registers.0.Rsp),
        ..Default::default()
    };
    let mut pcs = Vec::new();
    while pcs.len() < MAX_FRAMES {
        // SAFETY: every pointer is valid for the call; the routines are ours
        // (below) and forward to dbghelp.
        let ok = unsafe {
            StackWalk64(
                u32::from(IMAGE_FILE_MACHINE_AMD64.0),
                raw(&process),
                raw(&thread),
                &raw mut frame,
                (&raw mut registers.0).cast(),
                Some(read_memory),
                Some(table_access),
                Some(module_base),
                None,
            )
        };
        if !ok.as_bool() || frame.AddrPC.Offset == 0 {
            break;
        }
        pcs.push(frame.AddrPC.Offset);
    }
    let mut lines = vec![format!(
        "stack: thread {tid} suspended for {suspended_us} us, {} frames",
        pcs.len()
    )];
    lines.extend(
        pcs.iter()
            .enumerate()
            .map(|(index, &pc)| describe(&process, index, pc)),
    );
    Ok(lines)
}

/// Registers and stack, read while the thread is suspended.
fn copy_thread(
    process: &OwnedHandle,
    thread: &OwnedHandle,
) -> Result<(Registers, StackCopy), String> {
    // SAFETY: CONTEXT is plain data; all zeroes is a valid value.
    let mut registers = Registers(unsafe { std::mem::zeroed() });
    registers.0.ContextFlags = CONTEXT_FULL_AMD64;
    // SAFETY: the thread is suspended and `registers` is aligned as needed.
    unsafe { GetThreadContext(raw(thread), &raw mut registers.0) }
        .map_err(|err| format!("no registers: {err}"))?;
    let at = registers.0.Rsp;
    let mut region = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: `region` is a buffer of the size given.
    let filled = unsafe {
        VirtualQueryEx(
            raw(process),
            Some(std::ptr::with_exposed_provenance(to_usize(at))),
            &raw mut region,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    if filled == 0 {
        return Err("can't find the thread's stack".to_owned());
    }
    let end = (region.BaseAddress as u64).saturating_add(region.RegionSize as u64);
    let len = end.saturating_sub(at).min(MAX_STACK_BYTES);
    let mut bytes = vec![0u8; to_usize(len)];
    let mut read = 0usize;
    // SAFETY: `bytes` holds `len` bytes.
    unsafe {
        ReadProcessMemory(
            raw(process),
            std::ptr::with_exposed_provenance(to_usize(at)),
            bytes.as_mut_ptr().cast(),
            bytes.len(),
            Some(&raw mut read),
        )
    }
    .map_err(|err| format!("can't read the thread's stack: {err}"))?;
    bytes.truncate(read);
    Ok((registers, StackCopy { at, bytes }))
}

fn to_usize(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn flat(offset: u64) -> ADDRESS64 {
    ADDRESS64 {
        Offset: offset,
        Mode: AddrModeFlat,
        ..Default::default()
    }
}

/// dbghelp's reads: from the copy inside the stack, from the live process
/// anywhere else (code and unwind data, which don't change).
unsafe extern "system" fn read_memory(
    process: HANDLE,
    address: u64,
    buffer: *mut c_void,
    size: u32,
    read: *mut u32,
) -> BOOL {
    let wanted = usize::try_from(size).unwrap_or(0);
    let copied = COPY.with_borrow(|copy| {
        let copy = copy.as_ref()?;
        let start = to_usize(address.checked_sub(copy.at)?);
        let slice = copy.bytes.get(start..start.checked_add(wanted)?)?;
        // SAFETY: dbghelp hands a buffer of `size` bytes.
        unsafe { std::ptr::copy_nonoverlapping(slice.as_ptr(), buffer.cast::<u8>(), wanted) };
        Some(())
    });
    let (ok, done) = if copied.is_some() {
        (true, size)
    } else {
        let mut done = 0usize;
        // SAFETY: dbghelp hands a buffer of `size` bytes.
        let ok = unsafe {
            ReadProcessMemory(
                process,
                std::ptr::with_exposed_provenance(to_usize(address)),
                buffer,
                wanted,
                Some(&raw mut done),
            )
        }
        .is_ok();
        (ok, u32::try_from(done).unwrap_or(0))
    };
    if !read.is_null() {
        // SAFETY: dbghelp's out parameter, checked for null.
        unsafe { read.write(done) };
    }
    ok.into()
}

unsafe extern "system" fn table_access(process: HANDLE, base: u64) -> *mut c_void {
    // SAFETY: forwarded as dbghelp gave it.
    unsafe { SymFunctionTableAccess64(process, base) }
}

unsafe extern "system" fn module_base(process: HANDLE, address: u64) -> u64 {
    // SAFETY: forwarded as dbghelp gave it.
    unsafe { SymGetModuleBase64(process, address) }
}

/// A symbol's details with room for its name after them, as dbghelp wants.
#[repr(C)]
struct Symbol {
    info: SYMBOL_INFOW,
    _name: [u16; MAX_NAME],
}

/// One frame: `module!function+0x1f (module+0x2a31f)`. The part in
/// brackets is exact; the name is the nearest one dbghelp knows (without
/// the module's symbol file it is the nearest export, so a large offset
/// means the name is only a neighbour).
fn describe(process: &OwnedHandle, index: usize, pc: u64) -> String {
    // A return address points after the call; look up the call itself.
    let lookup = if index == 0 { pc } else { pc.saturating_sub(1) };
    let mut module = IMAGEHLP_MODULEW64 {
        SizeOfStruct: u32::try_from(size_of::<IMAGEHLP_MODULEW64>()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: `module` is sized as it says.
    if unsafe { SymGetModuleInfoW64(raw(process), lookup, &raw mut module) }.is_err() {
        return format!("{index:>2} 0x{pc:x}");
    }
    let name = wide(&module.ModuleName);
    let place = format!("{name}+0x{:x}", pc.saturating_sub(module.BaseOfImage));
    // SAFETY: plain data; all zeroes is a valid value.
    let mut symbol: Symbol = unsafe { std::mem::zeroed() };
    symbol.info.SizeOfStruct = u32::try_from(size_of::<SYMBOL_INFOW>()).unwrap_or(0);
    symbol.info.MaxNameLen = u32::try_from(MAX_NAME).unwrap_or(0);
    let mut offset = 0u64;
    // SAFETY: `symbol` has room for `MaxNameLen` characters after its details.
    let found = unsafe {
        SymFromAddrW(
            raw(process),
            lookup,
            Some(&raw mut offset),
            &raw mut symbol.info,
        )
    };
    if found.is_err() {
        return format!("{index:>2} {place}");
    }
    let len = to_usize(u64::from(symbol.info.NameLen)).min(MAX_NAME);
    // Taken from the place, not a reference, so it may reach past `Name`
    // into the room behind it.
    let name_at = (&raw const symbol.info.Name).cast::<u16>();
    // SAFETY: dbghelp wrote `NameLen` characters from `Name` on, within the
    // room `Symbol` has (`len` is capped to it).
    let chars = unsafe { std::slice::from_raw_parts(name_at, len) };
    let function = String::from_utf16_lossy(chars);
    let offset = offset.saturating_add(pc - lookup);
    format!("{index:>2} {name}!{function}+0x{offset:x} ({place})")
}

fn wide(chars: &[u16]) -> String {
    let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
    String::from_utf16_lossy(&chars[..end])
}
