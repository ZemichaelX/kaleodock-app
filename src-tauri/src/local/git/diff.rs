//! How many lines a file gained and lost, as `git diff --stat` counts.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Past this many different lines the shortest way from one to the other
/// isn't looked for; lines that moved then count as unchanged.
const FAR: usize = 2_000;
/// Git looks this far for a zero byte to tell a picture from a text.
const LOOK: usize = 8_000;

pub fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(LOOK).any(|&byte| byte == 0)
}

/// The text with every line end as one `\n`: Git for Windows checks files
/// out with `\r\n` and stores them without.
pub fn plain(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut left = bytes.iter().peekable();
    while let Some(&byte) = left.next() {
        if byte != b'\r' || left.peek() != Some(&&b'\n') {
            out.push(byte);
        }
    }
    out
}

fn lines(text: &[u8]) -> Vec<u64> {
    text.split_inclusive(|&byte| byte == b'\n')
        .map(|line| {
            let mut hasher = DefaultHasher::new();
            line.hash(&mut hasher);
            hasher.finish()
        })
        .collect()
}

/// Lines added and removed on the way from one text to the other.
pub fn counts(from: &[u8], to: &[u8]) -> (usize, usize) {
    let (from, to) = (lines(from), lines(to));
    let head = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let (from, to) = (&from[head..], &to[head..]);
    let tail = from
        .iter()
        .rev()
        .zip(to.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (from, to) = (&from[..from.len() - tail], &to[..to.len() - tail]);
    let kept = distance(from, to).map_or_else(
        || common(from, to),
        |apart| (from.len() + to.len() - apart) / 2,
    );
    (to.len() - kept, from.len() - kept)
}

/// The fewest lines to add and remove (Myers' greedy walk); none past `FAR`.
fn distance(from: &[u64], to: &[u64]) -> Option<usize> {
    if from.is_empty() || to.is_empty() {
        return Some(from.len() + to.len());
    }
    let most = (from.len() + to.len()).min(FAR);
    // The furthest line of `from` reached on each diagonal; `middle` is the
    // one both start on.
    let middle = most + 1;
    let mut reached = vec![0_usize; 2 * most + 3];
    for apart in 0..=most {
        for step in 0..=apart {
            // The diagonal `apart - 2 * step`, from the highest down, reads
            // only its neighbours from the round before.
            let at = middle + apart - 2 * step;
            let down = step == 0 || (step != apart && reached[at - 1] < reached[at + 1]);
            let mut x = if apart == 0 {
                0
            } else if step == apart || (step != 0 && down) {
                reached[at + 1]
            } else {
                reached[at - 1] + 1
            };
            // `y = x - diagonal`, which a step can take below the first line.
            let Some(mut y) = (x + middle).checked_sub(at) else {
                reached[at] = x;
                continue;
            };
            while x < from.len() && y < to.len() && from[x] == to[y] {
                x += 1;
                y += 1;
            }
            reached[at] = x;
            if x >= from.len() && y >= to.len() {
                return Some(apart);
            }
        }
    }
    None
}

/// The lines both have, wherever they stand.
fn common(from: &[u64], to: &[u64]) -> usize {
    let mut left: HashMap<u64, usize> = HashMap::new();
    for line in from {
        *left.entry(*line).or_default() += 1;
    }
    to.iter()
        .filter(|line| {
            left.get_mut(line)
                .filter(|times| **times > 0)
                .map(|times| *times -= 1)
                .is_some()
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_lines() {
        let count = |from: &str, to: &str| counts(from.as_bytes(), to.as_bytes());
        assert_eq!(count("", "a\nb\n"), (2, 0));
        assert_eq!(count("a\nb\n", ""), (0, 2));
        assert_eq!(count("a\nb\nc\n", "a\nc\n"), (0, 1));
        assert_eq!(count("a\nb\nc\n", "a\nx\nc\nd\n"), (2, 1));
        assert_eq!(count("a\nb\nc\nd\n", "c\nd\na\nb\n"), (2, 2));
        assert_eq!(count("a", "a\n"), (1, 1));
        assert_eq!(count("same\n", "same\n"), (0, 0));
    }

    #[test]
    fn finds_the_shortest_way() {
        // The classic pair: five lines apart.
        let split = |text: &str| text.chars().flat_map(|c| [c, '\n']).collect::<String>();
        assert_eq!(
            counts(split("ABCABBA").as_bytes(), split("CBABAC").as_bytes()),
            (2, 3)
        );
    }

    #[test]
    fn a_file_written_anew_is_counted_without_the_long_walk() {
        use std::fmt::Write;
        let text = |from: usize| {
            (from..from + 3_000).fold(String::new(), |mut all, line| {
                let _ = writeln!(all, "{line}");
                all
            })
        };
        assert_eq!(
            counts(text(0).as_bytes(), text(10_000).as_bytes()),
            (3_000, 3_000)
        );
        assert_eq!(
            counts(text(0).as_bytes(), text(2_500).as_bytes()),
            (2_500, 2_500)
        );
    }

    #[test]
    fn line_ends_are_one_kind() {
        assert_eq!(plain(b"a\r\nb\rc\r\n"), b"a\nb\rc\n");
        assert!(is_binary(b"\x89PNG\0"));
    }
}
