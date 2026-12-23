//! Updates: what is downloaded, how it is checked, and the way back when
//! a new version doesn't start.
//!
//! Tauri's updater finds and downloads an update (src-tauri/src/update.rs).
//! This module keeps it until the user restarts, then hands over to a
//! guard: a copy of the version that runs now, started on its own from the
//! data folder ([`guard`]). The dock quits the normal way, so the taskbar is
//! back before any file is touched. The guard runs the installer and starts
//! the new version. If that doesn't get its dock on screen, the guard puts
//! the old programs and the user's files back and starts the old version.
//!
//! In `%LOCALAPPDATA%\KaleoDock\update`:
//! - `ready\`: the downloaded installer, with its version and signature.
//! - `previous\`: the old version's programs and the user's files, while it changes.
//! - `trying.json`: there from the hand-over until the new version is on
//!   screen ([`started`]). Its going is what tells the guard.
//! - `failed.json`: the version that didn't start.
//! - `looked.json`: when the app last looked for a newer version.
//!
//! Only `std` here: the whole hand-over is tested with stand-in programs.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use taskbar_guard::{WATCHDOG_EXE, atomic};
use thiserror::Error;
use tracing::{error, info, warn};

use crate::online::kept_link;

/// The app looks for a newer version by itself at most this often, however
/// often it is started (the owner's rule, docs/decisions.md).
pub const LOOK_EVERY: Duration = Duration::from_hours(24);
/// The argument that makes the program a guard; the program folder follows.
pub const GUARD_ARG: &str = "--update-guard";
/// Not `kaleo-dock.exe`: the installer ends every program of that name.
const GUARD_EXE: &str = "kaleo-update-guard.exe";
const DOCK_EXE: &str = "kaleo-dock.exe";
/// The installer writes this next to the programs.
const UNINSTALL_EXE: &str = "uninstall.exe";
/// What a newer version may rewrite in a form this one can't read, which it
/// would take for missing: settings, a license, a linked calendar gone. Not
/// the taskbar's and Do Not Disturb's journals: they say how Windows is now.
/// The mark of a removed calendar goes with its link, and before it: on its
/// own, the link would be used again.
const USER_FILES: [&str; 4] = [
    "settings.json",
    "license.json",
    kept_link::MARK,
    kept_link::FILE,
];

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("the public key or the signature can't be read")]
    Unreadable,
    #[error("the signature doesn't match")]
    Forged,
    #[error("signed as {signed:?}, offered as {offered}")]
    OtherVersion {
        signed: Option<String>,
        offered: String,
    },
    #[error("nothing is ready to install")]
    NothingReady,
    #[error("this copy wasn't installed, so it can't be updated")]
    NotInstalled,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// `1.2.3`, in order. Kaleo Dock's versions are only ever three numbers.
fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

/// Whether `offered` is a later version than `current`.
#[must_use]
pub fn newer(offered: &str, current: &str) -> bool {
    numbers(offered)
        .zip(numbers(current))
        .is_some_and(|(offered, current)| offered > current)
}

fn text(base64: &str) -> Option<String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64.trim())
        .ok()?;
    String::from_utf8(bytes).ok()
}

/// The version in the installer's name (`Kaleo Dock_0.2.0_x64-setup.exe`),
/// which the signature covers.
fn signed_version(trusted_comment: &str) -> Option<String> {
    let file = trusted_comment
        .split('\t')
        .find_map(|part| part.strip_prefix("file:"))?;
    file.split('_')
        .find(|part| numbers(part).is_some())
        .map(str::to_owned)
}

/// Checks an installer against its signature and the version it is offered
/// as, so a genuine older installer can't be passed off as an update. Key
/// and signature are base64, as `tauri signer` writes them.
pub fn verify(
    installer: &[u8],
    signature: &str,
    public_key: &str,
    version: &str,
) -> Result<(), UpdateError> {
    let key = text(public_key)
        .and_then(|key| PublicKey::decode(&key).ok())
        .ok_or(UpdateError::Unreadable)?;
    let signature = text(signature)
        .and_then(|signature| Signature::decode(&signature).ok())
        .ok_or(UpdateError::Unreadable)?;
    key.verify(installer, &signature, false)
        .map_err(|_| UpdateError::Forged)?;
    let signed = signed_version(signature.trusted_comment());
    if signed.as_deref() == Some(version) {
        Ok(())
    } else {
        Err(UpdateError::OtherVersion {
            signed,
            offered: version.to_owned(),
        })
    }
}

