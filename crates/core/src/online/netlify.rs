//! Netlify deploys (Figma 81:3429), after a sign-in in the browser.
//!
//! The sign-in is Netlify's own for apps on a PC: the app asks for a
//! ticket with its public client ID, the user says yes to it on
//! app.netlify.com, and the app trades the ticket for a token. There is no
//! secret in the app, no server on the PC, and the token is never in an
//! address, as it is with a redirect: for a redirect to localhost Netlify
//! documents the implicit flow alone, without PKCE.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use tracing::warn;

use super::answer::{Answer, Body, Outcome, Request, encode, sort, unread};
use super::deploys::{
    DEPLOYS, DEPLOYS_MS, Deploy, MINUTE, SITES_MS, Site, Stage, WATCHED, first_line, good_id,
    known, of_one_site, paced, seconds,
};
use super::desk::{Desk, Reading};
use super::key::{Account, Key, Made, Stand, Why, clean};
use super::link::web;
use super::{Host, Parts};
use crate::weather::http_or_iso_ms;

/// Netlify's own address for its API.
pub const API: &str = "https://api.netlify.com/api/v1";
/// What the user's sites are asked with.
pub const SITES: &str = "/sites?filter=all&per_page=100";
const APP: &str = "https://app.netlify.com";
/// How often the ticket is looked at, and for how long.
const LOOK_MS: i64 = 3_000;
const WAIT_MS: i64 = 10 * MINUTE;
/// A deploy that took longer than this was published by hand later on.
const LONGEST_S: u32 = 3_600;

/// Where the account stands, for the Connect states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// A build without Netlify's client ID can't sign in.
    NotSetUp,
    Is(Stand),
}

fn read<T: DeserializeOwned>(answer: &Answer) -> Result<T, Outcome> {
    serde_json::from_str(&answer.body).map_err(|_| unread(answer))
}

// ---- Signing in -------------------------------------------------------

