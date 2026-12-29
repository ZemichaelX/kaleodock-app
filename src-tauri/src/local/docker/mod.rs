//! The containers of the Docker engine on this PC, for Docker containers.
//!
//! Read from the engine's own named pipe, as Docker's programs do, and only
//! while a widget asks. Only read: nothing here starts, stops or changes a
//! container, and no program is run. What it says is never logged: the
//! names are the user's own work.

mod answer;
#[cfg(windows)]
mod pipe;

use std::collections::HashMap;

use kaleo_core::outside;
use serde::Deserialize;

/// A container, running or not.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Container {
    pub id: String,
    pub name: String,
    pub image: String,
    /// Docker Compose's project and what it calls this one in it.
    pub project: Option<String>,
    pub service: Option<String>,
    pub running: bool,
    /// The ports of this PC that lead to it, the smallest first.
    pub ports: Vec<u16>,
    /// Of all the PC's processors, 0 to 100; none until it was read twice.
    pub cpu: Option<f64>,
    /// In bytes, without the files it could drop, as Docker counts it.
    pub memory: Option<u64>,
}

/// One of `/containers/json`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Listed {
    id: String,
    #[serde(default)]
    names: Vec<String>,
    #[serde(default)]
    image: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    ports: Option<Vec<Port>>,
    #[serde(default)]
    labels: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Port {
    public_port: Option<u16>,
}

