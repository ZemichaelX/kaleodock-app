//! Git branch: which branch a folder is on, how far it is from the main
//! one, and which files changed.
//!
//! All of it is read from the repository's own files. Git isn't run, no
//! program a repository asks for is either, nothing is written, and nothing
//! goes online: "2 behind" is as of the last time the user fetched. Paths
//! and names aren't logged.

mod diff;
mod ignore;
mod index;
mod store;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ignore::Rules;
use index::Index;
use store::{BIG, Id, Store};

/// The files are looked through again after this long at the soonest, and
/// never for more than a thirtieth of the time.
const AGAIN: Duration = Duration::from_secs(10);
const REST: u32 = 30;
/// What was found out about a folder is let go this long after it was asked for.
const FORGET: Duration = Duration::from_mins(1);
/// Bigger folders than this only show their branch.
const MANY: usize = 200_000;
const LONG: Duration = Duration::from_secs(20);
/// The files whose lines are counted, and the ones L lists.
const LISTED: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// From the repository's folder, with "/".
    pub path: String,
    /// Lines added and removed; none for a picture or a very big file.
    pub lines: Option<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Last {
    pub title: String,
    pub author: String,
    /// The name and address set up in git here are the author's.
    pub mine: bool,
    /// Seconds since 1970.
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    /// The folder's name.
    pub name: String,
    /// The branch, or the start of the commit's id without one.
    pub branch: String,
    pub loose: bool,
    /// What it is compared with: "main", or "origin" on the main one.
    pub base: Option<String>,
    /// Commits only this branch has, and only the other one.
    pub apart: Option<(usize, usize)>,
    /// How many files changed; none when the folder is too big or its list
    /// can't be read.
    pub changed: Option<usize>,
    pub files: Vec<Change>,
    pub last: Option<Last>,
}

/// Where a repository keeps its things.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Place {
    work: PathBuf,
    /// `.git`, or this work tree's own part of it.
    own: PathBuf,
    /// The part all its work trees share.
    shared: PathBuf,
}

/// The repository a folder is in.
fn place(folder: &Path) -> Option<Place> {
    folder.ancestors().find_map(|work| {
        let dot = work.join(".git");
        let own = if dot.is_dir() {
            dot
        } else {
            let text = fs::read_to_string(&dot).ok()?;
            work.join(text.strip_prefix("gitdir:")?.trim())
        };
        if !own.join("HEAD").is_file() {
            return None;
        }
        let shared = fs::read_to_string(own.join("commondir"))
            .map_or_else(|_| own.clone(), |shared| own.join(shared.trim()));
        Some(Place {
            work: work.to_owned(),
            own,
            shared,
        })
    })
}

/// A git settings file's values by "section.name" in small letters, or
/// "section.Part.name".
fn settings(text: &str, into: &mut HashMap<String, String>) {
    let mut section = String::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(head) = line.strip_prefix('[') {
            let head = head.split(']').next().unwrap_or(head);
            section = match head.split_once('"') {
                Some((name, part)) => {
                    format!(
                        "{}.{}",
                        name.trim().to_lowercase(),
                        part.trim_end_matches('"').replace("\\\\", "\\")
                    )
                }
                None => head.trim().to_lowercase(),
            };
        } else if !line.starts_with(['#', ';']) {
            let (name, value) = line.split_once('=').unwrap_or((line, "true"));
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|value| value.split('"').next())
                .unwrap_or(value);
            if !name.trim().is_empty() {
                into.insert(
                    format!("{section}.{}", name.trim().to_lowercase()),
                    value.to_owned(),
                );
            }
        }
    }
}

/// The user's folder.
fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

fn all_settings(place: &Place) -> HashMap<String, String> {
    let mut all = HashMap::new();
    let mut read = |path: PathBuf| {
        if let Ok(text) = fs::read_to_string(path) {
            settings(&text, &mut all);
        }
    };
    if let Some(home) = home() {
        read(home.join(".config/git/config"));
        read(home.join(".gitconfig"));
    }
    read(place.shared.join("config"));
    all
}

/// The names of branches in `.git`.
struct Refs {
    place: Place,
    packed: HashMap<String, Id>,
}

impl Refs {
    fn new(place: &Place) -> Self {
        let packed = fs::read_to_string(place.shared.join("packed-refs")).unwrap_or_default();
        Self {
            place: place.clone(),
            packed: packed
                .lines()
                .filter(|line| !line.starts_with(['#', '^']))
                .filter_map(|line| {
                    let (id, name) = line.split_once(' ')?;
                    Some((name.trim().to_owned(), Id::parse(id)?))
                })
                .collect(),
        }
    }