/// An update that is downloaded and waits for a restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ready {
    version: String,
    signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trying {
    from: String,
    to: String,
}

/// How an update ended that isn't there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Failed {
    pub version: String,
    /// The installer finished, and the new version didn't start. It isn't
    /// offered again. `false`: it didn't install, and can be tried again.
    pub installed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Looked {
    at_ms: i64,
}

/// The files of an update.
#[derive(Debug, Clone)]
pub struct Updates {
    data: PathBuf,
}

impl Updates {
    /// `data`: the app's data folder.
    #[must_use]
    pub fn in_dir(data: &Path) -> Self {
        Self {
            data: data.to_path_buf(),
        }
    }

    fn root(&self) -> PathBuf {
        self.data.join("update")
    }

    fn installer(&self) -> PathBuf {
        self.root().join("ready").join("setup.exe")
    }

    fn previous(&self, file: &str) -> PathBuf {
        self.root().join("previous").join(file)
    }

    fn note<T: for<'a> Deserialize<'a>>(&self, name: &str) -> Option<T> {
        serde_json::from_slice(&fs::read(self.root().join(name)).ok()?).ok()
    }

    fn write<T: Serialize>(&self, name: &str, note: &T) -> io::Result<()> {
        atomic::write(&self.root().join(name), &serde_json::to_vec(note)?)
    }

    fn remove(&self, name: &str) {
        let path = self.root().join(name);
        let removed = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        if let Err(err) = removed
            && err.kind() != io::ErrorKind::NotFound
        {
            warn!(%err, name, "update: not cleaned up");
        }
    }

    /// Notes that the app looks for a newer version now, before it does: a
    /// look that gets no answer counts too.
    pub fn looked(&self, now_ms: i64) -> io::Result<()> {
        self.write("looked.json", &Looked { at_ms: now_ms })
    }

    /// How long until the app may look by itself again; zero: now.
    ///
    /// A last look that is still to come means the clock was set back since.
    /// The day then starts over from now: never a look too soon, and never
    /// years without one after a clock that was far ahead.
    pub fn until_next_look(&self, now_ms: i64) -> Duration {
        let Some(Looked { at_ms }) = self.note("looked.json") else {
            return Duration::ZERO;
        };
        let Ok(since) = u64::try_from(now_ms.saturating_sub(at_ms)) else {
            if let Err(err) = self.looked(now_ms) {
                warn!(%err, "update: the last look isn't moved to the clock's time");
            }
            return LOOK_EVERY;
        };
        LOOK_EVERY.saturating_sub(Duration::from_millis(since))
    }

    /// The last update that failed, until one succeeds.
    #[must_use]
    pub fn failed(&self) -> Option<Failed> {
        self.note("failed.json")
    }

    /// Whether `version` is worth downloading for someone on `current`.
    #[must_use]
    pub fn wanted(&self, version: &str, current: &str) -> bool {
        let broken = self
            .failed()
            .is_some_and(|failed| failed.installed && failed.version == version);
        newer(version, current) && !broken
    }

    /// Keeps a downloaded installer until the user restarts, once it is
    /// checked ([`verify`]).
    pub fn keep(
        &self,
        installer: &[u8],
        signature: &str,
        public_key: &str,
        version: &str,
    ) -> Result<(), UpdateError> {
        verify(installer, signature, public_key, version)?;
        self.remove("ready");
        atomic::write(&self.installer(), installer)?;
        // Last: with it, the installer is whole.
        self.write(
            "ready/update.json",
            &Ready {
                version: version.to_owned(),
                signature: signature.to_owned(),
            },
        )?;
        Ok(())
    }

    /// The version that waits for a restart.
    #[must_use]
    pub fn ready(&self, current: &str) -> Option<String> {
        self.note::<Ready>("ready/update.json")
            .map(|ready| ready.version)
            .filter(|version| self.installer().is_file() && self.wanted(version, current))
    }

