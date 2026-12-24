//! Where our own process's memory sits, once per bench run (`memory-parts`,
//! or `memory-parts=58` for another moment than [`AFTER`]):
//! the pages Task Manager's Memory column counts (in the working set and not
//! shared), split into thread stacks, other private memory and each loaded
//! module, beside what every heap holds and uses. Sizes, and the modules'
//! file names without their folders.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::fmt::Write;

use tracing::{info, warn};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Memory::{
    GetProcessHeaps, HEAP_SUMMARY, HeapSummary, MEM_COMMIT, MEM_IMAGE, MEM_PRIVATE,
    MEMORY_BASIC_INFORMATION, PAGE_GUARD, VirtualQuery,
};
use windows::Win32::System::ProcessStatus::{
    K32GetMappedFileNameW, K32QueryWorkingSetEx, PSAPI_WORKING_SET_EX_INFORMATION,
};
use windows::Win32::System::Threading::GetCurrentProcess;

/// After CI's reading at 120 s, so looking doesn't change what it reads.
pub const AFTER: std::time::Duration = std::time::Duration::from_secs(130);
const PAGE: usize = 4096;
/// Pages asked about in one call.
const PAGES: usize = 1024;
/// Lines are for reading: only this many modules and blocks are named.
const SHOWN: usize = 30;

/// One stretch reserved in one go: a stack, a heap's part, a module.
#[derive(Default)]
struct Block {
    module: bool,
    /// It has a guard page, as every thread's stack does.
    stack: bool,
    /// Bytes in the working set that no other process shares.
    own: usize,
}

#[derive(Debug, Default)]
struct Parts {
    stacks: usize,
    threads: usize,
    modules: BTreeMap<String, usize>,
    /// Private blocks that are no stack, largest first.
    rest: Vec<usize>,
    /// Committed and used bytes of each heap.
    heaps: Vec<(usize, usize)>,
}

pub fn log_once(after: std::time::Duration) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(after).await;
        let parts = read();
        info!(
            stacks_kb = parts.stacks / 1024,
            threads = parts.threads,
            modules_kb = parts.modules.values().sum::<usize>() / 1024,
            rest_kb = parts.rest.iter().sum::<usize>() / 1024,
            modules = %by_size(&parts.modules),
            rest = %sizes(&parts.rest),
            heaps = %heaps(&parts.heaps),
            "bench: memory parts"
        );
    });
}

fn by_size(modules: &BTreeMap<String, usize>) -> String {
    let mut sorted: Vec<_> = modules.iter().collect();
    sorted.sort_by_key(|(_, own)| std::cmp::Reverse(**own));
    let mut line = String::new();
    for (name, own) in sorted.into_iter().take(SHOWN) {
        let _ = write!(line, "{name} {}, ", own / 1024);
    }
    line
}

fn sizes(blocks: &[usize]) -> String {
    let mut line = String::new();
    for own in blocks.iter().take(SHOWN) {
        let _ = write!(line, "{}, ", own / 1024);
    }
    line
}

/// "used of committed", in KB, for each heap.
fn heaps(heaps: &[(usize, usize)]) -> String {
    let mut line = String::new();
    for (committed, used) in heaps {
        let _ = write!(line, "{} of {}, ", used / 1024, committed / 1024);
    }
    line
}

