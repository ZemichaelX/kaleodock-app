//! Matching and ranking for Start search: which apps and windows a query
//! finds, best first. Pure, so it is tested on any OS.
//!
//! Text is compared folded ([`fold`]): lower case, with the accents of
//! Latin letters taken off, so `cafe` finds "Café" and `ZOOM` finds
//! "Zoom". A name matches a query, best first:
//!
//! 1. the whole name ([`Rank::Exact`]);
//! 2. the name starts with it ([`Rank::Prefix`]);
//! 3. a word of the name starts with it (`code` in "Visual Studio Code");
//! 4. each word of the query starts a word of the name (`vis co`);
//! 5. its words' first letters start with it (`vsc`);
//! 6. it is anywhere in the name (`tudi`).
//!
//! Ties go to the shorter name, then to the name in alphabetical order.

use std::cmp::Ordering;

/// How well a name matches, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Exact,
    Prefix,
    WordPrefix,
    AllWords,
    Initials,
    Substring,
}

/// `text` in lower case with the accents of Latin letters taken off.
/// Letters without a plain form (ß, æ, ø) become their usual spelling.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match plain(c) {
            Some(plain) => out.push_str(plain),
            None => out.push(c),
        }
    }
    out
}

/// The unaccented spelling of a lower-case Latin letter, if it has accents.
fn plain(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ŏ' | 'ő' | 'ø' => "o",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'þ' => "th",
        _ => return None,
    })
}

/// The words of folded text: runs of letters and digits.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

/// How `name` matches `query`, both folded ([`fold`]); `None` if it
/// doesn't. A query of only spaces or punctuation matches nothing.
pub fn rank(name: &str, query: &str) -> Option<Rank> {
    let query = query.trim();
    if query.is_empty() || words(query).next().is_none() {
        return None;
    }
    if name == query {
        return Some(Rank::Exact);
    }
    if name.starts_with(query) {
        return Some(Rank::Prefix);
    }
    if words(name).any(|word| word.starts_with(query)) {
        return Some(Rank::WordPrefix);
    }
    let name_words: Vec<&str> = words(name).collect();
    let query_words: Vec<&str> = words(query).collect();
    if query_words.len() > 1
        && query_words
            .iter()
            .all(|part| name_words.iter().any(|word| word.starts_with(part)))
    {
        return Some(Rank::AllWords);
    }
    if query_words.len() == 1 && query.chars().count() > 1 {
        let initials: String = name_words
            .iter()
            .filter_map(|word| word.chars().next())
            .collect();
        if initials.starts_with(query) {
            return Some(Rank::Initials);
        }
    }
    name.contains(query).then_some(Rank::Substring)
}

/// A name to rank: as shown, and folded.
pub trait Named {
    /// The folded name ([`fold`]).
    fn folded(&self) -> &str;
}

/// The indexes of `items` that match `query` (not folded yet), best first,
/// at most `limit`.
pub fn best<T: Named>(items: &[T], query: &str, limit: usize) -> Vec<usize> {
    let query = fold(query);
    let mut found: Vec<(Rank, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| rank(item.folded(), &query).map(|rank| (rank, at)))
        .collect();
    found.sort_by(|(rank_a, a), (rank_b, b)| {
        rank_a
            .cmp(rank_b)
            .then_with(|| by_name(&items[*a], &items[*b]))
    });
    found.into_iter().take(limit).map(|(_, at)| at).collect()
}

/// Shorter names first, then alphabetical.
fn by_name<T: Named>(a: &T, b: &T) -> Ordering {
    let (a, b) = (a.folded(), b.folded());
    a.chars()
        .count()
        .cmp(&b.chars().count())
        .then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct App(String);

    impl Named for App {
        fn folded(&self) -> &str {
            &self.0
        }
    }

    fn apps(names: &[&str]) -> Vec<App> {
        names.iter().map(|name| App(fold(name))).collect()
    }

    fn found(names: &[&str], query: &str) -> Vec<String> {
        let items = apps(names);
        best(&items, query, 10)
            .into_iter()
            .map(|at| names[at].to_owned())
            .collect()
    }

    #[test]
    fn folds_case_and_accents() {
        assert_eq!(fold("Café"), "cafe");
        assert_eq!(fold("ÉCRAN Ñandú"), "ecran nandu");
        assert_eq!(fold("Straße"), "strasse");
        assert_eq!(fold("Øresund Æble"), "oresund aeble");
        assert_eq!(fold("Пример"), "пример");
        assert_eq!(fold("微信"), "微信");
    }

    #[test]
    fn ranks_in_order() {
        let name = fold("Visual Studio Code");
        assert_eq!(rank(&name, "visual studio code"), Some(Rank::Exact));
        assert_eq!(rank(&name, "vis"), Some(Rank::Prefix));
        assert_eq!(rank(&name, "code"), Some(Rank::WordPrefix));
        assert_eq!(rank(&name, "vis co"), Some(Rank::AllWords));
        assert_eq!(rank(&name, "co vis"), Some(Rank::AllWords));
        assert_eq!(rank(&name, "vsc"), Some(Rank::Initials));
        assert_eq!(rank(&name, "tudi"), Some(Rank::Substring));
        assert_eq!(rank(&name, "zzz"), None);
        assert_eq!(rank(&name, ""), None);
        assert_eq!(rank(&name, "  "), None);
        assert_eq!(rank(&name, "-"), None);
    }

    #[test]
    fn word_prefixes_come_before_substrings() {
        assert_eq!(
            found(&["Notepad++", "Sticky Notes", "Keynote"], "note"),
            ["Notepad++", "Sticky Notes", "Keynote"]
        );
    }

    #[test]
    fn prefixes_of_the_name_come_first() {
        assert_eq!(
            found(
                &["Google Chrome", "Chrome Remote Desktop", "Chromium"],
                "chr"
            ),
            ["Chromium", "Chrome Remote Desktop", "Google Chrome"]
        );
    }

    #[test]
    fn ties_go_to_the_shorter_name_then_the_alphabet() {
        assert_eq!(
            found(&["Paint 3D", "Paint", "Paintbrush", "Paint 2D"], "paint"),
            ["Paint", "Paint 2D", "Paint 3D", "Paintbrush"]
        );
    }

    #[test]
    fn matches_without_case_or_accents() {
        assert_eq!(
            found(&["Café Manager", "Caffeine"], "CAFE"),
            ["Café Manager"]
        );
        assert_eq!(found(&["Résumé Builder"], "resume"), ["Résumé Builder"]);
        assert_eq!(found(&["Resume Builder"], "résumé"), ["Resume Builder"]);
    }

    #[test]
    fn keeps_to_the_limit() {
        let names: Vec<String> = (0..30).map(|n| format!("App {n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let items = apps(&names);
        assert_eq!(best(&items, "app", 8).len(), 8);
    }

    #[test]
    fn nothing_for_nothing() {
        assert!(found(&["Notepad"], "").is_empty());
        assert!(found(&["Notepad"], "qwzx").is_empty());
    }
}
