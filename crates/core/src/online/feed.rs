//! Reads RSS 2.0, RSS 1.0 and Atom feeds, and finds the feed a web page
//! names. Feeds are written by hand and by old software, so whatever can be
//! read is, and what can't is left out.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::outside;
use crate::weather::to_ms;

/// The most stories kept of one feed.
const MOST: usize = 40;
/// Longer titles are cut: no widget has the room.
const LONGEST_TITLE: usize = 300;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Feed {
    pub title: String,
    pub stories: Vec<Story>,
    /// How long the feed asks to be left alone, in minutes.
    pub ttl: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Story {
    pub title: String,
    /// An http or https page.
    pub link: String,
    /// ms since 1970, when the feed says.
    pub at: Option<i64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Title,
    Link,
    Id,
    Published,
    Updated,
    Ttl,
    Skipped,
}

/// The elements that only hold others.
const HOLDERS: [&str; 6] = ["rss", "rdf:RDF", "channel", "feed", "item", "entry"];

fn field(name: &str) -> Field {
    match name {
        "title" => Field::Title,
        "link" => Field::Link,
        "guid" | "id" => Field::Id,
        "pubDate" | "published" | "dc:date" => Field::Published,
        "updated" => Field::Updated,
        "ttl" => Field::Ttl,
        // A picture's title, a story's text, and all the rest.
        _ => Field::Skipped,
    }
}

/// One attribute, without its entities.
fn attribute(tag: &BytesStart<'_>, name: &str) -> Option<String> {
    tag.html_attributes().flatten().find_map(|one| {
        let known = one.key.as_ref().eq_ignore_ascii_case(name);
        known.then(|| entities(&one.value))
    })
}

/// A story, or the feed itself, while it is being read.
#[derive(Default)]
struct Draft {
    title: String,
    link: String,
    id: String,
    published: Option<i64>,
    updated: Option<i64>,
    ttl: Option<i64>,
}

impl Draft {
    fn take(&mut self, field: Field, text: &str) {
        let text = text.trim();
        match field {
            Field::Title if self.title.is_empty() => self.title = plain(text),
            Field::Link if self.link.is_empty() => text.clone_into(&mut self.link),
            Field::Id if self.id.is_empty() => text.clone_into(&mut self.id),
            Field::Published => self.published = self.published.or_else(|| when(text)),
            Field::Updated => self.updated = when(text),
            Field::Ttl => self.ttl = text.parse().ok(),
            _ => {}
        }
    }

    /// Atom's `<link href="…">`: the page, not the feed or a sound file.
    fn atom_link(&mut self, tag: &BytesStart<'_>) {
        let page = attribute(tag, "rel").is_none_or(|rel| rel == "alternate");
        if let (true, true, Some(href)) = (page, self.link.is_empty(), attribute(tag, "href")) {
            self.link = href;
        }
    }

    fn story(self, base: &str) -> Option<Story> {
        // Some feeds give the page's address only as the story's ID.
        let link = if self.link.is_empty() {
            Some(self.id).filter(|id| id.starts_with("http"))
        } else {
            resolve(base, &self.link)
        };
        let title = if self.title.is_empty() {
            "Untitled".to_owned()
        } else {
            self.title
        };
        Some(Story {
            title,
            link: link?,
            at: self.published.or(self.updated),
        })
    }
}

/// Reads a feed that came from `base`; `None` when it isn't one.
#[must_use]
pub fn read(xml: &str, base: &str) -> Option<Feed> {
    let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}').trim_start());
    let config = reader.config_mut();
    config.allow_dangling_amp = true;
    config.allow_unmatched_ends = true;
    config.check_end_names = false;
    let mut feed = Draft::default();
    let mut story: Option<Draft> = None;
    let mut stories = Vec::new();
    let mut known = false;
    // The field being read, how deep in it, and its text so far.
    let mut open: Option<(Field, usize, String)> = None;
    // A fault further on leaves what was read before it.
    while let Ok(event) = reader.read_event() {
        match event {
            Event::Eof => break,
            Event::Start(tag) => {
                if let Some((_, deep, _)) = &mut open {
                    *deep += 1;
                    continue;
                }
                let name = tag.name();
                let name = name.as_ref();
                if !known {
                    known = matches!(name, "rss" | "rdf:RDF" | "feed");
                    if !known {
                        return None;
                    }
                }
                if matches!(name, "item" | "entry") {
                    story = Some(Draft::default());
                } else if !HOLDERS.contains(&name) {
                    let into = story.as_mut().unwrap_or(&mut feed);
                    if name == "link" {
                        into.atom_link(&tag);
                    }
                    open = Some((field(name), 1, String::new()));
                }
            }
            Event::Empty(tag) => {
                if open.is_none() && tag.name().as_ref() == "link" {
                    story.as_mut().unwrap_or(&mut feed).atom_link(&tag);
                }
            }
            Event::End(tag) => {
                if let Some((field, deep, text)) = &mut open {
                    *deep -= 1;
                    if *deep == 0 {
                        story.as_mut().unwrap_or(&mut feed).take(*field, text);
                        open = None;
                    }
                } else if matches!(tag.name().as_ref(), "item" | "entry") {
                    stories.extend(story.take().and_then(|story| story.story(base)));
                    if stories.len() == MOST {
                        break;
                    }
                }
            }
            Event::Text(text) => {
                if let Some((.., so_far)) = &mut open {
                    so_far.push_str(&text.into_inner());
                }
            }
            Event::CData(text) => {
                if let Some((.., so_far)) = &mut open {
                    so_far.push_str(&text.into_inner());
                }
            }
            Event::GeneralRef(name) => {
                if let Some((.., so_far)) = &mut open {
                    so_far.push_str(&entities(&format!("&{};", name.into_inner())));
                }
            }
            _ => {}
        }
    }
    known.then(|| Feed {
        title: if feed.title.is_empty() {
            host(base).to_owned()
        } else {
            feed.title
        },
        stories,
        ttl: feed.ttl,
    })
}

