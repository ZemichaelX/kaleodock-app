//! What the UI thread's hang detector (`win::hang`) writes to the log, kept
//! apart from the Windows side so it can be tested anywhere.
//!
//! Every report starts with `ui stall:` and says how long the UI thread
//! didn't answer, in ms; CI reads that number (scripts/ci/ui-stalls.ps1).

use std::fmt::Write;

/// One stuck spell of the UI thread: the stacks taken during it.
#[derive(Debug, Default)]
pub struct Stall {
    stacks: Vec<Stack>,
    /// The stacks are already in the log (in a "still stuck" report).
    logged: bool,
}

#[derive(Debug)]
struct Stack {
    at_ms: u64,
    lines: Vec<String>,
    /// The thread answered while the stack was being taken, so it may
    /// show what came after.
    moved_on: bool,
}

/// What a report says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StallReport {
    /// Not answering yet, after this many ms.
    StillStuck(u64),
    /// Answered again after this many ms.
    Answered(u64),
}

impl Stall {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A stack taken `at_ms` into the spell.
    pub fn add_stack(&mut self, at_ms: u64, lines: Vec<String>, moved_on: bool) {
        self.stacks.push(Stack {
            at_ms,
            lines,
            moved_on,
        });
        self.logged = false;
    }

    /// The report's text. Stacks are included once.
    pub fn report(&mut self, what: StallReport) -> String {
        let mut text = match what {
            StallReport::StillStuck(ms) => {
                format!("ui stall: the UI thread hasn't answered for {ms} ms and is still stuck")
            }
            StallReport::Answered(ms) if self.logged => format!(
                "ui stall: the UI thread didn't answer for {ms} ms (its stacks are in the report before)"
            ),
            StallReport::Answered(ms) => {
                format!("ui stall: the UI thread didn't answer for {ms} ms")
            }
        };
        if !self.logged {
            for stack in &self.stacks {
                let _ = write!(text, "\n  stack {} ms in", stack.at_ms);
                if stack.moved_on {
                    text.push_str(
                        " (the thread answered while it was taken; it may show later work)",
                    );
                }
                text.push(':');
                for line in &stack.lines {
                    text.push_str("\n    ");
                    text.push_str(line);
                }
            }
            self.logged = true;
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(list: &[&str]) -> Vec<String> {
        list.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn a_report_says_how_long_and_shows_each_stack() {
        let mut stall = Stall::new();
        stall.add_stack(251, lines(&[" 0 win32u!NtUserSendMessage+0x14"]), false);
        stall.add_stack(2003, lines(&[" 0 combase!CoWait+0x9"]), true);
        let text = stall.report(StallReport::Answered(3215));
        assert_eq!(
            text,
            "ui stall: the UI thread didn't answer for 3215 ms\n  stack 251 ms in:\n     0 win32u!NtUserSendMessage+0x14\n  stack 2003 ms in (the thread answered while it was taken; it may show later work):\n     0 combase!CoWait+0x9"
        );
    }

    #[test]
    fn a_stall_still_stuck_logs_its_stacks_once() {
        let mut stall = Stall::new();
        stall.add_stack(250, lines(&[" 0 a!b"]), false);
        let first = stall.report(StallReport::StillStuck(5000));
        assert!(first.starts_with("ui stall: the UI thread hasn't answered for 5000 ms"));
        assert!(first.contains("a!b"));
        let last = stall.report(StallReport::Answered(9000));
        assert_eq!(
            last,
            "ui stall: the UI thread didn't answer for 9000 ms (its stacks are in the report before)"
        );
    }

    #[test]
    fn a_stall_without_a_stack_is_still_reported() {
        let mut stall = Stall::new();
        assert_eq!(
            stall.report(StallReport::Answered(300)),
            "ui stall: the UI thread didn't answer for 300 ms"
        );
    }
}