    fn text(&self, name: &str) -> Option<String> {
        // Names come out of the repository's own files: none leads out of it.
        if name.split('/').any(|part| part.is_empty() || part == "..") || name.contains([':', '\\'])
        {
            return None;
        }
        [&self.place.own, &self.place.shared]
            .iter()
            .find_map(|folder| fs::read_to_string(folder.join(name)).ok())
    }

    /// The name another one stands for.
    fn leads(&self, name: &str) -> Option<String> {
        Some(self.text(name)?.strip_prefix("ref:")?.trim().to_owned())
    }

    fn id(&self, name: &str) -> Option<Id> {
        let mut name = name.to_owned();
        for _ in 0..5 {
            match self.leads(&name) {
                Some(next) => name = next,
                None => break,
            }
        }
        self.text(&name)
            .and_then(|text| Id::parse(&text))
            .or_else(|| self.packed.get(&name).copied())
    }

    /// What to compare a branch with, and what to call it: the main branch
    /// as the user last fetched it, or for that one itself the branch it is
    /// pushed to.
    fn base(&self, branch: &str, settings: &HashMap<String, String>) -> Option<(String, Id)> {
        let remote = settings
            .get(&format!("branch.{branch}.remote"))
            .filter(|remote| *remote != ".")
            .map_or("origin", String::as_str);
        let there = format!("refs/remotes/{remote}/");
        let main = self
            .leads(&format!("{there}HEAD"))
            .and_then(|main| main.strip_prefix(there.as_str()).map(str::to_owned))
            .or_else(|| {
                ["main", "master"]
                    .into_iter()
                    .find(|name| {
                        self.id(&format!("{there}{name}")).is_some()
                            || self.id(&format!("refs/heads/{name}")).is_some()
                    })
                    .map(str::to_owned)
            })?;
        if branch == main {
            return Some((remote.to_owned(), self.id(&format!("{there}{main}"))?));
        }
        let id = self
            .id(&format!("{there}{main}"))
            .or_else(|| self.id(&format!("refs/heads/{main}")))?;
        Some((main, id))
    }
}

/// A file's date and size, and whether its text was found changed then.
type Looked = HashMap<String, (SystemTime, u64, Id, bool)>;

struct Kept {
    head: String,
    ids: (Option<Id>, Option<Id>),
    index: Option<SystemTime>,
    apart: Option<(usize, usize)>,
    looked: Looked,
    read: Instant,
    /// When it was last asked for.
    asked: Instant,
    took: Duration,
    repo: Repo,
}

static KEPT: Mutex<Option<HashMap<PathBuf, Kept>>> = Mutex::new(None);

static WANTED: AtomicBool = AtomicBool::new(true);

/// Whether the widget is out. Without it nothing is kept; a reading going on
/// is not waited for and lets go of it itself.
pub fn wanted(yes: bool) {
    WANTED.store(yes, Ordering::Relaxed);
    if !yes && let Ok(mut kept) = KEPT.try_lock() {
        *kept = None;
    }
}

/// The repositories these folders are in; none where there isn't one.
pub fn read(folders: &[PathBuf]) -> Vec<Option<Repo>> {
    let mut all = KEPT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let kept = all.get_or_insert_default();
    // The desktop and the dock ask for their own ones.
    kept.retain(|folder, one| folders.contains(folder) || one.asked.elapsed() < FORGET);
    let repos = folders
        .iter()
        .map(|folder| {
            let mut next = read_one(folder, kept.remove(folder))?;
            next.asked = Instant::now();
            let repo = next.repo.clone();
            kept.insert(folder.clone(), next);
            Some(repo)
        })
        .collect();
    if !WANTED.load(Ordering::Relaxed) {
        *all = None;
    }
    repos
}

