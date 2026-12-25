//! GitHub as the widgets use it: one account, and one reading of each kind
//! shared by every widget that shows it. The commands in
//! `src-tauri/src/online/github.rs` call these one to one.

use std::hash::Hash;

use super::account::{Account, NoToken, View};
use super::answer::{Answer, Outcome, Request, sort};
use super::desk::{Desk, Got, Reading};
use super::github::{self, Pulls, Repo, Streak};
use super::github_views::{self, Checks, Starred};
use super::link::on_site;
use super::{Host, Parts};

pub(super) const MINUTE: i64 = 60_000;
/// Branches whose runs are kept: one for each GitHub CI or Build status.
const WATCHED: usize = 12;
/// Where the account stands, for the Connect states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// A build without GitHub's client ID can't sign in.
    NotSetUp,
    Is(View),
}

/// A reading's value, and how often to ask when that depends on it.
pub(super) type Made<V> = Result<(V, Option<i64>), Outcome>;

pub struct Github {
    parts: Parts,
    /// `None` in a build without GitHub's client ID.
    account: Option<Account<'static>>,
    streak: Desk<(), Streak>,
    pulls: Desk<(), Pulls>,
    repos: Desk<(), Vec<Repo>>,
    checks: Desk<(String, String), Checks>,
    branches: Desk<String, Vec<String>>,
    stars: Desk<(), Starred>,
}

/// One reading being made: sends with the account's token.
pub(super) struct Session {
    parts: Parts,
    pub token: String,
}

impl Session {
    pub fn agent(&self) -> &'static str {
        self.parts.user_agent
    }

    pub fn now_ms(&self) -> i64 {
        self.parts.clock.now_ms()
    }

    /// Sends and sorts; only an answer worth reading comes back.
    pub fn send(&self, request: &Request) -> Result<Answer, Outcome> {
        let answer = self.parts.net.send(request);
        match (sort(answer.as_ref(), self.now_ms()), answer) {
            (Outcome::Fresh, Some(answer)) => Ok(answer),
            (outcome, _) => Err(outcome),
        }
    }

    /// Asks about one repository. GitHub says 404 for one that is gone and
    /// for one this sign-in can't see, and 403 for a part of it.
    pub fn look(&self, request: &Request) -> Result<Answer, Outcome> {
        let answer = self.parts.net.send(request);
        match (sort(answer.as_ref(), self.now_ms()), answer) {
            (Outcome::Fresh, Some(answer)) => Ok(answer),
            (Outcome::Refused, Some(answer)) if matches!(answer.status, 403 | 404) => {
                Err(Outcome::Missing)
            }
            (outcome, _) => Err(outcome),
        }
    }
}

impl Github {
    /// `client` is the app's public ID at GitHub.
    #[must_use]
    pub fn new(parts: Parts, client: Option<&'static str>) -> Self {
        Self {
            parts,
            account: client.map(|client| {
                Account::new(
                    github::service(client, parts.user_agent),
                    // A GitHub App's permissions are its own, set when it
                    // was registered; no scope is asked for here.
                    "",
                    "github/account",
                    parts.net,
                    parts.vault,
                    parts.clock,
                )
            }),
            streak: Desk::new(1),
            pulls: Desk::new(1),
            repos: Desk::new(1),
            checks: Desk::new(WATCHED),
            branches: Desk::new(WATCHED),
            stars: Desk::new(1),
        }
    }

    #[must_use]
    pub fn account(&self) -> Standing {
        self.account
            .as_ref()
            .map_or(Standing::NotSetUp, |account| Standing::Is(account.view()))
    }

    /// Signs in; the host hears of each step.
    pub fn connect(&'static self) {
        let Some(account) = &self.account else {
            return;
        };
        let host: &'static dyn Host = self.parts.host;
        host.spawn(Box::new(move || {
            account.connect(
                &|page| {
                    if let Some(page) = page {
                        host.open(page);
                    }
                    // Nothing read before this sign-in may show after it.
                    if account.view() == View::In {
                        self.forget();
                    }
                    host.account_changed();
                },
                &|| host.wanted(),
            );
        }));
    }

