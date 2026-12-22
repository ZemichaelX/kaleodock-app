//! This PC's `MachineGuid`, which Windows sets once at install. The
//! license check never sends it: it is hashed into an anonymous device ID
//! first (`license::device_id`). Read-only; needs no admin rights.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::w;

/// The GUID as Windows wrote it, or `None` where it can't be read.
pub fn guid() -> Option<String> {
    // A GUID is 36 characters; room for that, its end and a little more.
    let mut buffer = [0u16; 64];
    let mut size = u32::try_from(std::mem::size_of_val(&buffer)).ok()?;
    // SAFETY: `buffer` holds `size` bytes and both outlive the call; the
    // key and value names are static.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Cryptography"),
            w!("MachineGuid"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let text: String = String::from_utf16_lossy(&buffer)
        .chars()
        .take_while(|&c| c != '\0')
        .collect();
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}
