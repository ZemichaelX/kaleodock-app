# The Island steps aside for windows (KD-419)

The owner's decision of 26 December 2026; the brief is
`docs/island-and-music.md`. This is how it is built.

## What the user gets

Settings, Dock, "Island":

- **Automatic** (the default, also for a settings file without the
  choice). With nothing under it the Island is as it was. With a window of
  another app under it, it stays away and comes only
  - for 4 s when a song starts, changes or goes on after a pause; a skip
    begins the 4 s again, with no close in between
  - for 4 s when a timer starts, then from 10 s before its end until it is
    over; "Timer done" as before
  - for 4 s five minutes before an event, and for 10 s when it starts
  - for charging and a launched app: their few seconds, as before
  - for 4 s when Do Not Disturb comes on
  - when the pointer rests 250 ms at the top edge of the screen above it; it
    stays while the pointer is on the edge or on the Island and goes 300 ms
    after
  - with the dock on the top edge: when the dock comes in, and no edge of
    its own

  Charging, "opened just now" and "Timer done" stand in front of these. A
  song, a timer or Do Not Disturb that starts under one has its own 4 s once
  it is over.
  - by F6; it goes when the keyboard leaves it.
- **Always**: on top of every window while anything is live, as before.
- **Off**: never shown. A timer that ends still has its toast.

Stepping aside it goes up by its own height and fades in 200 ms, and comes
back down the same way. Under reduced motion it only fades. While it is
away its window is hidden and nothing of Kaleo's takes the pointer where it
was, except the strip below. Called back while it is still on its way out,
it turns round and stands whole.

## How

| Part | Where |
|---|---|
| The rule: which lasting states show now, and when that next changes | `src/island/aside.ts` |
| What the page hears and keeps for it | `src/island/useAside.ts`, `Island.tsx` |
| Whether a window is under it, the top edge's strip, F6 | `src-tauri/src/island_aside.rs` |
| The places on screen | `crates/core/src/island.rs` (`Beside::under`, `edge_strip`, `compact_span`) |
| The setting | `crates/core/src/island.rs` (`IslandMode`), `DockSettings::island`, settings version 18 |

- **A window under it** is the dock's own question, "is a window in the
  way", asked of the Island's place: the compact Island and 8 around it.
  One rule and one kind of watch for both (`win::in_the_way`): shown, not
  minimised, not cloaked, not click-through, not a tool window, not wholly
  clear (the Island's rule only), not one of Windows' panes, not Kaleo's own. It hears Windows'
  window events and polls nothing. A window the user drags or sizes counts
  once it is let go.
- The watch runs only while the choice is Automatic and the page says
  something lasting is live (`island_waits`). Before it starts there is one
  look, and until the page has been told it takes the place for covered: the
  Island never shows over a window and then goes.
- **The strip** is 2 px high and 200 wide, at the top edge above the Island.
  It is a window that draws nothing (`win::sensor`), and it is there only
  while the Island is away with something live. It never keeps a press from
  the window under it: at the pointer's first touch it lets go of everything
  and one wait of 250 ms begins. At its end the app looks once. The pointer
  still there and nothing pressed: the Island comes, and the strip takes the
  pointer again to tell when it leaves. The pointer gone: the strip is back.
  A button was pressed: the Island does not come until the pointer has left
  and returned, and the strip stays out of the way for the next press.
  Windows tells nobody of a pointer over another program's window, so whether
  it has gone is then looked at after 0.5 s and once a second: only while it
  stands in those 200 by 2 px where it has pressed. That is the one thing
  here that looks again by itself.
- The page reads the clock when something is heard and at each moment the
  answer may change (`nextTurn`), never in between. **The app keeps the
  time** for it (`island_wake_at`, `IslandTurn`): a page hidden for five
  minutes may have its own timers woken only once a minute. A timer's end is
  one of those moments, so its toast is on time with the Island away or off.
  One thread waits for the one moment asked for last, and goes by the PC's
  clock: it tells the page when the moment has come, not when a wait ends.
  Windows does not count the time asleep in a wait, so after the PC wakes,
  or its clock is set, it looks at once and the page reads its clock again.
- With the choice on Off the calendar is not read for the Island.
- **A song** is another one when the core's count goes up
  (`NowPlayingView.song`, KD-420), never for other words or a later cover of
  the same one. Until that count is there it goes by title and artist.
- What the page finds as it begins is no call: its process is recycled now
  and then, and a song that already plays has not started. Until the app has
  said whether a window is under it, nothing that lasts is shown.
- A pointer that rests where the Island comes does not hold it or open it
  until it has moved 4 px.

## For tests

`KALEO_ISLAND` in the environment (`automatic`, `always`, `off`) stands in
for the choice in Settings, in any build, as `KALEO_LOG` does for the log.
Every CI check runs with `always` (`scripts/ci/Kaleo.ps1`): they judge the
Island's pointer, look and place where it stays. `scripts/ci/island-aside.ps1`
takes it away and judges the rest, and so do the scripts that measure idle
CPU and memory (`measure.ps1`, `memory-*.ps1`, `suspend-compare.ps1`,
`waiting-memory.ps1`, `in-the-way.ps1`): that is what everybody has. Nothing
is saved by it.

The test build's `island-timer-cue` has a second cue,
`KaleoBench.IslandShortTimer`: a timer of one minute, so that its end comes
within a job.

## Not judged on the test machine

Two screens; the dock on the top edge; 125%; reduced motion; both looks;
F6; a song from a real player; and how the motion looks to the eye. They are
on the owner's list. Songs, a late cover and ten skips are judged with the
test player (`song-player.exe`, KD-420) where the build has it, and "never
blinks" and "no flicker" by the glitch watcher's recorder, frame by frame.
