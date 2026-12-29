//! Matching and ranking for Start search: which apps and windows a query
//! finds, best first. Pure, so it is tested on any OS.
//!
//! Text is compared folded ([`fold`]): lower case and without accents, so
//! `cafe` finds "Café" and `ZOOM` finds "Zoom". A name matches a query, best first:
//!
//! 1. the whole name ([`Rank::Exact`]);
//! 2. the name starts with it ([`Rank::Prefix`]);
//! 3. it is the whole name of the program (`cmd` for "Command Prompt");
//! 4. a word of the name starts with it (`code` in "Visual Studio Code");
//! 5. each word of the query starts a word of the name (`vis co`);
//! 6. its words' first letters start with it (`vsc`);
//! 7. it is anywhere in the name (`tudi`).
//!
//! Ties go to the shorter name, then to the name in alphabetical order.

use std::cmp::Ordering;
use std::time::{Duration, Instant};

use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};

/// How well a name matches, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Exact,
    Prefix,
    Program,
    WordPrefix,
    AllWords,
    Initials,
    Substring,
}

/// `text` as every search in Kaleo compares it, so what is typed finds a
/// name however either is written: lower case; without the accents, points
/// and vowel signs that a keyboard may not have; full-width and half-width
/// letters as plain ones; Japanese katakana as
/// hiragana; Turkish i with and without its dot as i; and
/// letters without a plain form (ß, æ, ø) in their usual spelling. It never
/// depends on the PC's language. The pages have the same in
/// `src/language/fold.ts`, and both are tested with one list.
pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let apart = DecomposingNormalizerBorrowed::new_nfkd();
    let together = ComposingNormalizerBorrowed::new_nfc();
    let mut out = String::with_capacity(text.len());
    let letters = apart
        .normalize_iter(text.chars().filter(|c| *c != '™'))
        .flat_map(char::to_lowercase)
        .filter(|c| !is_left_out(*c));
    // A Korean syllable or a Japanese ガ is one letter again.
    for c in together.normalize_iter(letters) {
        match plain(c) {
            Some(plain) => out.push_str(plain),
            None => out.push(hiragana(c)),
        }
    }
    out
}

/// Japanese has two letters for each sound: a name written "メモ帳" is typed
/// "めも" before the keyboard turns it into anything.
fn hiragana(c: char) -> char {
    match c {
        'ァ'..='ヶ' | 'ヽ' | 'ヾ' => char::from_u32(u32::from(c) - 0x60).unwrap_or(c),
        _ => c,
    }
}

/// Marks on a letter, once they stand apart from it: accents, Hebrew points,
/// Arabic vowel signs and its stretched line. And what isn't seen: a soft
/// hyphen, and the marks that turn a line's direction.
const fn is_left_out(c: char) -> bool {
    matches!(
        c,
        '\u{300}'..='\u{36f}'
            | '\u{591}'..='\u{5bd}'
            | '\u{5bf}' | '\u{5c1}' | '\u{5c2}' | '\u{5c4}' | '\u{5c5}' | '\u{5c7}'
            | '\u{610}'..='\u{61a}'
            | '\u{640}'
            | '\u{64b}'..='\u{65f}'
            | '\u{670}'
            | '\u{ad}' | '\u{b7}' | '\u{61c}' | '\u{feff}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
    )
}