fn read_one(folder: &Path, before: Option<Kept>) -> Option<Kept> {
    let place = place(folder)?;
    let head = fs::read_to_string(place.own.join("HEAD"))
        .ok()?
        .trim()
        .to_owned();
    let index = fs::metadata(place.own.join("index"))
        .and_then(|meta| meta.modified())
        .ok();
    let refs = Refs::new(&place);
    let settings = all_settings(&place);
    let now = refs.id("HEAD");
    let branch = head.strip_prefix("ref: refs/heads/").map(str::to_owned);
    let base = branch
        .as_deref()
        .and_then(|branch| refs.base(branch, &settings));
    let ids = (now, base.as_ref().map(|(_, id)| *id));

    let same = before
        .as_ref()
        .is_some_and(|kept| kept.head == head && kept.ids == ids);
    let fresh =
        |kept: &Kept| kept.index == index && kept.read.elapsed() < AGAIN.max(kept.took * REST);
    if same && before.as_ref().is_some_and(fresh) {
        return before;
    }

    let start = Instant::now();
    let wide = if settings
        .get("extensions.objectformat")
        .is_some_and(|format| format == "sha256")
    {
        32
    } else {
        20
    };
    let mut store = Store::open(&place.shared.join("objects"), wide);
    let commit = now.and_then(|id| store.commit(&id));
    let apart = match &before {
        Some(kept) if same => kept.apart,
        _ => now
            .zip(ids.1)
            .and_then(|(ours, theirs)| store.apart(ours, theirs)),
    };
    let mut looked = before.map(|kept| kept.looked).unwrap_or_default();
    let changes = changes(
        &place,
        &mut store,
        commit.as_ref().map(|commit| commit.tree),
        &settings,
        &mut looked,
    );
    let mine = settings.get("user.email");
    let repo = Repo {
        name: place
            .work
            .file_name()
            .unwrap_or(place.work.as_os_str())
            .to_string_lossy()
            .into_owned(),
        loose: branch.is_none(),
        branch: branch.or_else(|| now.map(|id| id.hex(4)))?,
        base: base.map(|(name, _)| name),
        apart,
        changed: changes.as_ref().map(|(count, _)| *count),
        files: changes.map(|(_, files)| files).unwrap_or_default(),
        last: commit.map(|commit| Last {
            mine: mine.is_some_and(|mine| mine.eq_ignore_ascii_case(&commit.email)),
            title: commit.title,
            author: commit.author,
            at: commit.at,
        }),
    };
    Some(Kept {
        head,
        ids,
        index,
        apart,
        looked,
        read: Instant::now(),
        asked: Instant::now(),
        took: start.elapsed(),
        repo,
    })
}

/// The files that aren't as in the last commit: how many, and the first few
/// with their lines counted.
fn changes(
    place: &Place,
    store: &mut Store,
    tree: Option<Id>,
    settings: &HashMap<String, String>,
    looked: &mut Looked,
) -> Option<(usize, Vec<Change>)> {
    let path = place.own.join("index");
    let (index, written) = match fs::read(&path) {
        Ok(bytes) => (
            index::parse(&bytes, store.wide)?,
            fs::metadata(&path).and_then(|meta| meta.modified()).ok()?,
        ),
        // A repository nothing was added to yet.
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => (Index::default(), UNIX_EPOCH),
        Err(_) => return None,
    };
    let mut staged = Staged {
        store,
        index: &index,
        found: HashMap::new(),
    };
    staged.compare("", tree)?;
    let mut old = staged.found;

    let mut walk = Walk::new(place, &index, settings);
    walk.folder(&place.work, "", 0)?;
    let mut paths: Vec<String> = old.keys().cloned().collect();
    for entry in index.entries.iter().filter(|entry| !entry.skip) {
        if entry.torn {
            old.entry(entry.path.clone()).or_insert(Some(entry.id));
            paths.push(entry.path.clone());
            continue;
        }
        let differs = match walk.seen.get(&walk.key(&entry.path)) {
            None => true,
            Some((changed, size)) => {
                differs(place, store, entry, (*changed, *size), written, looked)
            }
        };
        if differs {
            old.entry(entry.path.clone()).or_insert(Some(entry.id));
            paths.push(entry.path.clone());
        }
    }
    paths.append(&mut walk.new);
    paths.sort_unstable();
    paths.dedup();
    let files = paths
        .iter()
        .take(LISTED)
        .map(|path| {
            let was = old.get(path).copied().flatten();
            Change {
                path: path.clone(),
                lines: lines(place, store, path, was),
            }
        })
        .collect();
    Some((paths.len(), files))
}

/// Finds what was added to the next commit.
struct Staged<'a> {
    store: &'a mut Store,
    index: &'a Index,
    /// The files that differ, with what the last commit has.
    found: HashMap<String, Option<Id>>,
}

