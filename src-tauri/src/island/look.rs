//! The Island's look on Windows: reads the screen for it, tells the page.
//! The rule is `kaleo_core::island::look` (KD-441).
//!
//! - Closed, it reads the whole place it opens to, once, on the main
//!   thread: before it shows, when it comes to rest closed, when Windows
//!   says another window is there (`BehindWatch`) and when the wallpaper is
//!   another one ([`desk_changed`]). Nothing polls.
//! - From the moment it begins to open the tone stays, and nothing more is
//!   read: it has the glass for what lies there.
//! - A window is any that can be seen there, not only one the taskbar shows:
//!   a dialog, a floating panel, a small video (KD-496,
//!   `kaleo_core::glass::stands`). One that is clear there is none: what
//!   was read is the wallpaper ([`kaleo_core::glass::pill`]).
//! - Before it shows over the bare desktop it reads where the letters of the
//!   icons' names are, if an icon lies there at all (KD-570). What came since,
//!   or wasn't drawn yet, is covered by its whole place until the next read.
//! - The tone over the bare desktop is the wallpaper's own, from the
//!   picture the dock is read on too.
//!
//! What is read is never logged or written; the colours of one reading are
//! kept until the next.

use std::time::{Duration, Instant};

use kaleo_core::appbar::Rect;
use kaleo_core::glass::beside::Shot;
use kaleo_core::glass::pill::Pill;
use kaleo_core::glass::{TextLook, Under, Written};
use kaleo_core::island::look::{
    Bare, Beside, By, Kept, Look, Sight, beside, columns, hides, is_open, opens_to, reads,
};
use kaleo_core::island::on_screen;
use kaleo_core::tone::{Tone, cells};
use kaleo_core::win::{behind, screen, theme};
use tracing::{debug, info};

use super::{LABEL, State, Told, px, watch_behind, with};
use crate::ipc::{GlassLook, IslandGlass, IslandName};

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
    /// When it last did: until [`PICTURE_UP`] later the screen shows neither
    /// the old wallpaper nor the new one.
    changed: Option<Instant>,
    /// The last window that was seen to be clear there (KD-496). It is kept
    /// while another one is over it.
    clear: Option<Under>,
    /// What was written on the bare desktop there, read before the Island
    /// came (KD-570). It holds until it is read again.
    written: Option<Written>,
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

/// What the page last said it draws, on the screen.
fn parts(state: &State) -> Vec<Rect> {
    state
        .frame
        .map_or_else(Vec::new, |(left, top, width, height)| {
            on_screen(&state.parts, left, top, width, height)
        })
}

/// The same as one box.
fn surface(state: &State) -> Option<Rect> {
    let on = parts(state);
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

/// The screen at the place the Island opens to, pixel by pixel.
struct Read {
    bgra: Vec<u8>,
    width: u32,
    height: u32,
    /// What the pill stands on, as far as it can be seen.
    beside: Beside,
}

/// Reads the place the pill `closed` opens to, with the Island at `hidden` on
/// it.
fn read(closed: Rect, scale: f64, hidden: Option<Rect>) -> Option<Read> {
    let started = Instant::now();
    let place = opens_to(closed, scale);
    let area = hidden.map_or(place, |hidden| reads(closed, hidden, scale));
    let read = screen::pixels_in(area);
    debug!(
        read = read.is_some(),
        read_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX),
        "island: read the place it opens to"
    );
    let (bgra, width, height) = read?;
    let beside = beside(&bgra, area, closed, hidden, scale);
    // A pill nearly as wide as the place: more was read than is there.
    let (bgra, width) = if area == place {
        (bgra, width)
    } else {
        columns(&bgra, area, place)?
    };
    Some(Read {
        bgra,
        width,
        height,
        beside,
    })
}

/// `read` as the look is picked from it. `hidden`: where the Island itself is
/// on it.
fn sight(read: Option<&Read>, place: Rect, scale: f64, hidden: Option<Rect>) -> Sight {
    let cell = crate::tone::cell(scale);
    let cells = read.map_or_else(Vec::new, |read| {
        cells(&read.bgra, read.width, read.height, cell)
    });
    let beside = read.map_or_else(Beside::default, |read| read.beside.clone());
    Sight::new(place, cell, cells, hidden).and_beside(beside)
}

/// The window under `place`; none where that one was seen to be clear.
fn under(place: Rect) -> Option<Under> {
    let clear = with(|state| state.looks.clear).flatten();
    behind::solid(place).filter(|under| Some(*under) != clear)
}

