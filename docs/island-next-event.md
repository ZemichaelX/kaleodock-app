# Next event on the Island: the switch (KD-021)

The owner's decision of 23 December: the Island's Next event has a switch, "Next event on the Island", on by default. The Island needs the calendar only while a link is set, that switch is on, and "Island" in Settings, Dock is not Off (KD-433; on Automatic also while the Island is away, as the event may bring it).

## What it does

- **On** (the default): as before. From 30 minutes before an event starts until 5 minutes after, the Island shows it.
- **Off**: the Island shows no event, and no timer waits for one. The calendar is not read on the Island's account. If nothing else shows the calendar (no calendar widget out, "Focus when a meeting starts" off), the link is not downloaded at all.
- The switch is kept in `%LOCALAPPDATA%\KaleoDock\island.json` (`{"nextEvent":false}`). No file, a damaged one, or one from a build without the choice reads as on. It is Kaleo's own file; nothing in Windows changes.

## When the clock jumps

The Island waits for the moment an event comes within 30 minutes. A timer counts the PC's steady time, not its clock. When Windows puts the clock right, the user sets it, or the PC sleeps through the wait, one long timer would end that much late: the event showed late, up to the calendar's next read 15 minutes on, or not before it had begun.

So the wait is taken in looks of one minute (`LOOK_MS` in `src/island/sources.tsx`). A look reads the clock and works out again what is due. It draws nothing unless an event shows or has just stopped showing, so the Island's page is not drawn again while it waits. After a jump forward or a sleep the event shows within the minute, and after a jump back it goes within the minute.

There is one timer while an event is ahead, and none when no calendar is connected, when no event is ahead, or with the switch off. Windows has no message for the page to wait on here; the core hears a resume from sleep but not a change of the clock, and a minute's look covers both.

## Who tells the calendar's reader

Lane 3 owns the reader (`src-tauri/src/calendar.rs`) and its call, `calendar::needed(For, on)`. Two of its three users are here:

| Who | Says it needs the calendar | Where |
|---|---|---|
| The Island's Next event | while the switch is on and the Island is not Off | `island::calendar_needed`, called at the start, at the switch and when the Island's choice changes |
| "Focus when a meeting starts" | while that Smart moment is on | `moments::start` and `moments::set_switches` |

The reader itself knows whether a link is set, so neither passes that.

## The pieces

- `crates/core/src/island.rs`: `Choices { next_event }`, its default and its file's text.
- `src-tauri/src/island.rs`: loads the choice when the Island starts, `next_event()`, `set_next_event(on)`.
- `src/island/sources.tsx`: `IslandAgendaCore.shown`, the switch as the Island's page reads it. Until it has answered, no event shows, so an event the user turned off never shows for a moment at start. Where there is no switch (tests, previews) the event shows.
- `src/island/NextEventRow.tsx`: the row for Settings.
- Commands `island_next_event`, `set_island_next_event(on)` and the event `IslandNextEventChanged` (the lead's files, in a "For the lead" commit).

## Later

One clock watcher in the core for every page. `crates/core/src/win/shell_window.rs` already hears the resume from sleep (`PBT_APMRESUMEAUTOMATIC`); `WM_TIMECHANGE` could join it, and the two go out to the pages as one event. The Island's minute look, and the calendar widgets' own look for a moved clock, could then wait on that event and run no timer of their own while nothing is due. Not built: the minute look is within the idle budget and stays until then.

## Left for lane 5

One line, under the Calendar row (`CalendarRow`, lane 3's) wherever that is placed:

```tsx
<NextEventRow core={tauriNextEventRowCore} />
```

`tauriNextEventRowCore` is in `src/ipc/core.ts`. Until the row is placed the switch can't be reached and stays on, which is how the Island behaves today.
