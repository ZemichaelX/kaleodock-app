//! Windows' side of the online widgets: requests through Windows' own HTTP
//! stack (`Windows.Web.Http`: the PC's proxy and certificates, no crate),
//! and tokens in Windows Credential Manager.

use std::sync::mpsc;
use std::time::Duration;

use tracing::{debug, warn};
use windows::Foundation::Uri;
use windows::Storage::Streams::UnicodeEncoding;
use windows::Web::Http::Filters::{
    HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior, HttpCookieUsageBehavior,
};
use windows::Web::Http::{
    HttpClient, HttpMethod, HttpRequestMessage, HttpResponseMessage, HttpStringContent,
    IHttpContent,
};
use windows::Win32::Foundation::{ERROR_NOT_FOUND, FILETIME};
use windows::Win32::Security::Credentials::{
    CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
    CredReadW, CredWriteW,
};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR};

use super::answer::{Answer, Body, Request};
use super::{Net, Vault};

/// The longest a service may take.
const PATIENCE: Duration = Duration::from_secs(20);
/// Answers longer than this are dropped unread: no widget needs one.
const LONGEST: u64 = 4 * 1024 * 1024;

/// Sends requests through Windows.
pub struct WindowsNet;

impl Net for WindowsNet {
    fn send(&self, request: &Request) -> Option<Answer> {
        match send(request) {
            Ok(answer) => answer,
            Err(err) => {
                // The host only: a path can name a private repository.
                debug!(host = host(&request.url), %err, "online: not reached");
                None
            }
        }
    }
}

fn host(url: &str) -> &str {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?']).next())
        .unwrap_or("")
}

/// A client that keeps nothing on disk, sends no cookies, never asks the
/// user for a password and never follows a redirect: one could carry the
/// token to another host.
fn client() -> windows::core::Result<HttpClient> {
    let filter = HttpBaseProtocolFilter::new()?;
    filter.SetAllowUI(false)?;
    filter.SetAllowAutoRedirect(false)?;
    filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
    let cache = filter.CacheControl()?;
    cache.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
    cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
    HttpClient::Create(&filter)
}

fn content(body: &str, kind: &str) -> windows::core::Result<IHttpContent> {
    HttpStringContent::CreateFromStringWithEncodingAndMediaType(
        &HSTRING::from(body),
        UnicodeEncoding::Utf8,
        &HSTRING::from(kind),
    )?
    .cast()
}

fn send(request: &Request) -> windows::core::Result<Option<Answer>> {
    if !request.url.starts_with("https://") {
        warn!("online: only https addresses are asked");
        return Ok(None);
    }
    let url = Uri::CreateUri(&HSTRING::from(&request.url))?;
    let method = match request.body {
        Body::None => HttpMethod::Get()?,
        Body::Json(_) | Body::Form(_) => HttpMethod::Post()?,
    };
    let message = HttpRequestMessage::Create(&method, &url)?;
    let headers = message.Headers()?;
    for (name, value) in &request.headers {
        headers.TryAppendWithoutValidation(&HSTRING::from(*name), &HSTRING::from(value))?;
    }
    match &request.body {
        Body::None => {}
        Body::Json(body) => message.SetContent(&content(body, "application/json")?)?,
        Body::Form(body) => {
            message.SetContent(&content(body, "application/x-www-form-urlencoded")?)?;
        }
    }
    let client = client()?;
    let asked = client.SendRequestAsync(&message)?;
    let (done, wait) = mpsc::channel();
    asked.when(move |answer| {
        let _ = done.send(answer);
    })?;
    let Ok(answer) = wait.recv_timeout(PATIENCE) else {
        asked.Cancel()?;
        client.Close()?;
        return Ok(None);
    };
    let answer = answer.and_then(|response| read(&response));
    client.Close()?;
    answer.map(Some)
}

fn read(response: &HttpResponseMessage) -> windows::core::Result<Answer> {
    let status = u16::try_from(response.StatusCode()?.0).unwrap_or(0);
    let mut headers = Vec::new();
    for pair in response.Headers()? {
        headers.push((pair.Key()?.to_string(), pair.Value()?.to_string()));
    }
    let content = response.Content()?;
    for pair in content.Headers()? {
        headers.push((pair.Key()?.to_string(), pair.Value()?.to_string()));
    }
    // The whole answer is here already (the default completion option).
    let length = content.BufferAllAsync()?.join()?;
    let body = if length > LONGEST {
        warn!(length, "online: an answer too long to read");
        String::new()
    } else {
        // Bytes, not ReadAsString: that one fails on a character set it
        // doesn't know, and every service here answers in UTF-8.
        let buffer = content.ReadAsBufferAsync()?.join()?;
        String::from_utf8_lossy(&bytes(&buffer)?).into_owned()
    };
    Ok(Answer {
        status,
        headers,
        body,
    })
}

