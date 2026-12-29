//! Finds the link of a video call in a calendar event. Google and Outlook
//! put it in a field of their own; people paste it in the place or the notes.

use super::link::web;
use crate::ical::Event;

/// What a call's address looks like: the end of its host, and one of the
/// starts of its path (none: any page there is a call).
const CALLS: [(&str, &[&str]); 12] = [
    ("zoom.us", &["/j/", "/my/", "/w/", "/s/", "/wc/"]),
    ("zoomgov.com", &["/j/", "/my/"]),
    ("teams.microsoft.com", &["/l/meetup-join/", "/meet/"]),
    ("teams.live.com", &["/meet/"]),
    ("meet.google.com", &[]),
    ("webex.com", &["/meet/", "/join/", "/wbxmjs/"]),
    ("whereby.com", &[]),
    ("meet.jit.si", &[]),
    ("chime.aws", &[]),
    ("join.skype.com", &[]),
    ("facetime.apple.com", &["/join"]),
    ("meet.goto.com", &[]),
];

/// The page that joins the event's call.
#[must_use]
pub fn link(event: &Event) -> Option<String> {
    let own = event.conference.as_deref();
    own.and_then(|text| links(text).next())
        .or_else(|| {
            [&event.location, &event.description]
                .into_iter()
                .flatten()
                .flat_map(|text| links(text))
                .find(|url| is_call(url))
        })
        .and_then(|url| web(&url.replace("&amp;", "&")))
}

/// The https addresses in a text, which may be HTML.
fn links(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("https://").filter_map(|(at, _)| {
        let rest = text.get(at..)?;
        let ends = |next: char| {
            next.is_whitespace() || next.is_control() || matches!(next, '"' | '\'' | '<' | '>')
        };
        let url = rest.split(ends).next()?;
        Some(url.trim_end_matches(['.', ',', ';', ')', ']']))
    })
}

fn is_call(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    // Only the site's front page: a mention, not a call.
    if path.trim_matches('/').is_empty() {
        return false;
    }
    CALLS.iter().any(|(site, paths)| {
        let there = host
            .strip_suffix(site)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'));
        there && (paths.is_empty() || paths.iter().any(|start| path.contains(start)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(conference: Option<&str>, location: Option<&str>, notes: Option<&str>) -> Event {
        Event {
            uid: "1".into(),
            title: "Call".into(),
            start_ms: 0,
            end_ms: 1,
            all_day: false,
            location: location.map(str::to_owned),
            description: notes.map(str::to_owned),
            conference: conference.map(str::to_owned),
            guests: Vec::new(),
        }
    }

    #[test]
    fn takes_the_calendars_own_field_first() {
        let meet = "https://meet.google.com/abc-defg-hij";
        assert_eq!(
            link(&event(
                Some(meet),
                Some("https://example.zoom.us/j/1"),
                None
            ))
            .as_deref(),
            Some(meet)
        );
        // Their own field may name a service this list doesn't know.
        assert_eq!(
            link(&event(Some("https://calls.example/1"), None, None)).as_deref(),
            Some("https://calls.example/1")
        );
        assert_eq!(link(&event(Some("tel:+1"), None, None)), None);
    }

    #[test]
    fn finds_a_call_people_pasted() {
        for (text, found) in [
            (
                "Room 4 (https://example.zoom.us/j/123?pwd=a.1), bring notes",
                "https://example.zoom.us/j/123?pwd=a.1",
            ),
            (
                "<p>Join <a href=\"https://zoom.us/j/9?a=1&amp;b=2\">here</a></p>",
                "https://zoom.us/j/9?a=1&b=2",
            ),
            (
                "Agenda: https://docs.example/a\nJoin<https://teams.microsoft.com/l/meetup-join/19%3a/0>\n\
                 https://teams.microsoft.com/meetingOptions/?a=b",
                "https://teams.microsoft.com/l/meetup-join/19%3a/0",
            ),
            (
                "Find your number: https://zoom.us/u/ab. Meet: https://meet.google.com/abc.",
                "https://meet.google.com/abc",
            ),
        ] {
            assert_eq!(
                link(&event(None, None, Some(text))).as_deref(),
                Some(found),
                "{text}"
            );
        }
    }

    #[test]
    fn leaves_other_pages_alone() {
        for text in [
            "https://zoom.us/u/abc",
            "https://zoom.us",
            "https://meet.google.com/",
            "http://zoom.us/j/1",
            "https://notzoom.us/j/1",
            "https://zoom.us.example/j/1",
            "https://example.com/?to=https",
            "https://other.example\\.zoom.us/j/1",
            "https://other.example@zoom.us/j/1",
            "Brunch",
        ] {
            assert_eq!(link(&event(None, Some(text), None)), None, "{text}");
        }
    }
}