/// "example.com" of an address, without "www.".
#[must_use]
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host)
}

/// `href` as written on the page at `base`; `None` unless it is a web page.
#[must_use]
pub fn resolve(base: &str, href: &str) -> Option<String> {
    let href = href.trim();
    if href.starts_with("https://") || href.starts_with("http://") {
        return Some(href.to_owned());
    }
    let (scheme, rest) = base.split_once("://")?;
    if let Some(rest) = href.strip_prefix("//") {
        return Some(format!("{scheme}://{rest}"));
    }
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let host = path.split('/').next().unwrap_or_default();
    if href.starts_with('/') {
        return Some(format!("{scheme}://{host}{href}"));
    }
    // Another scheme (`javascript:`, `mailto:`), or nothing at all.
    let first = href.split(['/', '?', '#']).next().unwrap_or_default();
    if href.is_empty() || first.contains(':') {
        return None;
    }
    let folder = path.rsplit_once('/').map_or(host, |(folder, _)| folder);
    Some(format!("{scheme}://{folder}/{href}"))
}

/// The feed a web page names in its head.
#[must_use]
pub fn named_by(html: &str, base: &str) -> Option<String> {
    tags(html, "link").find_map(|tag| {
        let is = |name: &str, wanted: &str| {
            attribute(&tag, name).is_some_and(|value| value.to_ascii_lowercase().contains(wanted))
        };
        let feed = is("rel", "alternate")
            && (is("type", "application/rss+xml") || is("type", "application/atom+xml"));
        // Many blogs name a feed of the comments too, after their own.
        (feed && !is("title", "comments"))
            .then(|| resolve(base, &attribute(&tag, "href")?))
            .flatten()
    })
}

/// Every `<name …>` in a web page.
pub(super) fn tags<'a>(html: &'a str, name: &'a str) -> impl Iterator<Item = BytesStart<'a>> {
    html.split('<').filter_map(move |part| {
        let inside = part.split('>').next()?.trim_end_matches('/');
        let named = inside.get(..name.len())?.eq_ignore_ascii_case(name);
        let ends = inside
            .get(name.len()..)?
            .starts_with(|next: char| next.is_ascii_whitespace());
        (named && ends).then(|| BytesStart::from_content(inside, name.len()))
    })
}

/// Text without tags, entities or line breaks, cut to a title's length.
#[must_use]
pub fn plain(text: &str) -> String {
    let mut bare = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let (before, tag) = rest.split_at(at);
        bare.push_str(before);
        let is_tag = tag
            .chars()
            .nth(1)
            .is_some_and(|next| next.is_ascii_alphabetic() || matches!(next, '/' | '!'));
        rest = match tag.find('>') {
            Some(end) if is_tag => &tag[end + 1..],
            _ => {
                bare.push('<');
                &tag[1..]
            }
        };
    }
    bare.push_str(rest);
    let bare = entities(&bare);
    let words: Vec<&str> = bare.split_whitespace().collect();
    let line = outside::words(words.join(" "));
    match line.char_indices().nth(LONGEST_TITLE) {
        Some((at, _)) => format!("{}…", line[..at].trim_end()),
        None => line,
    }
}

/// Puts the characters in place of `&amp;`, `&#8217;` and the like; what
/// isn't one stays.
fn entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let found = rest
            .find(';')
            .filter(|end| *end <= 10)
            .and_then(|end| Some((character(&rest[..end])?, end)));
        if let Some((character, end)) = found {
            out.push(character);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
        }
    }
    out.push_str(rest);
    out
}

