//! A plain HTTPS GET through Windows' own HTTP stack (`Windows.Web.Http`):
//! it honours the PC's proxy and certificates, and adds no crate. Used by
//! the widgets the user turns on, for the services they name.

use windows::Foundation::Uri;
use windows::Storage::Streams::UnicodeEncoding;
use windows::Web::Http::{
    HttpClient, HttpMethod, HttpRequestMessage, HttpStatusCode, HttpStringContent,
};
use windows::core::HSTRING;

/// What came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// Empty for 304 Not Modified.
    pub body: String,
    /// The `Expires` and `Last-Modified` headers, as sent.
    pub expires: Option<String>,
    pub last_modified: Option<String>,
    /// The response's `Date` header, as sent (`post_json` only).
    pub date: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Windows HTTP: {0}")]
    Windows(#[from] windows::core::Error),
}

fn header(
    headers: &windows::Web::Http::Headers::HttpContentHeaderCollection,
    name: &str,
) -> Option<String> {
    let key = HSTRING::from(name);
    if !headers.HasKey(&key).unwrap_or(false) {
        return None;
    }
    headers.Lookup(&key).ok().map(|value| value.to_string())
}

fn response_header(
    headers: &windows::Web::Http::Headers::HttpResponseHeaderCollection,
    name: &str,
) -> Option<String> {
    let key = HSTRING::from(name);
    if !headers.HasKey(&key).unwrap_or(false) {
        return None;
    }
    headers.Lookup(&key).ok().map(|value| value.to_string())
}

/// GETs `url` with this `User-Agent`, and `If-Modified-Since` when given.
/// Blocks until the answer: call it off the UI.
///
/// # Errors
/// When Windows can't reach the host or the answer can't be read.
pub fn get(
    url: &str,
    user_agent: &str,
    if_modified_since: Option<&str>,
) -> Result<Response, Error> {
    let client = HttpClient::new()?;
    let headers = client.DefaultRequestHeaders()?;
    headers.UserAgent()?.ParseAdd(&HSTRING::from(user_agent))?;
    let request =
        HttpRequestMessage::Create(&HttpMethod::Get()?, &Uri::CreateUri(&HSTRING::from(url))?)?;
    if let Some(since) = if_modified_since {
        request.Headers()?.TryAppendWithoutValidation(
            &HSTRING::from("If-Modified-Since"),
            &HSTRING::from(since),
        )?;
    }
    let response = client.SendRequestAsync(&request)?.join()?;
    let status = response.StatusCode()?;
    let content = response.Content()?;
    let content_headers = content.Headers()?;
    let body = if status == HttpStatusCode::NotModified {
        String::new()
    } else {
        content.ReadAsStringAsync()?.join()?.to_string()
    };
    let _ = client.Close();
    Ok(Response {
        status: u16::try_from(status.0).unwrap_or(0),
        body,
        expires: header(&content_headers, "Expires"),
        last_modified: header(&content_headers, "Last-Modified"),
        date: None,
    })
}

/// POSTs `body` as JSON to `url` with this `User-Agent`. Blocks until the
/// answer: call it off the UI. Any status comes back as a [`Response`],
/// with the server's `Date`; only a host that can't be reached is an error.
///
/// # Errors
/// When Windows can't reach the host or the answer can't be read.
pub fn post_json(url: &str, user_agent: &str, body: &str) -> Result<Response, Error> {
    let client = HttpClient::new()?;
    let headers = client.DefaultRequestHeaders()?;
    headers.UserAgent()?.ParseAdd(&HSTRING::from(user_agent))?;
    let content = HttpStringContent::CreateFromStringWithEncodingAndMediaType(
        &HSTRING::from(body),
        UnicodeEncoding::Utf8,
        &HSTRING::from("application/json"),
    )?;
    let response = client
        .PostAsync(&Uri::CreateUri(&HSTRING::from(url))?, &content)?
        .join()?;
    let status = response.StatusCode()?;
    let date = response
        .Headers()
        .ok()
        .and_then(|headers| response_header(&headers, "Date"));
    let answer = response.Content()?.ReadAsStringAsync()?.join()?.to_string();
    let _ = client.Close();
    Ok(Response {
        status: u16::try_from(status.0).unwrap_or(0),
        body: answer,
        expires: None,
        last_modified: None,
        date,
    })
}
