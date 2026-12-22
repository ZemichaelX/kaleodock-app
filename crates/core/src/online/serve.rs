//! What the widgets ask the core, and the answers they draw, both as JSON.
//! One door for every online widget: `src-tauri/src/online.rs` passes the
//! text through, and `src/widgets/online/core.ts` has the same shapes in
//! TypeScript. The tests write the answers for recorded data to
//! `src/widgets/online/fixtures`, and the widgets' tests draw those, so the
//! two sides can't drift apart unseen.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::account::{Account, Clock, Failure, NoToken, View};
use super::answer::{Answer, Outcome, Request, sort};
use super::desk::{Desk, Got, Reading};
use super::poll::Health;
use super::{Net, Vault, github, github_views};

pub(super) const MINUTE: i64 = 60_000;
/// Readings kept: a widget or two of each kind, and a few repositories.
const READINGS: usize = 24;

/// What the dock does for the widgets.
pub trait Host: Send + Sync {
    /// Opens an https page in the user's browser.
    fn open(&self, url: &str);
    /// Tells every page that this service's account moved on.
    fn changed(&self, service: Service);
    /// Runs `work` on a thread of its own.
    fn spawn(&self, work: Box<dyn FnOnce() + Send>);
}

/// A service with an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Service {
    Github,
}

/// A widget's question.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "what",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Ask {
    /// Where the account stands.
    Account {
        service: Service,
    },
    /// Signs in; `OnlineChanged` follows each step.
    Connect {
        service: Service,
    },
    /// Stops a sign-in, or signs out.
    Leave {
        service: Service,
    },
    /// The browser page for the code again.
    OpenCode {
        service: Service,
    },
    /// A page a widget links to.
    Open {
        url: String,
    },
    /// Windows is back on the network.
    BackOnline,
    GithubStreak,
    GithubPulls,
    GithubRepos,
    GithubChecks {
        repo: String,
        branch: String,
    },
    GithubStars,
}

/// An account for the Connect states.
#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum AccountView {
    Out {
        failure: Option<&'static str>,
    },
    Asking,
    Code {
        code: String,
        page: String,
        until_ms: i64,
    },
    In,
    Ended,
}

impl From<View> for AccountView {
    fn from(view: View) -> Self {
        match view {
            View::Out(failure) => Self::Out {
                failure: failure.map(|failure| match failure {
                    Failure::Denied => "denied",
                    Failure::Expired => "expired",
                    Failure::Offline => "offline",
                    Failure::Refused => "refused",
                }),
            },
            View::Asking => Self::Asking,
            View::Code {
                code,
                page,
                until_ms,
            } => Self::Code {
                code,
                page,
                until_ms,
            },
            View::In => Self::In,
            View::Ended => Self::Ended,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadingView {
    value: Option<Value>,
    updated_ms: i64,
    health: &'static str,
    next_ms: i64,
}

impl From<Reading<Value>> for ReadingView {
    fn from(reading: Reading<Value>) -> Self {
        Self {
            value: reading.value,
            updated_ms: reading.updated_ms,
            health: match reading.health {
                Health::Waiting => "waiting",
                Health::Good => "good",
                Health::Offline => "offline",
                Health::Limited => "limited",
                Health::Refused => "refused",
                Health::SignedOut => "signedOut",
            },
            next_ms: reading.next_ms,
        }
    }
}

fn json(view: &impl Serialize) -> String {
    serde_json::to_string(view).unwrap_or_else(|_| "null".into())
}

/// Everything the online widgets share.
pub struct Online {
    net: &'static dyn Net,
    clock: &'static dyn Clock,
    host: &'static dyn Host,
    user_agent: &'static str,
    /// `None` in a build without GitHub's client ID.
    github: Option<Account<'static>>,
    github_desk: Desk<String, Value>,
}

/// What `Online` is made of.
pub struct Parts {
    pub net: &'static dyn Net,
    pub vault: &'static dyn Vault,
    pub clock: &'static dyn Clock,
    pub host: &'static dyn Host,
    pub user_agent: &'static str,
    pub github_client: Option<&'static str>,
}

/// One GitHub reading being made: sends with the account's token.
pub(super) struct Session<'a> {
    pub online: &'a Online,
    pub token: String,
}

impl Session<'_> {
    pub fn agent(&self) -> &'static str {
        self.online.user_agent
    }

