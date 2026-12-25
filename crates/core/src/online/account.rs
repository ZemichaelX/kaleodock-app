//! An account the user signs in to once, in the browser. Holds where that
//! stands, renews the tokens before they end, and says when the user has
//! to sign in again. The tokens are only ever in memory and in the vault.

use std::sync::{Mutex, MutexGuard, PoisonError};

use super::device::{
    Asked, Code, Service, Tokens, ask_code, ask_renewal, ask_tokens, read_code, read_tokens,
};
use super::{Net, Vault};

/// Why a sign-in didn't finish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Pressed Cancel in the browser.
    Denied,
    /// The code ran out before it was typed.
    Expired,
    Offline,
    /// The service refused the app, or the token couldn't be saved.
    Refused,
}

/// Where the account stands, for the widgets' Connect states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// Not connected; with why, when a try just failed.
    Out(Option<Failure>),
    /// Asking the service for a code.
    Asking,
    /// Waiting for the user to type the code in the browser.
    Code {
        code: String,
        page: String,
        until_ms: i64,
    },
    In,
    /// Was connected; the sign-in ended or was taken back.
    Ended,
}

/// Why there is no token to ask with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoToken {
    /// The user has to sign in (again).
    SignIn,
    /// The tokens need renewing and the service isn't reached.
    Offline,
}

enum Phase {
    Unread,
    Out(Option<Failure>),
    Asking,
    Code(Code),
    In(Tokens),
    Ended,
}

struct State {
    phase: Phase,
    /// Changes with every try, so a try that was left behind stops.
    attempt: u64,
}

/// The clock and the pauses, so a sign-in can be tested in no time.
pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
    fn sleep_ms(&self, ms: i64);
    /// This PC's place among all of them, 0 to 999: a number of its own, so
    /// that no service is asked by every PC in the same minute.
    fn turn(&self) -> i64 {
        0
    }
    /// Its part of a time that the questions of all PCs are spread over.
    fn part_of(&self, ms: i64) -> i64 {
        ms / 1000 * self.turn()
    }
}

pub struct Account<'a> {
    service: Service,
    scope: &'static str,
    /// The vault's name for the tokens.
    name: &'static str,
    net: &'a dyn Net,
    vault: &'a dyn Vault,
    clock: &'a dyn Clock,
    state: Mutex<State>,
    /// Held while renewing: GitHub ends the old pair with each renewal, so
    /// two at once would lose the account.
    renewing: Mutex<()>,
}

impl<'a> Account<'a> {
    #[must_use]
    pub const fn new(
        service: Service,
        scope: &'static str,
        name: &'static str,
        net: &'a dyn Net,
        vault: &'a dyn Vault,
        clock: &'a dyn Clock,
    ) -> Self {
        Self {
            service,
            scope,
            name,
            net,
            vault,
            clock,
            state: Mutex::new(State {
                phase: Phase::Unread,
                attempt: 0,
            }),
            renewing: Mutex::new(()),
        }
    }

    /// The state, with the tokens read from the vault the first time.
    fn state(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(state.phase, Phase::Unread) {
            state.phase = self
                .vault
                .read(self.name)
                .and_then(|kept| serde_json::from_str(&kept).ok())
                .map_or(Phase::Out(None), Phase::In);
        }
        state
    }

    #[must_use]
    pub fn view(&self) -> View {
        match &self.state().phase {
            Phase::Unread => View::Out(None),
            Phase::Out(failure) => View::Out(*failure),
            Phase::Asking => View::Asking,
            Phase::Code(code) => View::Code {
                code: code.user_code.clone(),
                page: code.page.clone(),
                until_ms: code.until_ms,
            },
            Phase::In(_) => View::In,
            Phase::Ended => View::Ended,
        }
    }

    /// Ends the sign-in and forgets its tokens in one step, unless a newer
    /// try or a cancel came first.
    fn end(&self, attempt: u64) {
        let mut state = self.state();
        if state.attempt == attempt {
            state.phase = Phase::Ended;
            self.vault.remove(self.name);
        }
    }

