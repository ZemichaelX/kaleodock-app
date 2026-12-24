//! Downloads one wallpaper the user picked and that isn't on the PC: from
//! the release only, to a file of its own, checked before it gets its name.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::library::File as Listed;

/// GitHub's file hosts: a release answers with a redirect to one of them.
const FILE_HOSTS: [&str; 2] = [
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];
/// Redirects followed for one file.
const HOPS: usize = 3;
/// What a file is called until it is whole and checked.
const PARTIAL: &str = "part";

/// The answer to one GET.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    /// The `Location` header of a redirect.
    pub location: Option<String>,
}

/// One GET at a time: `win::http` in the app, a stand-in in the tests.
pub trait Web {
    /// GETs `url` and follows no redirect. A 200's body goes to `take` in
    /// pieces; once that says no, the rest is let go of.
    ///
    /// # Errors
    /// When the host can't be reached or the answer breaks off.
    fn get(&mut self, url: &str, take: &mut dyn FnMut(&[u8]) -> bool) -> Result<Answer, Unreached>;
}

/// The host wasn't reached, or the answer broke off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreached;

/// Why a wallpaper didn't come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error("not reached")]
    Offline,
    /// GitHub asks for fewer requests.
    #[error("too many requests")]
    Busy,
    /// Not there, sent elsewhere, or not the file the list describes.
    #[error("not the wallpaper")]
    Wrong,
    #[error("not saved")]
    Disk,
}

/// A hash as the list has it.
#[must_use]
pub fn hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Whether the file at `path` is exactly the one the list describes.
///
/// # Errors
/// It can't be read, which says nothing about it.
pub fn right(one: &Listed, path: &Path) -> io::Result<bool> {
    // The size first: it bounds what is read.
    Ok(fs::metadata(path)?.len() == one.bytes && hash(&fs::read(path)?) == one.sha256)
}

/// Whether a redirect goes to one of GitHub's file hosts, over https.
fn allowed(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(host, _)| FILE_HOSTS.contains(&host))
}

/// Downloads `one` from the release into `dir`. `progress` hears the bytes so
/// far. A file that isn't exactly what the list says is deleted.
///
/// # Errors
/// [`Failure`]; nothing is left behind then.
pub fn fetch(
    web: &mut dyn Web,
    one: &Listed,
    dir: &Path,
    progress: &mut dyn FnMut(u64),
) -> Result<PathBuf, Failure> {
    fs::create_dir_all(dir).map_err(|_| Failure::Disk)?;
    let partial = dir.join(format!("{}.{PARTIAL}", one.file));
    let done = write(web, one, &partial, progress).and_then(|()| {
        let path = dir.join(&one.file);
        fs::rename(&partial, &path).map_err(|_| Failure::Disk)?;
        Ok(path)
    });
    if done.is_err() {
        let _ = fs::remove_file(&partial);
    }
    done
}