fn character(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        return char::from_u32(code.ok()?).filter(|one| !one.is_control() || one.is_whitespace());
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "ndash" => '–',
        "mdash" => '—',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "laquo" => '«',
        "raquo" => '»',
        "hellip" => '…',
        "middot" => '·',
        "bull" => '•',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "euro" => '€',
        "pound" => '£',
        "deg" => '°',
        "times" => '×',
        "eacute" => 'é',
        "egrave" => 'è',
        "agrave" => 'à',
        "ccedil" => 'ç',
        "ntilde" => 'ñ',
        "auml" => 'ä',
        "ouml" => 'ö',
        "uuml" => 'ü',
        "szlig" => 'ß',
        _ => return None,
    })
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// ms since 1970 from "2026-12-21T09:00:00+01:00", as in Atom, or
/// "Mon, 21 Dec 2026 09:00 GMT", as in RSS.
#[must_use]
pub fn when(text: &str) -> Option<i64> {
    let text = text.trim();
    let iso = text.as_bytes().get(4) == Some(&b'-');
    let (year, month, day, rest) = if iso {
        let (date, rest) = text.split_at_checked(10)?;
        let mut parts = date.split('-').map(|part| part.parse::<i64>().ok());
        let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
        (year, month, day, rest.trim_start_matches(['T', 't', ' ']))
    } else {
        let text = text.split_once(',').map_or(text, |(_, rest)| rest).trim();
        let mut parts = text.splitn(4, [' ', '-']).map(str::trim);
        let day = parts.next()?.parse().ok()?;
        let name = parts.next()?.get(..3)?.to_ascii_lowercase();
        let month = MONTHS.iter().position(|known| *known == name)?;
        let year: i64 = parts.next()?.parse().ok()?;
        let year = match year {
            0..50 => year + 2000,
            50..100 => year + 1900,
            _ => year,
        };
        let month = i64::try_from(month).ok()? + 1;
        (year, month, day, parts.next().unwrap_or_default())
    };
    if !(1970..3000).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let end = rest
        .find(|next: char| !next.is_ascii_digit() && !matches!(next, ':' | '.'))
        .unwrap_or(rest.len());
    let (time, zone) = rest.split_at(end);
    let mut time = time.split([':', '.']).map(|part| part.parse().unwrap_or(0));
    let mut next = || time.next().unwrap_or(0_i64);
    let (hour, minute, second) = (next(), next(), next());
    Some(to_ms(year, month, day, hour, minute, second) - offset(zone.trim())? * 60_000)
}