    /// Moves on, unless a newer try or a cancel came first.
    fn go(&self, attempt: u64, phase: Phase) -> bool {
        let mut state = self.state();
        let ours = state.attempt == attempt;
        if ours {
            state.phase = phase;
        }
        ours
    }

    /// Signs in, from asking for a code to the tokens in the vault. Blocks
    /// until the user is done in the browser, the code runs out,
    /// [`Account::leave`], or nothing is left that is `wanted`: call it on a
    /// thread of its own. `changed` is called at each step, with the page to
    /// open once there is a code.
    pub fn connect(&self, changed: &dyn Fn(Option<&str>), wanted: &dyn Fn() -> bool) {
        let attempt = {
            let mut state = self.state();
            if matches!(state.phase, Phase::In(_) | Phase::Asking | Phase::Code(_)) {
                return;
            }
            state.attempt += 1;
            state.phase = Phase::Asking;
            state.attempt
        };
        changed(None);
        match self.sign_in(attempt, changed, wanted) {
            Ok(true) => changed(None),
            // Left behind: whoever moved on has said so.
            Ok(false) => {}
            Err(why) => {
                if self.go(attempt, Phase::Out(why)) {
                    changed(None);
                }
            }
        }
    }

    /// Whether it signed in, or was left behind. An error without a failure
    /// is a try nobody waits for any more.
    fn sign_in(
        &self,
        attempt: u64,
        changed: &dyn Fn(Option<&str>),
        wanted: &dyn Fn() -> bool,
    ) -> Result<bool, Option<Failure>> {
        let answer = self
            .net
            .send(&ask_code(&self.service, self.scope))
            .ok_or(Some(Failure::Offline))?;
        let code =
            read_code(&self.service, &answer, self.clock.now_ms()).ok_or(Some(Failure::Refused))?;
        if !self.go(attempt, Phase::Code(code.clone())) {
            return Ok(false);
        }
        changed(Some(&code.page));
        let mut every = code.every_ms;
        loop {
            self.clock.sleep_ms(every);
            if self.state().attempt != attempt {
                return Ok(false);
            }
            // The last widget of the service went: nothing more is sent.
            if !wanted() {
                return Err(None);
            }
            if self.clock.now_ms() >= code.until_ms {
                return Err(Some(Failure::Expired));
            }
            // Not reached for a moment is not the end of it: the code
            // holds until it runs out.
            let Some(answer) = self.net.send(&ask_tokens(&self.service, &code)) else {
                continue;
            };
            match read_tokens(&answer, every, self.clock.now_ms()) {
                Asked::Wait(next) => every = next,
                Asked::Later => {}
                Asked::Denied => return Err(Some(Failure::Denied)),
                Asked::Expired => return Err(Some(Failure::Expired)),
                Asked::Ended | Asked::Failed => return Err(Some(Failure::Refused)),
                Asked::Tokens(tokens) => {
                    // Held from the check to the end, so that a Disconnect
                    // comes before both or after both, and never between.
                    let mut state = self.state();
                    // Cancelled while GitHub answered: nothing is kept.
                    if state.attempt != attempt {
                        return Ok(false);
                    }
                    if !self.save(&tokens) {
                        return Err(Some(Failure::Refused));
                    }
                    state.phase = Phase::In(tokens);
                    return Ok(true);
                }
            }
        }
    }

    fn save(&self, tokens: &Tokens) -> bool {
        serde_json::to_string(tokens).is_ok_and(|text| self.vault.write(self.name, &text))
    }

    /// Stops a sign-in, or signs out and forgets the tokens.
    pub fn leave(&self) {
        let mut state = self.state();
        state.attempt += 1;
        state.phase = Phase::Out(None);
        self.vault.remove(self.name);
    }

    /// The service didn't take `token`. A PC whose clock ran behind takes an
    /// ended one for good, so a new one is asked for before the next
    /// request. False when there is nothing to renew it with.
    pub fn doubt(&self, token: &str) -> bool {
        let mut state = self.state();
        let Phase::In(tokens) = &mut state.phase else {
            return false;
        };
        // Another widget has a newer one already.
        if tokens.access != token {
            return true;
        }
        tokens.access_until_ms = Some(0);
        tokens.refresh.is_some()
    }

