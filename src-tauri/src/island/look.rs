//! The Island's look on Windows: reads the screen for it, tells the page.
//! The rule is `kaleo_core::island::look` (KD-441).
//!
//! - Closed, it reads the whole place it opens to, once, on the main
//!   thread: before it shows, when it comes to rest closed, when Windows
//!   says another window is there (`BehindWatch`) and when the wallpaper is
//!   another one ([`desk_changed`]). Nothing polls.
//! - From the moment it begins to open the tone stays, and nothing more is
//!   read: it has the glass for what lies there.
//! - The tone over the bare desktop is the wallpaper's own, from the
//!   picture the dock is read on too.
//!
//! What is read is never logged or written; the colours of one reading are
//! kept until the next.

use std::time::{Duration, Instant};

use kaleo_core::appbar::Rect;
use kaleo_core::glass::Under;
use kaleo_core::island::look::{Bare, By, Kept, Look, Sight, hides, is_open, opens_to};
use kaleo_core::island::on_screen;
use kaleo_core::win::{behind, screen, theme};
use tauri_specta::Event;
use tracing::{debug, info, warn};

use super::{LABEL, State, Told, px, watch_behind, with};
use crate::ipc::{GlassLook, IslandGlass, IslandLook};

/// From Windows naming a new wallpaper to it standing still on the screen:
/// Windows fades it in. The icons on it are read then.
const PICTURE_UP: Duration = Duration::from_secs(2);

/// What the Island's look is made of now (`State::looks`).
#[derive(Default)]
pub(super) struct Looks {
    kept: Option<Kept>,
    /// The surface is open, or on its way there or back.
    open: bool,
    /// How many times the desk changed: a look owed for an older change is
    /// over.
    desks: u32,
}

impl Looks {
    /// The window was hidden: it comes back with a look of its own.
    pub(super) fn hidden(&mut self) {
        self.open = false;
    }
}

/// The closed surface on the screen, in physical pixels, and the scale:
/// where it last came to rest, or where the pill will.
fn closed(state: &State) -> Option<(Rect, f64)> {
    let scale = state.area?.scale;
    let (left, top, width, _) = state.frame?;
    let rect = match (state.spans.first(), state.spans.last()) {
        (Some(first), Some(last)) => Rect {
            left: first.0,
            top: state.rows.0,
            right: last.1,
            // Never taller than the pill: it may have been open when its
            // window went.
            bottom: state.rows.1.min(state.rows.0 + px(44.0, scale)),
        },
        // Nothing drawn yet: where the compact pill rests.
        _ => Rect {
            left: left + width / 2 - px(100.0, scale),
            top: top + px(16.0, scale),
            right: left + width / 2 + px(100.0, scale),
            bottom: top + px(60.0, scale),
        },
    };
    Some((rect, scale))
}

/// The place the Island opens to: what a watch on it follows.
pub(super) fn place(state: &State) -> Option<Rect> {
    closed(state).map(|(closed, scale)| opens_to(closed, scale))
}

/// What the page last said it draws, as one box on the screen.
fn surface(state: &State) -> Option<Rect> {
    let (left, top, width, height) = state.frame?;
    let on = on_screen(&state.parts, left, top, width, height);
    Some(Rect {
        left: on.iter().map(|part| part.left).min()?,
        top: on.iter().map(|part| part.top).min()?,
        right: on.iter().map(|part| part.right).max()?,
        bottom: on.iter().map(|part| part.bottom).max()?,
    })
}

fn by() -> By {
    By {
        glass: crate::glass::settings(),
        apps_dark: theme::apps_use_dark(),
        scene: crate::glass::scene(),
    }
}

/// Reads the screen where the Island opens to. `hidden`: where the Island
/// itself is on it.
fn see(place: Rect, scale: f64, hidden: Option<Rect>) -> Sight {
    let started = Instant::now();
    let cell = crate::tone::cell(scale);
    let cells = screen::cells_in(place, cell);
    debug!(
        cells = cells.len(),
        read_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX),
        "island: read the place it opens to"
    );
    Sight::new(place, cell, cells, hidden)
}

