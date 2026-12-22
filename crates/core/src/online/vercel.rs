//! Vercel deploys (Figma 80:1500), with a token the user makes at Vercel
//! and pastes. Four GET requests to api.vercel.com, and nothing else.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;

use super::Parts;
use super::answer::{Answer, Outcome, encode};
use super::deploys::{
    DEPLOYS, DEPLOYS_MS, Deploy, SITES_MS, Site, Stage, WATCHED, first_line, good_id, of_one_site,
    paced, seconds,
};
use super::desk::{Desk, Reading};
use super::key::{Account, Key, Made, Stand, Why, why};
use super::link::{on_site, web};

const API: &str = "https://api.vercel.com";
const SITE: &str = "https://vercel.com/";
/// Where a token is made.
pub const TOKENS_PAGE: &str = "https://vercel.com/account/settings/tokens";
/// Teams whose projects are listed.
const TEAMS: usize = 8;

#[derive(Deserialize)]
struct Refusal {
    error: Option<RefusalError>,
}

#[derive(Deserialize)]
struct RefusalError {
    #[serde(default, rename = "invalidToken")]
    invalid_token: bool,
}

/// Asks with the token. Vercel says 403 for a token it doesn't know, with
/// `invalidToken`, and for a thing that this token may not see.
fn ask(key: &Key, path: &str) -> Result<Answer, (Outcome, Option<u16>)> {
    let (outcome, answer) = key.send(&key.bearer(format!("{API}{path}")));
    match (outcome, answer) {
        (Outcome::Fresh, Some(answer)) => Ok(answer),
        (_, Some(answer))
            if answer.status == 403
                && serde_json::from_str::<Refusal>(&answer.body)
                    .is_ok_and(|said| said.error.is_some_and(|error| error.invalid_token)) =>
        {
            Err((Outcome::SignedOut, Some(403)))
        }
        (outcome, answer) => Err((outcome, answer.map(|answer| answer.status))),
    }
}

fn read<T: DeserializeOwned>(answer: &Answer) -> Result<T, Outcome> {
    serde_json::from_str(&answer.body).map_err(|_| Outcome::Refused)
}

/// Whether Vercel knows the token. One for a single project may not read
/// the user, and is still a good one.
fn check(key: &Key) -> Result<(), Why> {
    match ask(key, "/v2/user") {
        Ok(_) | Err((Outcome::Refused, Some(403 | 404))) => Ok(()),
        Err((outcome, _)) => Err(why(outcome).unwrap_or(Why::Refused)),
    }
}

/// Whether asking for the rest makes no sense after this.
const fn ends(outcome: Outcome) -> bool {
    matches!(
        outcome,
        Outcome::SignedOut | Outcome::Offline | Outcome::Limited(_)
    )
}

#[derive(Deserialize)]
struct Teams {
    teams: Vec<Team>,
}

#[derive(Deserialize)]
struct Team {
    id: String,
}

#[derive(Deserialize)]
struct Projects {
    projects: Vec<Project>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    id: String,
    name: String,
    account_id: Option<String>,
    updated_at: Option<i64>,
}

/// The projects this token can see, the last changed first: the user's own
/// and their teams'.
fn projects(key: &Key) -> Made<Vec<Site>> {
    let teams = match ask(key, "/v2/teams?limit=20") {
        Ok(answer) => read::<Teams>(&answer)?.teams,
        Err((outcome, _)) if ends(outcome) => return Err(outcome),
        // A token for one team or project may not list the teams.
        Err(_) => Vec::new(),
    };
    let mut found: Vec<(i64, Site)> = Vec::new();
    let mut refused = None;
    let teams = teams.into_iter().map(|team| team.id);
    let teams = teams.filter(|id| good_id(id)).take(TEAMS).map(Some);
    for team in std::iter::once(None).chain(teams) {
        let path = format!("/v10/projects?limit=50{}", of_team(team.as_deref()));
        let page: Projects = match ask(key, &path) {
            Ok(answer) => read(&answer)?,
            Err((outcome, _)) if ends(outcome) => return Err(outcome),
            Err((outcome, _)) => {
                refused = Some(outcome);
                continue;
            }
        };
        for project in page.projects {
            if found.iter().all(|(_, known)| known.id != project.id) {
                let account = project.account_id.filter(|id| id.starts_with("team_"));
                found.push((
                    project.updated_at.unwrap_or_default(),
                    Site {
                        id: project.id,
                        name: project.name,
                        team: account.or_else(|| team.clone()),
                    },
                ));
            }
        }
    }
    if found.is_empty() && refused.is_some() {
        return deployed(key).map(|sites| (sites, None));
    }
    found.sort_by_key(|(changed, _)| std::cmp::Reverse(*changed));
    Ok((found.into_iter().map(|(_, site)| site).collect(), None))
}

