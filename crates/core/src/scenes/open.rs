//! Which apps are open, however the dock names them (KD-117).
//!
//! The dock's key for an app is that of its pin: its AUMID, if the pin has
//! one. Many programs don't show theirs on their windows, so where the app
//! isn't pinned its key is its program's path. Each Scene has pins of its
//! own, so a Scene that turned on with an app could take away the very key
//! it had turned on with. Here an app goes by every key it has with the pins
//! of any place, whichever is on: a switch changes nothing about what is
//! open.

use crate::apps::{Identity, PinnedApp, pin_of};

/// The apps that are open, and those pinned anywhere.
#[derive(Debug, Clone, Default)]
pub struct Open {
    windows: Vec<Identity>,
    /// The keys of each window's app, and then of each pinned one.
    running: Vec<Vec<String>>,
    pinned: Vec<Vec<String>>,
}

impl Open {
    /// `windows` are the open windows' identities, `places` the pins of the
    /// Desktop and of every Scene.
    #[must_use]
    pub fn new(windows: &[Identity], places: &[&[PinnedApp]]) -> Self {
        let names = |app: &Identity| {
            let mut keys = vec![app.key()];
            for pins in places {
                if let Some(pin) = pin_of(app, pins).and_then(|at| pins.get(at)) {
                    let key = pin.identity.key();
                    if !keys.contains(&key) {
                        keys.push(key);
                    }
                }
            }
            keys
        };
        // An app may have many windows, and many places the same pin.
        let mut apps: Vec<Identity> = Vec::new();
        for window in windows {
            if !apps.contains(window) {
                apps.push(window.clone());
            }
        }
        let mut pins: Vec<&Identity> = Vec::new();
        for pin in places.iter().flat_map(|pins| pins.iter()) {
            if !pins.contains(&&pin.identity) {
                pins.push(&pin.identity);
            }
        }
        Self {
            running: apps.iter().map(names).collect(),
            pinned: pins.into_iter().map(names).collect(),
            windows: apps,
        }
    }

    /// Whether the app with this key is open.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        holds(&self.running, key)
    }

    /// As [`Self::has`], for an app that was pinned as `pin` once: with no
    /// pin left, it is still known by what that said.
    #[must_use]
    pub fn has_app(&self, key: &str, pin: Option<&Identity>) -> bool {
        self.has(key)
            || (!holds(&self.pinned, key)
                && pin.is_some_and(|pin| self.windows.iter().any(|one| one.belongs_to(pin))))
    }

    /// Whether two keys are the same app's.
    #[must_use]
    pub fn same_app(&self, one: &str, other: &str) -> bool {
        one == other
            || self.running.iter().chain(&self.pinned).any(|keys| {
                keys.iter().any(|key| key == one) && keys.iter().any(|key| key == other)
            })
    }
}

fn holds(apps: &[Vec<String>], key: &str) -> bool {
    apps.iter().flatten().any(|one| one == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::Launch;

    const EXE: &str = r"C:\Apps\Code\Code.exe";

    fn known(aumid: Option<&str>, exe: Option<&str>) -> Identity {
        Identity {
            aumid: aumid.map(Into::into),
            exe: exe.map(Into::into),
        }
    }

    fn pin(identity: Identity) -> PinnedApp {
        PinnedApp {
            name: "An app".into(),
            identity,
            launch: Launch::Exe { path: EXE.into() },
        }
    }

    #[test]
    fn an_app_goes_by_the_key_of_its_pin_in_any_place() {
        // Pinned on the Desktop only, with an ID its windows don't show.
        let desktop = [pin(known(Some("Vendor.Code"), Some(EXE)))];
        let window = known(None, Some(EXE));
        let open = Open::new(&[window.clone(), window], &[&[], &desktop]);
        assert!(open.has("aumid:vendor.code"));
        assert!(open.has(r"path:c:\apps\code\code.exe"));
        assert!(!open.has("aumid:other"));
        assert!(open.same_app("aumid:vendor.code", r"path:c:\apps\code\code.exe"));
        assert!(!open.same_app("aumid:vendor.code", "aumid:other"));
    }

    #[test]
    fn a_window_with_another_id_of_its_own_is_another_app() {
        // A web app in the browser's own program.
        let desktop = [
            pin(known(Some("Browser"), Some(EXE))),
            pin(known(Some("Browser.Mail"), Some(EXE))),
        ];
        let open = Open::new(&[known(Some("Browser"), Some(EXE))], &[&desktop]);
        assert!(open.has("aumid:browser") && !open.has("aumid:browser.mail"));
        // One that doesn't show its ID is the first pin's, as in the dock.
        let open = Open::new(&[known(None, Some(EXE))], &[&desktop]);
        assert!(open.has("aumid:browser") && !open.has("aumid:browser.mail"));
    }

    #[test]
    fn an_app_unpinned_everywhere_is_known_by_its_old_pin() {
        let old = known(Some("Vendor.Code"), Some(EXE));
        let open = Open::new(&[known(None, Some(EXE))], &[&[]]);
        assert!(!open.has("aumid:vendor.code"));
        assert!(open.has_app("aumid:vendor.code", Some(&old)));
        assert!(!open.has_app("aumid:vendor.code", None));
        let other = Open::new(&[known(None, Some(r"C:\Apps\Other.exe"))], &[&[]]);
        assert!(!other.has_app("aumid:vendor.code", Some(&old)));
    }

    #[test]
    fn a_closed_app_is_not_open_however_it_is_pinned() {
        let desktop = [pin(known(Some("Vendor.Code"), Some(EXE)))];
        let open = Open::new(&[], &[&desktop]);
        assert!(!open.has("aumid:vendor.code"));
        assert!(!open.has_app("aumid:vendor.code", Some(&desktop[0].identity)));
    }
}