fn read() -> Parts {
    let mut blocks: BTreeMap<usize, Block> = BTreeMap::new();
    let mut at = 0_usize;
    loop {
        let mut region = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: `region` is valid for writes of its own size; any address
        // may be asked about.
        let got = unsafe {
            VirtualQuery(
                Some(at as *const c_void),
                &raw mut region,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if got == 0 || region.RegionSize == 0 {
            break;
        }
        if region.State == MEM_COMMIT && (region.Type == MEM_IMAGE || region.Type == MEM_PRIVATE) {
            let block = blocks.entry(region.AllocationBase as usize).or_default();
            block.module |= region.Type == MEM_IMAGE;
            block.stack |= region.Type == MEM_PRIVATE && region.Protect.0 & PAGE_GUARD.0 != 0;
            block.own += own(region.BaseAddress as usize, region.RegionSize);
        }
        let Some(next) = (region.BaseAddress as usize).checked_add(region.RegionSize) else {
            break;
        };
        at = next;
    }
    let mut parts = Parts {
        heaps: read_heaps(),
        ..Parts::default()
    };
    for (base, block) in blocks {
        if block.module {
            *parts.modules.entry(name(base)).or_default() += block.own;
        } else if block.stack {
            parts.stacks += block.own;
            parts.threads += 1;
        } else {
            parts.rest.push(block.own);
        }
    }
    parts.rest.sort_unstable_by(|a, b| b.cmp(a));
    parts
}

/// The bytes from `from` that are in the working set and not shared.
fn own(from: usize, size: usize) -> usize {
    let mut own = 0;
    let addresses: Vec<usize> = (from..from + size).step_by(PAGE).collect();
    for some in addresses.chunks(PAGES) {
        let mut pages: Vec<PSAPI_WORKING_SET_EX_INFORMATION> = some
            .iter()
            .map(|page| PSAPI_WORKING_SET_EX_INFORMATION {
                VirtualAddress: *page as *mut c_void,
                ..Default::default()
            })
            .collect();
        let bytes = u32::try_from(size_of_val(pages.as_slice())).unwrap_or(0);
        // SAFETY: `pages` is valid for reads and writes of `bytes`.
        let read =
            unsafe { K32QueryWorkingSetEx(GetCurrentProcess(), pages.as_mut_ptr().cast(), bytes) };
        if !read.as_bool() {
            warn!("bench: the working set could not be read");
            return own;
        }
        for page in &pages {
            // SAFETY: every form of the union is the same plain bits.
            let flags = unsafe { page.VirtualAttributes.Flags };
            // Bit 0: in the working set. Bit 15: shared.
            if flags & 1 != 0 && flags & (1 << 15) == 0 {
                own += PAGE;
            }
        }
    }
    own
}

/// The file name of the module loaded at `base`, without its folder.
fn name(base: usize) -> String {
    let mut path = [0_u16; 1024];
    // SAFETY: `path` is valid for writes of its length.
    let len =
        unsafe { K32GetMappedFileNameW(GetCurrentProcess(), base as *const c_void, &mut path) };
    let path = String::from_utf16_lossy(&path[..usize::try_from(len).unwrap_or(0)]);
    path.rsplit('\\').next().unwrap_or_default().to_owned()
}

fn read_heaps() -> Vec<(usize, usize)> {
    let mut handles = [HANDLE::default(); 64];
    // SAFETY: `handles` is valid for writes of its length.
    let count = unsafe { GetProcessHeaps(&mut handles) };
    let count = usize::try_from(count).unwrap_or(0).min(handles.len());
    let mut heaps = Vec::new();
    for heap in &handles[..count] {
        let mut summary = HEAP_SUMMARY {
            cb: u32::try_from(size_of::<HEAP_SUMMARY>()).unwrap_or(0),
            ..Default::default()
        };
        // SAFETY: a heap of this process, and `summary` says its own size.
        if unsafe { HeapSummary(*heap, 0, &raw mut summary) }.as_bool() {
            heaps.push((summary.cbCommitted, summary.cbAllocated));
        }
    }
    heaps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_this_process_and_names_no_folder() {
        let parts = read();
        assert!(parts.threads >= 1 && parts.stacks > 0);
        assert!(!parts.heaps.is_empty() && !parts.rest.is_empty());
        assert!(
            parts
                .modules
                .keys()
                .any(|name| name.eq_ignore_ascii_case("ntdll.dll"))
        );
        assert!(
            parts
                .modules
                .keys()
                .all(|name| !name.contains(['\\', '/', ':']))
        );
        assert!(
            parts
                .heaps
                .iter()
                .all(|(committed, used)| used <= committed)
        );
    }

    #[test]
    fn writes_sizes_largest_first() {
        let modules = BTreeMap::from([("a.dll".to_owned(), 4096), ("b.dll".to_owned(), 8192)]);
        assert_eq!(by_size(&modules), "b.dll 8, a.dll 4, ");
        assert_eq!(sizes(&[8192, 4096]), "8, 4, ");
        assert_eq!(heaps(&[(4096, 2048)]), "2 of 4, ");
    }
}
