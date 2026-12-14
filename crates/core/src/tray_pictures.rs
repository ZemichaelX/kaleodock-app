//! Which picture goes with which mirrored tray icon.
//!
//! UI Automation gives an icon's tooltip and nothing else about it: no
//! pixels, no program. Windows keeps a record of every tray icon it has
//! seen (`HKCU\Control Panel\NotifyIconSettings`, read only): the
//! program's path, the first tooltip it saw and a still picture of the
//! first icon. A mirrored icon gets the record whose tooltip or program
//! name matches its own tooltip; each record goes to one icon at most.
//! With no match the icon shows without a picture (the dock draws a
//! neutral glyph), never somebody else's.

/// Windows' record of an icon, as far as matching goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The program, as Windows stored it (a known folder's id may stand
    /// for its start, as in `{6D809377-...}\Steam\steam.exe`).
    pub executable: String,
    /// The tooltip when Windows first saw the icon.
    pub tooltip: String,
    /// On the taskbar, which is where UI Automation can see it.
    pub promoted: bool,
}

/// For each tooltip in `names`, the index of its record in `records`.
pub fn pair(names: &[&str], records: &[Record]) -> Vec<Option<usize>> {
    let mut taken = vec![false; records.len()];
    let mut paired = vec![None; names.len()];
    // Best evidence first, across every icon, so a weak match for one icon
    // never takes the record another icon matches exactly.
    for strength in [Match::Exact, Match::FirstLine, Match::Program] {
        for (at, name) in names.iter().enumerate() {
            if paired[at].is_some() {
                continue;
            }
            // A promoted record first: only those can be on the taskbar.
            let found = [true, false].into_iter().find_map(|promoted| {
                (0..records.len()).find(|&index| {
                    !taken[index]
                        && records[index].promoted == promoted
                        && matches(name, &records[index], strength)
                })
            });
            if let Some(index) = found {
                taken[index] = true;
                paired[at] = Some(index);
            }
        }
    }
    paired
}

#[derive(Clone, Copy)]
enum Match {
    /// The same tooltip.
    Exact,
    /// The same first line (apps add a status line: "Steam" then "Online").
    FirstLine,
    /// The program's name appears in the tooltip (`OneDrive - Personal`).
    Program,
}

fn matches(name: &str, record: &Record, strength: Match) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    match strength {
        Match::Exact => name.eq_ignore_ascii_case(record.tooltip.trim()),
        Match::FirstLine => {
            let first = first_line(&record.tooltip);
            !first.is_empty() && first.eq_ignore_ascii_case(first_line(name))
        }
        Match::Program => program_name(&record.executable).is_some_and(|program| {
            program.len() >= 3 && name.to_lowercase().contains(&program.to_lowercase())
        }),
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default().trim()
}

/// `steam` for `...\Steam\steam.exe`.
pub fn program_name(executable: &str) -> Option<&str> {
    let file = executable.rsplit(['\\', '/']).next()?;
    let stem = file
        .rsplit_once('.')
        .map_or(file, |(stem, _extension)| stem);
    (!stem.is_empty()).then_some(stem)
}

/// A path that starts with a known folder's id (`{GUID}\rest`), split into
/// the id (without braces) and the rest.
pub fn known_folder(executable: &str) -> Option<(&str, &str)> {
    let inner = executable.strip_prefix('{')?;
    let (id, rest) = inner.split_once('}')?;
    let rest = rest.trim_start_matches('\\');
    (id.len() == 36).then_some((id, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(executable: &str, tooltip: &str, promoted: bool) -> Record {
        Record {
            executable: executable.into(),
            tooltip: tooltip.into(),
            promoted,
        }
    }

    #[test]
    fn exact_tooltips_pair_first() {
        let records = [
            record(r"C:\Apps\one.exe", "Steam", true),
            record(r"C:\Apps\steam.exe", "Steam", true),
        ];
        assert_eq!(pair(&["Steam"], &records), vec![Some(0)]);
    }

    #[test]
    fn a_status_line_still_pairs() {
        let records = [record(r"C:\Apps\steam.exe", "Steam", true)];
        assert_eq!(pair(&["Steam\nOnline"], &records), vec![Some(0)]);
    }

    #[test]
    fn the_program_name_pairs_when_the_tooltip_changed() {
        let records = [record(
            r"{6D809377-6AF0-444B-8957-A3773F02200E}\Microsoft OneDrive\OneDrive.exe",
            "OneDrive",
            true,
        )];
        assert_eq!(
            pair(&["onedrive - Personal\nUp to date"], &records),
            vec![Some(0)]
        );
    }

    #[test]
    fn a_record_goes_to_one_icon() {
        let records = [record(r"C:\Apps\steam.exe", "Steam", true)];
        assert_eq!(pair(&["Steam", "Steam"], &records), vec![Some(0), None]);
    }

    #[test]
    fn an_exact_match_beats_an_earlier_weak_one() {
        // The first icon only contains the program's name; the second is
        // the record's exact tooltip and must get it.
        let records = [record(r"C:\Apps\vpn.exe", "VPN connected", true)];
        assert_eq!(
            pair(&["Work vpn tools", "VPN connected"], &records),
            vec![None, Some(0)]
        );
    }

    #[test]
    fn promoted_records_come_first() {
        let records = [
            record(r"C:\Old\steam.exe", "Steam", false),
            record(r"C:\Apps\steam.exe", "Steam", true),
        ];
        assert_eq!(pair(&["Steam"], &records), vec![Some(1)]);
    }

    #[test]
    fn no_match_means_no_picture() {
        let records = [record(r"C:\Apps\x.exe", "Discord", true)];
        assert_eq!(pair(&["Volume", ""], &records), vec![None, None]);
    }

    #[test]
    fn short_program_names_never_match_inside_words() {
        let records = [record(r"C:\Apps\go.exe", "", true)];
        assert_eq!(pair(&["Google Drive"], &records), vec![None]);
    }

    #[test]
    fn program_names_and_known_folders() {
        assert_eq!(program_name(r"C:\A\steam.exe"), Some("steam"));
        assert_eq!(program_name("steam"), Some("steam"));
        assert_eq!(program_name(r"C:\A\"), None);
        assert_eq!(
            known_folder(r"{6D809377-6AF0-444B-8957-A3773F02200E}\Steam\steam.exe"),
            Some(("6D809377-6AF0-444B-8957-A3773F02200E", r"Steam\steam.exe"))
        );
        assert_eq!(known_folder(r"C:\Steam\steam.exe"), None);
    }
}
