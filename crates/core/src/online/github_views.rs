//! What each GitHub widget shows, made from one or two of GitHub's answers.

use super::answer::Outcome;
use super::github::{self, Check, Fault, Pulls, Repo, Run, Step, Streak};
use super::github_service::{MINUTE, Made, Session};

/// How often a run that is going is asked about.
const RUNNING: i64 = MINUTE / 2;
/// Pages of stars read at most, a hundred each: enough for a month of
/// nearly every repository without a burst of requests.
const STAR_PAGES: u32 = 5;
const POINTS: u32 = 31;
/// Weeks in the streak's largest grid.
const WEEKS: usize = 24;

impl From<Fault> for Outcome {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Limited => Self::Limited(None),
            Fault::Changed => {
                tracing::warn!("online: GitHub's answer has another form");
                Self::Unreadable
            }
            Fault::Broken => {
                tracing::warn!("online: GitHub's answer didn't read");
                Self::Refused
            }
        }
    }
}

/// The streak with the last 24 weeks' squares, the first a Sunday.
pub(super) fn streak(session: &Session) -> Made<Streak> {
    let answer = session.send(&github::ask_streak(&session.token, session.agent()))?;
    let mut read = github::read_streak(&answer)?;
    // Whole weeks back from this one, which may have a day or six.
    let this_week = match read.days.len() % 7 {
        0 => 7,
        days => days,
    };
    let from = read.days.len().saturating_sub((WEEKS - 1) * 7 + this_week);
    read.days.drain(..from);
    Ok((read, None))
}

pub(super) fn pulls(session: &Session) -> Made<Pulls> {
    let answer = session.send(&github::ask_pulls(&session.token, session.agent()))?;
    Ok((github::read_pulls(&answer)?, None))
}

pub(super) fn repos(session: &Session) -> Made<Vec<Repo>> {
    let answer = session.send(&github::ask_repos(&session.token, session.agent()))?;
    Ok((github::read_repos(&answer)?, None))
}

/// A branch's runs, and the lines of the newest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checks {
    /// Newest first. Empty when nothing has run on the branch.
    pub runs: Vec<Run>,
    pub steps: Vec<Step>,
}

pub(super) fn checks(session: &Session, repo: &str, branch: &str) -> Made<Checks> {
    let (token, agent) = (&session.token, session.agent());
    let ask = github::ask_runs(token, agent, repo, branch).ok_or(Outcome::Refused)?;
    let runs = github::read_runs(&session.look(&ask)?, repo)?;
    let steps = match runs
        .first()
        .and_then(|run| github::ask_jobs(token, agent, repo, run.id))
    {
        Some(ask) => github::read_jobs(&session.send(&ask)?, session.now_ms())?,
        None => Vec::new(),
    };
    let going = runs.first().is_some_and(|run| run.check == Check::Running);
    Ok((
        Checks { runs, steps },
        Some(if going { RUNNING } else { 2 * MINUTE }),
    ))
}

/// The branches of `repo` that ran lately.
pub(super) fn branches(session: &Session, repo: &str) -> Made<Vec<String>> {
    let ask = github::ask_recent(&session.token, session.agent(), repo).ok_or(Outcome::Refused)?;
    Ok((github::read_branches(&session.look(&ask)?, repo)?, None))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Starred {
    /// The most starred first, three at most.
    pub repos: Vec<StarredRepo>,
    /// The first one's count, step by step over 30 days and over a year.
    pub month: Option<Curve>,
    pub year: Option<Curve>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarredRepo {
    pub name: String,
    pub full_name: String,
    pub count: u32,
    /// New in the last 7 days, of the stars read.
    pub week: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Curve {
    /// How many days it covers: fewer when older stars weren't read.
    pub days: u32,
    pub new: u32,
    pub points: Vec<u32>,
}

pub(super) fn stars(session: &Session) -> Made<Starred> {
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
            Curve {
                days: u32::try_from(covered).unwrap_or(0),
                new: first.new_in(days, now),
                points,
            }
        })
    };
    let (month, year) = (curve(30), curve(365));
    let repos = repos
        .into_iter()
        .map(|repo| StarredRepo {
            week: repo.new_in(7, now),
            name: repo.name,
            full_name: repo.full_name,
            count: repo.count,
        })
        .collect();
    Ok((Starred { repos, month, year }, None))
}