    /// The service no longer takes `token`: the user signs in again. An
    /// older token than the one in use changes nothing.
    pub fn refused(&self, token: &str) -> bool {
        let mut state = self.state();
        let ours = matches!(&state.phase, Phase::In(tokens) if tokens.access == token);
        if ours {
            state.phase = Phase::Ended;
            self.vault.remove(self.name);
        }
        ours
    }

    /// A token to ask with, renewed first when it is about to end.
    pub fn token(&self) -> Result<String, NoToken> {
        if let Some(token) = self.good()? {
            return Ok(token);
        }
        let _one = self.renewing.lock().unwrap_or_else(PoisonError::into_inner);
        // Another widget may have renewed it while this one waited.
        if let Some(token) = self.good()? {
            return Ok(token);
        }
        let (attempt, refresh) = {
            let state = self.state();
            let Phase::In(tokens) = &state.phase else {
                return Err(NoToken::SignIn);
            };
            let refresh = tokens.refresh.clone().ok_or(NoToken::SignIn)?;
            (state.attempt, refresh)
        };
        let answer = self
            .net
            .send(&ask_renewal(&self.service, &refresh))
            .ok_or(NoToken::Offline)?;
        match read_tokens(&answer, 0, self.clock.now_ms()) {
            Asked::Tokens(tokens) => {
                let mut state = self.state();
                if state.attempt != attempt {
                    return Err(NoToken::SignIn);
                }
                // The old pair is gone already. If this one can't be
                // saved it still works until the app closes.
                let _ = self.save(&tokens);
                let access = tokens.access.clone();
                state.phase = Phase::In(tokens);
                Ok(access)
            }
            // The sign-in stays, and is renewed at the next request.
            Asked::Later | Asked::Wait(_) | Asked::Failed => Err(NoToken::Offline),
            Asked::Denied | Asked::Expired | Asked::Ended => {
                self.end(attempt);
                Err(NoToken::SignIn)
            }
        }
    }

