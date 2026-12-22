//! Which addresses may go to the user's browser. They end up in
//! `ShellExecuteExW`, which opens whatever it is given.

/// The longest address that is opened.
const LONGEST: usize = 2_048;

/// Nothing a real address holds: a quote or a space could end the address
/// and begin something else on a browser's command line.
fn clean(url: &str) -> bool {
    url.len() <= LONGEST
        && !url
            .chars()
            .any(|char| char.is_whitespace() || char.is_control() || matches!(char, '"' | '\\'))
}

/// Whether `url` is a page of `site`, given as `https://github.com/`. With
/// its last slash the host is exactly that one: no user, port or longer
/// name fits before it.
#[must_use]
pub fn on_site(url: &str, site: &str) -> bool {
    site.starts_with("https://") && site.ends_with('/') && url.starts_with(site) && clean(url)
}

/// `url` as a web page's address that may be opened: a story's link, from a
/// feed or a page that anyone may have written. A space, a quote or a
/// backslash after the host is escaped, as a browser does; any other
/// address that isn't plainly a page's gives `None`.
#[must_use]
pub fn web(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // A user name before the host makes one site look like another.
    if host.is_empty() || host.starts_with(['-', '.', ':']) || host.contains('@') || !clean(host) {
        return None;
    }
    let url = url
        .replace(' ', "%20")
        .replace('"', "%22")
        .replace('\\', "%5C");
    clean(&url).then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_storys_link_opens_only_as_a_web_page() {
        let same = |url: &str| assert_eq!(web(url).as_deref(), Some(url));
        same("https://harbor.example/ferry?a=1&b=2#top");
        same("http://old.example");
        same("http://nas.local:8080/feed");
        assert_eq!(
            web("https://a.example/two words\" --flag\\x").as_deref(),
            Some("https://a.example/two%20words%22%20--flag%5Cx")
        );
        for url in [
            "",
            "https://",
            "https:///a",
            "https://?a",
            "https://a.example@b.example/",
            "https://a.example\\@b.example/",
            "https://a b.example/",
            "https://a\"b.example/",
            "https://-a.example/",
            "https://a.example/\n",
            "https://a.example/\u{a0}",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "ms-settings:display",
            "\\\\server\\share",
            "C:\\Windows\\System32\\calc.exe",
        ] {
            assert_eq!(web(url), None, "{url:?}");
        }
        assert_eq!(
            web(&format!("https://a.example/{}", "a".repeat(3_000))),
            None
        );
    }

    #[test]
    fn only_the_sites_own_pages_open() {
        let github = |url| on_site(url, "https://github.com/");
        assert!(github("https://github.com/login/device"));
        assert!(github("https://github.com/pulls?q=is%3Aopen&a=b#c"));
        for url in [
            "http://github.com/login/device",
            "https://github.com",
            "https://github.com.example.org/",
            "https://github.com:8443/",
            "https://github.com@example.org/",
            "https://me@github.com/",
            "https://gist.github.com/",
            "https://example.org/https://github.com/",
            "HTTPS://github.com/",
            " https://github.com/",
            "https://github.com/a b",
            "https://github.com/\"--flag",
            "https://github.com/a\nb",
            "https://github.com/a\0",
            "https://github.com/..\\..\\calc.exe",
            "file:///C:/Windows/System32/calc.exe",
        ] {
            assert!(!github(url), "{url:?}");
        }
        assert!(!github(&format!(
            "https://github.com/{}",
            "a".repeat(3_000)
        )));
        // A site that isn't written whole takes nothing.
        assert!(!on_site(
            "https://github.com.example.org/",
            "https://github.com"
        ));
    }
}