/// Whether the window `under` the closed Island is clear there, by what was
/// `read`. `shown`: the Island is on the screen.
fn is_clear(under: Under, read: &Read, place: Rect, scale: f64, shown: bool) -> bool {
    let Some((parts, look, before, fading)) = with(|state| {
        let changed = state.looks.changed;
        (
            if shown { parts(state) } else { Vec::new() },
            state.look.look().cloned(),
            state.looks.clear == Some(under),
            changed.is_some_and(|at| at.elapsed() < PICTURE_UP),
        )
    }) else {
        return false;
    };
    // Neither picture can be told while one turns into the other.
    if before && fading {
        return true;
    }
    let pill = match look {
        // What is behind the pill was seen when the window was, before the
        // Island came or another window lay over it.
        _ if !shown || before => None,
        Some(look) => Some(Pill {
            parts: &parts,
            look: TextLook {
                tone: Tone::from_dark(look.dark),
                guard: (look.guard > 0).then_some(look.guard),
                help: look.help,
            },
            patched: look.help > 0 || !look.names.is_empty(),
        }),
        None => return false,
    };
    let shot = Shot {
        bgra: &read.bgra,
        area: place,
    };
    let clear = crate::glass::only_wallpaper_at_island(shot, &parts, pill.as_ref(), scale);
    debug!(clear, shown, "island: a window under it, read");
    clear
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
        closed: (under.is_none() || behind::solid(closed).is_none()).then(|| paper(closed)),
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
        let under = under(place);
        return change(|kept| kept.changed(&by(), under, bare(closed, place, under)));
    }
    if let Some(solid) = crate::tone::solid_look(crate::tone::OpensFrom::Itself) {
        with(|state| state.looks.kept = None);
        let GlassLook { dark, guard, help } = solid;
        let look = IslandGlass {
            dark,
            guard,
            help,
            ..IslandGlass::default()
        };
        return tell(&look, shown);
    }
    let place = opens_to(closed, scale);
    let hidden = shown.then(|| hides(surface.unwrap_or(closed), scale));
    let there = behind::solid(place);
    let mut seen = there.and_then(|_| read(closed, scale, hidden));
    let clear = there
        .zip(seen.as_ref())
        .is_some_and(|(under, seen)| is_clear(under, seen, place, scale, shown));
    with(|state| {
        // Another one says nothing of it.
        if clear || there.is_none() || there == state.looks.clear {
            state.looks.clear = there.filter(|_| clear);
        }
    });
    let under = there.filter(|_| !clear);
    let bare = bare(closed, place, under);
    let by = by();
    // Over the bare desktop the wallpaper says it all.
    let sight = if by.reads_paper(&bare) {
        unseen(place, scale)
    } else {
        seen = seen.or_else(|| read(closed, scale, hidden));
        sight(seen.as_ref(), place, scale, hidden)
    };
    let mut kept = Kept::read(&by, closed, sight, under, bare);
    // It comes back open.
    let tall = surface.filter(|on| !shown && is_open(on.top, on.bottom, scale));
    if let Some(on) = tall {
        kept.opens();
        kept.covers(&by, on);
    }
    if let Some(on) = kept.on_desktop(&by).filter(|_| !shown) {
        read_names(on, closed, scale, seen);
    }
    picked(&kept);
    let look = glass_look(&kept, with(|state| window(state)).flatten());
    with(|state| {
        state.looks.kept = Some(kept);
        state.looks.open = tall.is_some();
    });
    tell(&look, shown)
}

