//! Windows' side of the online widgets: requests through Windows' own HTTP
//! stack (`Windows.Web.Http`: the PC's proxy and certificates, no crate),
//! and tokens in Windows Credential Manager.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use tracing::{debug, warn};
use windows::Foundation::Uri;
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
use windows::Storage::Streams::{Buffer, DataReader, IBuffer, InputStreamOptions, UnicodeEncoding};
use windows::Web::Http::Filters::{
    HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior, HttpCookieUsageBehavior,
};
use windows::Web::Http::{
    HttpClient, HttpCompletionOption, HttpMethod, HttpRequestMessage, HttpResponseMessage,
    HttpStringContent, IHttpContent,
};
use windows::Win32::Foundation::{ERROR_NOT_FOUND, FILETIME};
use windows::Win32::Security::Credentials::{
    CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
    CredReadW, CredWriteW,
};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::{AgileReference, HRESULT, HSTRING, Interface, PCWSTR, PWSTR};

use super::answer::{Answer, Body, Request, text};
use super::{Net, Vault, time};
use crate::wallpapers::fetch;

/// The longest a service may take, to the end of its answer.
const PATIENCE: Duration = Duration::from_secs(20);
/// Reading stops here, and the answer is dropped: no widget needs one this
/// long.
const LONGEST: usize = 4 * 1024 * 1024;
/// A calendar can hold years of events, and its server may be slow to
/// write them all out.
const CALENDAR: Limits = Limits {
    patience: Duration::from_mins(1),
    longest: 20 * 1024 * 1024,
};
/// A calendar's link may lead on to another this many times.
const HOPS: usize = 5;
/// `WININET_E_SEC_CERT_DATE_INVALID`: the certificate isn't valid on the
/// PC's date.
const OUT_OF_DATE: HRESULT = HRESULT(0x8007_2F05_u32.cast_signed());
/// An answer is read in pieces of this size.
const PIECE: u32 = 64 * 1024;

/// How long an answer may take, and be.
#[derive(Clone, Copy)]
struct Limits {
    patience: Duration,
    longest: usize,
}

/// Waits for something Windows does, no longer than `until`: what `then`
/// makes of its result, or `None` when it was called off.
macro_rules! finish {
    ($asked:expr, $until:expr, $then:expr) => {{
        let asked = $asked;
        let (done, wait) = mpsc::channel();
        asked.when(move |result| {
            let _ = done.send(result.and_then($then));
        })?;
        let left = $until.saturating_duration_since(Instant::now());
        match wait.recv_timeout(left) {
            Ok(result) => Some(result),
            Err(_) => {
                let _ = asked.Cancel();
                None
            }
        }
    }};
}

/// Sends requests through Windows.
pub struct WindowsNet;

impl Net for WindowsNet {
    fn send(&self, request: &Request) -> Option<Answer> {
        let limits = Limits {
            patience: PATIENCE,
            longest: LONGEST,
        };
        match send(request, limits) {
            Ok(answer) => {
                if let Some(answer) = &answer {
                    time::answered(host(&request.url), answer);
                }
                answer
            }
            Err(err) => {
                if err.code() == OUT_OF_DATE {
                    time::out_of_date(host(&request.url), now_ms());
                }
                // The host only: a path can name a private repository.
                debug!(host = host(&request.url), %err, "online: not reached");
                None
            }
        }
    }
}

/// Asks for the user's calendar. Its link is a secret, the host too, so
/// neither is logged. Its server may lead on to another address.
#[must_use]
pub fn calendar(link: &str, user_agent: &str) -> Option<Answer> {
    let mut url = link.to_owned();
    for _ in 0..=HOPS {
        let request = Request {
            url,
            headers: vec![("User-Agent", user_agent.to_owned())],
            body: Body::None,
        };
        let answer = match send(&request, CALENDAR) {
            Ok(answer) => answer?,
            Err(err) => {
                if err.code() == OUT_OF_DATE {
                    time::out_of_date(host(&request.url), now_ms());
                }
                // Its number only: Windows' words can hold the address.
                debug!(code = err.code().0, "calendar: not reached");
                return None;
            }
        };
        time::answered(host(&request.url), &answer);
        match answer.leads_to(&request.url) {
            Some(next) => url = next,
            None => return Some(answer),
        }
    }
    warn!("calendar: led on without an end");
    Some(Answer {
        status: 508,
        ..Answer::default()
    })
}

