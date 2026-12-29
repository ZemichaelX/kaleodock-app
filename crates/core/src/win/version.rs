//! Which Windows this is, as Settings > System > About says it. Read-only;
//! needs no admin rights.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, REG_ROUTINE_FLAGS, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::core::{PCWSTR, w};

use crate::feedback::{is_eleven, windows_name};

/// Whether this Windows has the glass `DWMWA_USE_HOSTBACKDROPBRUSH` asks for:
/// Windows 11 (build 22000) on. Its own answer isn't enough: Server 2022
/// (build 20348) says yes and hands over a black picture (KD-634). A build
/// that can't be read counts as new, and Windows' answer decides.
#[must_use]
pub fn has_host_backdrop() -> bool {
    use std::sync::OnceLock;
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| build().is_none_or(is_eleven))
}

fn build() -> Option<u32> {
    text(w!("CurrentBuildNumber")).and_then(|build| build.parse().ok())
}

/// For a person to read: "Windows 11 24H2 (build 26100.4652)".
#[must_use]
pub fn name() -> String {
    windows_name(
        build(),
        number(w!("UBR")),
        text(w!("DisplayVersion")).as_deref(),
    )
}

fn text(value: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 64];
    read(value, RRF_RT_REG_SZ, &mut buffer)?;
    let text: String = String::from_utf16_lossy(&buffer)
        .chars()
        .take_while(|&c| c != '\0')
        .collect();
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn number(value: PCWSTR) -> Option<u32> {
    let mut number = [0u32];
    read(value, RRF_RT_REG_DWORD, &mut number)?;
    Some(number[0])
}

fn read<T>(value: PCWSTR, kind: REG_ROUTINE_FLAGS, into: &mut [T]) -> Option<()> {
    let mut size = u32::try_from(std::mem::size_of_val(into)).ok()?;
    // SAFETY: `into` holds `size` bytes and both outlive the call; the key's
    // name is static and `value` comes from `w!`.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            value,
            kind,
            None,
            Some(into.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    (status == ERROR_SUCCESS).then_some(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_windows_says_which_it_is() {
        let name = super::name();
        assert!(
            name.starts_with("Windows 1") && name.contains("(build "),
            "{name}"
        );
    }
}
