//! "Send feedback" in Settings: an email to support the user writes and
//! sends in their own mail app, with the versions already in it. The app
//! sends nothing.

use std::fmt::Write;

/// Where feedback goes.
pub const ADDRESS: &str = "support@kaleodock.com";
const SUBJECT: &str = "Kaleo Dock feedback";
/// The first build of Windows 11.
const ELEVEN: u32 = 22_000;

/// Whether this build is Windows 11. Below it is Windows 10, or a Server with
/// its shell (Server 2022 is 20348).
#[must_use]
pub const fn is_eleven(build: u32) -> bool {
    build >= ELEVEN
}

/// The link that opens the email. Its text starts with room to write and
/// ends with the versions. `windows` is what [`windows_name`] says.
#[must_use]
pub fn email(app: &str, windows: &str) -> String {
    let body = format!("\r\n\r\n\r\nKaleo Dock {app}\r\n{windows}\r\n");
    format!(
        "mailto:{ADDRESS}?subject={}&body={}",
        encoded(SUBJECT),
        encoded(&body)
    )
}

/// Whether `build` is Windows 11's or later.
#[must_use]
pub const fn is_windows_11(build: u32) -> bool {
    build >= ELEVEN
}

/// "Windows 11 24H2 (build 26100.4652)". Windows 11 still calls itself
/// Windows 10 in its product name, so the build decides.
#[must_use]
pub fn windows_name(build: Option<u32>, revision: Option<u32>, release: Option<&str>) -> String {
    let Some(build) = build else {
        return "Windows".into();
    };
    let mut name = String::from(if is_eleven(build) {
        "Windows 11"
    } else {
        "Windows 10"
    });
    if let Some(release) = release {
        let _ = write!(name, " {release}");
    }
    let _ = write!(name, " (build {build}");
    if let Some(revision) = revision {
        let _ = write!(name, ".{revision}");
    }
    name.push(')');
    name
}

/// For a `mailto:` link (RFC 6068): all but letters, digits and `-._~` as
/// `%XX`, a space too, which mail apps don't read as `+`.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_11_starts_at_its_first_build() {
        for (build, eleven) in [
            (19_045, false),
            (20_348, false),
            (21_999, false),
            (22_000, true),
            (26_100, true),
        ] {
            assert_eq!(is_eleven(build), eleven, "{build}");
        }
    }

    #[test]
    fn the_email_has_room_to_write_and_the_versions() {
        assert_eq!(
            email("0.1.0", "Windows 11 24H2 (build 26100.4652)"),
            "mailto:support@kaleodock.com?subject=Kaleo%20Dock%20feedback\
             &body=%0D%0A%0D%0A%0D%0AKaleo%20Dock%200.1.0%0D%0A\
             Windows%2011%2024H2%20%28build%2026100.4652%29%0D%0A"
        );
    }

    #[test]
    fn nothing_in_a_version_ends_the_text_or_adds_to_the_link() {
        let link = email("1&cc=a@b.example#", "Ünicode?");
        assert_eq!(link.matches(['&', '#']).count(), 1);
        assert_eq!(link.matches(['?', '@']).count(), 2);
        assert!(link.is_ascii());
    }

    #[test]
    fn windows_is_named_by_its_build() {
        let name = |build, revision, release| windows_name(build, revision, release);
        assert_eq!(
            name(Some(26_100), Some(4652), Some("24H2")),
            "Windows 11 24H2 (build 26100.4652)"
        );
        assert_eq!(
            name(Some(19_045), Some(5011), Some("22H2")),
            "Windows 10 22H2 (build 19045.5011)"
        );
        assert_eq!(name(Some(22_000), None, None), "Windows 11 (build 22000)");
        assert_eq!(name(None, Some(1), Some("24H2")), "Windows");
    }
}