/// Whether Windows has a connection to the internet now.
#[must_use]
pub fn is_connected() -> bool {
    NetworkInformation::GetInternetConnectionProfile()
        .and_then(|profile| profile.GetNetworkConnectivityLevel())
        .is_ok_and(|level| level == NetworkConnectivityLevel::InternetAccess)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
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

fn send(request: &Request, limits: Limits) -> windows::core::Result<Option<Answer>> {
    if !request.url.starts_with("https://") {
        warn!("online: only https addresses are asked");
        return Ok(None);
    }
    ask(request, limits)
}

/// The answer, or `None` when it took too long.
fn ask(request: &Request, limits: Limits) -> windows::core::Result<Option<Answer>> {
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
    let until = Instant::now() + limits.patience;
    let client = client()?;
    // Back once the headers are here: the body is read in pieces below, so
    // that one without an end is never held in memory.
    let asked =
        client.SendRequestWithOptionAsync(&message, HttpCompletionOption::ResponseHeadersRead)?;
    let answer = match finish!(asked, until, Ok) {
        Some(response) => response.and_then(|response| read(&response, until, limits.longest)),
        None => Ok(None),
    };
    // Ends a body that wasn't read to its end, too.
    client.Close()?;
    answer
}

/// The answer, or `None` when it took too long.
fn read(
    response: &HttpResponseMessage,
    until: Instant,
    longest: usize,
) -> windows::core::Result<Option<Answer>> {
    let status = u16::try_from(response.StatusCode()?.0).unwrap_or(0);
    let mut headers = Vec::new();
    for pair in response.Headers()? {
        headers.push((pair.Key()?.to_string(), pair.Value()?.to_string()));
    }
    let content = response.Content()?;
    for pair in content.Headers()? {
        headers.push((pair.Key()?.to_string(), pair.Value()?.to_string()));
    }
    let answer = |body: String| {
        Ok(Some(Answer {
            status,
            headers,
            body,
        }))
    };
    let mut body = Vec::new();
    let mut long = false;
    let whole = pieces(&content, || until, &mut |piece| {
        long = body.len() + piece.len() > longest;
        if !long {
            body.extend_from_slice(piece);
        }
        !long
    })?;
    if !whole {
        return Ok(None);
    }
    if long {
        warn!("online: an answer too long to read");
        return answer(String::new());
    }
    // Bytes, not a string from Windows: that one fails on a character set
    // it doesn't know.
    answer(text(body))
}

/// Hands a body to `take` as it comes, until its end or until `take` says
/// no. False when a piece didn't come by `until`.
fn pieces(
    content: &IHttpContent,
    until: impl Fn() -> Instant,
    take: &mut dyn FnMut(&[u8]) -> bool,
) -> windows::core::Result<bool> {
    // Handed over as Windows asks: a stream may belong to its thread.
    let asked = content.ReadAsInputStreamAsync()?;
    let found = finish!(asked, until(), |stream| AgileReference::new(&stream));
    let Some(stream) = found else {
        return Ok(false);
    };
    let stream = stream?.resolve()?;
    let piece = Buffer::Create(PIECE)?;
    loop {
        // Whatever has come so far, instead of waiting for a whole piece.
        let asked = stream.ReadAsync(&piece, PIECE, InputStreamOptions::Partial)?;
        let Some(got) = finish!(asked, until(), |piece| bytes(&piece)) else {
            return Ok(false);
        };
        let got = got?;
        if got.is_empty() || !take(&got) {
            return Ok(true);
        }
    }
}

/// Files, for the wallpapers: with the same client, so no cookie, no
/// redirect followed by itself and nothing kept.
impl fetch::Web for WindowsNet {
    fn get(
        &mut self,
        url: &str,
        take: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<fetch::Answer, fetch::Unreached> {
        match file(url, take) {
            Ok(Some(answer)) => Ok(answer),
            Ok(None) => Err(fetch::Unreached),
            Err(err) => {
                debug!(host = host(url), %err, "file: not reached");
                Err(fetch::Unreached)
            }
        }
    }
}

/// The answer, or `None` when nothing came for as long as `PATIENCE`. A
/// large file may take longer than that in all.
fn file(
    url: &str,
    take: &mut dyn FnMut(&[u8]) -> bool,
) -> windows::core::Result<Option<fetch::Answer>> {
    let soon = || Instant::now() + PATIENCE;
    let message =
        HttpRequestMessage::Create(&HttpMethod::Get()?, &Uri::CreateUri(&HSTRING::from(url))?)?;
    let client = client()?;
    let asked =
        client.SendRequestWithOptionAsync(&message, HttpCompletionOption::ResponseHeadersRead)?;
    let answer = match finish!(asked, soon(), Ok) {
        Some(response) => response.and_then(|response| {
            let status = u16::try_from(response.StatusCode()?.0).unwrap_or(0);
            if status == 200 && !pieces(&response.Content()?, soon, take)? {
                return Ok(None);
            }
            let name = HSTRING::from("Location");
            let headers = response.Headers()?;
            let location = headers
                .HasKey(&name)?
                .then(|| headers.Lookup(&name))
                .transpose()?
                .map(|location| location.to_string());
            Ok(Some(fetch::Answer { status, location }))
        }),
        None => Ok(None),
    };
    // Ends a body that wasn't read to its end, too.
    client.Close()?;
    answer
}

fn bytes(buffer: &IBuffer) -> windows::core::Result<Vec<u8>> {
    let mut bytes = vec![0; buffer.Length()? as usize];
    if !bytes.is_empty() {
        DataReader::FromBuffer(buffer)?.ReadBytes(&mut bytes)?;
    }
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
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// The address of a server on this PC that answers once, with `serve`.
    fn server(serve: impl FnOnce(&mut TcpStream) + Send + 'static) -> Option<String> {
        let server = TcpListener::bind("127.0.0.1:0").ok()?;
        let port = server.local_addr().ok()?.port();
        std::thread::spawn(move || {
            if let Ok((mut page, _)) = server.accept() {
                let _ = page.read(&mut [0; 4096]);
                serve(&mut page);
            }
        });
        Some(format!("http://127.0.0.1:{port}/"))
    }

    fn asked(
        patience: Duration,
        serve: impl FnOnce(&mut TcpStream) + Send + 'static,
    ) -> Option<Answer> {
        let request = Request {
            url: server(serve)?,
            headers: Vec::new(),
            body: Body::None,
        };
        let limits = Limits {
            patience,
            longest: LONGEST,
        };
        ask(&request, limits).ok().flatten()
    }

    #[test]
    fn reads_an_answer_that_comes_in_parts() {
        let answer = asked(PATIENCE, |page| {
            let _ = page.write_all("HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\né".as_bytes());
            std::thread::sleep(Duration::from_millis(100));
            let _ = page.write_all(b"n more");
        });
        assert_eq!(
            answer.map(|answer| (answer.status, answer.body)),
            Some((200, "én more".into()))
        );
    }

    /// The headers that say when to ask again, as Windows hands them over.
    #[test]
    fn the_times_in_an_answer_read() {
        let answer = asked(PATIENCE, |page| {
            let _ = page.write_all(
                b"HTTP/1.1 200 OK\r\nDate: Mon, 21 Dec 2026 21:00:00 GMT\r\n\
                  Expires: Mon, 21 Dec 2026 21:32:00 GMT\r\nAge: 7\r\nContent-Length: 0\r\n\r\n",
            );
        });
        let read = answer.map(|answer| {
            let expires = answer
                .header("expires")
                .and_then(crate::weather::http_or_iso_ms);
            (
                expires.map(|at| answer.until(at, 0)),
                answer.date_ms(),
                answer.header("age").map(str::to_owned),
            )
        });
        assert_eq!(
            read,
            Some((Some(32 * 60_000), Some(1_797_886_800_000), Some("7".into())))
        );
    }

    #[test]
    fn an_answer_without_an_end_is_dropped_at_the_limit() {
        let sent = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&sent);
        let answer = asked(PATIENCE, move |page| {
            let _ = page.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
            let piece = vec![b'a'; PIECE as usize];
            // Ends when the reader hangs up; a hundred times the limit if
            // it never does.
            while count.load(Ordering::SeqCst) < 100 * LONGEST && page.write_all(&piece).is_ok() {
                count.fetch_add(piece.len(), Ordering::SeqCst);
            }
        });
        assert_eq!(answer.map(|answer| answer.body), Some(String::new()));
        assert!(sent.load(Ordering::SeqCst) < 10 * LONGEST);
    }

    /// A year of a shared calendar is longer than other answers may be.
    #[test]
    fn a_calendar_may_be_longer_than_other_answers() {
        let length = LONGEST + 1_000_000;
        let calendar = |limits| {
            let url = server(move |page| {
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n");
                let _ = page.write_all(head.as_bytes());
                let _ = page.write_all(&vec![b'a'; length]);
            })?;
            let request = Request {
                url,
                headers: Vec::new(),
                body: Body::None,
            };
            let answer = ask(&request, limits).ok().flatten()?;
            Some((answer.status, answer.body.len()))
        };
        assert_eq!(calendar(CALENDAR), Some((200, length)));
        let other = Limits {
            longest: LONGEST,
            ..CALENDAR
        };
        assert_eq!(calendar(other), Some((200, 0)));
    }

    /// The answer to `file`, and the bytes it handed over.
    fn got(
        most: usize,
        serve: impl FnOnce(&mut TcpStream) + Send + 'static,
    ) -> (Option<fetch::Answer>, Vec<u8>) {
        let mut bytes = Vec::new();
        let url = server(serve).unwrap_or_default();
        let answer = file(&url, &mut |piece| {
            bytes.extend_from_slice(piece);
            bytes.len() < most
        });
        (answer.ok().flatten(), bytes)
    }

    #[test]
    fn a_file_comes_as_its_bytes() {
        let picture: Vec<u8> = (0..=u8::MAX).cycle().take(300_000).collect();
        let sent = picture.clone();
        let (answer, bytes) = got(usize::MAX, move |page| {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", sent.len());
            let _ = page.write_all(head.as_bytes());
            let _ = page.write_all(&sent);
        });
        assert_eq!(answer.map(|answer| answer.status), Some(200));
        assert!(bytes == picture, "{} bytes", bytes.len());
    }

    #[test]
    fn a_file_s_redirect_is_told_and_not_followed() {
        let (answer, bytes) = got(usize::MAX, |page| {
            let _ = page.write_all(
                b"HTTP/1.1 302 Found\r\nLocation: https://example.com/a?b=c\r\nContent-Length: 4\r\n\r\nmove",
            );
        });
        let expected = fetch::Answer {
            status: 302,
            location: Some("https://example.com/a?b=c".into()),
        };
        assert_eq!(answer, Some(expected));
        assert!(bytes.is_empty());
    }

    #[test]
    fn a_file_is_let_go_of_when_it_is_too_long() {
        let (answer, bytes) = got(100_000, |page| {
            let _ = page.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
            while page.write_all(&[b'a'; 4096]).is_ok() {}
        });
        assert_eq!(answer.map(|answer| answer.status), Some(200));
        assert!(bytes.len() < 100_000 + PIECE as usize);
    }

    #[test]
    fn an_answer_that_stalls_is_given_up() {
        let answer = asked(Duration::from_millis(500), |page| {
            let _ = page.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nhalf");
            std::thread::sleep(Duration::from_secs(5));
        });
        assert_eq!(answer, None);
    }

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