    /// Gets everything in place to update from `current`, which runs from
    /// `exe`, and returns the guard to start. Changes no installed file.
    pub fn prepare(
        &self,
        exe: &Path,
        current: &str,
        public_key: &str,
    ) -> Result<Command, UpdateError> {
        let program = exe.parent().ok_or(UpdateError::NotInstalled)?;
        if exe.file_name() != Some(OsStr::new(DOCK_EXE)) || !program.join(UNINSTALL_EXE).is_file() {
            return Err(UpdateError::NotInstalled);
        }
        let ready: Ready = self
            .note("ready/update.json")
            .ok_or(UpdateError::NothingReady)?;
        // Again: it sat on disk since the download.
        let installer = fs::read(self.installer())?;
        if let Err(err) = verify(&installer, &ready.signature, public_key, &ready.version) {
            // So the next look downloads it again.
            self.remove("ready");
            return Err(err);
        }
        self.remove("previous");
        fs::create_dir_all(self.root().join("previous"))?;
        for file in [DOCK_EXE, WATCHDOG_EXE] {
            fs::copy(program.join(file), self.previous(file))?;
        }
        let guard = self.root().join(GUARD_EXE);
        fs::copy(exe, &guard)?;
        self.write(
            "trying.json",
            &Trying {
                from: current.to_owned(),
                to: ready.version,
            },
        )?;
        let mut command = Command::new(guard);
        command
            .arg(GUARD_ARG)
            .arg(program)
            .current_dir(&self.data)
            // Closes when the dock's process is gone, however it goes.
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(command)
    }

    /// The hand-over didn't happen: the dock goes on as it is.
    pub fn abandon(&self) {
        self.remove("trying.json");
    }

    /// This version is on screen. The guard, if one waits, sees the note go
    /// and ends; the update is done.
    pub fn started(&self, current: &str) {
        let Some(trying) = self.note::<Trying>("trying.json") else {
            return;
        };
        if trying.to == current {
            info!(from = trying.from, to = trying.to, "update: done");
            self.remove("failed.json");
            self.remove("ready");
        } else {
            // The guard was stopped (a shutdown) before anything changed.
            warn!(?trying, current, "update: left unfinished");
        }
        self.remove("trying.json");
    }

    /// Clears what an update that is over leaves behind. Some time after a
    /// start, since a guard that just ended may still hold its file.
    pub fn tidy(&self, current: &str) {
        if !self.root().join("trying.json").exists() {
            if self.ready(current).is_none() {
                self.remove("ready");
            }
            self.remove("previous");
            self.remove(GUARD_EXE);
        }
    }
}

/// How long the guard waits for each step.
#[derive(Debug, Clone, Copy)]
pub struct Patience {
    /// The installer can wait 150 s for the user's Do Not Disturb to come
    /// back and 30 s for the first page (nsis/hooks.nsh).
    pub install: Duration,
    /// From starting the new version to its dock on screen.
    pub start: Duration,
    /// Files of a program that just ended can stay locked for a moment.
    pub files: Duration,
    pub look: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            install: Duration::from_mins(10),
            start: Duration::from_secs(90),
            files: Duration::from_secs(15),
            look: Duration::from_millis(250),
        }
    }
}

/// How the guard's work ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The new version is on screen.
    Updated,
    /// The old version is back and was started.
    RolledBack,
    /// The dock never quit, so nothing was touched.
    NothingDone,
}