    /// The token as it is, or `None` when it needs renewing.
    fn good(&self) -> Result<Option<String>, NoToken> {
        let state = self.state();
        let Phase::In(tokens) = &state.phase else {
            return Err(NoToken::SignIn);
        };
        let good = !tokens.needs_renewal(self.clock.now_ms());
        Ok(good.then(|| tokens.access.clone()))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::{HashMap, VecDeque};
    use std::sync::atomic::{AtomicI64, Ordering};

    use super::super::answer::{Answer, Body, Request};
    use super::*;

    const SERVICE: Service = Service {
        code_url: "https://example.com/code",
        token_url: "https://example.com/token",
        site: "https://example.com/",
        client_id: "app",
        user_agent: "KaleoDock/test",
    };
    const CODE: &str = r#"{"device_code":"dev","user_code":"WDJB-MJHT","verification_uri":"https://example.com/device","expires_in":900,"interval":5}"#;
    const PENDING: &str = r#"{"error":"authorization_pending"}"#;
    const TOKENS: &str = r#"{"access_token":"one","expires_in":28800,"refresh_token":"r1","refresh_token_expires_in":15897600}"#;
    const NEXT_TOKENS: &str = r#"{"access_token":"two","expires_in":28800,"refresh_token":"r2","refresh_token_expires_in":15897600}"#;

    /// Recorded answers in order; "" is a service that isn't reached.
    #[derive(Default)]
    struct Tape(Mutex<(VecDeque<&'static str>, Vec<String>)>);

    impl Tape {
        fn of(answers: &[&'static str]) -> Self {
            Self(Mutex::new((answers.iter().copied().collect(), Vec::new())))
        }
        fn asked(&self) -> Vec<String> {
            self.0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .1
                .clone()
        }
    }

    impl Net for Tape {
        fn send(&self, request: &Request) -> Option<Answer> {
            let mut tape = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if let Body::Form(form) = &request.body {
                tape.1.push(form.clone());
            }
            let body = tape.0.pop_front()?;
            (!body.is_empty()).then(|| Answer {
                status: 200,
                headers: Vec::new(),
                body: body.to_owned(),
            })
        }
    }

    #[derive(Default)]
    struct Safe {
        kept: Mutex<HashMap<String, String>>,
        full: bool,
    }

    impl Safe {
        fn has(&self) -> bool {
            self.read("test").is_some()
        }
    }

    impl Vault for Safe {
        fn read(&self, name: &str) -> Option<String> {
            self.kept
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(name)
                .cloned()
        }
        fn write(&self, name: &str, secret: &str) -> bool {
            if !self.full {
                self.kept
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(name.to_owned(), secret.to_owned());
            }
            !self.full
        }
        fn remove(&self, name: &str) {
            self.kept
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(name);
        }
    }

    #[derive(Default)]
    struct Hands(AtomicI64);

    impl Clock for Hands {
        fn now_ms(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
        fn sleep_ms(&self, ms: i64) {
            self.0.fetch_add(ms, Ordering::SeqCst);
        }
    }

    fn account<'a>(net: &'a Tape, vault: &'a Safe, clock: &'a Hands) -> Account<'a> {
        Account::new(SERVICE, "", "test", net, vault, clock)
    }

    #[test]
    fn signs_in_through_the_browser() {
        let (net, vault, clock) = (
            Tape::of(&[CODE, PENDING, "", PENDING, TOKENS]),
            Safe::default(),
            Hands::default(),
        );
        let account = account(&net, &vault, &clock);
        assert_eq!(account.view(), View::Out(None));
        assert_eq!(account.token(), Err(NoToken::SignIn));
        let seen = RefCell::new(Vec::new());
        account.connect(
            &|page| {
                seen.borrow_mut()
                    .push((account.view(), page.map(str::to_owned)));
            },
            &|| true,
        );
        let page = "https://example.com/device".to_owned();
        assert_eq!(
            seen.into_inner(),
            [
                (View::Asking, None),
                (
                    View::Code {
                        code: "WDJB-MJHT".into(),
                        page: page.clone(),
                        until_ms: 900_000
                    },
                    Some(page)
                ),
                (View::In, None)
            ]
        );
        assert_eq!(account.token().as_deref(), Ok("one"));
        assert!(vault.has());
    }

    #[test]
    fn stays_signed_in_after_a_restart() {
        let (net, vault, clock) = (Tape::of(&[CODE, TOKENS]), Safe::default(), Hands::default());
        account(&net, &vault, &clock).connect(&|_| {}, &|| true);
        let again = account(&net, &vault, &clock);
        assert_eq!(again.view(), View::In);
        assert_eq!(again.token().as_deref(), Ok("one"));
    }

    #[test]
    fn says_why_a_sign_in_failed() {
        let cases: [(&[&str], Failure); 5] = [
            (&[""], Failure::Offline),
            (&[r#"{"error":"device_flow_disabled"}"#], Failure::Refused),
            (&[CODE, r#"{"error":"access_denied"}"#], Failure::Denied),
            (&[CODE, r#"{"error":"expired_token"}"#], Failure::Expired),
            // Nobody types the code: it runs out after 15 minutes.
            (&[CODE], Failure::Expired),
        ];
        for (answers, failure) in cases {
            let (net, vault, clock) = (Tape::of(answers), Safe::default(), Hands::default());
            let account = account(&net, &vault, &clock);
            account.connect(&|_| {}, &|| true);
            assert_eq!(account.view(), View::Out(Some(failure)));
            assert!(!vault.has());
        }
    }

    #[test]
    fn a_token_that_cannot_be_saved_is_not_used() {
        let (net, clock) = (Tape::of(&[CODE, TOKENS]), Hands::default());
        let vault = Safe {
            full: true,
            ..Safe::default()
        };
        let account = account(&net, &vault, &clock);
        account.connect(&|_| {}, &|| true);
        assert_eq!(account.view(), View::Out(Some(Failure::Refused)));
    }

    #[test]
    fn cancelling_stops_the_waiting() {
        let (net, vault, clock) = (
            Tape::of(&[CODE, PENDING, TOKENS]),
            Safe::default(),
            Hands::default(),
        );
        let account = account(&net, &vault, &clock);
        account.connect(
            &|page| {
                if page.is_some() {
                    account.leave();
                }
            },
            &|| true,
        );
        assert_eq!(account.view(), View::Out(None));
        assert_eq!(net.asked().len(), 1, "only the code was asked for");
        assert!(!vault.has());
    }

    #[test]
    fn a_sign_in_nobody_waits_for_ends_without_another_question() {
        let (net, vault, clock) = (
            Tape::of(&[CODE, PENDING, TOKENS]),
            Safe::default(),
            Hands::default(),
        );
        let account = account(&net, &vault, &clock);
        // The last widget goes after the first question about the code.
        let changes = AtomicI64::new(0);
        account.connect(
            &|_| {
                changes.fetch_add(1, Ordering::SeqCst);
            },
            &|| net.asked().len() < 2,
        );
        assert_eq!(account.view(), View::Out(None));
        assert_eq!(net.asked().len(), 2, "the code, and one question about it");
        assert_eq!(changes.load(Ordering::SeqCst), 3);
        assert!(!vault.has());
    }

    /// Says when a write begins, and takes its time over it.
    struct Slow {
        safe: Safe,
        writing: std::sync::mpsc::Sender<()>,
    }

    impl Vault for Slow {
        fn read(&self, name: &str) -> Option<String> {
            self.safe.read(name)
        }
        fn write(&self, name: &str, secret: &str) -> bool {
            let _ = self.writing.send(());
            std::thread::sleep(std::time::Duration::from_millis(50));
            self.safe.write(name, secret)
        }
        fn remove(&self, name: &str) {
            self.safe.remove(name);
        }
    }

    #[test]
    fn a_disconnect_during_the_save_leaves_no_token_behind() {
        let (writing, written) = std::sync::mpsc::channel();
        let vault = Slow {
            safe: Safe::default(),
            writing,
        };
        let (net, clock) = (Tape::of(&[CODE, TOKENS]), Hands::default());
        let account = Account::new(SERVICE, "", "test", &net, &vault, &clock);
        std::thread::scope(|scope| {
            scope.spawn(|| account.connect(&|_| {}, &|| true));
            assert!(written.recv().is_ok());
            account.leave();
        });
        assert_eq!(account.view(), View::Out(None));
        assert!(!vault.safe.has(), "the token was written back");
    }

    #[test]
    fn renews_a_token_about_to_end_and_saves_the_new_pair() {
        let (net, vault, clock) = (
            Tape::of(&[CODE, TOKENS, "", NEXT_TOKENS]),
            Safe::default(),
            Hands::default(),
        );
        let account = account(&net, &vault, &clock);
        account.connect(&|_| {}, &|| true);
        clock.sleep_ms(28_700_000);
        assert_eq!(account.token(), Err(NoToken::Offline));
        assert_eq!(account.view(), View::In, "being offline signs nobody out");
        assert_eq!(account.token().as_deref(), Ok("two"));
        assert!(
            net.asked()
                .last()
                .is_some_and(|form| form.contains("refresh_token=r1"))
        );
        assert!(vault.read("test").is_some_and(|kept| kept.contains("r2")));
        assert_eq!(account.token().as_deref(), Ok("two"));
    }

    #[test]
    fn a_refused_renewal_asks_to_sign_in_again() {
        let (net, vault, clock) = (
            Tape::of(&[
                CODE,
                TOKENS,
                r#"{"error":"bad_refresh_token"}"#,
                CODE,
                NEXT_TOKENS,
            ]),
            Safe::default(),
            Hands::default(),
        );
        let account = account(&net, &vault, &clock);
        account.connect(&|_| {}, &|| true);
        clock.sleep_ms(28_800_000);
        assert_eq!(account.token(), Err(NoToken::SignIn));
        assert_eq!(account.view(), View::Ended);
        assert!(!vault.has());
        account.connect(&|_| {}, &|| true);
        assert_eq!(account.token().as_deref(), Ok("two"));
    }

    /// KD-096: any word in `error` ended the sign-in, a server's fault too.
    #[test]
    fn a_fault_of_theirs_during_a_renewal_signs_nobody_out() {
        let (net, vault, clock) = (
            Tape::of(&[
                CODE,
                TOKENS,
                r#"{"error":"server_error"}"#,
                r#"{"error":"slow_down"}"#,
                r#"{"error":"incorrect_client_credentials"}"#,
                NEXT_TOKENS,
            ]),
            Safe::default(),
            Hands::default(),
        );
        let account = account(&net, &vault, &clock);
        account.connect(&|_| {}, &|| true);
        clock.sleep_ms(28_800_000);
        for _ in 0..3 {
            assert_eq!(account.token(), Err(NoToken::Offline));
            assert_eq!(account.view(), View::In);
            assert!(vault.read("test").is_some_and(|kept| kept.contains("r1")));
        }
        assert_eq!(account.token().as_deref(), Ok("two"));
    }

    #[test]
    fn a_wrong_clock_signs_nobody_out() {
        const YEAR: i64 = 365 * 24 * 3_600_000;
        // Two years ahead, past the end of everything by the PC's clock:
        // the service still renews it.
        let (net, vault, clock) = (
            Tape::of(&[CODE, TOKENS, "", NEXT_TOKENS]),
            Safe::default(),
            Hands::default(),
        );
        let ahead = account(&net, &vault, &clock);
        ahead.connect(&|_| {}, &|| true);
        clock.sleep_ms(2 * YEAR);
        assert_eq!(ahead.token(), Err(NoToken::Offline));
        assert_eq!(ahead.view(), View::In);
        assert!(vault.has());
        assert_eq!(ahead.token().as_deref(), Ok("two"));

        // Put back: by the PC's clock the token is good for two years more,
        // and the service says it isn't.
        let (net, vault, clock) = (
            Tape::of(&[CODE, TOKENS, NEXT_TOKENS]),
            Safe::default(),
            Hands::default(),
        );
        clock.sleep_ms(2 * YEAR);
        let behind = account(&net, &vault, &clock);
        behind.connect(&|_| {}, &|| true);
        clock.sleep_ms(-2 * YEAR);
        assert_eq!(behind.token().as_deref(), Ok("one"));
        assert!(behind.doubt("one"));
        assert_eq!(behind.token().as_deref(), Ok("two"));
        assert!(behind.doubt("one"), "another widget asked with the old one");
        assert_eq!(behind.token().as_deref(), Ok("two"));
        assert!(behind.refused("two"), "not even the new one");
        assert!(!behind.doubt("two"));
    }

    #[test]
    fn a_sign_in_kept_by_an_older_version_still_reads() {
        let (net, vault, clock) = (Tape::of(&[]), Safe::default(), Hands::default());
        vault.write(
            "test",
            r#"{"access":"one","access_until_ms":28800000,"refresh":"r1","refresh_until_ms":15897600000}"#,
        );
        let account = account(&net, &vault, &clock);
        assert_eq!(account.view(), View::In);
        assert_eq!(account.token().as_deref(), Ok("one"));
    }

    #[test]
    fn only_the_token_in_use_ends_the_sign_in() {
        let (net, vault, clock) = (Tape::of(&[CODE, TOKENS]), Safe::default(), Hands::default());
        let account = account(&net, &vault, &clock);
        account.connect(&|_| {}, &|| true);
        assert!(!account.refused("zero"));
        assert_eq!(account.view(), View::In);
        assert!(account.refused("one"));
        assert_eq!(account.view(), View::Ended);
        assert!(!vault.has());
    }

    #[test]
    fn signing_out_forgets_the_tokens() {
        let (net, vault, clock) = (Tape::of(&[CODE, TOKENS]), Safe::default(), Hands::default());
        let account = account(&net, &vault, &clock);
        account.connect(&|_| {}, &|| true);
        account.leave();
        assert_eq!(account.view(), View::Out(None));
        assert!(!vault.has());
    }
}
