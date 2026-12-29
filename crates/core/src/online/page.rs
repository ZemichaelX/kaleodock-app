//! What Read later keeps of a web page: its title, whose it is and how long
//! it takes to read. The page itself isn't kept.

use super::feed::{host, plain, tags};

/// Words a minute, an adult's usual pace for articles.
const PACE: usize = 230;
/// Fewer words than this are a menu or a login, not something to read.
const FEWEST: usize = 80;
/// Elements whose words aren't the article's.
const ASIDE: [&str; 12] = [
    "script", "style", "noscript", "template", "svg", "nav", "header", "footer", "aside", "form",
    "button", "figure",
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    /// Empty when the page doesn't say.
    pub title: String,
    pub site: String,
    /// `None` when there is no article to time.
    pub minutes: Option<u32>,
}

/// Reads the page at `url`.
#[must_use]
pub fn read(html: &str, url: &str) -> Page {
    let named = |wanted: &str| {
        tags(html, "meta").find_map(|tag| {
            let mut content = None;
            let mut is = false;
            for one in tag.html_attributes().flatten() {
                match one.key.as_ref().to_ascii_lowercase().as_str() {
                    "property" | "name" => is = one.value == wanted,
                    "content" => content = Some(plain(&one.value)),
                    _ => {}
                }
            }
            content.filter(|text| is && !text.is_empty())
        })
    };
    let lower = html.to_ascii_lowercase();
    let title = named("og:title")
        .or_else(|| inside(html, &lower, "title").map(plain))
        .unwrap_or_default();
    let article = ["article", "main", "body"]
        .into_iter()
        .find_map(|name| Some((inside(html, &lower, name)?, inside(&lower, &lower, name)?)));
    let words = article.map_or(0, |(text, lower)| count(text, lower));
    Page {
        title,
        site: named("og:site_name").unwrap_or_else(|| host(url).to_owned()),
        minutes: (words >= FEWEST)
            .then(|| u32::try_from(words.div_ceil(PACE)).ok())
            .flatten(),
    }
}

/// Where `<name …>` starts at or after `from`, in lower case HTML.
fn opens(lower: &str, name: &str, from: usize) -> Option<usize> {
    let mut at = from;
    loop {
        at += lower.get(at..)?.find('<')?;
        let rest = lower.get(at + 1..)?;
        let ends = |next: char| next.is_ascii_whitespace() || matches!(next, '>' | '/');
        if rest
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with(ends))
        {
            return Some(at);
        }
        at += 1;
    }
}

/// What is between the first `<name>` and the last `</name>`, of `html` or
/// anything as long.
fn inside<'a>(html: &'a str, lower: &str, name: &str) -> Option<&'a str> {
    let open = opens(lower, name, 0)?;
    let start = open + lower.get(open..)?.find('>')? + 1;
    let end = format!("</{name}");
    let rest = lower.get(start..)?;
    // A page has one title, but can hold articles within its article.
    let end = if name == "title" {
        rest.find(&end)
    } else {
        rest.rfind(&end)
    };
    html.get(start..end.map_or(html.len(), |end| start + end))
}

/// The words of an article, without what stands around it.
fn count(text: &str, lower: &str) -> usize {
    let mut words = 0;
    let mut at = 0;
    while let Some(tag) = lower.get(at..).and_then(|rest| rest.find('<')) {
        let tag = at + tag;
        words += text
            .get(at..tag)
            .map_or(0, |part| part.split_whitespace().count());
        let name: &str = lower
            .get(tag + 1..)
            .and_then(|rest| {
                rest.split(|next: char| !next.is_ascii_alphanumeric())
                    .next()
            })
            .unwrap_or_default();
        let past = |from: usize, what: &str| {
            let found = lower.get(from..).and_then(|rest| rest.find(what));
            found.map_or(lower.len(), |found| from + found)
        };
        at = if ASIDE.contains(&name) {
            past(past(tag, &format!("</{name}")), ">") + 1
        } else {
            past(tag, ">") + 1
        };
    }
    words
        + text
            .get(at..)
            .map_or(0, |rest| rest.split_whitespace().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://www.type.example/serif";

    #[test]
    fn times_the_article_and_nothing_else() {
        let words = "word ".repeat(12 * PACE - 5);
        let html = format!(
            "<!DOCTYPE html><html><head><title>Serif | Notes</title>
             <meta property=\"og:title\" content=\"How serif headlines came back &amp; why\">
             <meta content='Notes on Type' property='og:site_name'></head>
             <body><nav>{words}</nav><ARTICLE class=a><header>By Mara</header><h1>How serif</h1><p>{words}</p>
             <script>if (a<b) {{ {words} }}</script></ARTICLE><footer>{words}</footer></body></html>"
        );
        assert_eq!(
            read(&html, URL),
            Page {
                title: "How serif headlines came back & why".into(),
                site: "Notes on Type".into(),
                minutes: Some(12),
            }
        );
    }

    #[test]
    fn does_without_what_a_page_leaves_out() {
        assert_eq!(
            read("<title>\n Sign &#105;n </title><body>Please sign in", URL),
            Page {
                title: "Sign in".into(),
                site: "type.example".into(),
                minutes: None,
            }
        );
        for odd in [
            "",
            "<",
            "<body",
            "<body><script>never ends",
            "é<bodyé>",
            "</title><title",
        ] {
            assert_eq!(read(odd, URL).minutes, None, "{odd}");
        }
    }
}