/// The usual spelling of a lower-case letter that isn't one with a mark.
const fn plain(c: char) -> Option<&'static str> {
    Some(match c {
        'đ' | 'ð' => "d",
        'ħ' => "h",
        'ı' => "i",
        'ł' => "l",
        'ø' => "o",
        'ŧ' => "t",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'þ' => "th",
        'ς' => "σ",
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

    /// The program's own name, folded ([`program_name`]): what people type
    /// for Windows' tools (`cmd`, `regedit`). Only the whole of it counts:
    /// every web app a browser installs shares one that starts like the
    /// browser's.
    fn program(&self) -> Option<&str> {
        None
    }
}

/// `C:\Windows\System32\cmd.exe`, or a Start menu id that ends like that:
/// "cmd", folded. `None` for anything else.
#[must_use]
pub fn program_name(path: &str) -> Option<String> {
    let file = fold(path.rsplit(['\\', '/']).next()?);
    let name = file.strip_suffix(".exe")?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// How `item` matches `query` (folded): by its name, or by its program's.
fn rank_of<T: Named>(item: &T, query: &str) -> Option<Rank> {
    let by_name = rank(item.folded(), query);
    let by_program = (item.program() == Some(query.trim())).then_some(Rank::Program);
    by_name.into_iter().chain(by_program).min()
}

/// The indexes of `items` that match `query` (not folded yet), best first,
/// at most `limit`.
pub fn best<T: Named>(items: &[T], query: &str, limit: usize) -> Vec<usize> {
    let query = fold(query);
    let mut found: Vec<(Rank, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| rank_of(item, &query).map(|rank| (rank, at)))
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

/// Reads `keys` one after the other and tells what is there each time
/// `every` has gone by, and at the end. On a PC where no program asked for
/// them yet Windows takes long for the icons, and all of them together came
/// after the last one (KD-515).
pub fn in_parts<K, T>(
    keys: Vec<K>,
    every: Duration,
    mut read: impl FnMut(K) -> Option<T>,
    mut tell: impl FnMut(Vec<T>),
) {
    let mut ready = Vec::new();
    let mut told = Instant::now();
    for key in keys {
        ready.extend(read(key));
        if !ready.is_empty() && told.elapsed() >= every {
            tell(std::mem::take(&mut ready));
            told = Instant::now();
        }
    }
    if !ready.is_empty() {
        tell(ready);
    }
}

/// An icon that takes no longer than this was at hand: Windows keeps each
/// one it has once made.
const AT_HAND: Duration = Duration::from_millis(30);

/// So many of them in a row, and Windows has the others too.
const AT_HAND_IN_A_ROW: usize = 8;

/// Asks for each of `keys` once, before anybody looks at them, so that
/// Windows has them made by then (KD-515). `read` says how long one took,
/// or `None` where the reading is to end. Ends early where they are all at
/// hand, which is each start but the first. The number asked for.
pub fn ask_ahead<K>(
    keys: impl IntoIterator<Item = K>,
    mut read: impl FnMut(K) -> Option<Duration>,
) -> usize {
    let (mut asked, mut at_hand) = (0, 0);
    for key in keys {
        let Some(took) = read(key) else {
            break;
        };
        asked += 1;
        at_hand = if took <= AT_HAND { at_hand + 1 } else { 0 };
        if at_hand == AT_HAND_IN_A_ROW {
            break;
        }
    }
    asked
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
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
    fn slow_icons_come_one_after_the_other_and_quick_ones_together() {
        let said = |every| {
            let said = std::cell::RefCell::new(Vec::new());
            in_parts(
                vec!["a", "none", "b"],
                every,
                |key| {
                    said.borrow_mut().push(format!("read {key}"));
                    (key != "none").then_some(key)
                },
                |icons| said.borrow_mut().push(format!("tell {}", icons.join(" "))),
            );
            said.into_inner()
        };
        let slow = ["read a", "tell a", "read none", "read b", "tell b"];
        assert_eq!(said(Duration::ZERO), slow);
        let quick = ["read a", "read none", "read b", "tell a b"];
        assert_eq!(said(Duration::MAX), quick);
    }

    #[test]
    fn icons_are_asked_for_ahead_until_windows_has_them() {
        let ahead = |took: &dyn Fn(usize) -> Option<u64>| {
            ask_ahead(0..60, |nth| took(nth).map(Duration::from_millis))
        };
        // The first start: Windows makes each of them, one a quick one.
        assert_eq!(ahead(&|nth| Some(if nth == 5 { 2 } else { 90 })), 60);
        // Every other start.
        assert_eq!(ahead(&|_| Some(12)), 8);
        // Two new apps since.
        assert_eq!(ahead(&|nth| Some(if nth == 3 { 400 } else { 12 })), 12);
        // A panel opens: it asks for them itself.
        assert_eq!(ahead(&|nth| (nth < 7).then_some(90)), 7);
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

    /// The pages' fold is tested with the same list
    /// (`src/language/fold.test.ts`).
    #[test]
    fn folds_every_language_as_the_pages_do() {
        let cases = include_str!("../../../src/language/fold.cases.json");
        let cases: Vec<(String, String)> = serde_json::from_str(cases).unwrap();
        assert!(cases.len() > 20);
        for (text, folded) in cases {
            assert_eq!(fold(&text), folded, "{text}");
            assert_eq!(fold(&folded), folded, "{text}, twice");
        }
    }

    /// KD-168.
    #[test]
    fn finds_a_name_however_it_is_written() {
        let names = [
            "İstanbul Kart",
            "Ｓｐｏｔｉｆｙ",
            "Mu\u{308}ller Rechner",
            "Ölçer",
            "Яндекс Музыка",
        ];
        for (query, name) in [
            ("istanbul", 0),
            ("ISTANBUL", 0),
            ("ıstanbul", 0),
            ("spotify", 1),
            ("ｓｐｏ", 1),
            ("müller", 2),
            ("muller", 2),
            ("mu\u{308}l", 2),
            ("olcer", 3),
            ("o\u{308}lc\u{327}er", 3),
            ("музыка", 4),
        ] {
            assert_eq!(found(&names, query), [names[name]], "{query}");
        }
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

    struct Tool(String, Option<String>);

    impl Named for Tool {
        fn folded(&self) -> &str {
            &self.0
        }
        fn program(&self) -> Option<&str> {
            self.1.as_deref()
        }
    }

    /// KD-649: "cmd" found only "Git CMD", as Command Prompt's name hasn't it.
    #[test]
    fn a_program_is_found_by_its_own_name() {
        let system = r"C:\Windows\System32";
        let tools = [
            ("Git CMD", r"C:\Program Files\Git\git-cmd.exe".to_owned()),
            ("Node.js command prompt", format!(r"{system}\cmd.exe")),
            ("Command Prompt", format!(r"{system}\CMD.EXE")),
            ("Registry Editor", r"C:\Windows\regedit.exe".to_owned()),
            ("Google Chrome", r"C:\Chrome\chrome.exe".to_owned()),
            ("TradingView", r"C:\Chrome\chrome_proxy.exe".to_owned()),
        ];
        let items = tools
            .iter()
            .map(|(name, exe)| Tool(fold(name), program_name(exe)))
            .collect::<Vec<_>>();
        let found = |query: &str| -> Vec<&str> {
            let at = best(&items, query, 10);
            at.into_iter().map(|at| tools[at].0).collect()
        };
        assert_eq!(
            found("cmd"),
            ["Command Prompt", "Node.js command prompt", "Git CMD"]
        );
        assert_eq!(found(" CMD "), found("cmd"));
        assert_eq!(found("regedit"), ["Registry Editor"]);
        assert_eq!(found("chrome"), ["Google Chrome"]);
        assert_eq!(found("chrome_proxy"), ["TradingView"]);
        assert!(found("regedi").is_empty());
    }

    #[test]
    fn a_program_name_is_the_file_without_its_ending() {
        let id = r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe";
        assert_eq!(program_name(id).as_deref(), Some("cmd"));
        assert_eq!(program_name("cmd.exe").as_deref(), Some("cmd"));
        for none in [
            "",
            ".exe",
            r"C:\Tools\",
            "Microsoft.Paint_8wekyb!App",
            r"C:\a\b.lnk",
        ] {
            assert_eq!(program_name(none), None, "{none}");
        }
    }

    #[test]
    fn nothing_for_nothing() {
        assert!(found(&["Notepad"], "").is_empty());
        assert!(found(&["Notepad"], "qwzx").is_empty());
    }
}
