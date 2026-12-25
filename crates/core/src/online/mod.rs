//! The widgets that talk to a service on the internet: what to ask, how to
//! read the answer and when to ask again. Pure, so every service is tested
//! against recorded answers; the sending is in the dock.
//!
//! - [`answer`]: a request and what came back, whatever sends it.
//! - [`poll`]: when a widget may ask again, and how it backs off.
//! - [`device`]: signing in through the browser with a short code.
//! - [`account`]: an account that is signed in that way, and stays so.
//! - [`desk`]: the last reading of each kind, shared by every widget.
//! - [`github`]: the four GitHub widgets.
//! - [`github_service`]: the account and its readings, as the commands
//!   (`src-tauri/src/online/github.rs`) hand them to the widgets.
//! - [`obs`]: OBS' own server on this PC, [`obs_service`] and [`obs_track`]:
//!   the four OBS widgets; [`obs_follow`]: the longest stream.
//! - [`feed`] and [`page`], [`feeds_service`]: the feeds and pages the
//!   user follows, for RSS feed, Headlines and Read later.
//! - [`rates`]: the European Central Bank's exchange rates.
//! - [`key`]: an account that is one key, pasted or handed over.
//! - [`deploys`], [`vercel`] and [`netlify`]: the two deploy widgets.
//! - [`met`]: the weather, from MET Norway.
//! - [`time`]: whether the PC's clock is wrong.
//! - [`history`]: what happened on a day, from Wikipedia.
//! - [`ping`]: how long a server takes to answer, and `icmp`, which asks.
//! - [`meeting`]: the call link in a calendar event.
//! - [`kinds`]: which widgets are here.
//! - [`link`]: which addresses may go to the browser.
//! - `windows`: Windows' own HTTP stack and Credential Manager.

pub mod account;
pub mod answer;
pub mod deploys;
pub mod desk;
pub mod device;
pub mod feed;
pub mod feeds_service;
pub mod github;
pub mod github_service;
pub mod github_views;
pub mod history;
#[cfg(windows)]
pub mod icmp;
pub mod kept_link;
pub mod key;
pub mod kinds;
pub mod link;
pub mod meeting;
pub mod met;
pub mod netlify;
pub mod obs;
pub mod obs_follow;
pub mod obs_service;
pub mod obs_track;
pub mod page;
pub mod ping;
pub mod poll;
pub mod rates;
pub mod time;
pub mod vercel;
#[cfg(windows)]
pub mod windows;

use answer::{Answer, Request};

/// How the app names itself to a service, as MET Norway and Wikimedia ask:
/// product contacts, never the user's.
pub const USER_AGENT: &str = concat!(
    "KaleoDock/",
    env!("CARGO_PKG_VERSION"),
    " (+https://kaleodock.com; support@kaleodock.com)"
);

/// Whatever sends requests: Windows' own HTTP stack in the app, recorded
/// answers in the tests. `None` when the service wasn't reached.
pub trait Net: Send + Sync {
    fn send(&self, request: &Request) -> Option<Answer>;
}

/// Where tokens are kept: Windows Credential Manager in the app.
pub trait Vault: Send + Sync {
    fn read(&self, name: &str) -> Option<String>;
    /// Whether it was saved.
    fn write(&self, name: &str, secret: &str) -> bool;
    fn remove(&self, name: &str);
}

/// What the dock does for a service.
pub trait Host: Send + Sync {
    /// Opens a page in the user's browser. The caller has checked it
    /// ([`link`]).
    fn open(&self, url: &str);
    /// The account moved on: tell every page.
    fn account_changed(&self);
    /// Whether a widget of the service is out, on the desktop or in the
    /// dock. Only a sign-in that waits in the browser asks.
    fn wanted(&self) -> bool {
        true
    }
    /// Runs `work` on a thread of its own.
    fn spawn(&self, work: Box<dyn FnOnce() + Send>);
}

/// What a service is made of.
#[derive(Clone, Copy)]
pub struct Parts {
    pub net: &'static dyn Net,
    pub vault: &'static dyn Vault,
    pub clock: &'static dyn account::Clock,
    pub host: &'static dyn Host,
    pub user_agent: &'static str,
}