fn write(
    web: &mut dyn Web,
    one: &Listed,
    partial: &Path,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Failure> {
    let mut url = one.address();
    for _ in 0..=HOPS {
        let mut file = File::create(partial).map_err(|_| Failure::Disk)?;
        let mut hash = Sha256::new();
        let mut bytes = 0;
        let mut stopped = None;
        let answer = web.get(&url, &mut |piece| {
            bytes += piece.len() as u64;
            hash.update(piece);
            if bytes > one.bytes {
                stopped = Some(Failure::Wrong);
            } else if file.write_all(piece).is_err() {
                stopped = Some(Failure::Disk);
            } else {
                progress(bytes);
            }
            stopped.is_none()
        });
        if let Some(why) = stopped {
            return Err(why);
        }
        match answer.map_err(|Unreached| Failure::Offline)? {
            Answer { status: 200, .. } => {
                if bytes != one.bytes || hex(&hash.finalize()) != one.sha256 {
                    return Err(Failure::Wrong);
                }
                return file.sync_all().map_err(|_| Failure::Disk);
            }
            Answer {
                status: 301 | 302 | 303 | 307 | 308,
                location: Some(next),
            } if allowed(&next) => url = next,
            Answer {
                status: 403 | 429, ..
            } => return Err(Failure::Busy),
            Answer {
                status: 500..=599, ..
            } => return Err(Failure::Offline),
            Answer { .. } => return Err(Failure::Wrong),
        }
    }
    Err(Failure::Wrong)
}

/// Deletes what a download that never ended left, at the start.
pub fn tidy(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.path().extension().is_some_and(|kind| kind == PARTIAL) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use std::collections::HashMap;

    use super::*;

    const ADDRESS: &str =
        "https://github.com/ZemichaelX/kaleodock-releases/releases/download/wallpapers-v1/a-1.jpg";
    const FILES: &str = "https://release-assets.githubusercontent.com/a?sig=1";

    enum Reply {
        Body(u16, Vec<u8>),
        To(&'static str),
        Breaks(Vec<u8>),
    }

    #[derive(Default)]
    struct Fake {
        replies: HashMap<&'static str, Reply>,
        asked: Vec<String>,
    }

    impl Web for Fake {
        fn get(
            &mut self,
            url: &str,
            take: &mut dyn FnMut(&[u8]) -> bool,
        ) -> Result<Answer, Unreached> {
            self.asked.push(url.to_owned());
            let answer = |status, location: Option<&str>| Answer {
                status,
                location: location.map(str::to_owned),
            };
            match self.replies.get(url).ok_or(Unreached)? {
                Reply::To(next) => Ok(answer(302, Some(next))),
                Reply::Body(status, body) => {
                    if *status == 200 {
                        let _ = body.chunks(4).all(take);
                    }
                    Ok(answer(*status, None))
                }
                Reply::Breaks(body) => {
                    take(body);
                    Err(Unreached)
                }
            }
        }
    }

    const PICTURE: &[u8] = b"a picture of some length";

    fn one() -> Listed {
        Listed {
            file: "a-1.jpg".into(),
            bytes: PICTURE.len() as u64,
            sha256: hash(PICTURE),
        }
    }

    fn with(replies: impl IntoIterator<Item = (&'static str, Reply)>) -> Fake {
        Fake {
            replies: replies.into_iter().collect(),
            asked: Vec::new(),
        }
    }

    /// The outcome, and the names left in the folder.
    fn run(web: &mut Fake) -> (Result<(), Failure>, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let into = dir.path().join("wallpapers");
        let done = fetch(web, &one(), &into, &mut |_| ()).map(|path| {
            assert_eq!(fs::read(&path).unwrap(), PICTURE);
            assert_eq!(path, into.join("a-1.jpg"));
        });
        let left = fs::read_dir(&into)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        (done, left)
    }

    #[test]
    fn it_follows_the_release_to_the_file() {
        let mut web = with([
            (ADDRESS, Reply::To(FILES)),
            (FILES, Reply::Body(200, PICTURE.to_vec())),
        ]);
        assert_eq!(run(&mut web), (Ok(()), vec!["a-1.jpg".to_owned()]));
        assert_eq!(web.asked, [ADDRESS, FILES]);
    }

    #[test]
    fn it_tells_how_far_it_is() {
        let mut web = with([(ADDRESS, Reply::Body(200, PICTURE.to_vec()))]);
        let dir = tempfile::tempdir().unwrap();
        let mut heard = Vec::new();
        fetch(&mut web, &one(), dir.path(), &mut |bytes| {
            heard.push(bytes);
        })
        .unwrap();
        assert_eq!(heard, [4, 8, 12, 16, 20, 24]);
    }

    #[test]
    fn it_goes_nowhere_else() {
        for elsewhere in [
            "https://example.com/a",
            "http://release-assets.githubusercontent.com/a",
            "https://release-assets.githubusercontent.com.example.com/a",
            "https://release-assets.githubusercontent.com@example.com/a",
            "https://release-assets.githubusercontent.com:81/a",
            "https://release-assets.githubusercontent.com",
            "/a",
        ] {
            let mut web = with([
                (ADDRESS, Reply::To(elsewhere)),
                (elsewhere, Reply::Body(200, PICTURE.to_vec())),
            ]);
            assert_eq!(run(&mut web), (Err(Failure::Wrong), vec![]), "{elsewhere}");
            assert_eq!(web.asked, [ADDRESS]);
        }
    }

    #[test]
    fn it_does_not_go_round_for_ever() {
        let mut web = with([(ADDRESS, Reply::To(FILES)), (FILES, Reply::To(FILES))]);
        assert_eq!(run(&mut web), (Err(Failure::Wrong), vec![]));
        assert_eq!(web.asked.len(), 4);
    }

    #[test]
    fn what_is_not_the_picture_is_deleted() {
        let mut other = PICTURE.to_vec();
        other[3] ^= 1;
        let mut longer = PICTURE.to_vec();
        longer.extend_from_slice(b"and more, and more");
        for body in [other, longer, PICTURE[..9].to_vec(), Vec::new()] {
            let mut web = with([(ADDRESS, Reply::Body(200, body))]);
            assert_eq!(run(&mut web), (Err(Failure::Wrong), vec![]));
        }
    }

    #[test]
    fn a_refusal_says_why() {
        for (status, why) in [
            (403, Failure::Busy),
            (429, Failure::Busy),
            (404, Failure::Wrong),
            (302, Failure::Wrong),
            (503, Failure::Offline),
        ] {
            let mut web = with([(ADDRESS, Reply::Body(status, Vec::new()))]);
            assert_eq!(run(&mut web), (Err(why), vec![]), "{status}");
        }
        assert_eq!(run(&mut with([])), (Err(Failure::Offline), vec![]));
        let mut web = with([(ADDRESS, Reply::Breaks(PICTURE[..9].to_vec()))]);
        assert_eq!(run(&mut web), (Err(Failure::Offline), vec![]));
    }

    #[test]
    fn a_download_that_never_ended_is_tidied_up() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a-1.jpg.part"), "half").unwrap();
        fs::write(dir.path().join("b-1.jpg"), "whole").unwrap();
        tidy(dir.path());
        assert!(!dir.path().join("a-1.jpg.part").exists());
        assert!(dir.path().join("b-1.jpg").exists());
        tidy(&dir.path().join("gone"));
    }
}
