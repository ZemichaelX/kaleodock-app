//! Windows' own interface for choosing the default playback device:
//! `IPolicyConfig` in `AudioSes.dll`. It is undocumented, but Windows' sound
//! panel uses it, and the well-known open source sound switchers have used
//! this same shape since Windows 7. If it ever stops working, creating it or the
//! call fails, the caller sees the default did not change, and Windows'
//! sound settings open instead: the switch never just does nothing.
//!
//! Only `SetDefaultEndpoint` is called. The methods before it are declared
//! so it sits at the right place in the table; their parameters are kept
//! opaque because nothing here calls them.

use std::ffi::c_void;

use windows::Win32::Media::Audio::ERole;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, Result, interface};

/// `CPolicyConfigClient`.
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870a_f99c_171d_4f9e_af0d_e63d_f40c_2bc9);

/// The generated code for the declared methods it never calls would trip
/// `dead_code`, and the macro's own code three pedantic lints; they are
/// allowed here only.
#[allow(
    dead_code,
    non_snake_case,
    clippy::inline_always,
    clippy::ref_as_ptr,
    clippy::transmute_ptr_to_ptr
)]
mod declared {
    use super::{ERole, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, c_void, interface};

    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub(super) unsafe trait IPolicyConfig: IUnknown {
        fn GetMixFormat(&self, device: PCWSTR, format: *mut *mut c_void) -> HRESULT;
        fn GetDeviceFormat(
            &self,
            device: PCWSTR,
            default: i32,
            format: *mut *mut c_void,
        ) -> HRESULT;
        fn ResetDeviceFormat(&self, device: PCWSTR) -> HRESULT;
        fn SetDeviceFormat(
            &self,
            device: PCWSTR,
            endpoint: *mut c_void,
            mix: *mut c_void,
        ) -> HRESULT;
        fn GetProcessingPeriod(
            &self,
            device: PCWSTR,
            default: i32,
            period: *mut i64,
            minimum: *mut i64,
        ) -> HRESULT;
        fn SetProcessingPeriod(&self, device: PCWSTR, period: *mut i64) -> HRESULT;
        fn GetShareMode(&self, device: PCWSTR, mode: *mut c_void) -> HRESULT;
        fn SetShareMode(&self, device: PCWSTR, mode: *mut c_void) -> HRESULT;
        fn GetPropertyValue(
            &self,
            device: PCWSTR,
            fx: i32,
            key: *const c_void,
            value: *mut c_void,
        ) -> HRESULT;
        fn SetPropertyValue(
            &self,
            device: PCWSTR,
            fx: i32,
            key: *const c_void,
            value: *mut c_void,
        ) -> HRESULT;
        pub fn SetDefaultEndpoint(&self, device: PCWSTR, role: ERole) -> HRESULT;
        fn SetEndpointVisibility(&self, device: PCWSTR, visible: i32) -> HRESULT;
    }
}

use declared::IPolicyConfig;

/// Makes `device` (an endpoint id) Windows' default for `roles`. Call on a
/// thread that initialised COM.
pub fn set_default(device: PCWSTR, roles: &[ERole]) -> Result<()> {
    // SAFETY: plain COM creation; fails cleanly if the class or the
    // interface is gone.
    let policy: IPolicyConfig =
        unsafe { CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) }?;
    for &role in roles {
        // SAFETY: `device` is a valid, NUL-terminated endpoint id that
        // outlives the call.
        unsafe { policy.SetDefaultEndpoint(device, role) }.ok()?;
    }
    Ok(())
}
