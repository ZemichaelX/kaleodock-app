//! What Vercel deploys and Netlify deploys have in common: a site the user
//! picks, and its latest deploys. Read only.

use super::answer::Outcome;
use crate::outside;

pub(super) const MINUTE: i64 = 60_000;
/// How often a site's deploys are asked for: while one is going, and while
/// none is.
const GOING_MS: i64 = MINUTE / 2;
pub(super) const DEPLOYS_MS: i64 = 2 * MINUTE;
/// How often the sites are, for the list to pick from.
pub(super) const SITES_MS: i64 = 10 * MINUTE;
/// How many deploys are asked for, and kept for a widget.
pub(super) const DEPLOYS: usize = 20;
/// Sites whose deploys are kept: one for each widget out.
pub(super) const WATCHED: usize = 12;

/// A site (Netlify) or project (Vercel) to watch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub id: String,
    pub name: String,
    /// The team it belongs to, where asking about it needs one.
    pub team: Option<String>,
}

/// How far a deploy is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Building,
    /// Built, and on its way to the servers.
    Deploying,
    Ready,
    Failed,
    /// Cancelled or skipped.
    Stopped,
}

impl Stage {
    #[must_use]
    pub const fn going(self) -> bool {
        matches!(self, Self::Waiting | Self::Building | Self::Deploying)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deploy {
    pub id: String,
    /// The commit's or pull request's title.
    pub title: Option<String>,
    pub branch: Option<String>,
    pub by: Option<String>,
    pub stage: Stage,
    /// For the site itself, not a preview.
    pub production: bool,
    pub started_ms: i64,
    /// How long it took; `None` while it is going, or when it isn't known.
    pub seconds: Option<u32>,
    /// When it became the live site, for the deploys that did.
    pub live_ms: Option<i64>,
    /// The page it made.
    pub url: Option<String>,
    /// Its page at the service, with the logs.
    pub logs: Option<String>,
}

/// An ID out of the page's storage goes into an address: nothing but what
/// the services' IDs are made of.
#[must_use]
pub(super) fn good_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// A title's first line, without the space around it.
#[must_use]
pub(super) fn first_line(text: &str) -> Option<String> {
    let line = text.trim().lines().next()?.trim();
    (!line.is_empty()).then(|| outside::words(line.to_owned()))
}

/// Whole seconds between two times, if that is an answer at all.
#[must_use]
pub(super) fn seconds(from_ms: i64, to_ms: i64) -> Option<u32> {
    u32::try_from((to_ms - from_ms) / 1000).ok()
}

/// The deploys with how soon to ask again: sooner while the newest few
/// still have some way to go.
pub(super) fn paced(deploys: Vec<Deploy>) -> (Vec<Deploy>, Option<i64>) {
    let going = deploys.iter().take(5).any(|deploy| deploy.stage.going());
    let every = if going { GOING_MS } else { DEPLOYS_MS };
    (deploys, Some(every))
}

/// The deploys in a form we know. When the newest isn't in one, the one
/// before it would pass for the latest: no reading, then.
pub(super) fn known(all: impl Iterator<Item = Option<Deploy>>) -> Result<Vec<Deploy>, Outcome> {
    let mut all = all.peekable();
    if matches!(all.peek(), Some(None)) {
        return Err(Outcome::Unreadable);
    }
    Ok(all.flatten().collect())
}

/// A 403 or a 404 about one site: gone, or not this account's to see.
#[must_use]
pub(super) fn of_one_site(outcome: Outcome, status: Option<u16>) -> Outcome {
    match (outcome, status) {
        (Outcome::Refused, Some(403 | 404)) => Outcome::Missing,
        (outcome, _) => outcome,
    }
}
