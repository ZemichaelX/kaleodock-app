//! GitHub's commands: the user's own account, and one reading for each of
//! its widgets (streak, pull requests, CI, stars, build status). The token stays in the
//! core and Windows Credential Manager; no command hands it to a page.
//! What goes to github.com and api.github.com: `kaleo_core::online::github`.

use kaleo_core::online::account::{Failure, View};
use kaleo_core::online::github::{Check, Day, Pull, Pulls, Repo, Run, Step, Streak};
use kaleo_core::online::github_service::{Github, Standing};
use kaleo_core::online::github_views::{Checks, Curve, Starred, StarredRepo};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event;

use super::ms;

/// Why connecting didn't finish.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum GithubFailure {
    /// The user said no in the browser.
    Denied,
    /// The code wasn't typed in time.
    Expired,
    Offline,
    Refused,
    /// This build has no app ID for GitHub.
    NotSetUp,
}

/// Where the account stands: the widgets' Connect states.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GithubAccount {
    Out {
        failure: Option<GithubFailure>,
    },
    /// Asking GitHub for a code.
    Asking,
    /// The code to type on `page`, which is open in the browser.
    Code {
        code: String,
        page: String,
        until_ms: f64,
    },
    In,
    /// GitHub ended the sign-in.
    Ended,
}

impl From<Standing> for GithubAccount {
    fn from(standing: Standing) -> Self {
        let view = match standing {
            Standing::NotSetUp => {
                return Self::Out {
                    failure: Some(GithubFailure::NotSetUp),
                };
            }
            Standing::Is(view) => view,
        };
        match view {
            View::Out(failure) => Self::Out {
                failure: failure.map(|failure| match failure {
                    Failure::Denied => GithubFailure::Denied,
                    Failure::Expired => GithubFailure::Expired,
                    Failure::Offline => GithubFailure::Offline,
                    Failure::Refused => GithubFailure::Refused,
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
                until_ms: ms(until_ms),
            },
            View::In => Self::In,
            View::Ended => Self::Ended,
        }
    }
}

/// The account moved on: connected, waiting for its code, ended.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct GithubAccountChanged(pub GithubAccount);

/// Where a pull request's or a run's checks stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum GithubCheck {
    None,
    Running,
    Passed,
    Failed,
    Stopped,
}

impl From<Check> for GithubCheck {
    fn from(check: Check) -> Self {
        match check {
            Check::None => Self::None,
            Check::Running => Self::Running,
            Check::Passed => Self::Passed,
            Check::Failed => Self::Failed,
            Check::Stopped => Self::Stopped,
        }
    }
}

/// Days in a row with a contribution.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubStreak {
    pub login: String,
    pub current: u32,
    /// The longest in the last year.
    pub best: u32,
    /// Commits in the last year.
    pub commits: u32,
    /// The last 24 weeks, oldest first, from a Sunday to today.
    pub days: Vec<GithubDay>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubDay {
    /// "2026-12-21".
    pub date: String,
    pub count: u32,
    /// 0 to 4, GitHub's own shade.
    pub level: u8,
}

impl From<Streak> for GithubStreak {
    fn from(streak: Streak) -> Self {
        Self {
            login: streak.login,
            current: streak.current,
            best: streak.best,
            commits: streak.commits,
            days: streak
                .days
                .into_iter()
                .map(|Day { date, count, level }| GithubDay { date, count, level })
                .collect(),
        }
    }
}

/// Open pull requests: those waiting for the user's review, and their own.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubPulls {
    /// All of them; the lists hold the first few.
    pub review_count: u32,
    pub review: Vec<GithubPull>,
    pub mine_count: u32,
    pub mine: Vec<GithubPull>,
    /// How many of the user's own are drafts.
    pub drafts: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubPull {
    pub number: u32,
    pub title: String,
    pub repo: String,
    pub url: String,
    pub draft: bool,
    pub comments: u32,
    pub check: GithubCheck,
}

impl From<Pull> for GithubPull {
    fn from(pull: Pull) -> Self {
        Self {
            number: pull.number,
            title: pull.title,
            repo: pull.repo,
            url: pull.url,
            draft: pull.draft,
            comments: pull.comments,
            check: pull.check.into(),
        }
    }
}

impl From<Pulls> for GithubPulls {
    fn from(pulls: Pulls) -> Self {
        Self {
            review_count: pulls.review_count,
            review: pulls.review.into_iter().map(Into::into).collect(),
            mine_count: pulls.mine_count,
            mine: pulls.mine.into_iter().map(Into::into).collect(),
            drafts: pulls.drafts,
        }
    }
}

/// A repository GitHub CI and Build status can watch, on its main branch.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubRepo {
    pub name: String,
    /// "owner/name".
    pub full_name: String,
    pub branch: String,
}