#[derive(Deserialize)]
struct Ticket {
    id: String,
    /// `null` until the user has answered: Netlify's description says a
    /// boolean, its answer to a new ticket doesn't.
    authorized: Option<bool>,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

/// Asks without a token, for the ticket.
fn ask(parts: &Parts, path: &str, body: Body) -> Result<Answer, Why> {
    let request = Request {
        url: format!("{API}{path}"),
        headers: vec![
            ("Accept", "application/json".to_owned()),
            ("User-Agent", parts.user_agent.to_owned()),
        ],
        body,
    };
    let answer = parts.net.send(&request);
    match (sort(answer.as_ref(), parts.clock.now_ms()), answer) {
        (Outcome::Fresh, Some(answer)) => Ok(answer),
        (Outcome::Offline, _) => Err(Why::Offline),
        (_, answer) => {
            refused(path, answer.map(|answer| answer.status));
            Err(Why::Refused)
        }
    }
}

/// The log's word on a sign-in that Netlify, or the reading of its answer,
/// ended: the step and the answer's number. Never the ticket.
fn refused(path: &str, status: Option<u16>) -> Why {
    let step = if path.ends_with("/exchange") {
        "trade the ticket for a token"
    } else if path.contains('?') {
        "ask for a ticket"
    } else {
        "look at the ticket"
    };
    warn!(step, status, "online: Netlify did not finish a sign-in");
    Why::Refused
}

/// From a ticket to the token. `None` as an error is a try nobody waits
/// for any more. Blocks while the user is in the browser.
fn sign_in(
    account: &Account,
    parts: &Parts,
    attempt: u64,
    client: &str,
) -> Result<String, Option<Why>> {
    let path = format!("/oauth/tickets?client_id={}", encode(client));
    let answer = ask(parts, &path, Body::Json("{}".to_owned()))?;
    let ticket: Ticket = read(&answer).map_err(|_| refused(&path, Some(answer.status)))?;
    if !good_id(&ticket.id) {
        return Err(Some(Why::Refused));
    }
    let page = format!("{APP}/authorize?response_type=ticket&ticket={}", ticket.id);
    if !account.to_browser(attempt, page.clone()) {
        return Err(None);
    }
    let host: &dyn Host = parts.host;
    host.open(&page);
    host.account_changed();
    let until = parts.clock.now_ms() + WAIT_MS;
    let look = format!("/oauth/tickets/{}", ticket.id);
    loop {
        parts.clock.sleep_ms(LOOK_MS);
        // Cancelled, or the last widget went: nothing more is sent.
        if !account.waits(attempt) || !host.wanted() {
            return Err(None);
        }
        if parts.clock.now_ms() >= until {
            return Err(Some(Why::Expired));
        }
        // Not reached for a moment is not the end of it.
        let said_yes = match ask(parts, &look, Body::None) {
            Ok(answer) => {
                read::<Ticket>(&answer).is_ok_and(|ticket| ticket.authorized == Some(true))
            }
            Err(Why::Offline) => false,
            Err(why) => return Err(Some(why)),
        };
        if said_yes {
            break;
        }
    }
    let trade = format!("{look}/exchange");
    let answer = ask(parts, &trade, Body::Json("{}".to_owned()))?;
    let token: Token = read(&answer).map_err(|_| refused(&trade, Some(answer.status)))?;
    let token = clean(&token.access_token).ok_or(Why::Refused)?;
    Ok(token.to_owned())
}

// ---- Reading ----------------------------------------------------------

fn get(key: &Key, path: &str) -> Result<Answer, (Outcome, Option<u16>)> {
    match key.send(&key.bearer(format!("{API}{path}"))) {
        (Outcome::Fresh, Some(answer)) => Ok(answer),
        (outcome, answer) => Err((outcome, answer.map(|answer| answer.status))),
    }
}

#[derive(Deserialize)]
struct NetlifySite {
    id: String,
    name: String,
    updated_at: Option<String>,
}

fn sites(key: &Key) -> Made<Vec<Site>> {
    let answer = get(key, SITES).map_err(|(outcome, _)| outcome)?;
    let mut all: Vec<NetlifySite> = read(&answer)?;
    // ISO times in UTC sort as text.
    all.sort_by(|one, two| two.updated_at.cmp(&one.updated_at));
    let sites = all.into_iter().map(|site| Site {
        id: site.id,
        name: site.name,
        team: None,
    });
    Ok((sites.collect(), None))
}

/// As `GET /sites/{id}/deploys` gives it (Netlify's published API
/// description, `definitions.deploy`).
#[derive(Deserialize)]
struct NetlifyDeploy {
    id: String,
    state: String,
    name: Option<String>,
    title: Option<String>,
    branch: Option<String>,
    context: Option<String>,
    error_message: Option<String>,
    #[serde(default)]
    skipped: Option<bool>,
    created_at: String,
    published_at: Option<String>,
    ssl_url: Option<String>,
    deploy_ssl_url: Option<String>,
}

impl NetlifyDeploy {
    fn deploy(self) -> Option<Deploy> {
        let started_ms = http_or_iso_ms(&self.created_at)?;
        // Netlify calls a build that was cancelled or skipped an error too.
        let stopped = self.skipped == Some(true)
            || self
                .error_message
                .as_deref()
                .is_some_and(|said| said.starts_with("Cancel") || said.starts_with("Skipped"));
        let stage = match self.state.as_str() {
            "new" | "pending_review" | "accepted" | "enqueued" => Stage::Waiting,
            "building" | "retrying" => Stage::Building,
            "uploading" | "uploaded" | "preparing" | "prepared" | "processing" | "processed" => {
                Stage::Deploying
            }
            "ready" => Stage::Ready,
            "error" if stopped => Stage::Stopped,
            "error" => Stage::Failed,
            "rejected" => Stage::Stopped,
            _ => return None,
        };
        let live_ms = self
            .published_at
            .as_deref()
            .and_then(http_or_iso_ms)
            .filter(|_| stage == Stage::Ready);
        let page = if live_ms.is_some() {
            self.ssl_url
        } else {
            self.deploy_ssl_url
        };
        Some(Deploy {
            title: self.title.as_deref().and_then(first_line),
            branch: self.branch.as_deref().and_then(first_line),
            by: None,
            stage,
            production: self.context.as_deref() == Some("production"),
            started_ms,
            seconds: live_ms
                .and_then(|at| seconds(started_ms, at))
                .filter(|took| *took <= LONGEST_S),
            live_ms,
            url: page
                .filter(|_| stage == Stage::Ready)
                .as_deref()
                .and_then(web),
            logs: self
                .name
                .filter(|name| good_id(name) && good_id(&self.id))
                .map(|name| format!("{APP}/sites/{name}/deploys/{}", self.id)),
            id: self.id,
        })
    }
}

fn deploys(key: &Key, site: &str) -> Made<Vec<Deploy>> {
    if !good_id(site) {
        return Err(Outcome::Refused);
    }
    let answer = get(key, &format!("/sites/{site}/deploys?per_page={DEPLOYS}"))
        .map_err(|(outcome, status)| of_one_site(outcome, status))?;
    let all: Vec<NetlifyDeploy> = read(&answer)?;
    Ok(paced(known(all.into_iter().map(NetlifyDeploy::deploy))?))
}

/// The user's Netlify, as the widgets use it. The commands in
/// `src-tauri/src/online/deploys.rs` call these one to one.
pub struct Netlify {
    parts: Parts,
    /// The app's public ID at Netlify; `None` in a build without it.
    client: Option<&'static str>,
    account: Account,
    sites: Desk<(), Vec<Site>>,
    deploys: Desk<String, Vec<Deploy>>,
}

impl Netlify {
    #[must_use]
    pub const fn new(parts: Parts, client: Option<&'static str>) -> Self {
        Self {
            parts,
            client,
            account: Account::new("netlify/account", parts),
            sites: Desk::new(1),
            deploys: Desk::new(WATCHED),
        }
    }