/// The guard's whole work, in a process of its own. `quit` waits for the
/// dock to be gone and says whether it is.
pub fn guard(
    updates: &Updates,
    program: &Path,
    patience: Patience,
    quit: impl FnOnce() -> bool,
) -> Outcome {
    let Some(trying) = updates.note::<Trying>("trying.json") else {
        warn!("update: no hand-over, so nothing to guard");
        return Outcome::NothingDone;
    };
    info!(from = trying.from, to = trying.to, "update: handed over");
    if !quit() {
        warn!("update: the dock didn't quit; nothing was changed");
        updates.abandon();
        return Outcome::NothingDone;
    }
    // Now, not in `prepare`: the dock writes its last changes as it quits.
    for file in USER_FILES {
        if let Err(err) = fs::copy(updates.data.join(file), updates.previous(file))
            && err.kind() != io::ErrorKind::NotFound
        {
            warn!(%err, file, "update: not kept for a way back");
        }
    }
    // Passive: the installer's progress shows, and it asks nothing.
    let installed = run(
        Command::new(updates.installer()).args(["/P", "/UPDATE"]),
        patience.install,
        patience.look,
    );
    info!(installed, "update: the installer ended");
    if installed && comes_up(updates, program, patience) {
        info!("update: the new version is on screen");
        return Outcome::Updated;
    }
    error!(to = trying.to, installed, "update: going back");
    roll_back(updates, program, patience);
    let failed = Failed {
        version: trying.to,
        installed,
    };
    if let Err(err) = updates.write("failed.json", &failed) {
        warn!(%err, "update: the failure wasn't noted");
    }
    updates.abandon();
    if let Err(err) = start(&program.join(DOCK_EXE)) {
        error!(%err, "update: the old version didn't start; the taskbar stays");
    }
    Outcome::RolledBack
}

fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW, for the watchdog's console.
        command.creation_flags(0x0800_0000);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

fn start(program: &Path) -> io::Result<Child> {
    quiet(&mut Command::new(program)).spawn()
}

/// Runs a program to its end and says whether it succeeded in time.
fn run(command: &mut Command, within: Duration, look: Duration) -> bool {
    let mut child = match quiet(command).spawn() {
        Ok(child) => child,
        Err(err) => {
            warn!(%err, ?command, "update: not started");
            return false;
        }
    };
    let until = Instant::now() + within;
    while Instant::now() < until {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(look),
            Err(err) => {
                warn!(%err, "update: can't be waited for");
                break;
            }
        }
    }
    end(&mut child);
    false
}

