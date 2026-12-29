//! Asks the engine over its named pipe. Every question has a time limit: an
//! engine that is starting takes a call and doesn't answer it.

use std::io::ErrorKind;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

use super::answer::{Answer, parse};

/// Where an engine listens: Docker's own place, which most others use too,
/// and Docker Desktop's when that one is switched off.
const PLACES: [&str; 2] = [
    r"\\.\pipe\docker_engine",
    r"\\.\pipe\dockerDesktopLinuxEngine",
];
const LIMIT: Duration = Duration::from_secs(3);
/// More is no answer to a question asked here.
const MOST: usize = 8 * 1024 * 1024;
/// `ERROR_PIPE_BUSY`: every end is taken, try again in a moment.
const BUSY: i32 = 231;

/// Where the engine is.
#[derive(Clone, Copy)]
pub struct Pipe(&'static str);

impl Pipe {
    pub async fn find() -> Option<Self> {
        for place in PLACES {
            if open(place).await.is_some() {
                return Some(Self(place));
            }
        }
        None
    }

    /// The body of a good answer.
    pub async fn get(self, path: &str) -> Option<Vec<u8>> {
        tokio::time::timeout(LIMIT, ask(self.0, path)).await.ok()?
    }
}

async fn open(place: &str) -> Option<NamedPipeClient> {
    for _ in 0..10 {
        match ClientOptions::new().open(place) {
            Ok(pipe) => return Some(pipe),
            Err(err) if err.raw_os_error() == Some(BUSY) => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            // None there, or not for this user.
            Err(_) => return None,
        }
    }
    None
}

async fn ask(place: &str, path: &str) -> Option<Vec<u8>> {
    let mut pipe = open(place).await?;
    let question = format!("GET {path} HTTP/1.1\r\nHost: docker\r\nConnection: close\r\n\r\n");
    pipe.write_all(question.as_bytes()).await.ok()?;
    let mut answer = Vec::new();
    let mut part = vec![0; 16 * 1024];
    loop {
        let ended = match pipe.read(&mut part).await {
            Ok(0) => true,
            Ok(read) => {
                answer.extend_from_slice(part.get(..read)?);
                false
            }
            // How a pipe says that the other side is done.
            Err(err) if err.kind() == ErrorKind::BrokenPipe => true,
            Err(_) => return None,
        };
        match parse(&answer, ended) {
            Answer::Whole(200, body) => return Some(body),
            Answer::More if answer.len() < MOST => {}
            _ => return None,
        }
    }
}
