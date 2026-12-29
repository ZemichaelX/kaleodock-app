//! The GitHub widgets (Figma 65:3879, 81:1369, 81:2273, 81:2783, 268:27727):
//! what to ask GitHub and how to read it. One GraphQL question each for
//! the streak, pull requests and stars; two REST ones for a branch's runs.
//! Everything is read only.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::answer::{Answer, Body, Outcome, Request, encode, unread};
use super::device::Service;
use crate::outside;
use crate::weather::http_or_iso_ms;

const API: &str = "https://api.github.com";
const API_VERSION: &str = "2022-11-28";
const DAY_MS: i64 = 24 * 3_600_000;

/// Every page a widget opens is on this site.
pub const SITE: &str = "https://github.com/";

/// GitHub's device flow, for our app's public client ID.
#[must_use]
pub const fn service(client_id: &'static str, user_agent: &'static str) -> Service {
    Service {
        code_url: "https://github.com/login/device/code",
        token_url: "https://github.com/login/oauth/access_token",
        site: SITE,
        client_id,
        user_agent,
    }
}

fn headers(token: &str, user_agent: &str) -> Vec<(&'static str, String)> {
    vec![
        ("Accept", "application/vnd.github+json".to_owned()),
        ("Authorization", format!("Bearer {token}")),
        ("User-Agent", user_agent.to_owned()),
        ("X-GitHub-Api-Version", API_VERSION.to_owned()),
    ]
}

fn ask(token: &str, user_agent: &str, query: &str, variables: &Value) -> Request {
    Request {
        url: format!("{API}/graphql"),
        headers: headers(token, user_agent),
        body: Body::Json(json!({ "query": query, "variables": variables }).to_string()),
    }
}

fn get(token: &str, user_agent: &str, path: &str) -> Request {
    Request {
        url: format!("{API}{path}"),
        headers: headers(token, user_agent),
        body: Body::None,
    }
}

/// Why an answer couldn't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// GraphQL reports its limit with status 200, in words.
    #[error("GitHub's limit is reached")]
    Limited,
    #[error("GitHub's answer has another form")]
    Changed,
    #[error("GitHub's answer didn't read")]
    Broken,
}

/// What is wrong with an answer that didn't read.
fn fault(answer: &Answer) -> Fault {
    match unread(answer) {
        Outcome::Unreadable => Fault::Changed,
        _ => Fault::Broken,
    }
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<GraphError>,
}

#[derive(Deserialize)]
struct GraphError {
    #[serde(rename = "type")]
    kind: Option<String>,
    extensions: Option<Extensions>,
}

/// GitHub's reason for a question it doesn't take, such as "undefinedField".
/// A fault while it answers has none.
#[derive(Deserialize)]
struct Extensions {
    code: Option<String>,
}

impl GraphError {
    fn is_about_the_question(&self) -> bool {
        self.extensions
            .as_ref()
            .is_some_and(|more| more.code.is_some())
    }
}

fn graph<T: DeserializeOwned>(answer: &Answer) -> Result<T, Fault> {
    // Data that came with errors is still good: GitHub leaves out only the
    // repositories the app wasn't let into.
    match serde_json::from_str::<Envelope<T>>(&answer.body) {
        Ok(Envelope {
            data: Some(data), ..
        }) => Ok(data),
        Ok(Envelope { errors, .. })
            if errors
                .iter()
                .any(|error| error.kind.as_deref() == Some("RATE_LIMITED")) =>
        {
            Err(Fault::Limited)
        }
        Ok(Envelope { errors, .. })
            if !errors.is_empty() && !errors.iter().any(GraphError::is_about_the_question) =>
        {
            Err(Fault::Broken)
        }
        _ => Err(fault(answer)),
    }
}

// ---- Streak ----------------------------------------------------------

/// The last year of contributions, day by day.
#[must_use]
pub fn ask_streak(token: &str, user_agent: &str) -> Request {
    ask(
        token,
        user_agent,
        "query{viewer{login contributionsCollection{totalCommitContributions \
         contributionCalendar{weeks{contributionDays{date contributionCount contributionLevel}}}}}}",
        &json!({}),
    )
}

/// One square of the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    /// "2026-12-21", as GitHub counts the user's days.
    pub date: String,
    pub count: u32,
    /// 0 to 4, GitHub's own shade.
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Streak {
    pub login: String,
    /// Days in a row up to today, or up to yesterday while today is empty.
    pub current: u32,
    /// The longest run in the last year.
    pub best: u32,
    /// Commits in the last year.
    pub commits: u32,
    /// Oldest first. The first is a Sunday; the last is today.
    pub days: Vec<Day>,
}

