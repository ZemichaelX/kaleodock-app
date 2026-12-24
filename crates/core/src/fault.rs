//! What the log says when a part of a page couldn't be drawn. An error can
//! quote what it choked on, and that may be a note or an event's title: the
//! log gets the error's words without it.

/// As much of an error as is worth a line.
const MOST: usize = 300;

/// `why` for the log: on one line, cut short, and with "…" for what stands
/// between quotes. A name from the code stays, in the way V8 quotes one
/// ("reading 'length'").
#[must_use]
pub fn reason(why: &str) -> String {
    let mut out = String::new();
    let mut rest = why;
    while let Some(at) = rest.find(['"', '\'', '`', '“']) {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let Some(mark) = from.chars().next() else {
            break;
        };
        let inside = &from[mark.len_utf8()..];
        let end = if mark == '“' { '”' } else { mark };
        let Some((quoted, after)) = inside
            .rsplit_once(end)
            .filter(|_| mark != '\'')
            .or_else(|| inside.split_once(end))
        else {
            out.push('…');
            rest = "";
            break;
        };
        let code = before.ends_with("reading ") || before.ends_with("setting ");
        let name = |ch: char| ch.is_ascii_alphanumeric() || "_$.".contains(ch);
        if mark == '\'' && code && quoted.chars().all(name) {
            out.push_str(&from[..quoted.len() + 2]);
        } else {
            out.push('…');
        }
        rest = after;
    }
    out.push_str(rest);
    out.chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .take(MOST)
        .collect()
}

/// `what` for the log: the page names its own parts, in a few plain words.
#[must_use]
pub fn part(what: &str) -> String {
    let plain = |ch: &char| ch.is_ascii_alphanumeric() || " -.".contains(*ch);
    what.chars().filter(plain).take(60).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_says_why_and_not_what_the_user_wrote() {
        let range = "RangeError: Incorrect locale information provided at files-abc.js:1:234";
        assert_eq!(reason(range), range);
        let read = "TypeError: Cannot read properties of undefined (reading 'length')";
        assert_eq!(reason(read), read);
        assert_eq!(
            reason(
                "SyntaxError: Unexpected token 'h', \"he said \"no\" to Ann\" is not valid JSON"
            ),
            "SyntaxError: Unexpected token …, … is not valid JSON"
        );
        assert_eq!(
            reason("TypeError: Cannot read properties of null (reading 'Ann’s party')"),
            "TypeError: Cannot read properties of null (reading …)"
        );
        assert_eq!(reason("Error: \"never closed"), "Error: …");
        assert_eq!(reason("one\ntwo"), "one two");
        assert_eq!(reason(&"a".repeat(900)).len(), MOST);
    }

    #[test]
    fn a_part_is_named_in_plain_words() {
        assert_eq!(part("claudeUsage widget S"), "claudeUsage widget S");
        assert_eq!(part("x\n\"y\"<z>"), "xyz");
        assert_eq!(part(&"a".repeat(900)).len(), 60);
    }
}
