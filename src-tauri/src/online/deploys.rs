//! Vercel deploys' and Netlify deploys' commands. What goes to
//! api.vercel.com and api.netlify.com: `kaleo_core::online::vercel` and
//! `kaleo_core::online::netlify`. No command hands a token to a page.

use kaleo_core::online::deploys::{Deploy, Site, Stage};
use kaleo_core::online::netlify::{Netlify, Standing};
use kaleo_core::online::vercel::Vercel;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event;

use super::key::{KeyAccount, KeyFailure};
use super::ms;

/// The Vercel token was kept, or is gone.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct VercelAccountChanged(pub KeyAccount);

/// The Netlify sign-in moved on.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct NetlifyAccountChanged(pub KeyAccount);

impl From<Standing> for KeyAccount {
    fn from(standing: Standing) -> Self {
        match standing {
            Standing::NotSetUp => Self::Out {
                failure: Some(KeyFailure::NotSetUp),
            },
            Standing::Is(stand) => stand.into(),
        }
    }
}

/// A Vercel project or a Netlify site to watch.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeploySite {
    pub id: String,
    pub name: String,
    /// The Vercel team it belongs to.
    pub team: Option<String>,
}

impl From<Site> for DeploySite {
    fn from(site: Site) -> Self {
        Self {
            id: site.id,
            name: site.name,
            team: site.team,
        }
    }
}

/// How far a deploy is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DeployStage {
    Waiting,
    Building,
    Deploying,
    Ready,
    Failed,
    Stopped,
}

impl From<Stage> for DeployStage {
    fn from(stage: Stage) -> Self {
        match stage {
            Stage::Waiting => Self::Waiting,
            Stage::Building => Self::Building,
            Stage::Deploying => Self::Deploying,
            Stage::Ready => Self::Ready,
            Stage::Failed => Self::Failed,
            Stage::Stopped => Self::Stopped,
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SiteDeploy {
    pub id: String,
    /// The commit's or pull request's title.
    pub title: Option<String>,
    pub branch: Option<String>,
    pub by: Option<String>,
    pub stage: DeployStage,
    /// For the site itself, not a preview.
    pub production: bool,
    pub started_ms: f64,
    /// How long it took.
    pub seconds: Option<u32>,
    /// When it became the live site.
    pub live_ms: Option<f64>,
    /// The page it made.
    pub url: Option<String>,
    /// Its page at the service.
    pub logs: Option<String>,
}

impl From<Deploy> for SiteDeploy {
    fn from(deploy: Deploy) -> Self {
        Self {
            id: deploy.id,
            title: deploy.title,
            branch: deploy.branch,
            by: deploy.by,
            stage: deploy.stage.into(),
            production: deploy.production,
            started_ms: ms(deploy.started_ms),
            seconds: deploy.seconds,
            live_ms: deploy.live_ms.map(ms),
            url: deploy.url,
            logs: deploy.logs,
        }
    }
}

online_reading!(DeploySitesReading, Vec<DeploySite>);
online_reading!(SiteDeploysReading, Vec<SiteDeploy>);

fn all<V, W: From<V>>(values: Vec<V>) -> Vec<W> {
    values.into_iter().map(Into::into).collect()
}

/// Runs `ask` off the UI, for it may wait on the network.
async fn vercel<T: Send + 'static>(
    app: AppHandle,
    ask: impl FnOnce(&'static Vercel) -> T + Send + 'static,
) -> Option<T> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || ask(dock::vercel(app)))
            .await
            .ok()
    }
    #[cfg(not(windows))]
    {
        let _ = (app, ask);
        std::future::ready(None).await
    }
}

/// As [`vercel`].
async fn netlify<T: Send + 'static>(
    app: AppHandle,
    ask: impl FnOnce(&'static Netlify) -> T + Send + 'static,
) -> Option<T> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || ask(dock::netlify(app)))
            .await
            .ok()
    }
    #[cfg(not(windows))]
    {
        let _ = (app, ask);
        std::future::ready(None).await
    }
}

/// Whether there is a Vercel token. Nothing goes online.
#[tauri::command]
#[specta::specta]
pub async fn vercel_account(app: AppHandle) -> KeyAccount {
    vercel(app, Vercel::account)
        .await
        .map_or(KeyAccount::Out { failure: None }, Into::into)
}

/// Tries the token the user pasted, and keeps it in Windows Credential
/// Manager if Vercel knows it. `VercelAccountChanged` follows.
#[tauri::command]
#[specta::specta]
pub async fn vercel_connect(app: AppHandle, token: String) {
    vercel(app, move |vercel| vercel.connect(&token)).await;
}

/// Forgets the token: it is deleted from this PC.
#[tauri::command]
#[specta::specta]
pub async fn vercel_disconnect(app: AppHandle) {
    vercel(app, Vercel::disconnect).await;
}