#[derive(Deserialize)]
struct ViewerData<T> {
    viewer: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StreakViewer {
    login: String,
    contributions_collection: Contributions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contributions {
    total_commit_contributions: u32,
    contribution_calendar: Calendar,
}

#[derive(Deserialize)]
struct Calendar {
    weeks: Vec<Week>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Week {
    contribution_days: Vec<RawDay>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDay {
    date: String,
    contribution_count: u32,
    contribution_level: String,
}

fn level(name: &str) -> u8 {
    match name {
        "FIRST_QUARTILE" => 1,
        "SECOND_QUARTILE" => 2,
        "THIRD_QUARTILE" => 3,
        "FOURTH_QUARTILE" => 4,
        _ => 0,
    }
}

pub fn read_streak(answer: &Answer) -> Result<Streak, Fault> {
    let ViewerData { viewer } = graph::<ViewerData<StreakViewer>>(answer)?;
    let days: Vec<Day> = viewer
        .contributions_collection
        .contribution_calendar
        .weeks
        .into_iter()
        .flat_map(|week| week.contribution_days)
        .map(|day| Day {
            level: level(&day.contribution_level),
            count: day.contribution_count,
            date: day.date,
        })
        .collect();
    // GitHub has a year of days for everyone. None is no streak of 0.
    if days.is_empty() {
        return Err(Fault::Changed);
    }
    let (current, best) = runs(&days);
    Ok(Streak {
        login: viewer.login,
        current,
        best,
        commits: viewer.contributions_collection.total_commit_contributions,
        days,
    })
}

/// The run that is still going, and the longest one. An empty today
/// doesn't end a streak: the day isn't over.
fn runs(days: &[Day]) -> (u32, u32) {
    let mut best = 0;
    let mut run = 0;
    let mut before_today = 0;
    for (at, day) in days.iter().enumerate() {
        if at + 1 == days.len() {
            before_today = run;
        }
        run = if day.count > 0 { run + 1 } else { 0 };
        best = best.max(run);
    }
    (if run == 0 { before_today } else { run }, best)
}

// ---- Pull requests ---------------------------------------------------

/// How many pull requests each list carries; L shows five.
const PULLS: u32 = 6;

const PULLS_QUERY: &str = "query($review:String!,$mine:String!,$drafts:String!,$most:Int!){\
review:search(query:$review,type:ISSUE,first:$most){issueCount nodes{...pull}}\
mine:search(query:$mine,type:ISSUE,first:$most){issueCount nodes{...pull}}\
drafts:search(query:$drafts,type:ISSUE,first:1){issueCount}}\
fragment pull on PullRequest{number title url isDraft repository{name} comments{totalCount} \
commits(last:1){nodes{commit{statusCheckRollup{state}}}}}";

/// Open pull requests waiting on the user, and the user's own.
#[must_use]
pub fn ask_pulls(token: &str, user_agent: &str) -> Request {
    ask(
        token,
        user_agent,
        PULLS_QUERY,
        &json!({
            "review": "is:pr is:open archived:false review-requested:@me sort:updated-desc",
            "mine": "is:pr is:open archived:false author:@me sort:updated-desc",
            "drafts": "is:pr is:open archived:false draft:true author:@me",
            "most": PULLS,
        }),
    )
}

/// Where a pull request's or a run's checks stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// No checks, or none we may see.
    None,
    Running,
    Passed,
    Failed,
    /// Cancelled or skipped.
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    pub number: u32,
    pub title: String,
    pub repo: String,
    pub url: String,
    pub draft: bool,
    pub comments: u32,
    pub check: Check,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pulls {
    pub review_count: u32,
    pub review: Vec<Pull>,
    pub mine_count: u32,
    pub mine: Vec<Pull>,
    /// How many of the user's own are drafts.
    pub drafts: u32,
}

#[derive(Deserialize)]
struct PullsData {
    review: Found,
    mine: Found,
    drafts: Found,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    issue_count: u32,
    /// Empty objects are results that aren't pull requests.
    #[serde(default)]
    nodes: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPull {
    number: u32,
    title: String,
    url: String,
    is_draft: bool,
    repository: Named,
    comments: Total,
    commits: Commits,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Total {
    total_count: u32,
}

#[derive(Deserialize)]
struct Commits {
    nodes: Vec<CommitNode>,
}

#[derive(Deserialize)]
struct CommitNode {
    commit: RawCommit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCommit {
    /// Null without checks; gone, it is no pull request we know.
    #[serde(deserialize_with = "Option::deserialize")]
    status_check_rollup: Option<Rollup>,
}

#[derive(Deserialize)]
struct Rollup {
    state: String,
}

impl From<RawPull> for Pull {
    fn from(raw: RawPull) -> Self {
        let check = raw
            .commits
            .nodes
            .last()
            .and_then(|node| node.commit.status_check_rollup.as_ref())
            .map_or(Check::None, |rollup| match rollup.state.as_str() {
                "SUCCESS" => Check::Passed,
                "FAILURE" | "ERROR" => Check::Failed,
                "PENDING" | "EXPECTED" => Check::Running,
                _ => Check::None,
            });
        Self {
            number: raw.number,
            title: outside::words(raw.title),
            repo: raw.repository.name,
            url: raw.url,
            draft: raw.is_draft,
            comments: raw.comments.total_count,
            check,
        }
    }
}

impl Found {
    /// A list of none beside a count of some would be a lie.
    fn pulls(self) -> Result<Vec<Pull>, Fault> {
        let any = self
            .nodes
            .iter()
            .any(|node| node.as_object().is_some_and(|node| !node.is_empty()));
        let pulls: Vec<Pull> = self
            .nodes
            .into_iter()
            .filter_map(|node| serde_json::from_value::<RawPull>(node).ok())
            .map(Pull::from)
            .collect();
        if any && pulls.is_empty() {
            return Err(Fault::Changed);
        }
        Ok(pulls)
    }
}

pub fn read_pulls(answer: &Answer) -> Result<Pulls, Fault> {
    let data: PullsData = graph(answer)?;
    Ok(Pulls {
        review_count: data.review.issue_count,
        review: data.review.pulls()?,
        mine_count: data.mine.issue_count,
        mine: data.mine.pulls()?,
        drafts: data.drafts.issue_count,
    })
}

// ---- Repositories ----------------------------------------------------

/// The repositories the CI widget offers, last pushed first.
#[must_use]
pub fn ask_repos(token: &str, user_agent: &str) -> Request {
    ask(
        token,
        user_agent,
        "query{viewer{repositories(first:30,ownerAffiliations:[OWNER,COLLABORATOR,ORGANIZATION_MEMBER],\
         affiliations:[OWNER,COLLABORATOR,ORGANIZATION_MEMBER],isArchived:false,\
         orderBy:{field:PUSHED_AT,direction:DESC}){nodes{name nameWithOwner defaultBranchRef{name}}}}}",
        &json!({}),
    )
}

/// A repository and the branch to watch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub name: String,
    /// "owner/name".
    pub full_name: String,
    pub branch: String,
}

#[derive(Deserialize)]
struct RepoViewer<T> {
    repositories: Nodes<T>,
}

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<Option<T>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRepo {
    name: String,
    name_with_owner: String,
    /// `None` for an empty repository.
    #[serde(deserialize_with = "Option::deserialize")]
    default_branch_ref: Option<Named>,
}

pub fn read_repos(answer: &Answer) -> Result<Vec<Repo>, Fault> {
    let data: ViewerData<RepoViewer<RawRepo>> = graph(answer)?;
    Ok(data
        .viewer
        .repositories
        .nodes
        .into_iter()
        .flatten()
        .filter_map(|raw| {
            Some(Repo {
                name: raw.name,
                full_name: raw.name_with_owner,
                branch: raw.default_branch_ref?.name,
            })
        })
        .collect())
}

// ---- Checks (GitHub Actions) -----------------------------------------

/// How many runs the bars show.
const RUNS: usize = 20;
/// How many runs are looked through for branches.
const RECENT: usize = 50;

/// Whether `full_name` is one "owner/name" of the letters GitHub allows,
/// so a saved setting can never steer the token to another address.
#[must_use]
pub fn is_repo(full_name: &str) -> bool {
    let fine = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    };
    full_name
        .split_once('/')
        .is_some_and(|(owner, name)| fine(owner) && fine(name))
}

/// The branch's latest runs. `None` when the name isn't a repository.
#[must_use]
pub fn ask_runs(token: &str, user_agent: &str, full_name: &str, branch: &str) -> Option<Request> {
    is_repo(full_name).then(|| {
        get(
            token,
            user_agent,
            &format!(
                "/repos/{full_name}/actions/runs?branch={}&per_page={RUNS}&exclude_pull_requests=true",
                encode(branch)
            ),
        )
    })
}

/// The repository's latest runs, on any branch: where [`read_branches`]
/// finds the branches worth picking. Listing branches themselves would need
/// a permission to read the code.
#[must_use]
pub fn ask_recent(token: &str, user_agent: &str, full_name: &str) -> Option<Request> {
    is_repo(full_name).then(|| {
        get(
            token,
            user_agent,
            &format!(
                "/repos/{full_name}/actions/runs?per_page={RECENT}&exclude_pull_requests=true"
            ),
        )
    })
}

/// The jobs of one run.
#[must_use]
pub fn ask_jobs(token: &str, user_agent: &str, full_name: &str, run: u64) -> Option<Request> {
    is_repo(full_name).then(|| {
        get(
            token,
            user_agent,
            &format!("/repos/{full_name}/actions/runs/{run}/jobs?per_page=50"),
        )
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: u64,
    pub number: u32,
    /// The commit's or pull request's title.
    pub title: String,
    pub url: String,
    pub check: Check,
    /// ms since 1970.
    pub started_ms: i64,
    /// `None` while it runs.
    pub ended_ms: Option<i64>,
}

impl Run {
    /// How long it took, in seconds, once done.
    #[must_use]
    pub fn seconds(&self) -> Option<u32> {
        let took = (self.ended_ms? - self.started_ms).max(0) / 1000;
        Some(u32::try_from(took).unwrap_or(u32::MAX))
    }
}

#[derive(Deserialize)]
struct RunsAnswer {
    workflow_runs: Vec<RawRun>,
}

#[derive(Deserialize)]
struct RawRun {
    id: u64,
    run_number: u32,
    display_title: Option<String>,
    html_url: String,
    // With `deserialize_with`, a field may be null but not gone: without
    // it a run would pass for another kind, or for nobody's.
    #[serde(deserialize_with = "Option::deserialize")]
    status: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    conclusion: Option<String>,
    run_started_at: Option<String>,
    created_at: String,
    updated_at: String,
    head_branch: Option<String>,
    /// `None` for a fork that was deleted.
    #[serde(deserialize_with = "Option::deserialize")]
    head_repository: Option<HeadRepo>,
}

#[derive(Deserialize)]
struct HeadRepo {
    full_name: String,
}

impl RawRun {
    /// A pull request from a fork runs under the fork's branch name, often
    /// `main` too. It says nothing about the repository's own `main`.
    fn is_from(&self, full_name: &str) -> bool {
        self.head_repository
            .as_ref()
            .is_some_and(|from| from.full_name.eq_ignore_ascii_case(full_name))
    }
}

/// GitHub's status and conclusion as one word.
fn check(status: Option<&str>, conclusion: Option<&str>) -> Check {
    match status {
        Some("completed") => {}
        Some("queued" | "in_progress" | "requested" | "waiting" | "pending") => {
            return Check::Running;
        }
        _ => return Check::None,
    }
    match conclusion {
        Some("success") => Check::Passed,
        Some("failure" | "timed_out" | "startup_failure" | "action_required") => Check::Failed,
        Some("cancelled" | "skipped" | "stale" | "neutral") => Check::Stopped,
        _ => Check::None,
    }
}

/// The runs of the repository's own branch, newest first.
pub fn read_runs(answer: &Answer, full_name: &str) -> Result<Vec<Run>, Fault> {
    let read: RunsAnswer = serde_json::from_str(&answer.body).map_err(|_| fault(answer))?;
    Ok(read
        .workflow_runs
        .into_iter()
        .filter(|raw| raw.is_from(full_name))
        .filter_map(|raw| {
            let check = check(raw.status.as_deref(), raw.conclusion.as_deref());
            Some(Run {
                id: raw.id,
                number: raw.run_number,
                title: outside::words(raw.display_title.unwrap_or_default()),
                url: raw.html_url,
                check,
                started_ms: http_or_iso_ms(
                    raw.run_started_at.as_deref().unwrap_or(&raw.created_at),
                )?,
                ended_ms: if check == Check::Running {
                    None
                } else {
                    http_or_iso_ms(&raw.updated_at)
                },
            })
        })
        .collect())
}

/// The repository's branches that ran lately, the last one first.
pub fn read_branches(answer: &Answer, full_name: &str) -> Result<Vec<String>, Fault> {
    let read: RunsAnswer = serde_json::from_str(&answer.body).map_err(|_| fault(answer))?;
    let mut branches: Vec<String> = Vec::new();
    for raw in read.workflow_runs {
        if raw.is_from(full_name)
            && let Some(branch) = raw.head_branch
            && !branches.contains(&branch)
        {
            branches.push(branch);
        }
    }
    Ok(branches)
}

/// One line of the run: a job, or a step of a run with a single job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    pub check: Check,
    /// How long it took or has run so far, seconds; `None` before it starts.
    pub seconds: Option<u32>,
}

#[derive(Deserialize)]
struct JobsAnswer {
    jobs: Vec<RawJob>,
}

#[derive(Deserialize)]
struct RawJob {
    #[serde(flatten)]
    line: RawStep,
    #[serde(default)]
    steps: Vec<RawStep>,
}

#[derive(Deserialize)]
struct RawStep {
    name: String,
    status: String,
    conclusion: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
}

impl RawStep {
    fn read(self, now_ms: i64) -> Step {
        let started = self.started_at.as_deref().and_then(http_or_iso_ms);
        let ended = self.completed_at.as_deref().and_then(http_or_iso_ms);
        let waiting = self.status == "queued" || self.status == "waiting";
        Step {
            check: if waiting {
                Check::None
            } else {
                check(Some(&self.status), self.conclusion.as_deref())
            },
            seconds: started.filter(|_| !waiting).map(|from| {
                let took = (ended.unwrap_or(now_ms) - from).max(0) / 1000;
                u32::try_from(took).unwrap_or(u32::MAX)
            }),
            name: outside::words(self.name),
        }
    }
}

/// Steps the runner adds around the user's own.
fn runners_own(name: &str) -> bool {
    name == "Set up job" || name == "Complete job" || name.starts_with("Post ")
}

/// The run's lines: its jobs, or the steps when there is only one job.
/// Skipped ones are left out.
pub fn read_jobs(answer: &Answer, now_ms: i64) -> Result<Vec<Step>, Fault> {
    let read: JobsAnswer = serde_json::from_str(&answer.body).map_err(|_| fault(answer))?;
    let mut jobs = read.jobs;
    let lines: Vec<RawStep> = match jobs.as_mut_slice() {
        [only] if !only.steps.is_empty() => std::mem::take(&mut only.steps)
            .into_iter()
            .filter(|step| !runners_own(&step.name))
            .collect(),
        _ => jobs.into_iter().map(|job| job.line).collect(),
    };
    Ok(lines
        .into_iter()
        .filter(|line| line.conclusion.as_deref() != Some("skipped"))
        .map(|line| line.read(now_ms))
        .collect())
}

// ---- Stars -----------------------------------------------------------

/// The user's most starred repositories, with the latest stars' dates.
#[must_use]
pub fn ask_stars(token: &str, user_agent: &str) -> Request {
    ask(
        token,
        user_agent,
        "query{viewer{repositories(first:3,ownerAffiliations:[OWNER],isFork:false,\
         orderBy:{field:STARGAZERS,direction:DESC}){nodes{name nameWithOwner stargazerCount \
         stargazers(last:100){pageInfo{hasPreviousPage startCursor} edges{starredAt}}}}}}",
        &json!({}),
    )
}

/// The hundred stars before `cursor`, further back in time.
#[must_use]
pub fn ask_more_stars(
    token: &str,
    user_agent: &str,
    full_name: &str,
    cursor: &str,
) -> Option<Request> {
    let (owner, name) = full_name.split_once('/')?;
    Some(ask(
        token,
        user_agent,
        "query($owner:String!,$name:String!,$before:String!){repository(owner:$owner,name:$name){\
         stargazers(last:100,before:$before){pageInfo{hasPreviousPage startCursor} edges{starredAt}}}}",
        &json!({ "owner": owner, "name": name, "before": cursor }),
    ))
}

/// A repository's stars, as far back as they have been read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stars {
    pub name: String,
    pub full_name: String,
    pub count: u32,
    /// When each star that was read came, ms since 1970, oldest first.
    pub starred_ms: Vec<i64>,
    /// There are older stars than these, from this cursor back.
    pub older: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawStars {
    name: String,
    name_with_owner: String,
    stargazer_count: u32,
    stargazers: Gazers,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Gazers {
    page_info: PageInfo,
    edges: Vec<Gazer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_previous_page: bool,
    start_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Gazer {
    starred_at: String,
}

impl Gazers {
    fn read(self) -> (Vec<i64>, Option<String>) {
        let mut dates: Vec<i64> = self
            .edges
            .iter()
            .filter_map(|edge| http_or_iso_ms(&edge.starred_at))
            .collect();
        dates.sort_unstable();
        let older = self
            .page_info
            .start_cursor
            .filter(|_| self.page_info.has_previous_page);
        (dates, older)
    }
}

pub fn read_stars(answer: &Answer) -> Result<Vec<Stars>, Fault> {
    let data: ViewerData<RepoViewer<RawStars>> = graph(answer)?;
    Ok(data
        .viewer
        .repositories
        .nodes
        .into_iter()
        .flatten()
        .map(|raw| {
            let (starred_ms, older) = raw.stargazers.read();
            Stars {
                name: raw.name,
                full_name: raw.name_with_owner,
                count: raw.stargazer_count,
                starred_ms,
                older,
            }
        })
        .collect())
}

#[derive(Deserialize)]
struct RepositoryData {
    repository: RepositoryStars,
}

#[derive(Deserialize)]
struct RepositoryStars {
    stargazers: Gazers,
}

impl Stars {
    /// Whether the dates read reach back `days` days.
    #[must_use]
    pub fn reaches(&self, days: i64, now_ms: i64) -> bool {
        self.older.is_none()
            || self
                .starred_ms
                .first()
                .is_some_and(|first| *first <= now_ms - days * DAY_MS)
    }

    /// Adds the page before the first one.
    pub fn add_older(&mut self, answer: &Answer) -> Result<(), Fault> {
        let data: RepositoryData = graph(answer)?;
        let (mut dates, older) = data.repository.stargazers.read();
        dates.append(&mut self.starred_ms);
        dates.sort_unstable();
        self.starred_ms = dates;
        self.older = older;
        Ok(())
    }

    /// New stars in the last `days` days, of those read.
    #[must_use]
    pub fn new_in(&self, days: i64, now_ms: i64) -> u32 {
        self.since(now_ms - days * DAY_MS)
    }

    fn since(&self, at_ms: i64) -> u32 {
        let from = self.starred_ms.partition_point(|star| *star <= at_ms);
        u32::try_from(self.starred_ms.len() - from).unwrap_or(u32::MAX)
    }

    /// The count at `points` even steps over the last `days` days, ending
    /// now. Starts later than that when the dates read don't reach back so
    /// far: the first value of the pair is how many days it covers.
    #[must_use]
    pub fn curve(&self, days: i64, points: u32, now_ms: i64) -> (i64, Vec<u32>) {
        let covered = if self.reaches(days, now_ms) {
            days * DAY_MS
        } else {
            now_ms - self.starred_ms.first().copied().unwrap_or(now_ms)
        };
        let steps = i64::from(points.max(2) - 1);
        let curve = (0..=steps)
            .map(|step| {
                self.count
                    .saturating_sub(self.since(now_ms - covered + covered * step / steps))
            })
            .collect();
        (covered / DAY_MS, curve)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(body: &str) -> Answer {
        Answer {
            status: 200,
            headers: Vec::new(),
            body: body.to_owned(),
        }
    }

    fn ms(iso: &str) -> i64 {
        http_or_iso_ms(iso).unwrap_or(0)
    }

    fn days(counts: &[u32]) -> Vec<Day> {
        counts
            .iter()
            .map(|count| Day {
                date: String::new(),
                count: *count,
                level: 0,
            })
            .collect()
    }

    #[test]
    fn counts_the_streak() {
        assert_eq!(runs(&days(&[])), (0, 0));
        assert_eq!(runs(&days(&[1, 1, 1, 0, 2, 3])), (2, 3));
        // Today is still empty: yesterday's streak stands.
        assert_eq!(runs(&days(&[0, 1, 1, 0])), (2, 2));
        // Yesterday was empty too: it's over.
        assert_eq!(runs(&days(&[1, 1, 0, 0])), (0, 2));
        assert_eq!(runs(&days(&[4])), (1, 1));
    }

    #[test]
    fn reads_the_contribution_graph() -> Result<(), Fault> {
        let streak = read_streak(&answer(include_str!("fixtures/github-streak.json")))?;
        assert_eq!(streak.login, "mara-builds");
        assert_eq!((streak.current, streak.best), (3, 4));
        assert_eq!(streak.commits, 1284);
        assert_eq!(streak.days.len(), 10);
        assert_eq!(
            streak
                .days
                .first()
                .map(|day| (day.date.as_str(), day.level)),
            Some(("2026-12-13", 1))
        );
        Ok(())
    }

    #[test]
    fn reads_pull_requests_and_their_checks() -> Result<(), Fault> {
        let pulls = read_pulls(&answer(include_str!("fixtures/github-pulls.json")))?;
        assert_eq!(
            (pulls.review_count, pulls.mine_count, pulls.drafts),
            (2, 4, 1)
        );
        // The empty object (an issue, not a pull request) is left out.
        assert_eq!(
            pulls
                .review
                .iter()
                .map(|pull| (pull.number, pull.repo.as_str(), pull.comments, pull.check))
                .collect::<Vec<_>>(),
            [
                (142, "fieldnote-site", 4, Check::Passed),
                (137, "fieldnote-site", 1, Check::Running)
            ]
        );
        assert_eq!(
            pulls.mine.iter().map(|pull| pull.check).collect::<Vec<_>>(),
            [Check::Failed, Check::None]
        );
        Ok(())
    }

    #[test]
    fn a_limit_told_in_words_is_a_limit() {
        let limited = answer(r#"{"errors":[{"type":"RATE_LIMITED","message":"API rate limit"}]}"#);
        assert_eq!(read_pulls(&limited), Err(Fault::Limited));
        assert_eq!(read_pulls(&answer("<html>")), Err(Fault::Broken));
        assert_eq!(read_pulls(&answer(r#"{"data":null}"#)), Err(Fault::Changed));
    }

    #[test]
    fn data_that_comes_with_errors_is_still_read() -> Result<(), Fault> {
        let some = answer(
            r#"{"data":{"viewer":{"repositories":{"nodes":[null,{"name":"empty","nameWithOwner":"mara-builds/empty","defaultBranchRef":null},{"name":"fieldnote-site","nameWithOwner":"mara-builds/fieldnote-site","defaultBranchRef":{"name":"main"}}]}}},"errors":[{"type":"FORBIDDEN","message":"Resource not accessible by integration"}]}"#,
        );
        assert_eq!(
            read_repos(&some)?,
            [Repo {
                name: "fieldnote-site".into(),
                full_name: "mara-builds/fieldnote-site".into(),
                branch: "main".into()
            }]
        );
        Ok(())
    }

    #[test]
    fn only_a_repository_gets_a_request() {
        assert!(is_repo("mara-builds/fieldnote.site_2"));
        for bad in [
            "", "a", "a/", "/b", "a/b/c", "a/../b", "a/..", "a/b?x=1", "a b/c",
        ] {
            assert!(!is_repo(bad), "{bad}");
            assert_eq!(ask_runs("t", "ua", bad, "main"), None);
        }
        let asked = ask_runs("t", "ua", "a/b", "feat/x&y");
        assert_eq!(
            asked.map(|request| (request.url, request.headers.last().cloned())),
            Some((
                "https://api.github.com/repos/a/b/actions/runs?branch=feat%2Fx%26y&per_page=20&exclude_pull_requests=true"
                    .into(),
                Some(("X-GitHub-Api-Version", API_VERSION.into()))
            ))
        );
    }

    #[test]
    fn reads_runs() -> Result<(), Fault> {
        let runs = read_runs(
            &answer(include_str!("fixtures/github-runs.json")),
            "mara-builds/fieldnote-site",
        )?;
        assert_eq!(
            runs.iter()
                .map(|run| (run.number, run.check))
                .collect::<Vec<_>>(),
            [
                (419, Check::Running),
                (418, Check::Passed),
                (417, Check::Failed),
                (416, Check::Stopped)
            ]
        );
        assert_eq!(runs[0].seconds(), None);
        assert_eq!(runs[1].seconds(), Some(372));
        assert_eq!(runs[1].title, "Tighten result card gaps");
        Ok(())
    }

    #[test]
    fn a_forks_run_is_not_the_repositorys() -> Result<(), Fault> {
        let run = |number: u32, branch: &str, from: &str| {
            format!(
                r#"{{"id":{number},"run_number":{number},"html_url":"https://github.com/a/b","status":"completed","conclusion":"success","created_at":"2026-12-21T20:56:00Z","updated_at":"2026-12-21T20:57:00Z","head_branch":{branch}{from}}}"#
            )
        };
        let own = r#","head_repository":{"full_name":"A/b"}"#;
        let body = [
            run(
                5,
                r#""main""#,
                r#","head_repository":{"full_name":"fork/b"}"#,
            ),
            run(4, r#""main""#, r#","head_repository":null"#),
            run(3, r#""feat/search""#, own),
            run(2, r#""main""#, own),
            run(1, r#""feat/search""#, own),
            run(0, "null", own),
        ]
        .join(",");
        let answer = answer(&format!(r#"{{"workflow_runs":[{body}]}}"#));
        let runs = read_runs(&answer, "a/b")?;
        assert_eq!(
            runs.iter().map(|run| run.number).collect::<Vec<_>>(),
            [3, 2, 1, 0]
        );
        assert_eq!(read_branches(&answer, "a/b")?, ["feat/search", "main"]);
        assert_eq!(ask_recent("t", "ua", "a/../b"), None);
        Ok(())
    }

    #[test]
    fn a_run_with_one_job_shows_its_steps() -> Result<(), Fault> {
        let now = ms("2026-12-21T21:00:00Z");
        let steps = read_jobs(&answer(include_str!("fixtures/github-jobs-one.json")), now)?;
        assert_eq!(
            steps
                .iter()
                .map(|step| (step.name.as_str(), step.check, step.seconds))
                .collect::<Vec<_>>(),
            [
                ("Install", Check::Passed, Some(48)),
                ("Build", Check::Passed, Some(130)),
                ("Tests", Check::Running, Some(60)),
                ("Lint", Check::None, None)
            ]
        );
        Ok(())
    }

    #[test]
    fn a_run_with_several_jobs_shows_the_jobs() -> Result<(), Fault> {
        let steps = read_jobs(
            &answer(include_str!("fixtures/github-jobs-many.json")),
            ms("2026-12-21T21:00:00Z"),
        )?;
        assert_eq!(
            steps
                .iter()
                .map(|step| (step.name.as_str(), step.check, step.seconds))
                .collect::<Vec<_>>(),
            [
                ("Build", Check::Passed, Some(130)),
                ("Tests", Check::Failed, Some(242))
            ]
        );
        Ok(())
    }

    #[test]
    fn counts_new_stars_and_draws_the_curve() -> Result<(), Fault> {
        let now = ms("2026-12-21T00:00:00Z");
        let mut stars = read_stars(&answer(include_str!("fixtures/github-stars.json")))?;
        let top = &mut stars[0];
        assert_eq!((top.name.as_str(), top.count), ("fieldnote-site", 2431));
        assert_eq!(top.new_in(7, now), 2);
        assert!(!top.reaches(30, now));
        // Only the 10 days that were read, not a flat line before them.
        assert_eq!(top.curve(30, 3, now), (10, vec![2429, 2429, 2431]));
        top.add_older(&answer(
            r#"{"data":{"repository":{"stargazers":{"pageInfo":{"hasPreviousPage":false,"startCursor":null},"edges":[{"starredAt":"2026-11-20T00:00:00Z"},{"starredAt":"2026-12-06T12:00:00Z"}]}}}}"#,
        ))?;
        assert!(top.reaches(30, now));
        assert_eq!(top.new_in(30, now), 4);
        assert_eq!(top.curve(30, 4, now), (30, vec![2427, 2427, 2429, 2431]));
        Ok(())
    }

    #[test]
    fn a_repository_without_stars_is_flat() {
        let none = Stars {
            name: "new".into(),
            full_name: "a/new".into(),
            count: 0,
            starred_ms: Vec::new(),
            older: None,
        };
        assert_eq!(none.curve(30, 3, 0), (30, vec![0, 0, 0]));
        assert_eq!(none.new_in(7, 0), 0);
    }

    #[test]
    fn broken_copies_are_no_reading_and_no_wrong_number() {
        const RUNS: &str = include_str!("fixtures/github-runs.json");
        const PULLS: &str = include_str!("fixtures/github-pulls.json");
        const STREAK: &str = include_str!("fixtures/github-streak.json");
        let changed = |file: &str, from: &str| {
            let name = format!("\"{from}\"");
            assert!(file.contains(&name), "{from}");
            answer(&file.replace(&name, "\"renamed\""))
        };
        // Not "nothing has run", "running" or "no checks".
        for field in [
            "workflow_runs",
            "head_repository",
            "status",
            "conclusion",
            "run_number",
        ] {
            let read = read_runs(&changed(RUNS, field), "fieldnote/app");
            assert_eq!(read, Err(Fault::Changed), "{field}");
        }
        // Not "3 waiting" above an empty list.
        for field in ["issueCount", "isDraft", "statusCheckRollup", "url"] {
            assert_eq!(
                read_pulls(&changed(PULLS, field)),
                Err(Fault::Changed),
                "{field}"
            );
        }
        // Not a streak of 0.
        for field in ["contributionDays", "contributionCount", "weeks"] {
            assert_eq!(
                read_streak(&changed(STREAK, field)),
                Err(Fault::Changed),
                "{field}"
            );
        }
        let none = r#"{"data":{"viewer":{"login":"a","contributionsCollection":{"totalCommitContributions":4,"contributionCalendar":{"weeks":[]}}}}}"#;
        assert_eq!(read_streak(&answer(none)), Err(Fault::Changed));
        assert_eq!(check(Some("resting"), None), Check::None);
        assert_eq!(check(None, None), Check::None);
        // A fault of theirs, and a question they no longer take.
        let fault = r#"{"data":null,"errors":[{"message":"Something went wrong"}]}"#;
        assert_eq!(read_pulls(&answer(fault)), Err(Fault::Broken));
        let gone =
            r#"{"errors":[{"message":"No such field","extensions":{"code":"undefinedField"}}]}"#;
        assert_eq!(read_pulls(&answer(gone)), Err(Fault::Changed));
        for cut in ["", r#"{"workflow_runs":[{"id":1"#, "<html></html>"] {
            assert_eq!(read_runs(&answer(cut), "a/b"), Err(Fault::Broken), "{cut}");
        }
    }
}
