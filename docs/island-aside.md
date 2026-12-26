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
  - by F6; it goes when the keyboard leaves it.
- **Always**: on top of every window while anything is live, as before.
- **Off**: never shown. A timer that ends still has its toast.

Stepping aside it goes up by its own height and fades in 200 ms, and comes
back down the same way. Under reduced motion it only fades. While it is
away its window is hidden and nothing of Kaleo's takes the pointer where it
was, except the strip below.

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
  clear, not one of Windows' panes, not Kaleo's own. It hears Windows'
  window events and polls nothing. A window the user drags or sizes counts
  once it is let go.
- The watch runs only while the choice is Automatic and the page says
  something lasting is live (`island_waits`). Before it starts there is one
  look, and until the page has been told it takes the place for covered: the
  Island never shows over a window and then goes.
- **The strip** is 2 px high and 200 wide, at the top edge above the Island.
  It is a window that draws nothing (`win::sensor`), and it is there only
  while the Island is away with something live. A press on it is not passed
  on: those 2 px, in the middle 200, do not reach the window under them
  while the Island is away. From the third pixel down everything does.
- The page reads the clock when something is heard and at each moment the
  answer may change (`nextTurn`), never in between. A hidden page's timers
  may be up to a second late, so "10 s before a timer's end" and "five
  minutes before an event" can be that late. A song is an event from
  Windows and is not.
- What the page finds as it begins is no call: its process is recycled now
  and then, and a song that already plays has not started.

## For tests

`KALEO_ISLAND` in the environment (`automatic`, `always`, `off`) stands in
for the choice in Settings, in any build, as `KALEO_LOG` does for the log.
Every CI check runs with `always` (`scripts/ci/Kaleo.ps1`): they judge the
Island's pointer, look and place where it stays. `scripts/ci/island-aside.ps1`
takes it away and judges the rest. Nothing is saved by it.

The test build's `island-timer-cue` has a second cue,
`KaleoBench.IslandShortTimer`: a timer of one minute, so that its end comes
within a job.

## Not judged on the test machine

Two screens; the dock on the top edge; 125%; reduced motion; both looks;
F6; a song from a real player; and how the motion looks. They are on the
owner's list.