/// `/containers/{id}/stats`, as much of it as is needed.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Stats {
    #[serde(rename = "cpu_stats")]
    cpu: Cpu,
    #[serde(rename = "memory_stats")]
    memory: Memory,
    /// Windows containers: the processors there are.
    num_procs: u32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Cpu {
    cpu_usage: Usage,
    /// All processors' time; not for Windows containers.
    system_cpu_usage: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Usage {
    total_usage: u64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Memory {
    usage: Option<u64>,
    stats: HashMap<String, serde_json::Value>,
    privateworkingset: Option<u64>,
}

/// The processor time a container had used, and of how much there was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spent {
    used: u64,
    of: u64,
}

/// The list; none if it isn't one.
fn list(body: &[u8]) -> Option<Vec<Container>> {
    let listed: Vec<Listed> = serde_json::from_slice(body).ok()?;
    let mut all: Vec<Container> = listed.into_iter().map(container).collect();
    // Docker's own order is by age, and a restart would move one.
    all.sort_by(|a, b| (!a.running, &a.name).cmp(&(!b.running, &b.name)));
    Some(all)
}

fn container(one: Listed) -> Container {
    let mut labels = one.labels.unwrap_or_default();
    let mut ports: Vec<u16> = one
        .ports
        .into_iter()
        .flatten()
        .filter_map(|port| port.public_port)
        .collect();
    // Each is there twice, for IPv4 and IPv6.
    ports.sort_unstable();
    ports.dedup();
    let name = one.names.first().map_or("", String::as_str);
    Container {
        name: outside::words(name.trim_start_matches('/').to_owned()),
        id: one.id,
        image: outside::words(one.image),
        project: labels
            .remove("com.docker.compose.project")
            .map(outside::words),
        service: labels
            .remove("com.docker.compose.service")
            .map(outside::words),
        // A paused one is there but does nothing.
        running: one.state == "running",
        ports,
        cpu: None,
        memory: None,
    }
}

/// `now`: milliseconds that only go up, for Windows containers, which don't
/// say how much time there was.
fn stats(body: &[u8], now: u64) -> Option<(Spent, Option<u64>)> {
    let stats: Stats = serde_json::from_slice(body).ok()?;
    let used = stats.cpu.cpu_usage.total_usage;
    let spent = match stats.cpu.system_cpu_usage {
        Some(of) => Spent { used, of },
        // In 100 ns there.
        None => Spent {
            used,
            of: now
                .saturating_mul(10_000)
                .saturating_mul(u64::from(stats.num_procs.max(1))),
        },
    };
    let memory = &stats.memory;
    let files = ["inactive_file", "total_inactive_file"]
        .into_iter()
        .find_map(|name| memory.stats.get(name)?.as_u64())
        .unwrap_or(0);
    let held = memory
        .privateworkingset
        .or_else(|| memory.usage.map(|usage| usage.saturating_sub(files)));
    Some((spent, held))
}

/// The share of all processors between two readings, 0 to 100.
fn share(before: Spent, now: Spent) -> Option<f64> {
    let used = now.used.checked_sub(before.used)?;
    let of = now.of.checked_sub(before.of).filter(|of| *of > 0)?;
    #[allow(clippy::cast_precision_loss)] // Nanoseconds between two looks.
    let share = used as f64 / of as f64 * 100.0;
    Some(share.clamp(0.0, 100.0))
}

#[cfg(windows)]
pub use reader::read;

#[cfg(windows)]
mod reader {
    use std::collections::HashMap;
    use std::sync::LazyLock;
    use std::time::{Duration, Instant};

    use tokio::sync::Mutex;

    use super::pipe::Pipe;
    use super::{Container, Spent, list, share, stats};

    /// However many widgets ask, the engine is asked this often.
    const EVERY: Duration = Duration::from_millis(3_500);
    /// Sooner after the first look, for the first processor figures.
    const SOON: Duration = Duration::from_millis(1_200);
    /// More running ones show no figures: each is a question of its own.
    const FIGURES: usize = 30;

    #[derive(Default)]
    struct Last {
        at: Option<Instant>,
        spent: HashMap<String, Spent>,
        said: Option<Vec<Container>>,
        /// No figures yet for some that run.
        fresh: bool,
    }

    static LAST: LazyLock<Mutex<Last>> = LazyLock::new(Mutex::default);
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);

    /// The containers; none if no engine answers. Waits a few seconds at
    /// most.
    pub async fn read() -> Option<Vec<Container>> {
        let mut last = LAST.lock().await;
        let wait = if last.fresh { SOON } else { EVERY };
        if last.at.is_some_and(|at| at.elapsed() < wait) {
            return last.said.clone();
        }
        let before = std::mem::take(&mut last.spent);
        last.said = look(&before, &mut last.spent).await;
        last.fresh = last
            .said
            .iter()
            .flatten()
            .take(FIGURES)
            .any(|one| one.running && one.cpu.is_none() && !before.contains_key(&one.id));
        last.at = Some(Instant::now());
        last.said.clone()
    }

    async fn look(
        before: &HashMap<String, Spent>,
        spent: &mut HashMap<String, Spent>,
    ) -> Option<Vec<Container>> {
        let pipe = Pipe::find().await?;
        let mut all = list(&pipe.get("/containers/json?all=1").await?)?;
        let asked: Vec<_> = all
            .iter()
            .take_while(|one| one.running)
            .take(FIGURES)
            .map(|one| {
                // `one-shot`: the engine answers at once instead of
                // measuring for a second itself.
                let path = format!("/containers/{}/stats?stream=false&one-shot=true", one.id);
                tauri::async_runtime::spawn(async move { pipe.get(&path).await })
            })
            .collect();
        for (one, answer) in all.iter_mut().zip(asked) {
            // One that stopped meanwhile has none.
            let Some(body) = answer.await.ok().flatten() else {
                continue;
            };
            let now = u64::try_from(START.elapsed().as_millis()).unwrap_or(0);
            if let Some((now, memory)) = stats(&body, now) {
                one.cpu = before.get(&one.id).and_then(|then| share(*then, now));
                one.memory = memory;
                spent.insert(one.id.clone(), now);
            }
        }
        Some(all)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;

    const LIST: &str = r#"[
      {"Id":"b1","Names":["/fieldnote-web-1"],"Image":"node:22-alpine","State":"running",
       "Ports":[{"IP":"0.0.0.0","PrivatePort":3000,"PublicPort":3000,"Type":"tcp"},
                {"IP":"::","PrivatePort":3000,"PublicPort":3000,"Type":"tcp"},
                {"PrivatePort":9229,"Type":"tcp"},
                {"IP":"0.0.0.0","PrivatePort":80,"PublicPort":80,"Type":"tcp"}],
       "Labels":{"com.docker.compose.project":"fieldnote","com.docker.compose.service":"web"}},
      {"Id":"a1","Names":["/adminer"],"Image":"adminer","State":"exited","Ports":[],"Labels":{}},
      {"Id":"c1","Names":["/cache"],"Image":"redis:7","State":"running","Ports":null,"Labels":null},
      {"Id":"d1","Names":[],"State":"paused"}
    ]"#;

    #[test]
    fn no_word_of_a_container_is_too_long_to_show() {
        let long = "a".repeat(10_000);
        let body = LIST
            .replace("fieldnote-web-1", &long)
            .replace("node:22-alpine", &long)
            .replace("\"fieldnote\"", &format!("\"{long}\""));
        let all = list(body.as_bytes()).unwrap();
        let web = all.iter().find(|one| one.id == "b1").unwrap();
        for shown in [&web.name, &web.image, web.project.as_ref().unwrap()] {
            assert_eq!(shown.chars().count(), outside::MOST + 1);
        }
    }

    #[test]
    fn the_running_ones_come_first() {
        let all = list(LIST.as_bytes()).unwrap();
        let names: Vec<_> = all
            .iter()
            .map(|one| (one.name.as_str(), one.running))
            .collect();
        assert_eq!(
            names,
            [
                ("cache", true),
                ("fieldnote-web-1", true),
                ("", false),
                ("adminer", false)
            ]
        );
        let web = all.get(1).unwrap();
        assert_eq!(web.ports, [80, 3000]);
        assert_eq!(web.project.as_deref(), Some("fieldnote"));
        assert_eq!(web.service.as_deref(), Some("web"));
        assert!(list(b"{\"message\":\"no\"}").is_none());
        assert_eq!(list(b"[]"), Some(Vec::new()));
    }

    #[test]
    fn the_share_is_of_all_processors_between_two_looks() {
        let body = |used: u64, system: u64| {
            format!(
                r#"{{"cpu_stats":{{"cpu_usage":{{"total_usage":{used}}},"system_cpu_usage":{system},"online_cpus":8}},
                "memory_stats":{{"usage":200000000,"stats":{{"inactive_file":7000000,"anon":1}},"limit":9}}}}"#
            )
        };
        let (first, memory) = stats(body(1_000, 50_000).as_bytes(), 0).unwrap();
        assert_eq!(memory, Some(193_000_000));
        let (second, _) = stats(body(3_000, 60_000).as_bytes(), 0).unwrap();
        assert_eq!(share(first, second), Some(20.0));
        // It was started again: its time began at nothing.
        assert_eq!(share(second, first), None);
        assert_eq!(share(first, first), None);
    }

    #[test]
    fn windows_containers_count_by_the_clock() {
        let body = |used: u64| {
            format!(
                r#"{{"cpu_stats":{{"cpu_usage":{{"total_usage":{used}}}}},"num_procs":4,
                "memory_stats":{{"privateworkingset":50}}}}"#
            )
        };
        // Four processors for one second; the container had one of them.
        let (first, _) = stats(body(0).as_bytes(), 1_000).unwrap();
        let (second, memory) = stats(body(10_000_000).as_bytes(), 2_000).unwrap();
        assert_eq!(share(first, second), Some(25.0));
        assert_eq!(memory, Some(50));
    }

    #[test]
    fn a_stopped_one_answers_with_nothing_in_it() {
        let (spent, memory) = stats(b"{\"cpu_stats\":{},\"memory_stats\":{}}", 0).unwrap();
        assert_eq!((spent.used, memory), (0, None));
        assert!(stats(b"nonsense", 0).is_none());
    }
}