impl Staged<'_> {
    fn compare(&mut self, folder: &str, tree: Option<Id>) -> Option<()> {
        if tree.is_some() && self.index.trees.get(folder).copied() == tree {
            return Some(());
        }
        let was = match tree {
            Some(tree) => self.store.tree(&tree)?,
            None => Vec::new(),
        };
        let from = self
            .index
            .entries
            .partition_point(|entry| entry.path.as_str() < folder);
        let inside = self.index.entries[from..]
            .iter()
            .take_while(|entry| entry.path.starts_with(folder));
        let mut files = HashMap::new();
        let mut folders = HashSet::new();
        for entry in inside {
            let name = &entry.path[folder.len()..];
            match name.split_once('/') {
                Some((name, _)) => {
                    folders.insert(name.to_owned());
                }
                None => {
                    files.insert(name.to_owned(), entry.id);
                }
            }
        }
        for child in was {
            let path = format!("{folder}{}", child.name);
            if child.folder {
                folders.remove(&child.name);
                self.compare(&format!("{path}/"), Some(child.id))?;
            } else if files.remove(&child.name) != Some(child.id) && !child.module {
                self.found.insert(path, Some(child.id));
            }
        }
        for name in files.into_keys() {
            self.found.insert(format!("{folder}{name}"), None);
        }
        for name in folders {
            self.compare(&format!("{folder}{name}/"), None)?;
        }
        Some(())
    }
}

/// Goes through the folder as it is now.
struct Walk<'a> {
    known: HashSet<String>,
    /// The folders with a known file in them.
    folders: HashSet<String>,
    rules: Rules,
    /// Windows' names are the same in small letters.
    small: bool,
    seen: HashMap<String, (SystemTime, u64)>,
    new: Vec<String>,
    place: &'a Place,
    until: Instant,
    count: usize,
}

impl<'a> Walk<'a> {
    fn new(place: &'a Place, index: &Index, settings: &HashMap<String, String>) -> Self {
        let small = settings
            .get("core.ignorecase")
            .is_some_and(|yes| yes == "true");
        let mut rules = Rules::default();
        let home = home().unwrap_or_default();
        let own = settings.get("core.excludesfile").map_or_else(
            || home.join(".config/git/ignore"),
            |path| {
                path.strip_prefix("~/")
                    .map_or_else(|| PathBuf::from(path), |path| home.join(path))
            },
        );
        for path in [own, place.shared.join("info/exclude")] {
            rules.add("", &fs::read_to_string(path).unwrap_or_default());
        }
        let mut walk = Self {
            known: HashSet::new(),
            folders: HashSet::new(),
            rules,
            small,
            seen: HashMap::new(),
            new: Vec::new(),
            place,
            until: Instant::now() + LONG,
            count: 0,
        };
        for entry in &index.entries {
            let key = walk.key(&entry.path);
            for (at, _) in key.match_indices('/').rev() {
                if !walk.folders.insert(key[..=at].to_owned()) {
                    break;
                }
            }
            walk.known.insert(key);
        }
        walk
    }

    fn key(&self, path: &str) -> String {
        if self.small {
            path.to_lowercase()
        } else {
            path.to_owned()
        }
    }

    /// None when there is too much of it.
    fn folder(&mut self, folder: &Path, name: &str, deep: usize) -> Option<()> {
        let Ok(entries) = fs::read_dir(folder) else {
            return Some(());
        };
        let before = self.rules.len();
        if let Ok(text) = fs::read_to_string(folder.join(".gitignore")) {
            self.rules.add(name, &text);
        }
        for entry in entries.flatten() {
            self.count += 1;
            if self.count > MANY || deep > 100 || Instant::now() > self.until {
                return None;
            }
            let own = entry.file_name();
            let path = format!("{name}{}", own.to_string_lossy());
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let inside = format!("{path}/");
                let known = self.folders.contains(&self.key(&inside));
                // `.git` itself, and other repositories, are none of its files.
                if own == ".git"
                    || !known
                        && (self.rules.ignores(&path, true) || entry.path().join(".git").exists())
                {
                    continue;
                }
                self.folder(&entry.path(), &inside, deep + 1)?;
                continue;
            }
            let key = self.key(&path);
            if self.known.contains(&key) {
                // On Windows this comes with the name, without opening the file.
                if let Ok(meta) = entry.metadata() {
                    self.seen
                        .insert(key, (meta.modified().unwrap_or(UNIX_EPOCH), meta.len()));
                }
            } else if !self.rules.ignores(&path, false)
                && (folder != self.place.work || own != ".git")
            {
                self.new.push(path);
            }
        }
        self.rules.cut(before);
        Some(())
    }
}