/// A time zone's minutes ahead of UTC.
fn offset(zone: &str) -> Option<i64> {
    let ahead = match zone.chars().next() {
        Some('+') => 1,
        Some('-') => -1,
        _ => {
            return Some(match zone {
                "EST" | "CDT" => -5 * 60,
                "EDT" => -4 * 60,
                "CST" | "MDT" => -6 * 60,
                "MST" | "PDT" => -7 * 60,
                "PST" => -8 * 60,
                "BST" | "CET" => 60,
                "CEST" => 120,
                _ => 0,
            });
        }
    };
    let digits: String = zone.chars().filter(char::is_ascii_digit).take(4).collect();
    let digits: i64 = digits.parse().ok()?;
    Some(ahead * (digits / 100 * 60 + digits % 100))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::http_or_iso_ms;

    const BASE: &str = "https://fieldnote.example/blog/feed.xml";

    fn story(title: &str, link: &str, at: Option<&str>) -> Story {
        Story {
            title: title.into(),
            link: link.into(),
            at: at.and_then(http_or_iso_ms),
        }
    }

    #[test]
    fn reads_rss() {
        let feed = read(include_str!("fixtures/feed-rss.xml"), BASE);
        let Some(feed) = feed else {
            unreachable!("it is a feed")
        };
        assert_eq!(feed.title, "Notes on Type");
        assert_eq!(feed.ttl, Some(90));
        assert_eq!(
            feed.stories.get(..4),
            Some(
                &[
                    story(
                        "A field guide to variable fonts",
                        "https://type.example/variable-fonts",
                        Some("2026-12-21T16:00:00Z")
                    ),
                    story(
                        "Q&A: “small caps” & where they went",
                        "https://type.example/small-caps?a=1&b=2",
                        Some("2026-12-20T22:30:00Z")
                    ),
                    story(
                        "How serif headlines came back",
                        "https://type.example/serif",
                        Some("2026-12-18T08:05:00Z")
                    ),
                    story("Untitled", "https://type.example/only-an-id", None),
                ][..]
            )
        );
        assert_eq!(feed.stories.len(), 4, "one without a page is left out");
    }

    #[test]
    fn reads_atom() {
        let feed = read(include_str!("fixtures/feed-atom.xml"), BASE);
        assert_eq!(
            feed,
            Some(Feed {
                title: "Small Systems".into(),
                ttl: None,
                stories: vec![
                    story(
                        "Why I still keep notes in plain text",
                        "https://small.example/plain-text",
                        Some("2026-12-21T19:00:00Z")
                    ),
                    story(
                        "Notes on keeping a field journal",
                        "https://fieldnote.example/blog/journal",
                        Some("2026-12-17T11:20:30Z")
                    ),
                ],
            })
        );
    }

    #[test]
    fn reads_the_old_rdf_kind() {
        let feed = read(
            r#"<rdf:RDF xmlns:rdf="r" xmlns="http://purl.org/rss/1.0/" xmlns:dc="d"><channel><title>Harbor Post</title></channel><item><title>Ferry</title><link>https://harbor.example/ferry</link><dc:date>2026-12-21T10:00+01:00</dc:date></item></rdf:RDF>"#,
            BASE,
        );
        assert_eq!(
            feed.map(|feed| (feed.title, feed.stories)),
            Some((
                "Harbor Post".into(),
                vec![story(
                    "Ferry",
                    "https://harbor.example/ferry",
                    Some("2026-12-21T09:00:00Z")
                )]
            ))
        );
    }

    #[test]
    fn keeps_what_came_before_a_fault() {
        let broken = "<rss><channel><item><title>Fine</title><link>https://a.example/</link></item><item><title>Cut o";
        let feed = read(broken, BASE);
        assert_eq!(
            feed.map(|feed| (feed.title, feed.stories)),
            Some((
                "fieldnote.example".into(),
                vec![story("Fine", "https://a.example/", None)]
            ))
        );
        for page in [
            "",
            "Not found",
            "{}",
            "<!DOCTYPE html><html><head><title>x</title></head></html>",
            "<opml><body/></opml>",
        ] {
            assert_eq!(read(page, BASE), None, "{page}");
        }
    }

    #[test]
    fn finds_the_feed_a_page_names() {
        let page = r#"<!doctype html><HEAD><link rel=stylesheet href=/a.css><LINK REL="alternate" type="application/rss+xml" title="Comments Feed" href="/comments/feed/">
            <link rel='alternate' type='application/atom+xml' href='atom.xml?a=1&amp;b=2' /></HEAD>"#;
        assert_eq!(
            named_by(page, "https://small.example/blog/"),
            Some("https://small.example/blog/atom.xml?a=1&b=2".into())
        );
        assert_eq!(named_by("<linked rel=alternate>", BASE), None);
    }

    #[test]
    fn follows_addresses_as_a_page_writes_them() {
        let from = |href: &str| resolve("https://www.a.example/b/c?d=/e", href);
        assert_eq!(from("/f").as_deref(), Some("https://www.a.example/f"));
        assert_eq!(from("f/g").as_deref(), Some("https://www.a.example/b/f/g"));
        assert_eq!(from("//b.example/").as_deref(), Some("https://b.example/"));
        assert_eq!(
            from("http://b.example").as_deref(),
            Some("http://b.example")
        );
        assert_eq!(
            resolve("https://a.example", "f").as_deref(),
            Some("https://a.example/f")
        );
        for bad in [
            "javascript:alert(1)",
            "mailto:a@b.example",
            "file:///c:/",
            "",
        ] {
            assert_eq!(from(bad), None, "{bad}");
        }
        assert_eq!(host("https://www.a.example/b"), "a.example");
    }

    #[test]
    fn titles_are_one_plain_line() {
        assert_eq!(
            plain(" <b>Bold</b>\n &amp; 3 < 4 &#8217; &bogus; "),
            "Bold & 3 < 4 ’ &bogus;"
        );
        assert_eq!(plain(&"é".repeat(400)).chars().count(), LONGEST_TITLE + 1);
        assert_eq!(plain("&#0;&#x1F600;"), "&#0;😀");
    }

    #[test]
    fn reads_dates_as_feeds_write_them() {
        let nine = http_or_iso_ms("2026-12-21T09:00:00Z");
        for text in [
            "2026-12-21T09:00:00Z",
            "2026-12-21T10:00:00.123+01:00",
            "2026-12-21 09:00:00",
            "Mon, 21 Dec 2026 09:00:00 GMT",
            "Mon, 21 Dec 2026 04:00:00 EST",
            "21 December 26 14:30 +0530",
            "Mon, 21-Dec-2026 09:00:00 GMT",
        ] {
            assert_eq!(when(text), nine, "{text}");
        }
        assert_eq!(when("2026-12-21"), http_or_iso_ms("2026-12-21T00:00:00Z"));
        for bad in [
            "",
            "yesterday",
            "2026-13-01",
            "Mon, 99 Dec 2026 09:00:00 GMT",
            "é, é é é",
        ] {
            assert_eq!(when(bad), None, "{bad}");
        }
    }
}
