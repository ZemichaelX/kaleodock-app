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
//! - [`serve`]: the widgets' questions and answers, as the page sends them.
//! - [`kinds`]: which widgets are here, and which are ready.
//! - `windows`: Windows' own HTTP stack and Credential Manager.

pub mod account;
pub mod answer;
pub mod desk;
pub mod device;
pub mod github;
mod github_views;
pub mod kinds;
pub mod poll;
pub mod serve;
#[cfg(windows)]
pub mod windows;

use answer::{Answer, Request};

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