/// Opens Vercel's page where a token is made.
#[tauri::command]
#[specta::specta]
pub async fn vercel_open_tokens(app: AppHandle) {
    vercel(app, Vercel::open_tokens).await;
}

/// Opens a deploy's page or its logs in the browser.
#[tauri::command]
#[specta::specta]
pub async fn vercel_open(app: AppHandle, url: String) {
    vercel(app, move |vercel| vercel.open(&url)).await;
}

/// Windows is back on the network: the next question is asked at once.
#[tauri::command]
#[specta::specta]
pub async fn vercel_back_online(app: AppHandle) {
    vercel(app, Vercel::back_online).await;
}

/// The projects the token can see; at most every 10 minutes.
#[tauri::command]
#[specta::specta]
pub async fn vercel_projects(app: AppHandle) -> DeploySitesReading {
    vercel(app, |vercel| DeploySitesReading::of(vercel.projects(), all))
        .await
        .unwrap_or(DeploySitesReading::none())
}

/// A project's latest deploys; at most every 2 minutes, or every 30
/// seconds while one is going.
#[tauri::command]
#[specta::specta]
pub async fn vercel_deploys(
    app: AppHandle,
    project: String,
    team: Option<String>,
) -> SiteDeploysReading {
    vercel(app, move |vercel| {
        SiteDeploysReading::of(vercel.deploys(&project, team.as_deref()), all)
    })
    .await
    .unwrap_or(SiteDeploysReading::none())
}

/// Where the Netlify sign-in stands. Nothing goes online.
#[tauri::command]
#[specta::specta]
pub async fn netlify_account(app: AppHandle) -> KeyAccount {
    netlify(app, Netlify::account)
        .await
        .map_or(KeyAccount::Out { failure: None }, Into::into)
}

/// Signs in: opens Netlify's page in the browser, where the user says yes.
/// `NetlifyAccountChanged` follows each step.
#[tauri::command]
#[specta::specta]
pub async fn netlify_connect(app: AppHandle) {
    netlify(app, Netlify::connect).await;
}

/// Stops a sign-in, or signs out: the token is deleted from this PC.
#[tauri::command]
#[specta::specta]
pub async fn netlify_disconnect(app: AppHandle) {
    netlify(app, Netlify::disconnect).await;
}

/// Opens the page to say yes on again.
#[tauri::command]
#[specta::specta]
pub async fn netlify_open_sign_in(app: AppHandle) {
    netlify(app, Netlify::open_sign_in).await;
}

/// Opens a deploy's page or its logs in the browser.
#[tauri::command]
#[specta::specta]
pub async fn netlify_open(app: AppHandle, url: String) {
    netlify(app, move |netlify| netlify.open(&url)).await;
}

/// Windows is back on the network: the next question is asked at once.
#[tauri::command]
#[specta::specta]
pub async fn netlify_back_online(app: AppHandle) {
    netlify(app, Netlify::back_online).await;
}

/// The user's sites; at most every 10 minutes.
#[tauri::command]
#[specta::specta]
pub async fn netlify_sites(app: AppHandle) -> DeploySitesReading {
    netlify(app, |netlify| DeploySitesReading::of(netlify.sites(), all))
        .await
        .unwrap_or(DeploySitesReading::none())
}

/// A site's latest deploys; at most every 2 minutes, or every 30 seconds
/// while one is going.
#[tauri::command]
#[specta::specta]
pub async fn netlify_deploys(app: AppHandle, site: String) -> SiteDeploysReading {
    netlify(app, move |netlify| {
        SiteDeploysReading::of(netlify.deploys(&site), all)
    })
    .await
    .unwrap_or(SiteDeploysReading::none())
}

#[cfg(windows)]
mod dock {
    use std::sync::OnceLock;

    use kaleo_core::online::netlify::Netlify;
    use kaleo_core::online::vercel::Vercel;
    use kaleo_core::online::windows::{CredentialManager, WindowsNet};
    use kaleo_core::online::{Host, Parts};
    use kaleo_core::widgets::WidgetKind;
    use tauri::AppHandle;
    use tauri_specta::Event;

    use super::super::parts;
    use super::{NetlifyAccountChanged, VercelAccountChanged};

    /// The app's public ID at Netlify, set when it is built. Not a secret:
    /// signing in with a ticket needs none. Without it, Connect says so.
    const CLIENT: Option<&str> = option_env!("KALEO_NETLIFY_CLIENT_ID");

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static VERCEL: OnceLock<Vercel> = OnceLock::new();
    static NETLIFY: OnceLock<Netlify> = OnceLock::new();

    const fn from(host: &'static dyn Host) -> Parts {
        Parts {
            net: &WindowsNet,
            vault: &CredentialManager,
            clock: &parts::Now,
            host,
            user_agent: parts::USER_AGENT,
        }
    }