    #[must_use]
    pub fn account(&self) -> Standing {
        match self.client {
            Some(_) => Standing::Is(self.account.stand()),
            None => Standing::NotSetUp,
        }
    }

    /// Signs in; the host hears of each step.
    pub fn connect(&'static self) {
        let Some(client) = self.client else {
            return;
        };
        let Some(attempt) = self.account.begin() else {
            return;
        };
        self.parts.host.account_changed();
        self.parts.host.spawn(Box::new(move || {
            let got = sign_in(&self.account, &self.parts, attempt, client);
            // Nothing read before this sign-in may show after it.
            self.forget();
            if self.account.finish(attempt, got) {
                self.parts.host.account_changed();
            }
        }));
    }

    /// Stops a sign-in, or signs out: the token and every reading go.
    pub fn disconnect(&self) {
        self.account.leave();
        self.forget();
        self.parts.host.account_changed();
    }

    fn forget(&self) {
        self.sites.clear();
        self.deploys.clear();
    }

    /// The browser page to say yes on, again.
    pub fn open_sign_in(&self) {
        if let Some(page) = self.account.page() {
            self.parts.host.open(&page);
        }
    }

    /// Opens a deploy's page or its logs.
    pub fn open(&self, url: &str) {
        if let Some(url) = web(url) {
            self.parts.host.open(&url);
        }
    }

    /// Windows is back on the network: the next question is asked at once.
    pub fn back_online(&self) {
        self.sites.back_online();
        self.deploys.back_online();
    }

    // The readings below may wait for the network: call them off the UI.

    pub fn sites(&self) -> Reading<Vec<Site>> {
        self.account.read(&self.sites, &(), SITES_MS, sites)
    }