    /// Stops a sign-in, or signs out: the token and every reading go.
    pub fn disconnect(&self) {
        if let Some(account) = &self.account {
            account.leave();
        }
        self.forget();
        self.parts.host.account_changed();
    }

    /// The browser page for the code, again.
    pub fn open_code(&self) {
        if let Standing::Is(View::Code { page, .. }) = self.account() {
            self.parts.host.open(&page);
        }
    }

    /// Opens a page on GitHub, and no other.
    pub fn open(&self, url: &str) {
        if on_site(url, github::SITE) {
            self.parts.host.open(url);
        }
    }

    /// Windows is back on the network: the next question is asked at once.
    pub fn back_online(&self) {
        self.streak.back_online();
        self.pulls.back_online();
        self.repos.back_online();
        self.checks.back_online();
        self.branches.back_online();
        self.stars.back_online();
    }

    fn forget(&self) {
        self.streak.clear();
        self.pulls.clear();
        self.repos.clear();
        self.checks.clear();
        self.branches.clear();
        self.stars.clear();
    }

    // The readings below may wait for the network: call them off the UI.

    pub fn streak(&self) -> Reading<Streak> {
        self.read(&self.streak, &(), 30 * MINUTE, github_views::streak)
    }

    pub fn pulls(&self) -> Reading<Pulls> {
        self.read(&self.pulls, &(), 3 * MINUTE, github_views::pulls)
    }

    pub fn repos(&self) -> Reading<Vec<Repo>> {
        self.read(&self.repos, &(), 5 * MINUTE, github_views::repos)
    }

    /// The runs on `branch` of `repo` ("owner/name").
    pub fn checks(&self, repo: &str, branch: &str) -> Reading<Checks> {
        let key = (repo.to_owned(), branch.to_owned());
        self.read(&self.checks, &key, 2 * MINUTE, |session| {
            github_views::checks(session, repo, branch)
        })
    }

    /// The branches of `repo` that ran lately, the last one first.
    pub fn branches(&self, repo: &str) -> Reading<Vec<String>> {
        self.read(&self.branches, &repo.to_owned(), 5 * MINUTE, |session| {
            github_views::branches(session, repo)
        })
    }

    pub fn stars(&self) -> Reading<Starred> {
        self.read(&self.stars, &(), 30 * MINUTE, github_views::stars)
    }

    fn read<K: Eq + Hash + Clone, V: Clone>(
        &self,
        desk: &Desk<K, V>,
        key: &K,
        every_ms: i64,
        ask: impl Fn(&Session) -> Made<V>,
    ) -> Reading<V> {
        desk.read(
            key,
            every_ms,
            &|| self.parts.clock.now_ms(),
            |_| match self.session(&ask) {
                Ok((value, every_ms)) => Got {
                    outcome: Outcome::Fresh,
                    value: Some(value),
                    every_ms,
                    made_ms: None,
                },
                Err(outcome) => Got::none(outcome),
            },
        )
    }

    fn session<V>(&self, ask: &impl Fn(&Session) -> Made<V>) -> Made<V> {
        let account = self.account.as_ref().ok_or(Outcome::SignedOut)?;
        let (token, made) = self.once(account, ask)?;
        if !matches!(made, Err(Outcome::SignedOut)) {
            return made;
        }
        // It may have ended by GitHub's clock and not by the PC's: once
        // more with a new one, and only then the sign-in is over.
        if account.doubt(&token) {
            let (token, made) = self.once(account, ask)?;
            if matches!(made, Err(Outcome::SignedOut)) {
                self.end(account, &token);
            }
            return made;
        }
        self.end(account, &token);
        made
    }

    fn end(&self, account: &Account, token: &str) {
        if account.refused(token) {
            self.parts.host.account_changed();
        }
    }