/// Whether a file isn't what the index has. Its text is only read when its
/// date or size changed.
fn differs(
    place: &Place,
    store: &mut Store,
    entry: &index::Entry,
    (changed, size): (SystemTime, u64),
    written: SystemTime,
    looked: &mut Looked,
) -> bool {
    let since = changed.duration_since(UNIX_EPOCH).unwrap_or_default();
    let (seconds, nanos) = entry.changed;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the index keeps the lowest 32 bits"
    )]
    let same = since.as_secs() as u32 == seconds
        && (nanos == 0 || since.subsec_nanos() == nanos)
        && size as u32 == entry.size;
    // Written in the same moment as the index, it may have changed after.
    if same && changed < written {
        return false;
    }
    if let Some((then, was, id, differed)) = looked.get(&entry.path)
        && (*then, *was, *id) == (changed, size, entry.id)
    {
        return *differed;
    }
    let differed = if size > BIG {
        !same
    } else {
        match (
            fs::read(place.work.join(&entry.path)),
            store.blob(&entry.id),
        ) {
            (Ok(now), Some(was)) => {
                now != was && !stands_for(&was, size) && diff::plain(&now) != diff::plain(&was)
            }
            _ => !same,
        }
    };
    looked.insert(entry.path.clone(), (changed, size, entry.id, differed));
    differed
}

/// Git LFS keeps a note of a big file's size in its place.
fn stands_for(was: &[u8], size: u64) -> bool {
    was.starts_with(b"version https://git-lfs")
        && String::from_utf8_lossy(was)
            .lines()
            .any(|line| line.strip_prefix("size ") == Some(size.to_string().as_str()))
}

fn lines(place: &Place, store: &mut Store, path: &str, was: Option<Id>) -> Option<(usize, usize)> {
    let old = match was {
        Some(id) => store.blob(&id)?,
        None => Vec::new(),
    };
    let file = place.work.join(path);
    let new = match fs::symlink_metadata(&file) {
        Ok(meta) if meta.is_file() && meta.len() <= BIG => fs::read(&file).ok()?,
        Ok(_) => return None,
        Err(_) => Vec::new(),
    };
    if diff::is_binary(&old) || diff::is_binary(&new) {
        return None;
    }
    Some(diff::counts(&diff::plain(&old), &diff::plain(&new)))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "a test that can't set itself up should stop"
)]
mod tests {
    use std::process::Command;

    use super::*;