    pub fn vercel(app: AppHandle) -> &'static Vercel {
        let _ = APP.set(app);
        VERCEL.get_or_init(|| Vercel::new(from(&VercelDock)))
    }

    pub fn netlify(app: AppHandle) -> &'static Netlify {
        let _ = APP.set(app);
        // CI passes an empty value when the owner hasn't set it.
        NETLIFY.get_or_init(|| Netlify::new(from(&NetlifyDock), CLIENT.filter(|id| !id.is_empty())))
    }

    struct VercelDock;

    impl Host for VercelDock {
        fn open(&self, url: &str) {
            parts::open(url);
        }

        fn account_changed(&self) {
            if let (Some(app), Some(vercel)) = (APP.get(), VERCEL.get()) {
                let _ = VercelAccountChanged(vercel.account().into()).emit(app);
            }
        }

        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            parts::spawn(work);
        }
    }

    struct NetlifyDock;

    impl Host for NetlifyDock {
        fn open(&self, url: &str) {
            parts::open(url);
        }

        fn account_changed(&self) {
            if let (Some(app), Some(netlify)) = (APP.get(), NETLIFY.get()) {
                let _ = NetlifyAccountChanged(netlify.account().into()).emit(app);
            }
        }

        fn wanted(&self) -> bool {
            APP.get()
                .is_none_or(|app| parts::any_out(app, &[WidgetKind::NetlifyDeploys]))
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
    use kaleo_core::online::answer::{Answer, Request};
    use kaleo_core::online::{Host, Net, Parts, Vault};
    use serde_json::json;

    use super::*;

    struct Bench;

    impl Net for Bench {
        fn send(&self, request: &Request) -> Option<Answer> {
            let body = [
                (
                    "/v10/projects",
                    r#"{"projects":[{"id":"prj_site","name":"fieldnote-site","accountId":"team_fieldnote","updatedAt":3},{"id":"prj_docs","name":"fieldnote-docs","accountId":"team_fieldnote","updatedAt":2}]}"#,
                ),
                (
                    "/v7/deployments",
                    include_str!(
                        "../../../crates/core/src/online/fixtures/vercel-deployments.json"
                    ),
                ),
                (
                    "/deploys?",
                    include_str!("../../../crates/core/src/online/fixtures/netlify-deploys.json"),
                ),
                (
                    "/sites?",
                    r#"[{"id":"9d1c2f34-docs","name":"fieldnote-docs"},{"id":"9d1c2f34-help","name":"fieldnote-help"}]"#,
                ),
            ]
            .into_iter()
            .find_map(|(path, body)| request.url.contains(path).then_some(body))?;
            Some(Answer {
                status: 200,
                headers: Vec::new(),
                body: body.to_owned(),
            })
        }
    }

    impl Vault for Bench {
        fn read(&self, _: &str) -> Option<String> {
            Some("tok".to_owned())
        }
        fn write(&self, _: &str, _: &str) -> bool {
            true
        }
        fn remove(&self, _: &str) {}
    }

    impl Clock for Bench {
        /// 21 December 2026, 21:39 UTC.
        fn now_ms(&self) -> i64 {
            1_797_889_140_000
        }
        fn sleep_ms(&self, _: i64) {}
    }

    impl Host for Bench {
        fn open(&self, _: &str) {}
        fn account_changed(&self) {}
        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            work();
        }
    }

    /// The recorded answers as the commands send them, kept where the
    /// widgets' tests draw them. `KALEO_WRITE=1 cargo test` writes them.
    #[test]
    fn the_widgets_fixture_is_what_the_commands_send() -> std::io::Result<()> {
        let parts = Parts {
            net: &Bench,
            vault: &Bench,
            clock: &Bench,
            host: &Bench,
            user_agent: "KaleoDock/test",
        };
        let vercel = Vercel::new(parts);
        let netlify = Netlify::new(parts, Some("app"));
        let fresh = json!({
            "vercel": {
                "sites": DeploySitesReading::of(vercel.projects(), all),
                "deploys": SiteDeploysReading::of(vercel.deploys("prj_site", None), all),
            },
            "netlify": {
                "sites": DeploySitesReading::of(netlify.sites(), all),
                "deploys": SiteDeploysReading::of(netlify.deploys("9d1c2f34-docs"), all),
            },
        });
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/widgets/online/fixtures/deploys.json");
        if std::env::var_os("KALEO_WRITE").is_some() {
            return std::fs::write(path, format!("{fresh}\n"));
        }
        let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        assert!(
            kept == fresh,
            "deploys.json is out of date: KALEO_WRITE=1 cargo test -p kaleo-dock online"
        );
        Ok(())
    }

    #[test]
    fn a_build_without_netlifys_app_id_says_so() {
        assert_eq!(
            KeyAccount::from(Standing::NotSetUp),
            KeyAccount::Out {
                failure: Some(KeyFailure::NotSetUp)
            }
        );
    }
}
