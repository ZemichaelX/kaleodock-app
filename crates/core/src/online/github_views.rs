//! GitHub's answers as the four widgets draw them.

use serde::Serialize;
use serde_json::Value;

use super::answer::Outcome;
use super::github::{self, Check, Fault};
use super::serve::{MINUTE, Made, Session};

/// How often a run that is going is asked about.
const RUNNING: i64 = MINUTE / 2;
/// Pages of stars read at most, a hundred each: enough for a month of
/// nearly every repository without a burst of requests.
const STAR_PAGES: u32 = 5;
const POINTS: u32 = 31;

impl From<Fault> for Outcome {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Limited => Self::Limited(None),
            Fault::Unread => {
                tracing::warn!("online: GitHub's answer didn't read");
                Self::Refused
            }
        }
    }
}

fn made(view: impl Serialize, every_ms: Option<i64>) -> Made {
    serde_json::to_value(view)
        .map(|value: Value| (value, every_ms))
        .map_err(|_| Outcome::Refused)
}

fn word(check: Check) -> &'static str {
    match check {
        Check::None => "none",
        Check::Running => "running",
        Check::Passed => "passed",
        Check::Failed => "failed",
        Check::Stopped => "stopped",
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StreakView {
    login: String,
    current: u32,
    best: u32,
    commits: u32,
    /// The last 24 weeks, L's grid, oldest first. The first is a Sunday.
    days: Vec<DayView>,
}

#[derive(Serialize)]
struct DayView {
    date: String,
    count: u32,
    level: u8,
}

/// Weeks in L's grid.
const WEEKS: usize = 24;

pub(super) fn streak(session: &Session) -> Made {
    let answer = session.send(&github::ask_streak(&session.token, session.agent()))?;
    let read = github::read_streak(&answer)?;
    // Whole weeks back from this one, which may have a day or six.
    let this_week = match read.days.len() % 7 {
        0 => 7,
        days => days,
    };
    let from = read.days.len().saturating_sub((WEEKS - 1) * 7 + this_week);
    made(
        StreakView {
            login: read.login,
            current: read.current,
            best: read.best,
            commits: read.commits,
            days: read
                .days
                .into_iter()
                .skip(from)
                .map(|day| DayView {
                    date: day.date,
                    count: day.count,
                    level: day.level,
                })
                .collect(),
        },
        None,
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PullsView {
    review_count: u32,
    review: Vec<PullView>,
    mine_count: u32,
    mine: Vec<PullView>,
    drafts: u32,
}

#[derive(Serialize)]
struct PullView {
    number: u32,
    title: String,
    repo: String,
    url: String,
    draft: bool,
    comments: u32,
    check: &'static str,
}

impl From<github::Pull> for PullView {
    fn from(pull: github::Pull) -> Self {
        Self {
            number: pull.number,
            title: pull.title,
            repo: pull.repo,
            url: pull.url,
            draft: pull.draft,
            comments: pull.comments,
            check: word(pull.check),
        }
    }
}

pub(super) fn pulls(session: &Session) -> Made {
    let answer = session.send(&github::ask_pulls(&session.token, session.agent()))?;
    let read = github::read_pulls(&answer)?;
    made(
        PullsView {
            review_count: read.review_count,
            review: read.review.into_iter().map(PullView::from).collect(),
            mine_count: read.mine_count,
            mine: read.mine.into_iter().map(PullView::from).collect(),
            drafts: read.drafts,
        },
        None,
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RepoView {
    name: String,
    full_name: String,
    branch: String,
}

pub(super) fn repos(session: &Session) -> Made {
    let answer = session.send(&github::ask_repos(&session.token, session.agent()))?;
    let views: Vec<RepoView> = github::read_repos(&answer)?
        .into_iter()
        .map(|repo| RepoView {
            name: repo.name,
            full_name: repo.full_name,
            branch: repo.branch,
        })
        .collect();
    made(views, None)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChecksView {
    /// Newest first. Empty when nothing has run on the branch.
    runs: Vec<RunView>,
    /// The newest run's lines.
    steps: Vec<StepView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunView {
    number: u32,
    title: String,
    url: String,
    check: &'static str,
    started_ms: i64,
    seconds: Option<u32>,
}

#[derive(Serialize)]
struct StepView {
    name: String,
    check: &'static str,
    seconds: Option<u32>,
}

pub(super) fn checks(session: &Session, repo: &str, branch: &str) -> Made {
    let (token, agent) = (&session.token, session.agent());
    let ask = github::ask_runs(token, agent, repo, branch).ok_or(Outcome::Refused)?;
    let runs = github::read_runs(&session.send(&ask)?)?;
    let steps = match runs
        .first()
        .and_then(|run| github::ask_jobs(token, agent, repo, run.id))
    {
        Some(ask) => github::read_jobs(&session.send(&ask)?, session.now_ms())?,
        None => Vec::new(),
    };
    let going = runs.first().is_some_and(|run| run.check == Check::Running);
    made(
        ChecksView {
            steps: steps
                .into_iter()
                .map(|step| StepView {
                    name: step.name,
                    check: word(step.check),
                    seconds: step.seconds,
                })
                .collect(),
            runs: runs
                .into_iter()
                .map(|run| RunView {
                    number: run.number,
                    seconds: run.seconds(),
                    title: run.title,
                    url: run.url,
                    check: word(run.check),
                    started_ms: run.started_ms,
                })
                .collect(),
        },
        Some(if going { RUNNING } else { 2 * MINUTE }),
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StarsView {
    /// The most starred first, three at most.
    repos: Vec<StarredView>,
    /// The first one's count, step by step over 30 days and over a year.
    month: Option<CurveView>,
    year: Option<CurveView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StarredView {
    name: String,
    full_name: String,
    count: u32,
    /// New in the last 7 days, of the stars read.
    week: u32,
}

#[derive(Serialize)]
struct CurveView {
    /// How many days it covers: fewer when older stars weren't read.
    days: i64,
    new: u32,
    points: Vec<u32>,
}

pub(super) fn stars(session: &Session) -> Made {
    let (token, agent) = (&session.token, session.agent());
    let mut repos = github::read_stars(&session.send(&github::ask_stars(token, agent))?)?;
    let now = session.now_ms();
    if let Some(first) = repos.first_mut() {
        for _ in 1..STAR_PAGES {
            if first.reaches(365, now) {
                break;
            }
            let Some(ask) = first
                .older
                .as_deref()
                .and_then(|cursor| github::ask_more_stars(token, agent, &first.full_name, cursor))
            else {
                break;
            };
            // The first page is enough to draw from: a later one that
            // fails only makes the year shorter.
            let Ok(answer) = session.send(&ask) else {
                break;
            };
            if first.add_older(&answer).is_err() {
                break;
            }
        }
    }
    let curve = |days: i64| {
        repos.first().map(|first| {
            let (covered, points) = first.curve(days, POINTS, now);
            CurveView {
                days: covered,
                new: first.new_in(days, now),
                points,
            }
        })
    };
    let (month, year) = (curve(30), curve(365));
    made(
        StarsView {
            month,
            year,
            repos: repos
                .into_iter()
                .map(|repo| StarredView {
                    week: repo.new_in(7, now),
                    name: repo.name,
                    full_name: repo.full_name,
                    count: repo.count,
                })
                .collect(),
        },
        None,
    )
}