/// Nothing read there.
fn unseen(place: Rect, scale: f64) -> Sight {
    Sight::new(place, crate::tone::cell(scale), Vec::new(), None)
}

/// The wallpaper alone, behind each size where no window is under it.
fn bare(closed: Rect, place: Rect, under: Option<Under>) -> Bare {
    let paper = |area| crate::glass::wallpaper_in(area).unwrap_or_default();
    Bare {
        // No window under the whole place is none under the pill either.
        closed: (under.is_none() || behind::under(closed).is_none()).then(|| paper(closed)),
        opened: under.is_none().then(|| paper(place)),
    }
}

/// Looks at what is behind the Island and, if its look changed, tells the
/// page. Returns whether it changed. `shown`: the window is on screen.
/// Open, nothing is read: the tone stays, and the glass grows where another
/// window came under it.
pub(super) fn look_again(shown: bool) -> bool {
    let Some(Some((closed, scale, surface, open))) = with(|state| {
        let (closed, scale) = closed(state)?;
        Some((closed, scale, surface(state), state.looks.open))
    }) else {
        return false;
    };
    if shown && open {
        let place = opens_to(closed, scale);
        let under = behind::under(place);
        return change(|kept| kept.changed(&by(), under, bare(closed, place, under)));
    }
    if let Some(solid) = crate::tone::solid_look() {
        with(|state| state.looks.kept = None);
        let GlassLook { dark, guard, help } = solid;
        let look = IslandGlass {
            dark,
            guard,
            help,
            ..IslandGlass::default()
        };
        return tell(look, shown);
    }
    let place = opens_to(closed, scale);
    let hidden = shown.then(|| hides(surface.unwrap_or(closed), scale));
    let under = behind::under(place);
    let bare = bare(closed, place, under);
    let by = by();
    // Over the bare desktop the wallpaper says it all.
    let sight = if by.reads_paper(&bare) {
        unseen(place, scale)
    } else {
        see(place, scale, hidden)
    };
    let mut kept = Kept::read(&by, closed, sight, under, bare);
    // It comes back open.
    let tall = surface.filter(|on| !shown && is_open(on.top, on.bottom, scale));
    if let Some(on) = tall {
        kept.opens();
        kept.covers(&by, on);
    }
    picked(&kept);
    let look = glass_look(&kept);
    with(|state| {
        state.looks.kept = Some(kept);
        state.looks.open = tall.is_some();
    });
    tell(look, shown)
}

/// The surface is somewhere else while the window shows. `resting`: it came
/// to rest; `moved`: somewhere new.
pub(super) fn surface_moved(resting: bool, moved: bool) {
    let Some(Some((scale, on, was_open))) = with(|state| {
        if !state.shown {
            return None;
        }
        Some((state.area?.scale, surface(state)?, state.looks.open))
    }) else {
        return;
    };
    let tall = is_open(on.top, on.bottom, scale);
    if tall && !was_open {
        with(|state| {
            state.looks.open = true;
            if let Some(kept) = state.looks.kept.as_mut() {
                kept.opens();
            }
        });
    }
    if tall || (was_open && !resting) {
        change(|kept| kept.covers(&by(), on));
    } else if resting && (moved || was_open) {
        with(|state| state.looks.open = false);
        look_again(true);
        watch_behind();
    }
}

/// Gives an open Island the glass `needs` says, and its texts their covers.
fn change(needs: impl FnOnce(&mut Kept) -> Option<Look>) -> bool {
    let changed = with(|state| {
        let kept = state.looks.kept.as_mut()?;
        if needs(kept).is_some() {
            picked(kept);
        }
        Some(glass_look(kept))
    })
    .flatten();
    changed.is_some_and(|look| tell(look, true))
}

