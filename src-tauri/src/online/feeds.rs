//! RSS feed, Headlines and Read later: the feeds and pages the user
//! follows. No account; what goes to them is
//! `kaleo_core::online::feeds_service`.

use kaleo_core::online::feeds_service::{Followed, Found, Saved, Stories, Told};
use serde::Serialize;
use specta::Type;

use super::{OnlineHealth, ms};

/// The feeds of one widget, together.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FeedStories {
    /// How each feed asked about is doing.
    pub feeds: Vec<FeedHealth>,
    /// Newest first; those without a date come last.
    pub stories: Vec<FeedStory>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FeedHealth {
    pub url: String,
    pub health: OnlineHealth,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FeedStory {
    pub title: String,
    pub link: String,
    /// The feed's own name.
    pub source: String,
    /// Its place in `feeds`.
    pub feed: u32,
    /// ms since 1970, when the feed says.
    pub at: Option<f64>,
}

impl From<Stories> for FeedStories {
    fn from(stories: Stories) -> Self {
        Self {
            feeds: stories
                .feeds
                .into_iter()
                .map(|Followed { url, health }| FeedHealth {
                    url,
                    health: health.into(),
                })
                .collect(),
            stories: stories.stories.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<Told> for FeedStory {
    fn from(story: Told) -> Self {
        Self {
            title: story.title,
            link: story.link,
            source: story.source,
            feed: u32::try_from(story.feed).unwrap_or(u32::MAX),
            at: story.at.map(ms),
        }
    }
}

/// What an address the user typed led to.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum FeedFound {
    Feed {
        url: String,
        title: String,
    },
    /// Not an address of a web page.
    NoAddress,
    /// The site wasn't reached, or said no.
    NotReached,
    /// A page, without a feed.
    NoFeed,
}

impl From<Found> for FeedFound {
    fn from(found: Found) -> Self {
        match found {
            Found::Feed { url, title } => Self::Feed { url, title },
            Found::NoAddress => Self::NoAddress,
            Found::NotReached => Self::NotReached,
            Found::NoFeed => Self::NoFeed,
        }
    }
}

/// A page to read later.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FeedPage {
    pub url: String,
    /// `None` when the page wasn't reached; empty when it has no title.
    pub title: Option<String>,
    /// Whose page it is.
    pub site: Option<String>,
    /// How long it takes to read; `None` when there is no article.
    pub minutes: Option<u32>,
}

impl From<Saved> for FeedPage {
    fn from(Saved { url, page }: Saved) -> Self {
        let minutes = page.as_ref().and_then(|page| page.minutes);
        let (title, site) = page.map(|page| (page.title, page.site)).unzip();
        Self {
            url,
            title,
            site,
            minutes,
        }
    }
}

online_reading!(FeedReading, FeedStories);

/// The stories of these feeds, each asked at most every half hour.
#[tauri::command]
#[specta::specta]
pub async fn feed_stories(urls: Vec<String>) -> FeedReading {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || {
            FeedReading::of(FEEDS.stories(&urls), Into::into)
        })
        .await
        .unwrap_or(FeedReading::none())
    }
    #[cfg(not(windows))]
    {
        drop(urls);
        std::future::ready(FeedReading::none()).await
    }
}

/// The feed at an address the user typed, or the one its page names.
#[tauri::command]
#[specta::specta]
pub async fn feed_find(address: String) -> FeedFound {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || FEEDS.find(&address).into())
            .await
            .unwrap_or(FeedFound::NotReached)
    }
    #[cfg(not(windows))]
    {
        drop(address);
        std::future::ready(FeedFound::NotReached).await
    }
}

/// What the page at an address the user typed is called; `None` when it
/// isn't one.
#[tauri::command]
#[specta::specta]
pub async fn feed_page(address: String) -> Option<FeedPage> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || FEEDS.page(&address).map(Into::into))
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    {
        drop(address);
        std::future::ready(None).await
    }
}

/// Opens a story in the browser: http and https pages only.
#[tauri::command]
#[specta::specta]
pub async fn feed_open(url: String) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || FEEDS.open(&url)).await;
    #[cfg(not(windows))]
    {
        drop(url);
        std::future::ready(()).await;
    }
}

/// Windows is back on the network: the next question is asked at once.
#[tauri::command]
#[specta::specta]
pub fn feed_back_online() {
    #[cfg(windows)]
    FEEDS.back_online();
}

#[cfg(windows)]
static FEEDS: kaleo_core::online::feeds_service::Feeds =
    kaleo_core::online::feeds_service::Feeds::new(
        &kaleo_core::online::windows::WindowsNet,
        &super::parts::Now,
        &windows::Browser,
        super::parts::USER_AGENT,
    );

#[cfg(windows)]
mod windows {
    use kaleo_core::online::Host;

    use crate::online::parts;

    pub struct Browser;

    impl Host for Browser {
        fn open(&self, url: &str) {
            parts::open(url);
        }
        // There is no account.
        fn account_changed(&self) {}
        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            parts::spawn(work);
        }
    }
}