    pub fn now_ms(&self) -> i64 {
        self.online.clock.now_ms()
    }

    /// Sends and sorts; only an answer worth reading comes back.
    pub fn send(&self, request: &Request) -> Result<Answer, Outcome> {
        let answer = self.online.net.send(request);
        match (sort(answer.as_ref(), self.now_ms()), answer) {
            (Outcome::Fresh, Some(answer)) => Ok(answer),
            (outcome, _) => Err(outcome),
        }
    }
}

/// A reading's value, and how often to ask when that depends on it.
pub(super) type Made = Result<(Value, Option<i64>), Outcome>;

impl Online {
    #[must_use]
    pub fn new(parts: &Parts) -> Self {
        Self {
            net: parts.net,
            clock: parts.clock,
            host: parts.host,
            user_agent: parts.user_agent,
            github: parts.github_client.map(|client| {
                Account::new(
                    github::service(client, parts.user_agent),
                    // A GitHub App's permissions are its own, set when it
                    // was registered; no scope is asked for here.
                    "",
                    "GitHub",
                    parts.net,
                    parts.vault,
                    parts.clock,
                )
            }),
            github_desk: Desk::new(READINGS),
        }
    }

    /// Answers a widget. May wait for the network: call it off the UI.
    /// Anything that isn't a question gets `null`.
    pub fn answer(&'static self, ask: &str) -> String {
        let Ok(asked) = serde_json::from_str::<Ask>(ask) else {
            tracing::warn!("online: a question that isn't known");
            return "null".into();
        };
        match asked {
            Ask::Account { service } => json(&self.account_view(service)),
            Ask::Connect { service } => {
                self.connect(service);
                json(&self.account_view(service))
            }
            Ask::Leave { service } => {
                if let Some(account) = self.account(service) {
                    account.leave();
                }
                self.github_desk.clear();
                self.host.changed(service);
                json(&self.account_view(service))
            }
            Ask::OpenCode { service } => {
                if let Some(View::Code { page, .. }) = self.account(service).map(Account::view) {
                    self.host.open(&page);
                }
                "null".into()
            }
            Ask::Open { url } => {
                if url.starts_with("https://") {
                    self.host.open(&url);
                }
                "null".into()
            }
            Ask::BackOnline => {
                self.github_desk.back_online();
                "null".into()
            }
            Ask::GithubStreak => self.github("streak", 30 * MINUTE, |session| {
                github_views::streak(session)
            }),
            Ask::GithubPulls => self.github("pulls", 3 * MINUTE, github_views::pulls),
            Ask::GithubRepos => self.github("repos", 5 * MINUTE, github_views::repos),
            Ask::GithubChecks { repo, branch } => {
                self.github(&format!("checks {repo} {branch}"), 2 * MINUTE, |session| {
                    github_views::checks(session, &repo, &branch)
                })
            }
            Ask::GithubStars => self.github("stars", 30 * MINUTE, github_views::stars),
        }
    }

