//! Build status: runs the user's own build or test command, when they
//! press Run. Nothing goes online. What is kept is
//! `kaleo_core::online::builds`.

use kaleo_core::online::builds::{Failure, Found, Run, State, Step, View};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event;

use super::ms;

/// A project as the widget shows it.
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BuildView {
    /// Whether its folder is there.
    pub found: bool,
    /// The run that is going on; `took_ms` and `passed` mean nothing yet.
    pub running: Option<BuildRun>,
    pub last: Option<BuildRun>,
    /// Whether the last 10 passed, oldest first.
    pub recent: Vec<bool>,
    pub failure: Option<BuildFailure>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BuildRun {
    pub number: u32,
    pub branch: Option<String>,
    /// ms since 1970.
    pub started: f64,
    pub took_ms: u32,
    pub passed: bool,
    pub steps: Vec<BuildStep>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BuildStep {
    pub command: String,
    pub took_ms: Option<u32>,
    pub state: BuildState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BuildState {
    Waiting,
    Running,
    Passed,
    Failed,
}

/// The last run that failed.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BuildFailure {
    pub number: u32,
    /// ms since 1970.
    pub at: f64,
}

/// What the user typed, as it can be used.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum BuildFound {
    Project { folder: String, command: String },
    NoFolder,
    NoCommand,
}

/// A run began, went on or ended: read the project again.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct BuildChanged;

impl From<View> for BuildView {
    fn from(view: View) -> Self {
        Self {
            found: view.found,
            running: view.running.map(Into::into),
            last: view.last.map(Into::into),
            recent: view.recent,
            failure: view
                .failure
                .map(|Failure { number, at }| BuildFailure { number, at: ms(at) }),
        }
    }
}

impl From<Run> for BuildRun {
    fn from(run: Run) -> Self {
        Self {
            number: run.number,
            branch: run.branch,
            started: ms(run.started),
            took_ms: run.took_ms,
            passed: run.passed,
            steps: run.steps.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<Step> for BuildStep {
    fn from(step: Step) -> Self {
        Self {
            command: step.command,
            took_ms: step.took_ms,
            state: match step.state {
                State::Waiting => BuildState::Waiting,
                State::Running => BuildState::Running,
                State::Passed => BuildState::Passed,
                State::Failed => BuildState::Failed,
            },
        }
    }
}

impl From<Found> for BuildFound {
    fn from(found: Found) -> Self {
        match found {
            Found::Project { folder, command } => Self::Project { folder, command },
            Found::NoFolder => Self::NoFolder,
            Found::NoCommand => Self::NoCommand,
        }
    }
}

/// Looks at the folder and the command the user typed; runs nothing.
#[tauri::command]
#[specta::specta]
pub async fn build_find(folder: String, command: String) -> BuildFound {
    tauri::async_runtime::spawn_blocking(move || {
        kaleo_core::online::builds::find(&folder, &command).into()
    })
    .await
    .unwrap_or(BuildFound::NoFolder)
}

/// How the project's runs went, and the one that is going on.
#[tauri::command]
#[specta::specta]
pub async fn build_view(app: AppHandle, folder: String, command: String) -> BuildView {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || pc::builds(app).view(&folder, &command).into())
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        drop((app, folder, command));
        std::future::ready(BuildView::default()).await
    }
}

/// Runs the project's command, unless it is running. `BuildChanged`
/// follows each step.
#[tauri::command]
#[specta::specta]
pub fn build_run(app: AppHandle, folder: String, command: String) {
    #[cfg(windows)]
    super::parts::spawn(Box::new(move || pc::builds(app).run(&folder, &command)));
    #[cfg(not(windows))]
    drop((app, folder, command));
}

/// Stops the project's run and everything it started.
#[tauri::command]
#[specta::specta]
pub async fn build_stop(app: AppHandle, folder: String, command: String) {
    #[cfg(windows)]
    {
        let _ = tauri::async_runtime::spawn_blocking(move || {
            pc::builds(app).stop(&folder, &command);
        })
        .await;
    }
    #[cfg(not(windows))]
    {
        drop((app, folder, command));
        std::future::ready(()).await;
    }
}

#[cfg(windows)]
mod pc {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    use kaleo_core::online::builds::Builds;
    use kaleo_core::online::command::CommandPrompt;
    use tauri::AppHandle;
    use tauri_specta::Event;

    use super::super::parts;
    use super::BuildChanged;

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static PROMPT: CommandPrompt = CommandPrompt::new();
    static BUILDS: Builds = Builds::new(&PROMPT, &parts::Now, file, changed);

    pub fn builds(app: AppHandle) -> &'static Builds {
        let _ = APP.set(app);
        &BUILDS
    }

    fn file() -> PathBuf {
        taskbar_guard::paths::data_dir().join("builds.json")
    }

    fn changed() {
        if let Some(app) = APP.get() {
            let _ = BuildChanged.emit(app);
        }
    }
}
