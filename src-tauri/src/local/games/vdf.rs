//! Steam's own text files (VDF): names and values in quotes, groups in
//! braces.

/// A group's entries, in the file's order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Group(Vec<(String, Value)>);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    Text(String),
    Group(Group),
}

/// Deeper than any of Steam's files goes.
const DEEPEST: usize = 32;

impl Group {
    /// Reads a file; one that ends too early gives what was read.
    pub fn read(text: &str) -> Self {
        entries(&mut Tokens(text.chars()), 0)
    }

    /// Steam writes the same name in upper or lower case, by version.
    fn get(&self, name: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    pub fn group(&self, name: &str) -> Option<&Self> {
        match self.get(name)? {
            Value::Group(group) => Some(group),
            Value::Text(_) => None,
        }
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            Value::Text(text) => Some(text),
            Value::Group(_) => None,
        }
    }

    pub fn number(&self, name: &str) -> Option<u64> {
        self.text(name)?.parse().ok()
    }

    /// The groups in it, with their names.
    pub fn groups(&self) -> impl Iterator<Item = (&str, &Self)> {
        self.0.iter().filter_map(|(name, value)| match value {
            Value::Group(group) => Some((name.as_str(), group)),
            Value::Text(_) => None,
        })
    }

    pub fn texts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().filter_map(|(name, value)| match value {
            Value::Text(text) => Some((name.as_str(), text.as_str())),
            Value::Group(_) => None,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Text(String),
    Open,
    Close,
}

struct Tokens<'a>(std::str::Chars<'a>);

impl Iterator for Tokens<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        loop {
            match self.0.next()? {
                '{' => return Some(Token::Open),
                '}' => return Some(Token::Close),
                '"' => return Some(Token::Text(self.quoted())),
                // A comment, to the end of its line.
                '/' => {
                    self.0.by_ref().find(|letter| *letter == '\n')?;
                }
                _ => {}
            }
        }
    }
}

impl Tokens<'_> {
    fn quoted(&mut self) -> String {
        let mut text = String::new();
        while let Some(letter) = self.0.next() {
            match letter {
                '"' => break,
                '\\' => match self.0.next() {
                    Some('n') => text.push('\n'),
                    Some('t') => text.push('\t'),
                    Some(other) => text.push(other),
                    None => break,
                },
                _ => text.push(letter),
            }
        }
        text
    }
}

fn entries(tokens: &mut Tokens, depth: usize) -> Group {
    let mut group = Group::default();
    while let Some(token) = tokens.next() {
        let Token::Text(name) = token else { break };
        match tokens.next() {
            Some(Token::Text(text)) => group.0.push((name, Value::Text(text))),
            Some(Token::Open) if depth < DEEPEST => {
                let inner = entries(tokens, depth + 1);
                group.0.push((name, Value::Group(inner)));
            }
            _ => break,
        }
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_values_and_groups_are_read() {
        let file = Group::read(
            "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"apps\" { \"10\" \"1234\" }\n\t}\n\t// moved\n\t\"1\" \"D:\\\\Games\"\n}\n",
        );
        let folders = file.group("LibraryFolders");
        let first = folders.and_then(|folders| folders.group("0"));
        assert_eq!(
            first.and_then(|first| first.text("path")),
            Some("C:\\Program Files (x86)\\Steam")
        );
        let apps = first.and_then(|first| first.group("apps"));
        assert_eq!(apps.and_then(|apps| apps.number("10")), Some(1234));
        let texts: Vec<_> = folders.into_iter().flat_map(Group::texts).collect();
        assert_eq!(texts, [("1", "D:\\Games")]);
        assert_eq!(folders.map(|folders| folders.groups().count()), Some(1));
    }

    #[test]
    fn a_broken_file_gives_what_was_read() {
        let cut = Group::read("\"AppState\" { \"appid\" \"10\" \"name\" \"Half");
        let state = cut.group("AppState");
        assert_eq!(state.and_then(|state| state.number("appid")), Some(10));
        assert_eq!(state.and_then(|state| state.text("name")), Some("Half"));
        assert_eq!(Group::read(""), Group::default());
        assert_eq!(Group::read("}{\"a\""), Group::default());
        let deep = "\"a\"{".repeat(5_000);
        assert_eq!(Group::read(&deep).groups().count(), 1);
    }
}