/// A token for one project may not list projects: the ones it can see
/// deploys of, then.
fn deployed(key: &Key) -> Result<Vec<Site>, Outcome> {
    let answer = ask(key, "/v7/deployments?limit=50").map_err(|(outcome, _)| outcome)?;
    let mut sites: Vec<Site> = Vec::new();
    for deployment in read::<Deployments>(&answer)?.deployments {
        if let (Some(id), Some(name)) = (deployment.project_id, deployment.name)
            && sites.iter().all(|site| site.id != id)
        {
            let team = deployment.owner_id.filter(|id| id.starts_with("team_"));
            sites.push(Site { id, name, team });
        }
    }
    Ok(sites)
}

fn of_team(team: Option<&str>) -> String {
    team.map(|id| format!("&teamId={}", encode(id)))
        .unwrap_or_default()
}

#[derive(Deserialize)]
struct Deployments {
    deployments: Vec<Deployment>,
}

/// As `GET /v7/deployments` gives it (Vercel's own SDK, `getdeploymentsop`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Deployment {
    uid: String,
    name: Option<String>,
    project_id: Option<String>,
    owner_id: Option<String>,
    url: Option<String>,
    created: i64,
    building_at: Option<i64>,
    ready: Option<i64>,
    ready_state: Option<String>,
    state: Option<String>,
    ready_substate: Option<String>,
    target: Option<String>,
    inspector_url: Option<String>,
    creator: Option<Creator>,
    #[serde(default)]
    meta: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Creator {
    username: Option<String>,
}

impl Deployment {
    /// What the commit's own service calls it: `githubCommitRef`,
    /// `gitlabCommitRef`, `bitbucketCommitRef`.
    fn commit(&self, what: &str) -> Option<String> {
        ["github", "gitlab", "bitbucket"]
            .iter()
            .find_map(|git| self.meta.get(&format!("{git}Commit{what}"))?.as_str())
            .and_then(first_line)
    }

    fn deploy(self) -> Option<Deploy> {
        let stage = match self.ready_state.as_deref().or(self.state.as_deref())? {
            "QUEUED" | "INITIALIZING" => Stage::Waiting,
            "BUILDING" => Stage::Building,
            "READY" => Stage::Ready,
            "ERROR" => Stage::Failed,
            "CANCELED" | "BLOCKED" => Stage::Stopped,
            // Deleted, or a state that is new to us.
            _ => return None,
        };
        let production = self.target.as_deref() == Some("production");
        let live =
            production && stage == Stage::Ready && self.ready_substate.as_deref() != Some("STAGED");
        Some(Deploy {
            title: self.commit("Message"),
            branch: self.commit("Ref"),
            by: self
                .commit("AuthorLogin")
                .or_else(|| self.creator.as_ref()?.username.clone()),
            stage,
            production,
            started_ms: self.created,
            seconds: self
                .ready
                .filter(|_| !stage.going())
                .and_then(|ready| seconds(self.building_at.unwrap_or(self.created), ready)),
            live_ms: self.ready.filter(|_| live),
            url: self
                .url
                .filter(|_| stage == Stage::Ready)
                .and_then(|host| web(&format!("https://{host}"))),
            logs: self.inspector_url.filter(|url| on_site(url, SITE)),
            id: self.uid,
        })
    }
}

fn deploys(key: &Key, project: &str, team: Option<&str>) -> Made<Vec<Deploy>> {
    if !good_id(project) || !team.is_none_or(good_id) {
        return Err(Outcome::Refused);
    }
    let path = format!(
        "/v7/deployments?projectId={project}&limit={DEPLOYS}{}",
        of_team(team)
    );
    let answer = ask(key, &path).map_err(|(outcome, status)| of_one_site(outcome, status))?;
    let all = read::<Deployments>(&answer)?.deployments;
    Ok(paced(
        all.into_iter().filter_map(Deployment::deploy).collect(),
    ))
}

/// The user's Vercel, as the widgets use it. The commands in
/// `src-tauri/src/online/deploys.rs` call these one to one.
pub struct Vercel {
    parts: Parts,
    account: Account,
    projects: Desk<(), Vec<Site>>,
    deploys: Desk<(String, Option<String>), Vec<Deploy>>,
}

impl Vercel {
    #[must_use]
    pub const fn new(parts: Parts) -> Self {
        Self {
            parts,
            account: Account::new("vercel/token", parts),
            projects: Desk::new(1),
            deploys: Desk::new(WATCHED),
        }
    }

