//! `.gitignore` files: which files that git doesn't know are left out.

/// One line of a `.gitignore`.
#[derive(Debug, Clone)]
struct Rule {
    /// The folder its file is in, "" or ending in "/".
    base: String,
    glob: Vec<u8>,
    /// It starts with "!": what it matches isn't ignored after all.
    keeps: bool,
    folders_only: bool,
    /// It has a "/" and so names a path, not just a name.
    path: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Rules(Vec<Rule>);

impl Rules {
    /// Adds a file's lines; the last one that matches decides.
    pub fn add(&mut self, base: &str, text: &str) {
        for line in text.lines() {
            let mut line = line.trim_end_matches('\r');
            // Spaces at the end don't count, unless written "\ ".
            while line.ends_with(' ') && !line.ends_with("\\ ") {
                line = &line[..line.len() - 1];
            }
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (keeps, line) = line
                .strip_prefix('!')
                .map_or((false, line), |rest| (true, rest));
            let (folders_only, line) = line
                .strip_suffix('/')
                .map_or((false, line), |rest| (true, rest));
            let path = line.contains('/');
            let glob = line.strip_prefix('/').unwrap_or(line);
            if !glob.is_empty() {
                self.0.push(Rule {
                    base: base.to_owned(),
                    glob: glob.as_bytes().to_vec(),
                    keeps,
                    folders_only,
                    path,
                });
            }
        }
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Forgets the rules of a folder that has been left.
    pub fn cut(&mut self, len: usize) {
        self.0.truncate(len);
    }

    /// Whether `path`, from the repository's folder with "/", is ignored by
    /// itself. The caller doesn't look into an ignored folder.
    pub fn ignores(&self, path: &str, folder: bool) -> bool {
        self.0
            .iter()
            .rev()
            .find(|rule| {
                let Some(inside) = path.strip_prefix(rule.base.as_str()) else {
                    return false;
                };
                let name = inside.rsplit('/').next().unwrap_or(inside);
                (folder || !rule.folders_only)
                    && matches(&rule.glob, if rule.path { inside } else { name }.as_bytes())
            })
            .is_some_and(|rule| !rule.keeps)
    }
}

/// `*` and `?` stay within a name; `**` between slashes is any folders.
fn matches(glob: &[u8], text: &[u8]) -> bool {
    match glob {
        [] => text.is_empty(),
        [b'*', b'*', b'/', rest @ ..] => {
            matches(rest, text)
                || text
                    .iter()
                    .enumerate()
                    .any(|(at, &byte)| byte == b'/' && matches(rest, &text[at + 1..]))
        }
        [b'/', b'*', b'*'] => text.len() > 1 && text[0] == b'/',
        [b'*', rest @ ..] => {
            let name = text.iter().take_while(|&&byte| byte != b'/').count();
            (0..=name).any(|taken| matches(rest, &text[taken..]))
        }
        [b'?', rest @ ..] => {
            matches!(text, [byte, ..] if *byte != b'/') && matches(rest, &text[1..])
        }
        [b'[', rest @ ..] => match (set(rest), text) {
            (Some((within, after)), [byte, left @ ..]) => {
                *byte != b'/' && within(*byte) && matches(after, left)
            }
            _ => false,
        },
        [b'\\', byte, rest @ ..] | [byte, rest @ ..] => {
            text.first() == Some(byte) && matches(rest, &text[1..])
        }
    }
}

/// What stands in "[...]", and the glob after it.
fn set(glob: &[u8]) -> Option<(impl Fn(u8) -> bool, &[u8])> {
    let (not, glob) = match glob {
        [b'!' | b'^', rest @ ..] => (true, rest),
        _ => (false, glob),
    };
    // A "]" that comes first is one of the letters.
    let end = 1 + glob.iter().skip(1).position(|&byte| byte == b']')?;
    let (letters, after) = (&glob[..end], &glob[end + 1..]);
    Some((
        move |byte| {
            let mut left = letters;
            let mut found = false;
            while let [first, rest @ ..] = left {
                let (last, rest) = match rest {
                    [b'-', last, rest @ ..] => (last, rest),
                    _ => (first, rest),
                };
                found |= (*first..=*last).contains(&byte);
                left = rest;
            }
            found != not
        },
        after,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_git() {
        let mut rules = Rules::default();
        rules.add(
            "",
            "node_modules/\n*.log\n!keep.log\n/dist\ndocs/*.pdf\n**/tmp/x\n# no\nab[0-9].t?t\n",
        );
        assert!(rules.ignores("node_modules", true));
        assert!(rules.ignores("a/node_modules", true));
        assert!(!rules.ignores("node_modules", false));
        assert!(rules.ignores("a/b.log", false));
        assert!(!rules.ignores("a/keep.log", false));
        assert!(rules.ignores("dist", true));
        assert!(!rules.ignores("a/dist", true));
        assert!(rules.ignores("docs/a.pdf", false));
        assert!(!rules.ignores("docs/a/b.pdf", false));
        assert!(rules.ignores("tmp/x", false));
        assert!(rules.ignores("a/b/tmp/x", false));
        assert!(rules.ignores("ab7.txt", false));
        assert!(!rules.ignores("abc.txt", false));
        assert!(!rules.ignores("# no", false));
    }

    #[test]
    fn a_folder_has_its_own() {
        let mut rules = Rules::default();
        rules.add("", "*.png\n");
        let before = rules.len();
        rules.add("art/", "!*.png\n/raw\n");
        assert!(!rules.ignores("art/a.png", false));
        assert!(rules.ignores("b.png", false));
        assert!(rules.ignores("art/raw", true));
        assert!(!rules.ignores("raw", true));
        rules.cut(before);
        assert!(rules.ignores("art/a.png", false));
    }
}