    /// What it was asked with, and what came of it.
    fn once<V>(
        &self,
        account: &Account,
        ask: &impl Fn(&Session) -> Made<V>,
    ) -> Result<(String, Made<V>), Outcome> {
        let token = account.token().map_err(|why| match why {
            NoToken::SignIn => {
                // It ended just now, while its renewal was asked for.
                if account.view() == View::Ended {
                    self.parts.host.account_changed();
                }
                Outcome::SignedOut
            }
            NoToken::Offline => Outcome::Offline,
        })?;
        let session = Session {
            parts: self.parts,
            token,
        };
        let made = ask(&session);
        Ok((session.token, made))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
    use std::sync::{Mutex, PoisonError};

    use super::super::account::{Clock, Failure};
    use super::super::answer::Body;
    use super::super::github::Check;
    use super::super::poll::Health;
    use super::super::{Net, Vault};
    use super::*;

    /// 21 December 2026, three minutes after the last recorded run began.
    const NOW: i64 = 1_797_886_740_000;
    const REPO: &str = "mara-builds/fieldnote-site";
    const TOKENS: &str = r#"{"access_token":"tok","expires_in":28800,"refresh_token":"r","refresh_token_expires_in":15897600}"#;
    const CODE: &str = r#"{"device_code":"d","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#;

    /// GitHub as it was recorded, or in trouble.
    #[derive(Default)]
    struct Recorded {
        status: AtomicU32,
        away: AtomicBool,
        /// The token isn't good any more, until it is renewed.
        ended: AtomicBool,
        sent: Mutex<Vec<String>>,
    }

    impl Recorded {
        fn sent(&self) -> usize {
            self.sent
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .len()
        }
    }

    impl Net for Recorded {
        fn send(&self, request: &Request) -> Option<Answer> {
            self.sent
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(request.url.clone());
            if self.away.load(Ordering::SeqCst) {
                return None;
            }
            let asks = |word: &str| match &request.body {
                Body::Json(body) => body.contains(word),
                _ => request.url.contains(word),
            };
            let body = if asks("login/device/code") {
                CODE
            } else if asks("login/oauth/access_token") {
                self.ended.store(false, Ordering::SeqCst);
                TOKENS
            } else if self.status.load(Ordering::SeqCst) != 0 {
                ""
            } else if asks("contributionsCollection") {
                include_str!("fixtures/github-streak.json")
            } else if asks("review-requested") {
                include_str!("fixtures/github-pulls.json")
            } else if asks("stargazerCount") {
                include_str!("fixtures/github-stars.json")
            } else if asks("/jobs") {
                include_str!("fixtures/github-jobs-one.json")
            } else if asks("/actions/runs") {
                include_str!("fixtures/github-runs.json")
            } else if asks("nameWithOwner") {
                r#"{"data":{"viewer":{"repositories":{"nodes":[{"name":"fieldnote-site","nameWithOwner":"mara-builds/fieldnote-site","defaultBranchRef":{"name":"main"}},{"name":"empty","nameWithOwner":"mara-builds/empty","defaultBranchRef":null}]}}}}"#
            } else {
                return None;
            };
            let status = match self.status.load(Ordering::SeqCst) {
                0 if self.ended.load(Ordering::SeqCst) => 401,
                0 => 200,
                other if request.url.contains("api.github.com") => {
                    u16::try_from(other).unwrap_or(500)
                }
                _ => 200,
            };
            Some(Answer {
                status,
                headers: Vec::new(),
                body: body.to_owned(),
            })
        }
    }

    #[derive(Default)]
    struct Safe(Mutex<HashMap<String, String>>);

    impl Safe {
        fn kept(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
            self.0.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    impl Vault for Safe {
        fn read(&self, name: &str) -> Option<String> {
            self.kept().get(name).cloned()
        }
        fn write(&self, name: &str, secret: &str) -> bool {
            self.kept().insert(name.into(), secret.into());
            true
        }
        fn remove(&self, name: &str) {
            self.kept().remove(name);
        }
    }

    struct Hands(AtomicI64);

    impl Clock for Hands {
        fn now_ms(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
        fn sleep_ms(&self, _ms: i64) {}
    }

    #[derive(Default)]
    struct Dock {
        opened: Mutex<Vec<String>>,
        changes: AtomicU32,
    }

    impl Dock {
        fn opened(&self) -> Vec<String> {
            self.opened
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }
    }

    impl Host for Dock {
        fn open(&self, url: &str) {
            self.opened
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(url.into());
        }
        fn account_changed(&self) {
            self.changes.fetch_add(1, Ordering::SeqCst);
        }
        fn wanted(&self) -> bool {
            true
        }
        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            work();
        }
    }

    struct Bench {
        github: &'static Github,
        net: &'static Recorded,
        clock: &'static Hands,
        host: &'static Dock,
        vault: &'static Safe,
    }

    fn bench(client: Option<&'static str>) -> Bench {
        let net: &'static Recorded = Box::leak(Box::default());
        let vault: &'static Safe = Box::leak(Box::default());
        let clock: &'static Hands = Box::leak(Box::new(Hands(AtomicI64::new(NOW))));
        let host: &'static Dock = Box::leak(Box::default());
        let parts = Parts {
            net,
            vault,
            clock,
            host,
            user_agent: "KaleoDock/test",
        };
        Bench {
            github: Box::leak(Box::new(Github::new(parts, client))),
            net,
            clock,
            host,
            vault,
        }
    }

    fn signed_in() -> Bench {
        let bench = bench(Some("app"));
        bench.github.connect();
        bench
    }

    #[test]
    fn nothing_is_sent_before_the_user_connects() {
        let bench = bench(Some("app"));
        assert_eq!(bench.github.account(), Standing::Is(View::Out(None)));
        assert_eq!(bench.github.streak().health, Health::SignedOut);
        bench.github.open_code();
        bench.github.back_online();
        assert_eq!(bench.net.sent(), 0);
    }

    #[test]
    fn connecting_opens_the_browser_and_tells_the_pages() {
        let bench = signed_in();
        assert_eq!(bench.github.account(), Standing::Is(View::In));
        assert_eq!(bench.host.opened(), ["https://github.com/login/device"]);
        // Asking, the code, connected.
        assert_eq!(bench.host.changes.load(Ordering::SeqCst), 3);
        assert!(bench.vault.kept().contains_key("github/account"));
    }

    #[test]
    fn a_failed_try_says_why() {
        let bench = bench(Some("app"));
        bench.net.away.store(true, Ordering::SeqCst);
        bench.github.connect();
        assert_eq!(
            bench.github.account(),
            Standing::Is(View::Out(Some(Failure::Offline)))
        );
    }

    #[test]
    fn a_build_without_a_client_id_says_so() {
        let bench = bench(None);
        bench.github.connect();
        assert_eq!(bench.github.account(), Standing::NotSetUp);
        assert_eq!(bench.github.stars().health, Health::SignedOut);
        assert_eq!(bench.net.sent(), 0);
    }

    #[test]
    fn every_reading_reads() {
        let bench = signed_in();
        let github = bench.github;
        assert_eq!(
            github.streak().value.map(|streak| streak.commits),
            Some(1284)
        );
        assert_eq!(
            github.pulls().value.map(|pulls| pulls.review.len()),
            Some(2)
        );
        // The one without a branch has nothing to watch.
        assert_eq!(github.repos().value.map(|repos| repos.len()), Some(1));
        let checks = github.checks(REPO, "main").value;
        assert!(checks.is_some_and(|checks| checks.runs.len() == 4 && checks.steps.len() == 4));
        let stars = github.stars().value;
        assert!(stars.is_some_and(|stars| stars.repos.len() == 3 && stars.month.is_some()));
    }

    #[test]
    fn a_reading_is_shared_until_it_is_due_and_kept_while_offline() {
        let bench = signed_in();
        let first = bench.github.streak();
        let sent = bench.net.sent();
        assert_eq!(bench.github.streak(), first);
        assert_eq!(bench.net.sent(), sent);
        bench.net.away.store(true, Ordering::SeqCst);
        bench.clock.0.fetch_add(31 * MINUTE, Ordering::SeqCst);
        let old = bench.github.streak();
        assert_eq!(old.health, Health::Offline);
        assert_eq!(old.value, first.value);
        assert_eq!(old.updated_ms, first.updated_ms);
        // Back on the network: asked at once, not when the wait ends.
        bench.net.away.store(false, Ordering::SeqCst);
        bench.github.back_online();
        assert_eq!(bench.github.streak().health, Health::Good);
    }

    #[test]
    fn a_token_github_took_back_ends_the_account_once() {
        let bench = signed_in();
        let changes = bench.host.changes.load(Ordering::SeqCst);
        bench.net.status.store(401, Ordering::SeqCst);
        assert_eq!(bench.github.streak().health, Health::SignedOut);
        assert_eq!(bench.github.account(), Standing::Is(View::Ended));
        assert!(bench.vault.kept().is_empty());
        bench.github.checks(REPO, "main");
        bench.github.checks(REPO, "main");
        // Once for the end; at most one more for each kind that finds out.
        assert!(bench.host.changes.load(Ordering::SeqCst) <= changes + 3);
    }

    #[test]
    fn a_token_that_ended_unseen_is_renewed_and_nobody_signs_in_again() {
        let bench = signed_in();
        // By the PC's clock it is good for hours yet; GitHub says 401 once.
        bench.net.ended.store(true, Ordering::SeqCst);
        let streak = bench.github.streak();
        assert_eq!(streak.health, Health::Good);
        assert!(streak.value.is_some());
        assert_eq!(bench.github.account(), Standing::Is(View::In));
        assert!(!bench.vault.kept().is_empty());
    }

    #[test]
    fn disconnecting_deletes_the_token_and_the_readings() {
        let bench = signed_in();
        assert!(bench.github.streak().value.is_some());
        bench.github.disconnect();
        assert_eq!(bench.github.account(), Standing::Is(View::Out(None)));
        assert!(bench.vault.kept().is_empty());
        assert_eq!(bench.github.streak().value, None);
    }

    #[test]
    fn a_limit_waits_and_a_going_run_is_asked_sooner() {
        let bench = signed_in();
        bench.net.status.store(429, Ordering::SeqCst);
        let limited = bench.github.streak();
        assert_eq!(limited.health, Health::Limited);
        assert!(limited.next_ms > NOW);
        bench.net.status.store(0, Ordering::SeqCst);
        let checks = bench.github.checks(REPO, "main");
        let first = checks.value.and_then(|checks| checks.runs.first().cloned());
        assert_eq!(first.map(|run| run.check), Some(Check::Running));
        assert_eq!(checks.next_ms, NOW + MINUTE / 2);
    }

    #[test]
    fn a_repository_that_is_gone_is_told_from_a_fault() {
        for (status, health) in [
            (404, Health::Missing),
            (403, Health::Missing),
            (500, Health::Refused),
        ] {
            let bench = signed_in();
            bench.net.status.store(status, Ordering::SeqCst);
            assert_eq!(bench.github.checks(REPO, "main").health, health);
            assert_eq!(bench.github.branches(REPO).health, health);
            // It still waits before the next question.
            assert!(bench.github.checks(REPO, "main").next_ms > NOW);
        }
        let bench = signed_in();
        assert_eq!(
            bench.github.branches(REPO).value,
            Some(vec!["main".to_owned()])
        );
    }

    #[test]
    fn only_githubs_own_pages_open() {
        let bench = bench(None);
        for url in [
            "file:///c:/windows",
            "http://github.com/a",
            "https://github.com.example.com/a",
            "https://example.com/",
            "https://github.com/a/b/pull/1",
        ] {
            bench.github.open(url);
        }
        assert_eq!(bench.host.opened(), ["https://github.com/a/b/pull/1"]);
    }

    #[test]
    fn a_repository_that_isnt_one_is_never_asked() {
        let bench = signed_in();
        let sent = bench.net.sent();
        assert_eq!(
            bench.github.checks("a/../user", "main").health,
            Health::Refused
        );
        assert_eq!(bench.net.sent(), sent);
    }
}