    fn account(&self, service: Service) -> Option<&Account<'static>> {
        match service {
            Service::Github => self.github.as_ref(),
        }
    }

    fn account_view(&self, service: Service) -> AccountView {
        self.account(service).map_or(
            AccountView::Out {
                failure: Some("notSetUp"),
            },
            |account| account.view().into(),
        )
    }

    fn connect(&'static self, service: Service) {
        let Some(account) = self.account(service) else {
            return;
        };
        self.host.spawn(Box::new(move || {
            account.connect(&|page| {
                if let Some(page) = page {
                    self.host.open(page);
                }
                // Nothing read before this sign-in may show after it.
                if account.view() == View::In {
                    self.github_desk.clear();
                }
                self.host.changed(service);
            });
        }));
    }

    fn github(&self, key: &str, every_ms: i64, ask: impl FnOnce(&Session) -> Made) -> String {
        let reading = self.github_desk.read(
            &key.to_owned(),
            every_ms,
            &|| self.clock.now_ms(),
            |_| match self.session(ask) {
                Ok((value, every_ms)) => Got {
                    outcome: Outcome::Fresh,
                    value: Some(value),
                    every_ms,
                },
                Err(outcome) => Got::none(outcome),
            },
        );
        json(&ReadingView::from(reading))
    }

    fn session(&self, ask: impl FnOnce(&Session) -> Made) -> Made {
        let account = self.github.as_ref().ok_or(Outcome::SignedOut)?;
        let token = account.token().map_err(|why| match why {
            NoToken::SignIn => {
                // It ended just now, while its renewal was asked for.
                if account.view() == View::Ended {
                    self.host.changed(Service::Github);
                }
                Outcome::SignedOut
            }
            NoToken::Offline => Outcome::Offline,
        })?;
        let session = Session {
            online: self,
            token,
        };
        let made = ask(&session);
        if matches!(made, Err(Outcome::SignedOut)) && account.refused(&session.token) {
            self.host.changed(Service::Github);
        }
        made
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
    use std::sync::{Mutex, PoisonError};

    use super::super::answer::Body;
    use super::*;

    /// 21 December 2026, three minutes after the last recorded run began.
    const NOW: i64 = 1_797_886_740_000;
    const TOKENS: &str = r#"{"access_token":"tok","expires_in":28800,"refresh_token":"r","refresh_token_expires_in":15897600}"#;
    const CODE: &str = r#"{"device_code":"d","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#;

    /// GitHub as it was recorded, or in trouble.
    #[derive(Default)]
    struct Recorded {
        status: AtomicU32,
        away: AtomicBool,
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

    impl Host for Dock {
        fn open(&self, url: &str) {
            self.opened
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(url.into());
        }
        fn changed(&self, _: Service) {
            self.changes.fetch_add(1, Ordering::SeqCst);
        }
        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            work();
        }
    }

    struct Bench {
        online: &'static Online,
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
        let online = Box::leak(Box::new(Online::new(&Parts {
            net,
            vault,
            clock,
            host,
            user_agent: "KaleoDock/test",
            github_client: client,
        })));
        Bench {
            online,
            net,
            clock,
            host,
            vault,
        }
    }

    fn signed_in() -> Bench {
        let bench = bench(Some("app"));
        bench
            .online
            .answer(r#"{"what":"connect","service":"github"}"#);
        bench
    }

    impl Bench {
        fn ask(&self, ask: &str) -> Value {
            serde_json::from_str(&self.online.answer(ask)).unwrap_or_default()
        }
    }

    const ACCOUNT: &str = r#"{"what":"account","service":"github"}"#;
    const STREAK: &str = r#"{"what":"githubStreak"}"#;
    const CHECKS: &str =
        r#"{"what":"githubChecks","repo":"mara-builds/fieldnote-site","branch":"main"}"#;

    /// The recorded answers as the widgets get them, kept where the
    /// widgets' tests draw them. `KALEO_WRITE=1 cargo test` writes them.
    #[test]
    fn the_widgets_fixtures_are_what_the_core_says() -> std::io::Result<()> {
        let bench = signed_in();
        let mut all = serde_json::Map::new();
        for (name, ask) in [
            ("account", ACCOUNT),
            ("streak", STREAK),
            ("pulls", r#"{"what":"githubPulls"}"#),
            ("repos", r#"{"what":"githubRepos"}"#),
            ("checks", CHECKS),
            ("stars", r#"{"what":"githubStars"}"#),
        ] {
            let answer = bench.ask(ask);
            assert!(
                name == "account" || answer["health"] == "good",
                "{name}: {answer}"
            );
            all.insert(name.into(), answer);
        }
        same_as_kept("github", &Value::Object(all))
    }

    fn same_as_kept(name: &str, fresh: &Value) -> std::io::Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/widgets/online/fixtures")
            .join(format!("{name}.json"));
        if std::env::var_os("KALEO_WRITE").is_some() {
            return std::fs::write(path, format!("{fresh:#}\n"));
        }
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        assert!(
            kept == *fresh,
            "{name}.json is out of date: KALEO_WRITE=1 cargo test -p kaleo-core online"
        );
        Ok(())
    }

    #[test]
    fn nothing_is_sent_before_the_user_connects() {
        let bench = bench(Some("app"));
        assert_eq!(bench.ask(ACCOUNT)["state"], "out");
        assert_eq!(bench.ask(STREAK)["health"], "signedOut");
        assert_eq!(bench.net.sent(), 0);
    }

    #[test]
    fn connecting_opens_the_browser_and_tells_the_pages() {
        let bench = signed_in();
        assert_eq!(bench.ask(ACCOUNT)["state"], "in");
        assert_eq!(
            *bench
                .host
                .opened
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            ["https://github.com/login/device"]
        );
        // Asking, the code, connected.
        assert_eq!(bench.host.changes.load(Ordering::SeqCst), 3);
        assert!(bench.vault.kept().contains_key("GitHub"));
    }

    #[test]
    fn a_build_without_a_client_id_says_so() {
        let bench = bench(None);
        let view = bench.ask(r#"{"what":"connect","service":"github"}"#);
        assert_eq!(view["failure"], "notSetUp");
        assert_eq!(bench.net.sent(), 0);
    }

    #[test]
    fn a_reading_is_shared_until_it_is_due_and_kept_while_offline() {
        let bench = signed_in();
        let first = bench.ask(STREAK);
        let sent = bench.net.sent();
        assert_eq!(bench.ask(STREAK), first);
        assert_eq!(bench.net.sent(), sent);
        bench.net.away.store(true, Ordering::SeqCst);
        bench.clock.0.fetch_add(31 * MINUTE, Ordering::SeqCst);
        let old = bench.ask(STREAK);
        assert_eq!(old["health"], "offline");
        assert_eq!(old["value"], first["value"]);
        assert_eq!(old["updatedMs"], first["updatedMs"]);
        // Back on the network: asked at once, not when the wait ends.
        bench.net.away.store(false, Ordering::SeqCst);
        bench.ask(r#"{"what":"backOnline"}"#);
        assert_eq!(bench.ask(STREAK)["health"], "good");
    }

    #[test]
    fn a_token_github_took_back_ends_the_account_once() {
        let bench = signed_in();
        let changes = bench.host.changes.load(Ordering::SeqCst);
        bench.net.status.store(401, Ordering::SeqCst);
        assert_eq!(bench.ask(STREAK)["health"], "signedOut");
        assert_eq!(bench.ask(ACCOUNT)["state"], "ended");
        assert!(!bench.vault.kept().contains_key("GitHub"));
        bench.ask(CHECKS);
        bench.ask(CHECKS);
        // Once for the end; at most one more for each kind that finds out.
        assert!(bench.host.changes.load(Ordering::SeqCst) <= changes + 3);
    }

    #[test]
    fn leaving_forgets_the_token_and_the_readings() {
        let bench = signed_in();
        bench.ask(STREAK);
        let view = bench.ask(r#"{"what":"leave","service":"github"}"#);
        assert_eq!(view["state"], "out");
        assert!(bench.vault.kept().is_empty());
        assert_eq!(bench.ask(STREAK)["value"], Value::Null);
    }

    #[test]
    fn a_limit_waits_and_a_going_run_is_asked_sooner() {
        let bench = signed_in();
        bench.net.status.store(429, Ordering::SeqCst);
        let limited = bench.ask(STREAK);
        assert_eq!(limited["health"], "limited");
        assert!(limited["nextMs"].as_i64() > Some(NOW));
        bench.net.status.store(0, Ordering::SeqCst);
        let checks = bench.ask(CHECKS);
        let every = if checks["value"]["runs"][0]["check"] == "running" {
            MINUTE / 2
        } else {
            2 * MINUTE
        };
        assert_eq!(checks["nextMs"].as_i64(), Some(NOW + every));
    }

    #[test]
    fn only_https_pages_open_and_unknown_questions_get_nothing() {
        let bench = bench(None);
        for ask in [
            r#"{"what":"open","url":"file:///c:/windows"}"#,
            r#"{"what":"open","url":"https://github.com/a/b/pull/1"}"#,
            r#"{"what":"format"}"#,
            "not json",
            r#"{"what":"open"}"#,
        ] {
            assert_eq!(bench.online.answer(ask), "null", "{ask}");
        }
        let opened = bench
            .host
            .opened
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        assert_eq!(*opened, ["https://github.com/a/b/pull/1"]);
    }

    #[test]
    fn a_repository_that_isnt_one_is_never_asked() {
        let bench = signed_in();
        let sent = bench.net.sent();
        let odd = bench.ask(r#"{"what":"githubChecks","repo":"a/../user","branch":"main"}"#);
        assert_eq!(odd["health"], "refused");
        assert_eq!(bench.net.sent(), sent);
    }
}