impl From<Repo> for GithubRepo {
    fn from(repo: Repo) -> Self {
        Self {
            name: repo.name,
            full_name: repo.full_name,
            branch: repo.branch,
        }
    }
}

/// A branch's workflow runs, newest first, and the lines of the newest.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubChecks {
    pub runs: Vec<GithubRun>,
    pub steps: Vec<GithubStep>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubRun {
    pub number: u32,
    /// The commit's or pull request's title.
    pub title: String,
    pub url: String,
    pub check: GithubCheck,
    pub started_ms: f64,
    /// How long it took; `None` while it runs.
    pub seconds: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubStep {
    pub name: String,
    pub check: GithubCheck,
    /// How long it took or has run so far; `None` before it starts.
    pub seconds: Option<u32>,
}

impl From<Checks> for GithubChecks {
    fn from(checks: Checks) -> Self {
        Self {
            runs: checks
                .runs
                .into_iter()
                .map(|run: Run| GithubRun {
                    number: run.number,
                    seconds: run.seconds(),
                    title: run.title,
                    url: run.url,
                    check: run.check.into(),
                    started_ms: ms(run.started_ms),
                })
                .collect(),
            steps: checks
                .steps
                .into_iter()
                .map(|step: Step| GithubStep {
                    name: step.name,
                    check: step.check.into(),
                    seconds: step.seconds,
                })
                .collect(),
        }
    }
}

/// Stars on the user's own repositories.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubStars {
    /// The most starred first, three at most.
    pub repos: Vec<GithubStarred>,
    /// The first one's count over 30 days, and over a year.
    pub month: Option<GithubCurve>,
    pub year: Option<GithubCurve>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubStarred {
    pub name: String,
    pub full_name: String,
    pub count: u32,
    /// New in the last 7 days.
    pub week: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubCurve {
    /// How many days it covers: fewer when older stars weren't read.
    pub days: u32,
    pub new: u32,
    /// Evenly spaced, the last one now.
    pub points: Vec<u32>,
}

impl From<Curve> for GithubCurve {
    fn from(curve: Curve) -> Self {
        Self {
            days: curve.days,
            new: curve.new,
            points: curve.points,
        }
    }
}

impl From<Starred> for GithubStars {
    fn from(stars: Starred) -> Self {
        Self {
            repos: stars
                .repos
                .into_iter()
                .map(|repo: StarredRepo| GithubStarred {
                    name: repo.name,
                    full_name: repo.full_name,
                    count: repo.count,
                    week: repo.week,
                })
                .collect(),
            month: stars.month.map(Into::into),
            year: stars.year.map(Into::into),
        }
    }
}

online_reading!(GithubStreakReading, GithubStreak);
online_reading!(GithubPullsReading, GithubPulls);
online_reading!(GithubReposReading, Vec<GithubRepo>);
online_reading!(GithubChecksReading, GithubChecks);
online_reading!(GithubBranchesReading, Vec<String>);
online_reading!(GithubStarsReading, GithubStars);

/// Runs `ask` off the UI, for it may wait on the network.
async fn asked<T: Send + 'static>(
    app: AppHandle,
    ask: impl FnOnce(&'static Github) -> T + Send + 'static,
) -> Option<T> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || ask(dock::github(app)))
            .await
            .ok()
    }
    #[cfg(not(windows))]
    {
        let _ = (app, ask);
        std::future::ready(None).await
    }
}

/// Where the user's GitHub account stands. Nothing goes online.
#[tauri::command]
#[specta::specta]
pub async fn github_account(app: AppHandle) -> GithubAccount {
    asked(app, Github::account)
        .await
        .map_or(GithubAccount::Out { failure: None }, Into::into)
}

/// Signs in: asks GitHub for a code and opens its page in the browser.
/// `GithubAccountChanged` follows each step.
#[tauri::command]
#[specta::specta]
pub async fn github_connect(app: AppHandle) {
    asked(app, Github::connect).await;
}

/// Stops a sign-in, or signs out: the token is deleted from this PC.
#[tauri::command]
#[specta::specta]
pub async fn github_disconnect(app: AppHandle) {
    asked(app, Github::disconnect).await;
}

