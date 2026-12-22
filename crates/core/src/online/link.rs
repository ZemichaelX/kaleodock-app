//! Which addresses may go to the user's browser. They end up in
//! `ShellExecuteExW`, which opens whatever it is given.

/// Nothing a real address holds: a quote or a space could end the address
/// and begin something else on a browser's command line.
fn clean(url: &str) -> bool {
    url.len() <= 2_048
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

#[cfg(test)]
mod tests {
    use super::*;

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
