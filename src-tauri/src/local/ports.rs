//! Which programs on this PC wait for connections, and on which port, for
//! Port monitor and Dev servers.
//!
//! It is read when a widget asks and not kept. What a program was started
//! with is only looked at to tell "next dev" from other uses of Node, here
//! in memory. No port, address or program's name is logged, and nothing is
//! sent over a port.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Something a browser could show.
    Web,
    Database,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub number: u16,
    pub pid: u32,
    /// "node", "postgres".
    pub program: String,
    /// What it runs, when that says more: "next dev".
    pub runs: Option<String>,
    /// The folder of the project it belongs to.
    pub project: Option<String>,
    /// When the program was started, ms since 1970.
    pub since: Option<i64>,
    pub kind: Kind,
    /// Something a developer would have started.
    pub dev: bool,
    /// One of Windows' own.
    pub windows: bool,
    /// It can't be stopped from here: Windows' own, another user's, or all of
    /// Docker or WSL.
    pub locked: bool,
}

/// What is worked out from a program's file and what it was started with.
#[derive(Debug, Clone, PartialEq, Eq)]
struct About {
    program: String,
    runs: Option<String>,
    project: Option<String>,
    kind: Kind,
    dev: bool,
    windows: bool,
    /// It answers for what runs inside Docker or WSL.
    inside: bool,
}

const RUNTIMES: [&str; 12] = [
    "node", "bun", "deno", "python", "pythonw", "python3", "py", "ruby", "php", "java", "javaw",
    "dotnet",
];
const DATABASES: [&str; 11] = [
    "postgres",
    "mysqld",
    "mariadbd",
    "mongod",
    "redis-server",
    "memurai",
    "valkey-server",
    "sqlservr",
    "clickhouse",
    "elasticsearch",
    "influxd",
];
const SERVERS: [&str; 12] = [
    "nginx", "httpd", "caddy", "hugo", "esbuild", "uvicorn", "gunicorn", "flask", "php-cgi",
    "traefik", "ollama", "supabase",
];
/// Ports where databases are, for the ones inside Docker and WSL.
const DATABASE_PORTS: [u16; 10] = [1433, 3306, 5432, 5672, 6379, 6380, 9042, 9200, 11211, 27017];
/// Windows' own programs, for the ones it doesn't let us look at.
const WINDOWS: [&str; 10] = [
    "system", "svchost", "lsass", "wininit", "services", "spoolsv", "winlogon", "registry", "smss",
    "csrss",
];