    /// The latest deploys of a site, newest first.
    pub fn deploys(&self, site: &str) -> Reading<Vec<Deploy>> {
        self.account
            .read(&self.deploys, &site.to_owned(), DEPLOYS_MS, |key| {
                deploys(key, site)
            })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::super::key::bench::{Bench, NOW, answer, bench};
    use super::super::poll::Health;
    use super::*;

    const SITE: &str = "9d1c2f34-docs";

    fn recorded(request: &Request) -> Option<Answer> {
        let url = request.url.strip_prefix(API)?;
        let (status, body) = match url {
            "/oauth/tickets?client_id=app" => (
                201,
                r#"{"id":"t1c-k3t","client_id":"app","authorized":null,"created_at":"2026-12-21T21:39:00.000Z"}"#,
            ),
            "/oauth/tickets?client_id=stranger" => (
                401,
                r#"{"code":401,"message":"OAuth application not found"}"#,
            ),
            "/oauth/tickets/t1c-k3t" => (200, r#"{"id":"t1c-k3t","authorized":true}"#),
            "/oauth/tickets/t1c-k3t/exchange" => (
                201,
                r#"{"id":"a","access_token":"tok","user_id":"u","user_email":"mara@example.com"}"#,
            ),
            "/sites?filter=all&per_page=100" => (
                200,
                r#"[{"id":"9d1c2f34-site","name":"fieldnote-help","updated_at":"2026-12-01T10:00:00.000Z"},{"id":"9d1c2f34-docs","name":"fieldnote-docs","updated_at":"2026-12-21T21:38:00.000Z"}]"#,
            ),
            "/sites/9d1c2f34-docs/deploys?per_page=20" => {
                (200, include_str!("fixtures/netlify-deploys.json"))
            }
            "/sites/gone/deploys?per_page=20" => (404, r#"{"code":404,"message":"Not Found"}"#),
            _ => return None,
        };
        Some(answer(status, body))
    }

    fn netlify(client: Option<&'static str>) -> (&'static Netlify, Bench) {
        let bench = bench(recorded);
        (
            Box::leak(Box::new(Netlify::new(bench.parts, client))),
            bench,
        )
    }

    #[test]
    fn signing_in_goes_through_the_browser_and_keeps_the_token() {
        let (netlify, bench) = netlify(Some("app"));
        netlify.connect();
        assert_eq!(netlify.account(), Standing::Is(Stand::In));
        assert_eq!(
            bench.host.opened(),
            ["https://app.netlify.com/authorize?response_type=ticket&ticket=t1c-k3t"]
        );
        // The user's address, which comes with the token, is not kept.
        let kept = bench.vault.kept();
        assert_eq!(kept.get("netlify/account").map(String::as_str), Some("tok"));
        // The ticket is asked for without any token, and by POST.
        let sent = bench.net.sent();
        assert_eq!(sent.len(), 3);
        assert!(
            sent.iter()
                .all(|one| one.headers.iter().all(|(name, _)| *name != "Authorization"))
        );
        assert!(matches!(
            (&sent[0].body, &sent[1].body, &sent[2].body),
            (Body::Json(_), Body::None, Body::Json(_))
        ));
        netlify.disconnect();
        assert_eq!(netlify.account(), Standing::Is(Stand::Out(None)));
        assert!(bench.vault.kept().is_empty());
    }

    #[test]
    fn a_sign_in_that_fails_says_why() {
        let (netlify_, bench) = netlify(None);
        netlify_.connect();
        assert_eq!(netlify_.account(), Standing::NotSetUp);
        assert!(bench.net.sent().is_empty());

        let (netlify_, _) = netlify(Some("stranger"));
        netlify_.connect();
        assert_eq!(
            netlify_.account(),
            Standing::Is(Stand::Out(Some(Why::Refused)))
        );

        let (netlify_, bench) = netlify(Some("app"));
        bench.net.away.store(true, Ordering::SeqCst);
        netlify_.connect();
        assert_eq!(
            netlify_.account(),
            Standing::Is(Stand::Out(Some(Why::Offline)))
        );

        // No widget left to show it: it stops, and nobody is told off.
        let (netlify_, bench) = netlify(Some("app"));
        bench.host.gone.store(true, Ordering::SeqCst);
        netlify_.connect();
        assert_eq!(netlify_.account(), Standing::Is(Stand::Out(None)));
        assert_eq!(bench.net.sent().len(), 1);
    }

    #[test]
    fn a_ticket_nobody_says_yes_to_runs_out() {
        let waiting = |request: &Request| {
            // As Netlify sends a ticket nobody has answered.
            let id = r#"{"id":"t1c-k3t","authorized":null}"#;
            request
                .url
                .contains("/oauth/tickets")
                .then(|| answer(200, id))
        };
        let bench = bench(waiting);
        let netlify: &'static Netlify = Box::leak(Box::new(Netlify::new(bench.parts, Some("app"))));
        netlify.connect();
        assert_eq!(
            netlify.account(),
            Standing::Is(Stand::Out(Some(Why::Expired)))
        );
        // Every three seconds for ten minutes, and no more.
        assert_eq!(bench.net.sent().len(), 200);
        assert_eq!(bench.clock.0.load(Ordering::SeqCst), NOW + WAIT_MS);
    }

    #[test]
    fn a_ticket_reads_with_any_word_on_the_yes() {
        for (body, yes) in [
            (r#"{"id":"t","authorized":true}"#, Some(true)),
            (r#"{"id":"t","authorized":false}"#, Some(false)),
            (r#"{"id":"t","authorized":null}"#, None),
            (r#"{"id":"t"}"#, None),
        ] {
            let ticket: Ticket = serde_json::from_str(body).unwrap_or_else(|_| panic!("{body}"));
            assert_eq!(ticket.authorized, yes, "{body}");
        }
    }

    #[test]
    fn deploys_read_as_netlify_sends_them() {
        let (netlify, _) = netlify(Some("app"));
        netlify.connect();
        let sites = netlify.sites().value.unwrap_or_default();
        let names: Vec<_> = sites.iter().map(|site| site.name.as_str()).collect();
        assert_eq!(names, ["fieldnote-docs", "fieldnote-help"]);
        let all = netlify.deploys(SITE).value.unwrap_or_default();
        let stages: Vec<_> = all.iter().map(|deploy| deploy.stage).collect();
        assert_eq!(
            stages,
            [
                Stage::Building,
                Stage::Ready,
                Stage::Ready,
                Stage::Failed,
                Stage::Stopped,
                Stage::Ready
            ]
        );
        let live = &all[1];
        assert_eq!(live.title.as_deref(), Some("Fix nav contrast"));
        assert_eq!(live.seconds, Some(180));
        assert!(live.production && live.live_ms.is_some());
        assert_eq!(
            live.url.as_deref(),
            Some("https://fieldnote-docs.netlify.app")
        );
        assert_eq!(
            live.logs.as_deref(),
            Some("https://app.netlify.com/sites/fieldnote-docs/deploys/6766d047")
        );
        // A preview has a page of its own, and never was the live site.
        let preview = &all[5];
        assert!(!preview.production && preview.live_ms.is_none());
        assert_eq!(
            preview.url.as_deref(),
            Some("https://6766d042--fieldnote-docs.netlify.app")
        );
    }

    #[test]
    fn trouble_is_told_apart() {
        let (netlify, bench) = netlify(Some("app"));
        netlify.connect();
        assert_eq!(netlify.deploys("gone").health, Health::Missing);
        let sent = bench.net.sent().len();
        assert_eq!(netlify.deploys("../user").health, Health::Refused);
        assert_eq!(bench.net.sent().len(), sent);
        bench.net.status.store(401, Ordering::SeqCst);
        assert_eq!(netlify.deploys(SITE).health, Health::SignedOut);
        assert_eq!(netlify.account(), Standing::Is(Stand::Ended));
        assert!(bench.vault.kept().is_empty());
    }
}