/// Reads what is written on the bare desktop at `bare`, where the pill
/// `closed` is about to show: `seen`, or the screen where that wasn't read.
fn read_names(bare: Rect, closed: Rect, scale: f64, seen: Option<Read>) {
    if !crate::glass::may_be_written(bare) {
        return;
    }
    let place = opens_to(closed, scale);
    let written = seen
        .or_else(|| read(closed, scale, None))
        .and_then(|seen| crate::glass::written_on(&seen.bgra, place, bare, scale));
    let Some(written) = written else {
        return;
    };
    with(|state| {
        // One of the pill alone says less than one of the whole place.
        let less = |was: &Written| was.covers(place) && !written.covers(place);
        if !state.looks.written.as_ref().is_some_and(less) {
            state.looks.written = Some(written);
        }
    });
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
        let window = window(state);
        let kept = state.looks.kept.as_mut()?;
        if needs(kept).is_some() {
            picked(kept);
        }
        Some(glass_look(kept, window))
    })
    .flatten();
    changed.is_some_and(|look| tell(&look, true))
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
        state.looks.changed = Some(Instant::now());
        Some((state.app.clone()?, state.looks.desks))
    }) else {
        return;
    };
    let on_picture = with(|state| {
        // Hidden, it looks before it shows.
        if !state.shown {
            return None;
        }
        let (closed, scale) = closed(state)?;
        Some((closed, scale, surface(state), state.looks.open))
    })
    .flatten();
    if let Some((closed, scale, surface, open)) = on_picture {
        let place = opens_to(closed, scale);
        if open {
            let on = surface.unwrap_or(place);
            let bare = bare(closed, place, under(place));
            change(|kept| kept.repainted(&by(), on, bare));
        } else if crate::solid::wanted() {
            look_again(true);
        } else if under(place).is_none() || behind::solid(closed).is_none() {
            let under = under(place);
            let kept = Kept::read(
                &by(),
                closed,
                unseen(place, scale),
                under,
                bare(closed, place, under),
            );
            picked(&kept);
            let look = glass_look(&kept, with(|state| window(state)).flatten());
            with(|state| state.looks.kept = Some(kept));
            tell(&look, true);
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

/// What its words lie on is told by: its window's left top corner on the
/// screen, its scale, and what was last read there.
type Window = ((i32, i32), f64, Option<Written>);

fn window(state: &State) -> Option<Window> {
    let ((left, top, ..), area) = (state.frame?, state.area?);
    Some(((left, top), area.scale, state.looks.written.clone()))
}

/// `window` is given, as whoever has the state open can't be asked for it.
fn glass_look(kept: &Kept, window: Option<Window>) -> IslandGlass {
    let Look { tone, guard, help } = kept.look();
    let look = TextLook {
        tone,
        guard: (guard > 0).then_some(guard),
        help,
    };
    let names = kept.on_desktop(&by()).zip(window);
    IslandGlass {
        dark: tone.is_dark(),
        guard,
        help,
        names: names.map_or_else(Vec::new, |(area, window)| names_in(look, area, &window)),
    }
}

/// What runs behind its words at `area`, in its `window`'s own px.
fn names_in(look: TextLook, area: Rect, window: &Window) -> Vec<IslandName> {
    let (corner, scale, written) = window;
    crate::glass::behind_words(look, area, *scale, written.as_ref())
        .into_iter()
        .map(|name| {
            let [left, top, right, bottom] = crate::widgets::on_page(&name.area, *corner, *scale);
            IslandName {
                left,
                top,
                right,
                bottom,
                colour: name.colour,
                strength: name.strength,
                seen: name.seen,
            }
        })
        .collect()
}

/// Windows said where the desktop's icons are, or a widget came, went or
/// moved. Hidden, the Island takes it in before it shows.
///
/// A window may have been taken for one only because nobody knew that yet
/// (KD-496): closed over one it looks again.
pub fn names_heard() {
    let again = with(|state| {
        let kept = state.looks.kept.as_ref()?;
        Some(state.shown && !state.looks.open && kept.is_over_window())
    });
    if again.flatten() == Some(true) {
        look_again(true);
        return;
    }
    let look = with(|state| {
        let kept = state.looks.kept.as_ref().filter(|_| state.shown)?;
        Some(glass_look(kept, window(state)))
    });
    if let Some(Some(look)) = look {
        tell(&look, true);
    }
}

/// Tells the page `look` where that is not the one it has.
fn tell(look: &IslandGlass, shown: bool) -> bool {
    let Some((app, open, pill)) = with(|state| {
        let fresh = is_news(state, look);
        fresh
            .then(|| Some((state.app.clone()?, state.looks.open, pill(state))))
            .flatten()
    })
    .flatten() else {
        return false;
    };
    info!(
        dark = look.dark,
        guard = look.guard,
        help = look.help,
        shown,
        open,
        names = pill.map(|pill| look.names.iter().any(|name| f64::from(name.top) < pill)),
        names_open = !look.names.is_empty(),
        "island: look"
    );
    super::say_look(&app, look);
    true
}

/// Notes `look` as the one the page is told now. False where it has it.
fn is_news(state: &mut State, look: &IslandGlass) -> bool {
    if state.look.look() == Some(look) {
        return false;
    }
    state.look = Told::Waiting(look.clone());
    state.told = state.told.wrapping_add(1);
    true
}

/// Where the closed pill ends, in the window's own px, for the log alone: not
/// known yet, it keeps nothing from the page.
fn pill(state: &State) -> Option<f64> {
    let ((closed, scale), (_, top, ..)) = (closed(state)?, state.frame?);
    Some(f64::from(closed.bottom - top) / scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A look noted as told and not sent would never be sent again: the next
    /// one like it is no news.
    #[test]
    fn a_look_before_the_window_has_its_place_is_news_all_the_same() {
        let mut state = State::default();
        let look = IslandGlass {
            dark: true,
            ..IslandGlass::default()
        };
        assert!(pill(&state).is_none(), "nothing for the log");
        assert!(is_news(&mut state, &look), "and the page is told");
        assert!(!is_news(&mut state, &look), "once");
    }
}