/// Cuts a command line up at its spaces, but not inside quotes.
fn words(line: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut quoted = false;
    for letter in line.chars() {
        match letter {
            '"' => quoted = !quoted,
            ' ' | '\t' if !quoted => words.push(String::new()),
            _ => {
                if let Some(word) = words.last_mut() {
                    word.push(letter);
                }
            }
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

/// The folder that holds a well known one: `shop` in `.../shop/node_modules/...`.
fn holder(path: &str) -> Option<String> {
    let small = path.to_lowercase();
    let at = [
        "/node_modules/",
        "/target/",
        "/bin/debug/",
        "/bin/release/",
        "/.venv/",
        "/venv/",
    ]
    .iter()
    .filter_map(|inside| small.find(inside))
    .min()?;
    // Small letters can take another number of bytes than capital ones.
    let name = path.get(..at)?.rsplit('/').next()?;
    // Tools installed for the whole PC belong to no project.
    (!name.is_empty() && !name.ends_with(':') && !small.contains("/appdata/"))
        .then(|| name.to_owned())
}

/// What a runtime was told to run.
fn runs(program: &str, words: &[String]) -> (Option<String>, Option<String>) {
    let mut left = words.iter().skip(1);
    let script = loop {
        let Some(word) = left.next() else {
            return (None, None);
        };
        match word.as_str() {
            "-m" | "-jar" => break left.next(),
            _ if word.starts_with('-') => {}
            // `bun run dev`, `dotnet run`, `deno task dev`.
            "run" | "task" | "exec" | "watch" | "x" => {}
            _ => break Some(word),
        }
    };
    let Some(script) = script.map(|script| script.replace('\\', "/")) else {
        return (None, None);
    };
    let project = holder(&script);
    let small = script.to_lowercase();
    if let Some(at) = small
        .rfind("/node_modules/")
        .and_then(|at| script.get(at + 14..))
    {
        let mut parts = at.trim_start_matches(".bin/").split('/');
        let mut name = parts.next().unwrap_or_default().to_owned();
        if name.starts_with('@') {
            name = format!("{name}/{}", parts.next().unwrap_or_default());
        }
        // One plain word after it says what it does: "dev", "start".
        let does = left.next().filter(|word| {
            word.len() <= 8 && word.chars().all(|letter| letter.is_ascii_lowercase())
        });
        return (
            Some(does.map_or_else(|| name.clone(), |does| format!("{name} {does}"))),
            project,
        );
    }
    let name = script.rsplit('/').next().unwrap_or(&script).to_owned();
    let folder = script
        .contains('/')
        .then(|| script.rsplit('/').nth(1))
        .flatten();
    let folder =
        folder.filter(|folder| !matches!(*folder, "" | "." | "..") && !folder.ends_with(':'));
    let project = project.or_else(|| folder.map(str::to_owned));
    (Some(name).filter(|name| name != program), project)
}

/// `file` is the program's path, if Windows gives it; `name` its file name.
fn about(port: u16, name: &str, file: Option<&Path>, line: Option<&str>) -> About {
    let program = name
        .strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name)
        .to_owned();
    let small = program.to_lowercase();
    let path = file.map(|file| file.to_string_lossy().replace('\\', "/"));
    let folder = path.as_deref().unwrap_or_default().to_lowercase();
    let windows = match &path {
        Some(_) => folder.contains(":/windows/"),
        None => WINDOWS.contains(&small.as_str()),
    };
    let installed = folder.contains(":/program files") || folder.contains("/windowsapps/");
    let known = |list: &[&str]| list.contains(&small.as_str());
    // Docker and WSL answer for what runs inside them.
    let inside = match small.as_str() {
        "com.docker.backend" | "docker-proxy" | "com.docker.proxy" => Some("Docker"),
        "wslrelay" | "wslhost" => Some("WSL"),
        _ => None,
    };
    let kind = if known(&DATABASES) || inside.is_some() && DATABASE_PORTS.contains(&port) {
        Kind::Database
    } else if windows || inside.is_none() && installed && !known(&RUNTIMES) && !known(&SERVERS) {
        Kind::Other
    } else {
        Kind::Web
    };
    if let Some(inside) = inside {
        return About {
            program: inside.to_owned(),
            runs: None,
            project: None,
            kind,
            dev: true,
            windows: false,
            inside: true,
        };
    }
    let line = line.map(words).unwrap_or_default();
    let (runs, project) = if known(&RUNTIMES) {
        runs(&program, &line)
    } else {
        (None, None)
    };
    let project = project.or_else(|| path.as_deref().and_then(holder));
    let dev = if known(&DATABASES) || known(&SERVERS) {
        true
    } else if known(&RUNTIMES) {
        // Some apps bring a Node of their own, in their own folder.
        !installed
            || folder.contains("/nodejs/")
            || folder.contains("/dotnet/")
            || folder.contains("/python")
            || folder.contains("/java")
    } else {
        // A program that isn't installed anywhere is one being made.
        path.is_some()
            && !windows
            && !installed
            && (!folder.contains("/appdata/") || folder.contains("/go-build"))
    };
    About {
        program,
        runs,
        project,
        kind,
        dev,
        windows,
        inside: false,
    }
}

/// Listening ports with their process's id, out of Windows' table: a count,
/// then rows of `wide` bytes with the port and the id at the given places.
fn rows(table: &[u8], wide: usize, port: usize, pid: usize) -> Vec<(u16, u32)> {
    let word =
        |bytes: &[u8], at: usize| -> Option<[u8; 4]> { bytes.get(at..at + 4)?.try_into().ok() };
    let count = word(table, 0).map_or(0, u32::from_ne_bytes) as usize;
    table
        .get(4..)
        .unwrap_or_default()
        .chunks_exact(wide)
        .take(count)
        .filter_map(|row| {
            // The port is in the network's order, the id in the PC's.
            let [high, low, ..] = word(row, port)?;
            Some((
                u16::from_be_bytes([high, low]),
                u32::from_ne_bytes(word(row, pid)?),
            ))
        })
        .collect()
}

#[cfg(windows)]
pub use here::{open, read, stop};

#[cfg(windows)]
mod here {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::sync::{Mutex, PoisonError};

    use kaleo_core::win::apps::shell;
    use tracing::{info, warn};
    use windows::Wdk::System::Threading::{
        NtQueryInformationProcess, ProcessCommandLineInformation,
    };
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, TCP_TABLE_OWNER_PID_LISTENER,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    };
    use windows::core::PWSTR;

    use super::super::com::Com;
    use super::{About, Kind, Port, about, rows};

    const IPV4: u32 = 2;
    const IPV6: u32 = 23;
    /// How long a program gets to be gone, in ms.
    const GONE: u32 = 2_000;

    struct Process(HANDLE);

    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: opened in `open`, closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    impl Process {
        fn open(pid: u32, rights: PROCESS_ACCESS_RIGHTS) -> Option<Self> {
            // SAFETY: plain call; refused for programs of others.
            unsafe { OpenProcess(rights, false, pid) }.ok().map(Self)
        }

        fn file(&self) -> Option<PathBuf> {
            let mut buffer = [0_u16; 1024];
            let mut length = 1024;
            // SAFETY: a live handle, and a buffer with its true length.
            unsafe {
                QueryFullProcessImageNameW(
                    self.0,
                    PROCESS_NAME_WIN32,
                    PWSTR(buffer.as_mut_ptr()),
                    &raw mut length,
                )
            }
            .ok()?;
            Some(PathBuf::from(String::from_utf16_lossy(
                buffer.get(..length as usize)?,
            )))
        }

        /// When it was started, ms since 1970.
        fn since(&self) -> Option<i64> {
            let mut times = [FILETIME::default(); 4];
            let [made, ended, kernel, user] = &mut times;
            // SAFETY: a live handle and four places to fill.
            unsafe { GetProcessTimes(self.0, made, ended, kernel, user) }.ok()?;
            let ticks = i64::from(made.dwHighDateTime) << 32 | i64::from(made.dwLowDateTime);
            Some(ticks / 10_000 - 11_644_473_600_000)
        }

        /// What it was started with.
        fn line(&self) -> Option<String> {
            // At most 64 kB of letters behind a head of 16 bytes: the length
            // in bytes, and where the letters are, which is right behind.
            let mut buffer = vec![0_u64; 8 + 0x1_0000 / 8];
            let size = u32::try_from(buffer.len() * 8).ok()?;
            let mut used = 0;
            // SAFETY: a live handle, and a buffer with its true size.
            let status = unsafe {
                NtQueryInformationProcess(
                    self.0,
                    ProcessCommandLineInformation,
                    buffer.as_mut_ptr().cast::<c_void>(),
                    size,
                    &raw mut used,
                )
            };
            status.ok().ok()?;
            let letters: Vec<u16> = buffer
                .iter()
                .flat_map(|word| word.to_ne_bytes())
                .collect::<Vec<u8>>()
                .chunks_exact(2)
                .filter_map(|pair| pair.try_into().ok().map(u16::from_ne_bytes))
                .collect();
            let long = usize::from(*letters.first()?) / 2;
            Some(String::from_utf16_lossy(letters.get(8..8 + long)?))
        }
    }

    fn table(family: u32) -> Vec<u8> {
        let mut size = 0;
        // Between asking the size and the table there may be one more.
        for _ in 0..3 {
            let mut table = vec![0_u32; (size as usize).div_ceil(4) + 64];
            size = u32::try_from(table.len() * 4).unwrap_or(0);
            // SAFETY: a buffer with its true size.
            let failed = unsafe {
                GetExtendedTcpTable(
                    Some(table.as_mut_ptr().cast::<c_void>()),
                    &raw mut size,
                    false,
                    family,
                    TCP_TABLE_OWNER_PID_LISTENER,
                    0,
                )
            };
            if failed == 0 {
                return table.iter().flat_map(|word| word.to_ne_bytes()).collect();
            }
        }
        Vec::new()
    }

    /// Every listening port once for each program on it, the lowest first.
    fn listening() -> Vec<(u16, u32)> {
        let mut all = rows(&table(IPV4), 24, 8, 20);
        all.extend(rows(&table(IPV6), 56, 20, 52));
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Every program's file name, also of those Windows keeps closed.
    fn names() -> HashMap<u32, String> {
        let mut names = HashMap::new();
        // SAFETY: plain call.
        let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
            return names;
        };
        let snapshot = Process(snapshot);
        let mut entry = PROCESSENTRY32W {
            dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(0),
            ..Default::default()
        };
        // SAFETY: a live snapshot, and an entry that says its size.
        let mut more = unsafe { Process32FirstW(snapshot.0, &raw mut entry) }.is_ok();
        while more {
            let name: Vec<u16> = entry
                .szExeFile
                .iter()
                .copied()
                .take_while(|&unit| unit != 0)
                .collect();
            names.insert(entry.th32ProcessID, String::from_utf16_lossy(&name));
            // SAFETY: as above.
            more = unsafe { Process32NextW(snapshot.0, &raw mut entry) }.is_ok();
        }
        names
    }

    /// What was found out about a program, while it goes on listening.
    #[derive(Clone)]
    struct Known {
        since: Option<i64>,
        about: About,
        locked: bool,
    }

    static KNOWN: Mutex<Option<HashMap<(u16, u32), Known>>> = Mutex::new(None);

    pub fn read() -> Vec<Port> {
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let before = known.take().unwrap_or_default();
        let mut now = HashMap::new();
        let mut closed: Option<HashMap<u32, String>> = None;
        let ours = std::process::id();
        let mut ports = Vec::new();
        for (port, pid) in listening() {
            let process = Process::open(pid, PROCESS_QUERY_LIMITED_INFORMATION);
            let since = process.as_ref().and_then(Process::since);
            // Windows gives a closed program's id to a new one.
            let one = before
                .get(&(port, pid))
                .filter(|known| known.since == since)
                .cloned()
                .unwrap_or_else(|| {
                    let file = process.as_ref().and_then(Process::file);
                    let name = file
                        .as_ref()
                        .and_then(|file| Some(file.file_name()?.to_string_lossy().into_owned()))
                        .unwrap_or_else(|| {
                            let names = closed.get_or_insert_with(names);
                            names
                                .get(&pid)
                                .cloned()
                                .unwrap_or_else(|| "System".to_owned())
                        });
                    let line = process.as_ref().and_then(Process::line);
                    let about = about(port, &name, file.as_deref(), line.as_deref());
                    let locked = about.windows
                        || about.inside
                        || pid == ours
                        || Process::open(pid, PROCESS_TERMINATE).is_none();
                    Known {
                        since,
                        about,
                        locked,
                    }
                });
            now.insert((port, pid), one.clone());
            ports.push(Port {
                number: port,
                pid,
                program: one.about.program,
                runs: one.about.runs,
                project: one.about.project,
                since: one.since,
                kind: one.about.kind,
                dev: one.about.dev,
                windows: one.about.windows,
                locked: one.locked,
            });
        }
        *known = Some(now);
        ports
    }

    /// Ends the program that listens on a port, if it is still the one the
    /// user saw there. Windows' own are never ended, nor is this app.
    pub fn stop(port: u16, pid: u32, since: i64) -> bool {
        let same = read().into_iter().any(|one| {
            (one.number, one.pid, one.since, one.locked) == (port, pid, Some(since), false)
        });
        if !same {
            return false;
        }
        let rights = PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        let Some(process) =
            Process::open(pid, rights).filter(|process| process.since() == Some(since))
        else {
            return false;
        };
        // SAFETY: a live handle, opened for this.
        if let Err(err) = unsafe { TerminateProcess(process.0, 1) } {
            warn!(code = err.code().0, "ports: not stopped");
            return false;
        }
        // SAFETY: as above.
        let gone = unsafe { WaitForSingleObject(process.0, GONE) } == WAIT_OBJECT_0;
        info!(gone, "ports: one stopped");
        gone
    }

    /// Opens a page of this PC in the browser.
    pub fn open(port: u16) {
        if !read()
            .iter()
            .any(|one| one.number == port && one.kind == Kind::Web)
        {
            return;
        }
        let _com = Com::enter();
        if let Err(err) = shell::open(&format!("http://localhost:{port}"), None, false) {
            warn!(code = err.code().0, "ports: page not opened");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(port: u16, file: &str, line: &str) -> About {
        let name = file.rsplit('\\').next().unwrap_or(file);
        about(port, name, Some(Path::new(file)), Some(line))
    }

    fn short(about: &About) -> (&str, Option<&str>, Option<&str>, bool) {
        (
            &about.program,
            about.runs.as_deref(),
            about.project.as_deref(),
            about.dev,
        )
    }

    #[test]
    fn says_what_node_runs() {
        let node = r"C:\Program Files\nodejs\node.exe";
        let next = seen(
            3000,
            node,
            r#""C:\Program Files\nodejs\node.exe" --inspect "C:\code\field site\node_modules\next\dist\bin\next" dev --port 3000"#,
        );
        assert_eq!(
            short(&next),
            ("node", Some("next dev"), Some("field site"), true)
        );
        assert_eq!(next.kind, Kind::Web);
        let vite = seen(
            5173,
            node,
            r"node C:\code\api\node_modules\.bin\..\vite\bin\vite.js --token=secret",
        );
        assert_eq!(vite.project.as_deref(), Some("api"));
        let vite = seen(
            5173,
            node,
            r"node C:/code/api/node_modules/.pnpm/vite@8/node_modules/vite/bin/vite.js SECRET",
        );
        assert_eq!(short(&vite), ("node", Some("vite"), Some("api"), true));
        let story = seen(
            6006,
            node,
            r"node C:\code\api\node_modules\@storybook\cli\bin\index.js dev",
        );
        assert_eq!(story.runs.as_deref(), Some("@storybook/cli dev"));
        let global = seen(
            8080,
            node,
            r"node C:\Users\a\AppData\Roaming\npm\node_modules\http-server\bin\http-server",
        );
        assert_eq!(short(&global), ("node", Some("http-server"), None, true));
        let plain = seen(4000, node, "node server.js --key abc");
        assert_eq!(short(&plain), ("node", Some("server.js"), None, true));
        assert_eq!(short(&seen(4000, node, "node")), ("node", None, None, true));
    }

    #[test]
    fn says_what_others_run() {
        let python = r"C:\code\shop\.venv\Scripts\python.exe";
        assert_eq!(
            short(&seen(8000, python, "python manage.py runserver")),
            ("python", Some("manage.py"), Some("shop"), true)
        );
        assert_eq!(
            seen(8000, python, "python -m http.server 8000")
                .runs
                .as_deref(),
            Some("http.server")
        );
        let own = seen(8080, r"C:\code\api\target\debug\api.exe", "");
        assert_eq!(short(&own), ("api", None, Some("api"), true));
        let go = seen(
            8080,
            r"C:\Users\a\AppData\Local\Temp\go-build1\b001\exe\main.exe",
            "",
        );
        assert_eq!(short(&go), ("main", None, None, true));
        assert_eq!(
            seen(5432, r"C:\Program Files\PostgreSQL\18\bin\postgres.exe", "").kind,
            Kind::Database
        );
        assert_eq!(
            seen(
                6379,
                r"C:\Program Files\Docker\Docker\resources\com.docker.backend.exe",
                ""
            )
            .kind,
            Kind::Database
        );
        assert_eq!(
            short(&seen(3000, r"C:\Program Files\WSL\wslrelay.exe", "")),
            ("WSL", None, None, true)
        );
    }

    #[test]
    fn apps_are_not_dev_servers() {
        let dev = |file: &str| seen(6463, file, "").dev;
        assert!(!dev(r"C:\Users\a\AppData\Local\Discord\app-1\Discord.exe"));
        assert!(!dev(r"C:\Program Files (x86)\Steam\steam.exe"));
        assert!(!dev(r"C:\Program Files\Adobe\Common\node.exe"));
        assert!(!dev(r"C:\Windows\System32\svchost.exe"));
        let closed = about(135, "svchost.exe", None, None);
        assert!(closed.windows && !closed.dev);
    }

    #[test]
    fn reads_windows_table() {
        let mut table = 1_u32.to_ne_bytes().to_vec();
        table.extend([2, 0, 0, 0, 127, 0, 0, 1, 0x0b, 0xb8, 0, 0]);
        table.extend([0; 8]);
        table.extend(18_244_u32.to_ne_bytes());
        // Past the count there may be anything.
        table.extend([9; 48]);
        assert_eq!(rows(&table, 24, 8, 20), [(3000, 18_244)]);
        assert!(rows(&[], 24, 8, 20).is_empty());
    }
}