/// The wallpaper, the glass or the tone changed (`tone::apply`): Windows
/// says nothing of that to whoever watches its windows. Main thread.
///
/// Over the bare desktop the new picture's colours are known before it is
/// on the screen, so the Island takes its tone with the dock and the
/// widgets. What lies on it is read once it stands still.
pub fn desk_changed() {
    let Some(Some((app, desks))) = with(|state| {
        state.looks.desks = state.looks.desks.wrapping_add(1);
        // Hidden, it looks before it shows.
        if !state.shown {
            return None;
        }
        Some((state.app.clone()?, state.looks.desks))
    }) else {
        return;
    };
    let on_picture = with(|state| {
        let (closed, scale) = closed(state)?;
        Some((closed, scale, surface(state), state.looks.open))
    })
    .flatten();
    if let Some((closed, scale, surface, open)) = on_picture {
        let place = opens_to(closed, scale);
        if open {
            let on = surface.unwrap_or(place);
            let bare = bare(closed, place, behind::under(place));
            change(|kept| kept.repainted(&by(), on, bare));
        } else if crate::solid::wanted() {
            look_again(true);
        } else if behind::under(closed).is_none() {
            let under = behind::under(place);
            let kept = Kept::read(
                &by(),
                closed,
                unseen(place, scale),
                under,
                bare(closed, place, under),
            );
            picked(&kept);
            let look = glass_look(&kept);
            with(|state| state.looks.kept = Some(kept));
            tell(look, true);
        }
    }
    std::thread::spawn(move || {
        std::thread::sleep(PICTURE_UP);
        let _ = app.run_on_main_thread(move || {
            let owed = with(|state| state.shown && state.looks.desks == desks);
            if owed == Some(true) {
                look_again(true);
            }
        });
    });
}

/// Says which look was picked, in the words every popup's is said in
/// (`tone::look_behind`).
fn picked(kept: &Kept) {
    let look = kept.look();
    debug!(
        what = LABEL,
        tone = ?look.tone,
        guard = look.guard > 0,
        worst = kept.worst(),
        percent = look.guard,
        help = look.help,
        "popup tone: picked"
    );
}

fn glass_look(kept: &Kept) -> IslandGlass {
    let look = kept.look();
    // `by` asks glass.rs too, so it is asked first.
    let by = by();
    let names = kept.names(&by, crate::glass::icons().as_deref());
    IslandGlass {
        dark: look.tone.is_dark(),
        guard: look.guard,
        help: look.help,
        backed: names.closed,
        backed_open: names.opened,
    }
}

/// Windows said where the desktop's icons are. Hidden, the Island takes it
/// in before it shows.
pub fn names_heard() {
    let look = with(|state| {
        let kept = state.looks.kept.as_ref().filter(|_| state.shown)?;
        Some(glass_look(kept))
    });
    if let Some(Some(look)) = look {
        tell(look, true);
    }
}

/// Tells the page `look` where that is not the one it has.
fn tell(look: IslandGlass, shown: bool) -> bool {
    let Some(Some((app, open))) = with(|state| {
        if state.look.look() == Some(look) {
            return None;
        }
        state.look = Told::Waiting(look);
        state.told = state.told.wrapping_add(1);
        Some((state.app.clone()?, state.looks.open))
    }) else {
        return false;
    };
    info!(
        dark = look.dark,
        guard = look.guard,
        help = look.help,
        shown,
        open,
        names = look.backed,
        names_open = look.backed_open,
        "island: look"
    );
    if let Err(err) = IslandLook(look).emit_to(&app, LABEL) {
        warn!(%err, "island: the page was not told its look");
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    /// A build hung a second after every start (KD-475): what the look asks
    /// of glass.rs waited for a lock that the look held itself. On a thread
    /// of its own, so that a hang is a failed test and not a stuck one.
    #[test]
    fn a_look_over_the_desktops_icons_comes_back() {
        let (say, heard) = mpsc::channel();
        std::thread::spawn(move || {
            let closed = Rect {
                left: 900,
                top: 16,
                right: 1020,
                bottom: 60,
            };
            crate::glass::icons_are(Some(vec![closed]));
            let bare = Bare {
                closed: Some(Vec::new()),
                opened: Some(Vec::new()),
            };
            let sight = unseen(opens_to(closed, 1.0), 1.0);
            let kept = Kept::read(&by(), closed, sight, None, bare);
            let _ = say.send(glass_look(&kept));
        });
        assert!(heard.recv_timeout(Duration::from_secs(20)).is_ok());
    }
}