    /// Runs git in a folder, for something to read.
    fn git(folder: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args([
                "-c",
                "user.name=Ada",
                "-c",
                "user.email=ada@example.com",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(folder)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn write(folder: &Path, name: &str, text: &str) {
        let path = folder.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn now(folder: &Path) -> Repo {
        read_one(folder, None).unwrap().repo
    }

    fn repository() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path();
        git(at, &["init", "-q"]);
        write(at, "README.md", "one\ntwo\nthree\n");
        write(at, "src/a.ts", "a\n");
        write(at, "src/deep/b.ts", "b\n");
        write(at, ".gitignore", "node_modules/\n*.log\n");
        git(at, &["add", "."]);
        git(at, &["commit", "-qm", "First"]);
        folder
    }

    #[test]
    fn a_branch_with_changes() {
        let folder = repository();
        let at = folder.path();
        git(at, &["checkout", "-qb", "feat/search"]);
        write(at, "src/deep/b.ts", "b\nc\n");
        git(
            at,
            &["commit", "-qam", "Add result ranking\n\nWith more words."],
        );
        assert_eq!(now(at).changed, Some(0));
        write(at, "README.md", "one\nthree\nfour\nfive\n");
        write(at, "src/new.ts", "1\n2\n");
        write(at, "src/staged.ts", "1\n");
        write(at, "node_modules/x/index.js", "x\n");
        write(at, "a.log", "x\n");
        fs::remove_file(at.join("src/a.ts")).unwrap();
        git(at, &["add", "src/staged.ts"]);
        let repo = now(&at.join("src"));
        assert_eq!(
            (repo.branch.as_str(), repo.base.as_deref(), repo.apart),
            ("feat/search", Some("main"), Some((1, 0)))
        );
        assert_eq!(repo.last.unwrap().title, "Add result ranking");
        let files: Vec<_> = repo
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.lines))
            .collect();
        assert_eq!(
            files,
            [
                ("README.md", Some((2, 1))),
                ("src/a.ts", Some((0, 1))),
                ("src/new.ts", Some((2, 0))),
                ("src/staged.ts", Some((1, 0))),
            ]
        );
    }

    #[test]
    fn a_touched_file_or_other_line_ends_are_no_change() {
        let folder = repository();
        let at = folder.path();
        write(at, "README.md", "one\r\ntwo\r\nthree\r\n");
        write(at, "src/a.ts", "a\n");
        assert_eq!(now(at).changed, Some(0));
    }

    #[test]
    fn reads_packs_and_counts_both_ways() {
        let folder = repository();
        let at = folder.path();
        for round in 0..40 {
            let mut lines: Vec<String> = (0..200).map(|line| line.to_string()).collect();
            lines[round] = (1000 + round).to_string();
            let text = lines.join("\n") + "\n";
            write(at, "long.txt", &text);
            git(at, &["add", "."]);
            git(at, &["commit", "-qm", &format!("Round {round}")]);
        }
        git(at, &["checkout", "-qb", "side", "HEAD~3"]);
        write(at, "side.txt", "x\n");
        git(at, &["add", "."]);
        git(at, &["commit", "-qm", "Side"]);
        git(at, &["gc", "-q"]);
        write(at, "long.txt", "gone\n");
        let repo = now(at);
        assert_eq!(repo.apart, Some((1, 3)));
        assert_eq!(
            repo.files,
            [Change {
                path: "long.txt".into(),
                lines: Some((1, 200))
            }]
        );
        // A merge brings both sides together.
        git(at, &["checkout", "-q", "long.txt"]);
        git(at, &["merge", "-q", "--no-edit", "main"]);
        assert_eq!(now(at).apart, Some((2, 0)));
    }

    #[test]
    fn the_main_branch_is_compared_with_where_it_goes() {
        let folder = repository();
        let copy = tempfile::tempdir().unwrap();
        git(
            copy.path(),
            &["clone", "-q", &folder.path().to_string_lossy(), "copy"],
        );
        let at = copy.path().join("copy");
        assert_eq!(now(&at).base.as_deref(), Some("origin"));
        write(&at, "x.txt", "x\n");
        git(&at, &["add", "."]);
        git(&at, &["commit", "-qm", "X"]);
        assert_eq!(now(&at).apart, Some((1, 0)));
        // Alone, there is nothing to compare it with.
        assert_eq!(
            (now(folder.path()).base, now(folder.path()).apart),
            (None, None)
        );
        // A commit without a branch goes by its number.
        git(&at, &["checkout", "-q", "--detach"]);
        let repo = now(&at);
        assert!(repo.loose && repo.branch.len() == 8);
    }

    #[test]
    fn other_kinds_of_repository() {
        // Another work tree, the index's fourth version, longer ids.
        let folder = repository();
        let other = tempfile::tempdir().unwrap();
        let tree = other.path().join("tree");
        git(
            folder.path(),
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "other",
                &tree.to_string_lossy(),
            ],
        );
        git(&tree, &["update-index", "--index-version", "4"]);
        write(&tree, "src/deep/b.ts", "c\n");
        let repo = now(&tree);
        assert_eq!((repo.branch.as_str(), repo.changed), ("other", Some(1)));

        let long = tempfile::tempdir().unwrap();
        git(long.path(), &["init", "-q", "--object-format=sha256"]);
        assert_eq!(
            (now(long.path()).branch.as_str(), now(long.path()).changed),
            ("main", Some(0))
        );
        write(long.path(), "a", "a\n");
        git(long.path(), &["add", "."]);
        git(long.path(), &["commit", "-qm", "A"]);
        assert_eq!(now(long.path()).changed, Some(0));
        assert!(place(Path::new("/")).is_none());
    }

    #[test]
    fn reads_settings() {
        let mut all = HashMap::new();
        settings(
            "[user]\n\temail = a@b.c\n; no\n[branch \"feat/X\"]\n\tremote = \"up\"\n[core]\n\tbare\n",
            &mut all,
        );
        assert_eq!(all.get("user.email").map(String::as_str), Some("a@b.c"));
        assert_eq!(
            all.get("branch.feat/X.remote").map(String::as_str),
            Some("up")
        );
        assert_eq!(all.get("core.bare").map(String::as_str), Some("true"));
    }

    #[test]
    fn names_never_lead_out_of_the_repository() {
        let folder = repository();
        write(folder.path(), "secret", "ref: x\n");
        fs::write(folder.path().join(".git/HEAD"), "ref: ../secret\n").unwrap();
        assert_eq!(Refs::new(&place(folder.path()).unwrap()).id("HEAD"), None);
    }
}