fn end(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Starts the new version and waits for its dock ([`Updates::started`]).
fn comes_up(updates: &Updates, program: &Path, patience: Patience) -> bool {
    let mut dock = match start(&program.join(DOCK_EXE)) {
        Ok(dock) => dock,
        Err(err) => {
            error!(%err, "update: the new version can't be started");
            return false;
        }
    };
    let until = Instant::now() + patience.start;
    let trying = updates.root().join("trying.json");
    while Instant::now() < until {
        // Looked at before the note: a dock that came up and was quit at
        // once took the note first.
        let ended = dock.try_wait().ok().flatten();
        if !trying.exists() {
            return true;
        }
        // Ended well without a dock: another copy may have been opened in
        // between, and answers for itself.
        if let Some(status) = ended
            && !status.success()
        {
            error!(%status, "update: the new version ended while starting");
            return false;
        }
        std::thread::sleep(patience.look);
    }
    error!("update: the new version's dock never came up");
    end(&mut dock);
    false
}

/// The old programs and the user's files back in place. The taskbar first: the new
/// version may have ended with it hidden, and its own watchdog may be what
/// is broken.
fn roll_back(updates: &Updates, program: &Path, patience: Patience) {
    let _ = run(
        Command::new(updates.previous(WATCHDOG_EXE)).arg("--restore"),
        patience.files,
        patience.look,
    );
    for file in [DOCK_EXE, WATCHDOG_EXE] {
        put_back(&updates.previous(file), &program.join(file), patience);
    }
    for file in USER_FILES {
        let kept = updates.previous(file);
        if kept.is_file() {
            put_back(&kept, &updates.data.join(file), patience);
        }
    }
}

/// Copied beside and moved over, so the file there is always whole.
fn put_back(from: &Path, to: &Path, patience: Patience) {
    let aside = to.with_extension("back");
    let until = Instant::now() + patience.files;
    loop {
        match fs::copy(from, &aside).and_then(|_| fs::rename(&aside, to)) {
            Ok(()) => return,
            Err(err) if Instant::now() >= until => {
                error!(%err, ?to, "update: not put back");
                // A copy of a license or a calendar's link has no business
                // staying behind.
                let _ = fs::remove_file(&aside);
                return;
            }
            Err(_) => std::thread::sleep(patience.look),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Signed once by `tauri signer` with a throwaway key that wasn't kept.
    const INSTALLER: &[u8] = b"not a real installer\n";
    const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDIxMjQxRjYxMUY4Q0NBNUIKUldSYnlvd2ZZUjhrSVI5MXUzRWZKbGFNS3g3UHdkdUF3SmdKYUxvb2VybEpJZTBocDl3QlNOSW0K";
    const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSYnlvd2ZZUjhrSVdIb280UGphZlZjZm5XMm1XeFVKWU0xbmJKWU8xNkgzKzg0MmpZc1FqdzY4d1Zka0pJMGZCWWFxQ0VuQzE1eWVaNE9YRWRiRmUxWXk1SlIvYlZ0RndvPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3OTIwMTU5CWZpbGU6S2FsZW8gRG9ja18wLjIuMF94NjQtc2V0dXAuZXhlClZhbTBUZS9LQzJ2TGtnRk9HYzRPS05nbTl1N0x0ZEtQbmpicHI2TTNvbklDT002UCs4R2pITVFKcTZia3I4Z0tzSWM4YjNCVTV5Z3JMREhuQ0lXRkRnPT0K";

    #[test]
    fn a_file_that_cannot_be_put_back_leaves_no_copy() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let from = dir.path().join("kept.json");
        fs::write(&from, "a license")?;
        // A folder with something in it can't be moved over.
        let to = dir.path().join("license.json");
        fs::create_dir_all(to.join("inside"))?;
        let patience = Patience {
            files: Duration::ZERO,
            ..Patience::default()
        };
        put_back(&from, &to, patience);
        assert!(to.join("inside").exists());
        assert!(!dir.path().join("license.back").exists());
        Ok(())
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(!newer("0.2.0", "0.2.0"));
        assert!(!newer("0.1.9", "0.2.0"));
        for odd in ["0.3", "0.3.0.1", "0.3.0-beta", "", "v0.3.0"] {
            assert!(!newer(odd, "0.2.0"), "{odd}");
        }
    }

    #[test]
    fn only_the_signed_installer_passes_and_only_as_its_own_version() {
        assert!(verify(INSTALLER, SIGNATURE, PUBLIC_KEY, "0.2.0").is_ok());
        assert!(matches!(
            verify(b"something else", SIGNATURE, PUBLIC_KEY, "0.2.0"),
            Err(UpdateError::Forged)
        ));
        assert!(matches!(
            verify(INSTALLER, SIGNATURE, PUBLIC_KEY, "0.3.0"),
            Err(UpdateError::OtherVersion { signed: Some(signed), .. }) if signed == "0.2.0"
        ));
        assert!(matches!(
            verify(INSTALLER, "bm90IG9uZQ==", PUBLIC_KEY, "0.2.0"),
            Err(UpdateError::Unreadable)
        ));
    }

    /// For CI and releases: a signed installer and its latest.json, checked
    /// the way the app checks them.
    /// `KALEO_RELEASE_DIR=<folder> KALEO_UPDATE_PUBLIC_KEY=<key> cargo test
    /// -p kaleo-core --lib -- --ignored a_built_release`
    #[test]
    #[ignore = "needs a signed installer"]
    fn a_built_release_passes() -> Result<(), Box<dyn std::error::Error>> {
        let dir = PathBuf::from(std::env::var("KALEO_RELEASE_DIR")?);
        let key = std::env::var("KALEO_UPDATE_PUBLIC_KEY")?;
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("latest.json"))?)?;
        let version = manifest["version"].as_str().ok_or("no version")?;
        let signature = manifest["platforms"]["windows-x86_64"]["signature"]
            .as_str()
            .ok_or("no signature")?;
        let installer = fs::read_dir(&dir)?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .find(|path| path.extension() == Some(OsStr::new("exe")))
            .ok_or("no installer")?;
        verify(&fs::read(installer)?, signature, &key, version)?;
        Ok(())
    }

    #[test]
    fn a_download_waits_until_it_is_installed_or_too_old() -> Result<(), UpdateError> {
        let data = tempfile::tempdir()?;
        let updates = Updates::in_dir(data.path());
        assert_eq!(updates.ready("0.1.0"), None);
        assert!(
            updates
                .keep(b"forged", SIGNATURE, PUBLIC_KEY, "0.2.0")
                .is_err()
        );
        assert_eq!(updates.ready("0.1.0"), None);
        updates.keep(INSTALLER, SIGNATURE, PUBLIC_KEY, "0.2.0")?;
        assert_eq!(updates.ready("0.1.0").as_deref(), Some("0.2.0"));
        assert_eq!(updates.ready("0.2.0"), None);
        Ok(())
    }

    #[test]
    fn a_download_that_changed_on_disk_is_dropped() -> Result<(), UpdateError> {
        let data = tempfile::tempdir()?;
        let updates = Updates::in_dir(data.path());
        updates.keep(INSTALLER, SIGNATURE, PUBLIC_KEY, "0.2.0")?;
        fs::write(updates.installer(), "swapped")?;
        fs::write(data.path().join(UNINSTALL_EXE), "")?;
        assert!(matches!(
            updates.prepare(&data.path().join(DOCK_EXE), "0.1.0", PUBLIC_KEY),
            Err(UpdateError::Forged)
        ));
        assert_eq!(updates.ready("0.1.0"), None);
        Ok(())
    }

    #[test]
    fn a_version_that_did_not_start_is_not_offered_again() -> io::Result<()> {
        let data = tempfile::tempdir()?;
        let updates = Updates::in_dir(data.path());
        for installed in [true, false] {
            updates.write(
                "failed.json",
                &Failed {
                    version: "0.2.0".into(),
                    installed,
                },
            )?;
            assert_eq!(updates.wanted("0.2.0", "0.1.0"), !installed);
            assert!(updates.wanted("0.2.1", "0.1.0"));
        }
        Ok(())
    }

    const HOUR_MS: i64 = 3_600_000;
    const HOUR: Duration = Duration::from_hours(1);

    #[test]
    fn a_restart_within_a_day_does_not_look() -> io::Result<()> {
        let data = tempfile::tempdir()?;
        let start = 1_800_000_000_000;
        // Each question is a new start: only the disk remembers.
        let wait = |now_ms| Updates::in_dir(data.path()).until_next_look(now_ms);
        assert_eq!(wait(start), Duration::ZERO, "never looked");
        Updates::in_dir(data.path()).looked(start)?;
        assert_eq!(wait(start), LOOK_EVERY);
        for hours in 1..24 {
            let left = 24 - u32::try_from(hours).unwrap_or(0);
            assert_eq!(wait(start + hours * HOUR_MS), HOUR * left);
        }
        assert_eq!(wait(start + 24 * HOUR_MS), Duration::ZERO);
        assert_eq!(wait(start + 900 * HOUR_MS), Duration::ZERO);
        Ok(())
    }

    #[test]
    fn a_clock_set_back_does_not_look_early() -> io::Result<()> {
        let data = tempfile::tempdir()?;
        let updates = Updates::in_dir(data.path());
        let start = 1_800_000_000_000;
        updates.looked(start)?;
        // Set back again and again, with starts in between.
        for days in 1..5 {
            assert_eq!(
                updates.until_next_look(start - days * 24 * HOUR_MS),
                LOOK_EVERY
            );
        }
        // From the last of those on, a day like any other, not one that
        // waits for the time the clock showed at first.
        let back = start - 4 * 24 * HOUR_MS;
        assert_eq!(updates.until_next_look(back + 23 * HOUR_MS), HOUR);
        assert_eq!(updates.until_next_look(back + 24 * HOUR_MS), Duration::ZERO);
        Ok(())
    }

    #[test]
    fn an_update_keeps_the_time_of_the_last_look() -> Result<(), UpdateError> {
        let data = tempfile::tempdir()?;
        let updates = Updates::in_dir(data.path());
        updates.looked(5)?;
        updates.keep(INSTALLER, SIGNATURE, PUBLIC_KEY, "0.2.0")?;
        updates.write(
            "trying.json",
            &Trying {
                from: "0.1.0".into(),
                to: "0.2.0".into(),
            },
        )?;
        updates.started("0.2.0");
        updates.tidy("0.2.0");
        assert_eq!(updates.until_next_look(5), LOOK_EVERY);
        Ok(())
    }

    #[test]
    fn a_copy_that_was_not_installed_is_left_alone() -> io::Result<()> {
        let data = tempfile::tempdir()?;
        let updates = Updates::in_dir(data.path());
        let exe = data.path().join(DOCK_EXE);
        fs::write(&exe, "")?;
        assert!(matches!(
            updates.prepare(&exe, "0.1.0", PUBLIC_KEY),
            Err(UpdateError::NotInstalled)
        ));
        Ok(())
    }

    /// The whole hand-over, with shell scripts for programs.
    #[cfg(unix)]
    mod hand_over {
        use super::*;
        use std::os::unix::fs::PermissionsExt;
        use std::sync::{Mutex, MutexGuard, PoisonError};

        const QUICK: Patience = Patience {
            install: Duration::from_secs(10),
            start: Duration::from_millis(1500),
            files: Duration::from_secs(1),
            look: Duration::from_millis(10),
        };

        /// One hand-over at a time. A script can't be run while any process
        /// holds it open for writing, and a child forked by another test
        /// holds every file this process has open until it execs: running
        /// one then fails with "Text file busy", and moving the file aside
        /// doesn't help, as it is the same file. These are the only tests
        /// here that start processes on Linux, so in turn none can be
        /// forked while another writes.
        static ALONE: Mutex<()> = Mutex::new(());

        struct Pc {
            dir: tempfile::TempDir,
            updates: Updates,
            _alone: MutexGuard<'static, ()>,
        }

        fn script(path: &Path, lines: &str) -> io::Result<()> {
            fs::write(path, format!("#!/bin/sh\n{lines}\n"))?;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        }

        impl Pc {
            /// A PC on 0.1.0 whose update installs a dock that runs `new`.
            fn new(new: &str, installer_ends: &str) -> Result<Self, UpdateError> {
                // A test that failed while it held it leaves nothing behind
                // that the next one needs.
                let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
                let dir = tempfile::tempdir()?;
                let program = dir.path().join("program");
                let data = dir.path().join("data");
                fs::create_dir_all(&program)?;
                fs::create_dir_all(&data)?;
                fs::write(program.join(UNINSTALL_EXE), "")?;
                for file in USER_FILES {
                    fs::write(data.join(file), "old")?;
                }
                fs::write(data.join("taskbar-journal.json"), "old")?;
                let log = dir.path().join("log");
                let log = log.display();
                script(&program.join(DOCK_EXE), &format!("echo old dock >> {log}"))?;
                script(
                    &program.join(WATCHDOG_EXE),
                    &format!("echo old watchdog $1 >> {log}"),
                )?;
                let updates = Updates::in_dir(&data);
                updates.keep(INSTALLER, SIGNATURE, PUBLIC_KEY, "0.2.0")?;
                updates.prepare(&program.join(DOCK_EXE), "0.1.0", PUBLIC_KEY)?;
                let payload = dir.path().join("payload");
                let trying = updates.root().join("trying.json");
                script(
                    &payload,
                    &new.replace("$TRYING", &trying.display().to_string()),
                )?;
                // In place of the checked one, now that it was checked.
                script(
                    &updates.installer(),
                    &format!(
                        "echo installer $1 $2 >> {log}\n\
                         for file in {DOCK_EXE} {WATCHDOG_EXE}; do cp {} {}/$file; done\n\
                         for file in {} taskbar-journal.json; do echo new > {}/$file; done\n\
                         {installer_ends}",
                        payload.display(),
                        program.display(),
                        USER_FILES.join(" "),
                        data.display(),
                    ),
                )?;
                Ok(Self {
                    dir,
                    updates,
                    _alone: alone,
                })
            }

            fn guard(&self) -> Outcome {
                guard(
                    &self.updates,
                    &self.dir.path().join("program"),
                    QUICK,
                    || true,
                )
            }

            fn kept(&self, file: &str) -> io::Result<String> {
                fs::read_to_string(self.updates.data.join(file))
            }

            fn log(&self) -> io::Result<String> {
                fs::read_to_string(self.dir.path().join("log"))
            }

            /// The old dock is started and left to itself.
            fn wait_for(&self, line: &str) -> io::Result<String> {
                for _ in 0..200 {
                    if self.log()?.contains(line) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                self.log()
            }

            fn assert_old_version_is_back(&self, installed: bool) -> io::Result<()> {
                assert_eq!(
                    self.wait_for("old dock")?,
                    "installer /P /UPDATE\nold watchdog --restore\nold dock\n"
                );
                for file in USER_FILES {
                    assert_eq!(self.kept(file)?, "old", "{file}");
                }
                // It says how the taskbar is now, not how it was.
                assert_eq!(self.kept("taskbar-journal.json")?, "new\n");
                assert_eq!(
                    self.updates.failed(),
                    Some(Failed {
                        version: "0.2.0".into(),
                        installed,
                    })
                );
                Ok(())
            }
        }

        #[test]
        fn the_new_version_starts() -> Result<(), UpdateError> {
            let pc = Pc::new("rm \"$TRYING\"; sleep 5", "exit 0")?;
            assert_eq!(pc.guard(), Outcome::Updated);
            assert_eq!(pc.log()?, "installer /P /UPDATE\n");
            for file in USER_FILES {
                assert_eq!(pc.kept(file)?, "new\n", "{file}");
            }
            assert_eq!(pc.updates.failed(), None);
            pc.updates.tidy("0.2.0");
            assert!(!pc.updates.root().join("previous").exists());
            assert!(!pc.updates.root().join(GUARD_EXE).exists());
            Ok(())
        }

        #[test]
        fn a_new_version_that_crashes_is_rolled_back() -> Result<(), UpdateError> {
            let pc = Pc::new("exit 3", "exit 0")?;
            assert_eq!(pc.guard(), Outcome::RolledBack);
            pc.assert_old_version_is_back(true)?;
            assert_eq!(pc.updates.ready("0.1.0"), None);
            Ok(())
        }

        /// KD-075: the link of a removed calendar that couldn't be deleted
        /// has a mark beside it. The new version deletes both, then crashes.
        #[test]
        fn a_removed_calendar_does_not_come_back_with_the_old_version() -> Result<(), UpdateError> {
            let pc = Pc::new("exit 3", "rm \"${0%/update/*}\"/calendar.*; exit 0")?;
            let data = &pc.updates.data;
            fs::write(data.join(kept_link::MARK), "")?;
            fs::write(
                data.join(kept_link::FILE),
                r#"{"link":"https://fieldnote.example/a.ics"}"#,
            )?;
            assert_eq!(pc.guard(), Outcome::RolledBack);
            assert!(data.join(kept_link::MARK).exists());
            let kept = kept_link::KeptLink::in_dir(data.clone());
            assert_eq!(kept.load(), (None, None));
            assert!(!data.join(kept_link::FILE).exists());
            Ok(())
        }

        #[test]
        fn a_new_version_that_hangs_is_ended_and_rolled_back() -> Result<(), UpdateError> {
            let pc = Pc::new("exec sleep 60", "exit 0")?;
            assert_eq!(pc.guard(), Outcome::RolledBack);
            pc.assert_old_version_is_back(true)?;
            Ok(())
        }

        #[test]
        fn an_installer_that_fails_half_way_is_undone_and_can_be_tried_again()
        -> Result<(), UpdateError> {
            let pc = Pc::new("rm \"$TRYING\"", "exit 2")?;
            assert_eq!(pc.guard(), Outcome::RolledBack);
            pc.assert_old_version_is_back(false)?;
            assert_eq!(pc.updates.ready("0.1.0").as_deref(), Some("0.2.0"));
            Ok(())
        }

        #[test]
        fn a_dock_that_does_not_quit_is_left_alone() -> Result<(), UpdateError> {
            let pc = Pc::new("exit 0", "exit 0")?;
            let program = pc.dir.path().join("program");
            assert_eq!(
                guard(&pc.updates, &program, QUICK, || false),
                Outcome::NothingDone
            );
            assert!(pc.log().is_err(), "nothing ran");
            assert_eq!(pc.updates.ready("0.1.0").as_deref(), Some("0.2.0"));
            Ok(())
        }

        #[test]
        fn the_new_version_says_it_started_once() -> Result<(), UpdateError> {
            let pc = Pc::new("exit 0", "exit 0")?;
            pc.updates.started("0.2.0");
            assert!(!pc.updates.root().join("trying.json").exists());
            assert!(!pc.updates.root().join("ready").exists());
            pc.updates.started("0.2.0");
            Ok(())
        }
    }
}