    #[must_use]
    pub fn account(&self) -> Stand {
        self.account.stand()
    }

    /// Tries the token the user pasted, and keeps it if Vercel knows it.
    pub fn connect(&'static self, token: &str) {
        self.account.paste(token, check, || self.forget());
    }

    /// Forgets the token and every reading.
    pub fn disconnect(&self) {
        self.account.leave();
        self.forget();
        self.parts.host.account_changed();
    }

    fn forget(&self) {
        self.projects.clear();
        self.deploys.clear();
    }

    /// Vercel's page where a token is made.
    pub fn open_tokens(&self) {
        self.parts.host.open(TOKENS_PAGE);
    }

    /// Opens a deploy's page or its logs.
    pub fn open(&self, url: &str) {
        if let Some(url) = web(url) {
            self.parts.host.open(&url);
        }
    }

    /// Windows is back on the network: the next question is asked at once.
    pub fn back_online(&self) {
        self.projects.back_online();
        self.deploys.back_online();
    }

    // The readings below may wait for the network: call them off the UI.

    pub fn projects(&self) -> Reading<Vec<Site>> {
        self.account.read(&self.projects, &(), SITES_MS, projects)
    }

    /// The latest deploys of a project, newest first.
    pub fn deploys(&self, project: &str, team: Option<&str>) -> Reading<Vec<Deploy>> {
        let key = (project.to_owned(), team.map(ToOwned::to_owned));
        self.account.read(&self.deploys, &key, DEPLOYS_MS, |key| {
            deploys(key, project, team)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::super::answer::Request;
    use super::super::deploys::MINUTE;
    use super::super::key::bench::{Bench, NOW, answer, bench};
    use super::super::poll::Health;
    use super::*;

    const TEAM: &str = "team_fieldnote";
    const PROJECT: &str = "prj_site";

    fn recorded(request: &Request) -> Option<Answer> {
        let known = request
            .headers
            .iter()
            .any(|(name, value)| *name == "Authorization" && value != "Bearer bad");
        if !known {
            let body =
                r#"{"error":{"code":"forbidden","message":"Not authorized","invalidToken":true}}"#;
            return Some(answer(403, body));
        }
        let url = request.url.strip_prefix(API)?;
        let narrow = request
            .headers
            .iter()
            .any(|(_, value)| value == "Bearer project");
        let no = || {
            Some(answer(
                403,
                r#"{"error":{"code":"forbidden","message":"Not authorized"}}"#,
            ))
        };
        if narrow && !url.starts_with("/v7/deployments") {
            return no();
        }
        let body = match url {
            "/v2/user" => r#"{"user":{"username":"mara-builds"}}"#,
            "/v2/teams?limit=20" => {
                r#"{"teams":[{"id":"team_fieldnote","slug":"fieldnote","name":"Fieldnote"},{"id":"team_other","slug":"other"}],"pagination":{"count":2,"next":null,"prev":null}}"#
            }
            "/v10/projects?limit=50" | "/v10/projects?limit=50&teamId=team_fieldnote" => {
                r#"{"projects":[{"id":"prj_docs","name":"fieldnote-docs","accountId":"team_fieldnote","updatedAt":1797800000000},{"id":"prj_site","name":"fieldnote-site","accountId":"team_fieldnote","updatedAt":1797889020000}],"pagination":{}}"#
            }
            "/v10/projects?limit=50&teamId=team_other" => return no(),
            url if url.starts_with("/v7/deployments?") => {
                if url.contains("prj_gone") {
                    return Some(answer(404, r#"{"error":{"code":"not_found"}}"#));
                }
                include_str!("fixtures/vercel-deployments.json")
            }
            _ => return None,
        };
        Some(answer(200, body))
    }

    fn connected(token: &str) -> (&'static Vercel, Bench) {
        let bench = bench(recorded);
        let vercel: &'static Vercel = Box::leak(Box::new(Vercel::new(bench.parts)));
        vercel.connect(token);
        (vercel, bench)
    }

    #[test]
    fn a_token_is_kept_when_vercel_knows_it() {
        let (vercel, bench) = connected("tok");
        assert_eq!(vercel.account(), Stand::In);
        let kept = bench.vault.kept();
        assert_eq!(kept.get("vercel/token").map(String::as_str), Some("tok"));
        vercel.disconnect();
        assert_eq!(vercel.account(), Stand::Out(None));
        assert!(bench.vault.kept().is_empty());
        let (vercel, bench) = connected("bad");
        assert_eq!(vercel.account(), Stand::Out(Some(Why::Key)));
        assert!(bench.vault.kept().is_empty());
    }

    #[test]
    fn projects_are_listed_once_with_their_team() {
        let (vercel, bench) = connected("tok");
        let sites = vercel.projects().value.unwrap_or_default();
        let names: Vec<_> = sites.iter().map(|site| site.name.as_str()).collect();
        assert_eq!(names, ["fieldnote-site", "fieldnote-docs"]);
        assert!(sites.iter().all(|site| site.team.as_deref() == Some(TEAM)));
        assert!(
            bench
                .net
                .sent()
                .iter()
                .all(|sent| sent.url.starts_with("https://api.vercel.com/"))
        );
    }

    #[test]
    fn a_token_for_one_project_is_enough() {
        let (vercel, _) = connected("project");
        assert_eq!(vercel.account(), Stand::In);
        let sites = vercel.projects().value.unwrap_or_default();
        assert_eq!(
            sites,
            [Site {
                id: PROJECT.to_owned(),
                name: "fieldnote-site".to_owned(),
                team: Some(TEAM.to_owned())
            }]
        );
        assert!(vercel.deploys(PROJECT, Some(TEAM)).value.is_some());
        assert_eq!(vercel.account(), Stand::In);
    }

    #[test]
    fn deploys_read_as_vercel_sends_them() {
        let (vercel, bench) = connected("tok");
        let reading = vercel.deploys(PROJECT, Some(TEAM));
        let all = reading.value.unwrap_or_default();
        // The deleted one is left out.
        assert_eq!(all.len(), 5);
        let going = &all[0];
        assert_eq!(going.stage, Stage::Building);
        assert_eq!(going.branch.as_deref(), Some("feat/saved-searches"));
        assert_eq!((going.seconds, going.url.as_deref()), (None, None));
        let live = &all[1];
        assert_eq!(live.stage, Stage::Ready);
        assert!(live.production && live.live_ms.is_some());
        // A commit message's first line.
        assert_eq!(live.title.as_deref(), Some("Tighten result card gaps"));
        assert_eq!(live.by.as_deref(), Some("mara-builds"));
        assert_eq!(live.seconds, Some(41));
        assert_eq!(
            live.url.as_deref(),
            Some("https://fieldnote-site-k2x9.vercel.app")
        );
        assert!(
            live.logs
                .as_deref()
                .is_some_and(|url| url.starts_with(SITE))
        );
        let failed = &all[3];
        assert_eq!((failed.stage, failed.url.as_deref()), (Stage::Failed, None));
        // Deployed from a folder: no commit to name it.
        assert_eq!(
            (all[4].stage, all[4].title.as_deref()),
            (Stage::Stopped, None)
        );
        // One is building, so it is asked about sooner.
        assert_eq!(reading.next_ms, NOW + MINUTE / 2);
        let last = bench.net.sent().pop().map(|sent| sent.url);
        assert_eq!(
            last.as_deref(),
            Some(
                "https://api.vercel.com/v7/deployments?projectId=prj_site&limit=20&teamId=team_fieldnote"
            )
        );
    }

    #[test]
    fn trouble_is_told_apart() {
        let (vercel, bench) = connected("tok");
        assert_eq!(vercel.deploys("prj_gone", None).health, Health::Missing);
        let sent = bench.net.sent().len();
        assert_eq!(vercel.deploys("../v2/user", None).health, Health::Refused);
        assert_eq!(vercel.deploys(PROJECT, Some("a&b")).health, Health::Refused);
        assert_eq!(bench.net.sent().len(), sent);
        bench.net.status.store(429, Ordering::SeqCst);
        let limited = vercel.deploys(PROJECT, None);
        assert_eq!(limited.health, Health::Limited);
        assert!(limited.next_ms > NOW);
        bench.net.away.store(true, Ordering::SeqCst);
        assert_eq!(vercel.projects().health, Health::Offline);
        bench.net.away.store(false, Ordering::SeqCst);
        bench.net.status.store(401, Ordering::SeqCst);
        vercel.back_online();
        assert_eq!(vercel.projects().health, Health::SignedOut);
        assert_eq!(vercel.account(), Stand::Ended);
        assert!(bench.vault.kept().is_empty());
    }

    #[test]
    fn only_web_pages_open() {
        let (vercel, bench) = connected("tok");
        for url in [
            "file:///C:/a.exe",
            "javascript:alert(1)",
            "https://fieldnote-site-k2x9.vercel.app",
        ] {
            vercel.open(url);
        }
        vercel.open_tokens();
        assert_eq!(
            bench.host.opened(),
            ["https://fieldnote-site-k2x9.vercel.app", TOKENS_PAGE]
        );
    }
}