/// Opens the page for the code again.
#[tauri::command]
#[specta::specta]
pub async fn github_open_code(app: AppHandle) {
    asked(app, Github::open_code).await;
}

/// Opens a page on github.com in the browser; any other is left alone.
#[tauri::command]
#[specta::specta]
pub async fn github_open(app: AppHandle, url: String) {
    asked(app, move |github| github.open(&url)).await;
}

/// Windows is back on the network: the next question is asked at once.
#[tauri::command]
#[specta::specta]
pub async fn github_back_online(app: AppHandle) {
    asked(app, Github::back_online).await;
}

/// The user's contributions; asked of GitHub at most every 30 minutes.
#[tauri::command]
#[specta::specta]
pub async fn github_streak(app: AppHandle) -> GithubStreakReading {
    asked(app, |github| {
        GithubStreakReading::of(github.streak(), Into::into)
    })
    .await
    .unwrap_or(GithubStreakReading::none())
}

/// Open pull requests; at most every 3 minutes.
#[tauri::command]
#[specta::specta]
pub async fn github_pulls(app: AppHandle) -> GithubPullsReading {
    asked(app, |github| {
        GithubPullsReading::of(github.pulls(), Into::into)
    })
    .await
    .unwrap_or(GithubPullsReading::none())
}

/// The repositories pushed to last; at most every 5 minutes.
#[tauri::command]
#[specta::specta]
pub async fn github_repos(app: AppHandle) -> GithubReposReading {
    asked(app, |github| {
        GithubReposReading::of(github.repos(), |repos| {
            repos.into_iter().map(Into::into).collect()
        })
    })
    .await
    .unwrap_or(GithubReposReading::none())
}

/// The runs on a branch of `repo` ("owner/name"); at most every 2 minutes,
/// or every 30 seconds while one is going.
#[tauri::command]
#[specta::specta]
pub async fn github_checks(app: AppHandle, repo: String, branch: String) -> GithubChecksReading {
    asked(app, move |github| {
        GithubChecksReading::of(github.checks(&repo, &branch), Into::into)
    })
    .await
    .unwrap_or(GithubChecksReading::none())
}

/// The branches of `repo` that ran lately, the last one first; at most
/// every 5 minutes.
#[tauri::command]
#[specta::specta]
pub async fn github_branches(app: AppHandle, repo: String) -> GithubBranchesReading {
    asked(app, move |github| {
        GithubBranchesReading::of(github.branches(&repo), |branches| branches)
    })
    .await
    .unwrap_or(GithubBranchesReading::none())
}

/// Stars on the user's repositories; at most every 30 minutes.
#[tauri::command]
#[specta::specta]
pub async fn github_stars(app: AppHandle) -> GithubStarsReading {
    asked(app, |github| {
        GithubStarsReading::of(github.stars(), Into::into)
    })
    .await
    .unwrap_or(GithubStarsReading::none())
}

#[cfg(windows)]
mod dock {
    use std::sync::OnceLock;

    use kaleo_core::online::github_service::Github;
    use kaleo_core::online::windows::{CredentialManager, WindowsNet};
    use kaleo_core::online::{Host, Parts};
    use tauri::AppHandle;
    use tauri_specta::Event;

    use super::super::parts;
    use super::GithubAccountChanged;

    /// The app's public ID at GitHub, set when it is built. Not a secret:
    /// signing in with a code needs none. A build without it leaves the
    /// GitHub widgets out (`WidgetKind::offered`).
    const CLIENT: Option<&str> = option_env!("KALEO_GITHUB_CLIENT_ID");

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static GITHUB: OnceLock<Github> = OnceLock::new();