fn bytes(buffer: &windows::Storage::Streams::IBuffer) -> windows::core::Result<Vec<u8>> {
    let reader = windows::Storage::Streams::DataReader::FromBuffer(buffer)?;
    let mut bytes = vec![0; buffer.Length()? as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

/// Windows Credential Manager, for this Windows user on this PC (it
/// doesn't roam). Each entry is named `KaleoDock/<service>/...`, so the
/// uninstaller can find and delete them all (docs/decisions.md).
pub struct CredentialManager;

fn target(name: &str) -> HSTRING {
    HSTRING::from(format!("KaleoDock/{name}"))
}

impl Vault for CredentialManager {
    fn read(&self, name: &str) -> Option<String> {
        let target = target(name);
        let mut found: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `target` lives through the call; `found` is ours to fill.
        let read = unsafe {
            CredReadW(
                PCWSTR(target.as_ptr()),
                CRED_TYPE_GENERIC,
                None,
                &raw mut found,
            )
        };
        if let Err(err) = read {
            if err.code() != ERROR_NOT_FOUND.to_hresult() {
                warn!(%err, "online: a saved sign-in wasn't read");
            }
            return None;
        }
        // SAFETY: CredReadW succeeded, so `found` points to a credential
        // that is ours until CredFree.
        let credential = unsafe { found.as_ref() }?;
        let length = credential.CredentialBlobSize as usize;
        let secret = if credential.CredentialBlob.is_null() || length == 0 {
            None
        } else {
            // SAFETY: Windows says the blob holds `length` bytes, and it
            // stays until CredFree below; the text is copied out first.
            let blob = unsafe { std::slice::from_raw_parts(credential.CredentialBlob, length) };
            std::str::from_utf8(blob).ok().map(str::to_owned)
        };
        // SAFETY: from CredReadW, freed once, and not used after this.
        unsafe { CredFree(found.cast()) };
        secret
    }

    fn write(&self, name: &str, secret: &str) -> bool {
        let target = target(name);
        let user = HSTRING::from("Kaleo Dock");
        let Ok(length) = u32::try_from(secret.len()) else {
            return false;
        };
        let credential = CREDENTIALW {
            Flags: CRED_FLAGS(0),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_ptr().cast_mut()),
            Comment: PWSTR::null(),
            LastWritten: FILETIME::default(),
            CredentialBlobSize: length,
            CredentialBlob: secret.as_ptr().cast_mut(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: PWSTR::null(),
            UserName: PWSTR(user.as_ptr().cast_mut()),
        };
        // SAFETY: every pointer in `credential` lives through the call,
        // and Windows only reads them.
        match unsafe { CredWriteW(&raw const credential, 0) } {
            Ok(()) => true,
            Err(err) => {
                warn!(%err, "online: a sign-in wasn't saved");
                false
            }
        }
    }

    fn remove(&self, name: &str) {
        let target = target(name);
        // SAFETY: `target` lives through the call.
        let removed = unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) };
        if let Err(err) = removed
            && err.code() != ERROR_NOT_FOUND.to_hresult()
        {
            warn!(%err, "online: a sign-in wasn't removed");
        }
    }
}

/// A disk's size by its letter.
#[must_use]
pub fn disk_size(letter: char) -> Option<u64> {
    let root = HSTRING::from(format!("{letter}:\\"));
    let mut total = 0_u64;
    // SAFETY: `root` and `total` live through the call.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), None, Some(&raw mut total), None) }.ok()?;
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_manager_keeps_changes_and_forgets_a_secret() {
        let name = format!("test {}", std::process::id());
        let vault = CredentialManager;
        assert_eq!(vault.read(&name), None);
        assert!(vault.write(&name, "één"));
        assert_eq!(vault.read(&name).as_deref(), Some("één"));
        assert!(vault.write(&name, "two"));
        assert_eq!(vault.read(&name).as_deref(), Some("two"));
        vault.remove(&name);
        assert_eq!(vault.read(&name), None);
        vault.remove(&name);
    }

    #[test]
    fn only_https_is_asked() {
        let request = Request {
            url: "http://example.com/".into(),
            headers: Vec::new(),
            body: Body::None,
        };
        assert!(WindowsNet.send(&request).is_none());
    }

    #[test]
    fn the_log_names_only_the_host() {
        assert_eq!(
            host("https://api.github.com/repos/a/private"),
            "api.github.com"
        );
    }
}
