//! "Copy diagnostics": a plain-text report the user can paste into a support
//! email. Built only when the user asks, never sent anywhere by the app.

use std::fmt::Write;

/// One labelled section of the report.
#[derive(Debug, Clone)]
pub struct Section {
    pub title: &'static str,
    pub body: String,
}

/// Renders the sections as text. Paths under the user's profile are
/// shortened to `%USERPROFILE%` so the user name isn't pasted around.
#[must_use]
pub fn render(sections: &[Section], user_profile: Option<&str>) -> String {
    let mut out = String::from("Kaleo Dock diagnostics\n");
    for section in sections {
        let _ = write!(out, "\n## {}\n{}\n", section.title, section.body.trim_end());
    }
    match user_profile {
        Some(profile) if !profile.is_empty() => out.replace(profile, "%USERPROFILE%"),
        _ => out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_sections_and_hides_the_profile_path() {
        let text = render(
            &[
                Section {
                    title: "App",
                    body: "version 0.1.0\n".into(),
                },
                Section {
                    title: "Log",
                    body: r"opened C:\Users\Abebe\AppData\Local\KaleoDock\settings.json".into(),
                },
            ],
            Some(r"C:\Users\Abebe"),
        );
        assert!(text.starts_with("Kaleo Dock diagnostics\n"));
        assert!(text.contains("## App\nversion 0.1.0\n"));
        assert!(text.contains(r"%USERPROFILE%\AppData\Local\KaleoDock"));
        assert!(!text.contains("Abebe"));
    }
}
