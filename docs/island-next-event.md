# Next event on the Island: the switch (KD-021)

The owner's decision of 23 December: the Island's Next event has a switch, "Next event on the Island", on by default. The Island needs the calendar only while a link is set and that switch is on.

## What it does

- **On** (the default): as before. From 30 minutes before an event starts until 5 minutes after, the Island shows it.
- **Off**: the Island shows no event, and no timer waits for one. The calendar is not read on the Island's account. If nothing else shows the calendar (no calendar widget out, "Focus when a meeting starts" off), the link is not downloaded at all.
- The switch is kept in `%LOCALAPPDATA%\KaleoDock\island.json` (`{"nextEvent":false}`). No file, a damaged one, or one from a build without the choice reads as on. It is Kaleo's own file; nothing in Windows changes.

## Who tells the calendar's reader

Lane 3 owns the reader (`src-tauri/src/calendar.rs`) and its call, `calendar::needed(For, on)`. Two of its three users are here:

| Who | Says it needs the calendar | Where |
|---|---|---|
| The Island's Next event | while the switch is on | `island::start` and `island::set_next_event` |
| "Focus when a meeting starts" | while that Smart moment is on | `moments::start` and `moments::set_switches` |

The reader itself knows whether a link is set, so neither passes that.

## The pieces

- `crates/core/src/island.rs`: `Choices { next_event }`, its default and its file's text.
- `src-tauri/src/island.rs`: loads the choice when the Island starts, `next_event()`, `set_next_event(on)`.
- `src/island/sources.tsx`: `IslandAgendaCore.shown`, the switch as the Island's page reads it. Until it has answered, no event shows, so an event the user turned off never shows for a moment at start. Where there is no switch (tests, previews) the event shows.
- `src/island/NextEventRow.tsx`: the row for Settings.
- Commands `island_next_event`, `set_island_next_event(on)` and the event `IslandNextEventChanged` (the lead's files, in a "For the lead" commit).

## Left for lane 5

One line, under the Calendar row (`CalendarRow`, lane 3's) wherever that is placed:

```tsx
<NextEventRow core={tauriNextEventRowCore} />
```

`tauriNextEventRowCore` is in `src/ipc/core.ts`. Until the row is placed the switch can't be reached and stays on, which is how the Island behaves today.