    pub fn github(app: AppHandle) -> &'static Github {
        let _ = APP.set(app);
        GITHUB.get_or_init(|| {
            Github::new(
                Parts {
                    net: &WindowsNet,
                    vault: &CredentialManager,
                    clock: &parts::Now,
                    host: &Dock,
                    user_agent: parts::USER_AGENT,
                },
                // CI passes an empty value when the owner hasn't set it.
                CLIENT.filter(|id| !id.is_empty()),
            )
        })
    }

    struct Dock;

    impl Host for Dock {
        fn open(&self, url: &str) {
            parts::open(url);
        }

        fn account_changed(&self) {
            if let (Some(app), Some(github)) = (APP.get(), GITHUB.get()) {
                let _ = GithubAccountChanged(github.account().into()).emit(app);
            }
        }

        fn wanted(&self) -> bool {
            use kaleo_core::widgets::WidgetKind as Kind;
            const KINDS: &[Kind] = &[
                Kind::GithubStreak,
                Kind::GithubPulls,
                Kind::GithubChecks,
                Kind::GithubStars,
                Kind::BuildStatus,
            ];
            APP.get().is_none_or(|app| parts::any_out(app, KINDS))
        }

        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            parts::spawn(work);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use kaleo_core::online::account::Clock;
    use kaleo_core::online::answer::{Answer, Body, Request};
    use kaleo_core::online::{Host, Net, Parts, Vault};
    use serde_json::json;

    use super::*;

    /// GitHub's answers, as `kaleo_core`'s own tests read them.
    macro_rules! recorded {
        ($name:literal) => {
            include_str!(concat!(
                "../../../crates/core/src/online/fixtures/github-",
                $name,
                ".json"
            ))
        };
    }

    struct Bench;

    impl Net for Bench {
        fn send(&self, request: &Request) -> Option<Answer> {
            let asks = |word: &str| match &request.body {
                Body::Json(body) => body.contains(word),
                _ => request.url.contains(word),
            };
            let body = [
                ("contributionsCollection", recorded!("streak")),
                ("review-requested", recorded!("pulls")),
                ("stargazerCount", recorded!("stars")),
                ("/jobs", recorded!("jobs-one")),
                ("/actions/runs", recorded!("runs")),
                (
                    "nameWithOwner",
                    r#"{"data":{"viewer":{"repositories":{"nodes":[{"name":"fieldnote-site","nameWithOwner":"mara-builds/fieldnote-site","defaultBranchRef":{"name":"main"}}]}}}}"#,
                ),
            ]
            .into_iter()
            .find_map(|(word, body)| asks(word).then_some(body))?;
            Some(Answer {
                status: 200,
                headers: Vec::new(),
                body: body.to_owned(),
            })
        }
    }

    impl Vault for Bench {
        fn read(&self, _: &str) -> Option<String> {
            Some(TOKENS.into())
        }
        fn write(&self, _: &str, _: &str) -> bool {
            true
        }
        fn remove(&self, _: &str) {}
    }

    impl Clock for Bench {
        /// 21 December 2026, three minutes after the last recorded run began.
        fn now_ms(&self) -> i64 {
            1_797_886_740_000
        }
        fn sleep_ms(&self, _: i64) {}
    }

    impl Host for Bench {
        fn open(&self, _: &str) {}
        fn account_changed(&self) {}
        fn wanted(&self) -> bool {
            true
        }
        fn spawn(&self, _: Box<dyn FnOnce() + Send>) {}
    }

    const TOKENS: &str =
        r#"{"access":"tok","access_until_ms":null,"refresh":null,"refresh_until_ms":null}"#;

    /// GitHub's recorded answers as the commands send them, kept where the
    /// widgets' tests draw them, so the two sides can't drift apart.
    /// `KALEO_WRITE=1 cargo test` writes them.
    #[test]
    fn the_widgets_fixtures_are_what_the_commands_send() -> std::io::Result<()> {
        let github = Github::new(
            Parts {
                net: &Bench,
                vault: &Bench,
                clock: &Bench,
                host: &Bench,
                user_agent: "KaleoDock/test",
            },
            Some("app"),
        );
        let fresh = json!({
            "account": GithubAccount::from(github.account()),
            "streak": GithubStreakReading::of(github.streak(), GithubStreak::from),
            "pulls": GithubPullsReading::of(github.pulls(), GithubPulls::from),
            "repos": GithubReposReading::of(github.repos(), |repos| {
                repos.into_iter().map(GithubRepo::from).collect::<Vec<_>>()
            }),
            "checks": GithubChecksReading::of(
                github.checks("mara-builds/fieldnote-site", "main"),
                GithubChecks::from,
            ),
            "branches": GithubBranchesReading::of(
                github.branches("mara-builds/fieldnote-site"),
                |branches| branches,
            ),
            "stars": GithubStarsReading::of(github.stars(), GithubStars::from),
        });
        for name in ["streak", "pulls", "repos", "checks", "branches", "stars"] {
            assert_eq!(fresh[name]["health"], "good", "{name}");
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/widgets/online/fixtures/github.json");
        if std::env::var_os("KALEO_WRITE").is_some() {
            return std::fs::write(path, format!("{fresh:#}\n"));
        }
        let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        assert!(
            kept == fresh,
            "github.json is out of date: KALEO_WRITE=1 cargo test -p kaleo-dock online"
        );
        Ok(())
    }
}
