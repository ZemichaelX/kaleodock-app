# The Island: a Scene's timer

The site says Focus and Create start a 25 minute focus timer. Scenes are switched in the core, and a Scene can come on by itself, so no page is in that call. The core sends an event and the Island's page starts the timer, because it is the page that is always there.

## The event

`IslandStartTimer { minutes, focusWidget }` (`src-tauri/src/ipc.rs`), sent once each time Focus or Create comes on, by hand or by itself (`start_timer` in `src-tauri/src/scenes/win.rs`; what it asks for is `Settings::scene_timer`). A Scene that was still on when Kaleo quit sends nothing at the next start:

- `minutes`: how long. 25 for Focus and Create.
- `focusWidget`: the id of that Scene's Focus widget, or none when the user took it off.

## What the Island does with it

`startSceneTimer` in `src/island/startTimer.ts`, heard through `IslandCore.onStartTimer`:

1. **A timer that already runs is left alone**, whichever it is: another Focus widget's round, or the Island's own. A switch of Scene never throws a running one away.
2. **With the Scene's Focus widget**: that widget's timer starts where it stands, so the widget on the desk and the Island count the same one. A widget that was never started gets its first round. A round the user paused goes on with the time it had left. A break that was waiting is ended first, so what starts is focus. The widget keeps its own round length; `minutes` is not used for it.
3. **Without one**: the Island's own timer, `minutes` long. One the user had paused goes on from where it was instead.

Leaving the Scene stops nothing. The timer is the user's from then on.

## Decisions (mine, to change if the owner says otherwise)

- Rule 1 and "leaving the Scene doesn't stop it" are lane 5's proposal, with the orchestrator.
- A waiting break is ended, not started: the Scene promises a focus timer.
- A paused timer is resumed, not replaced: nothing of the user's is thrown away.

## Limit

Only the Island's page listens. If a build ever runs without that page, nothing starts the timer; the desktop widgets' page would then need the same listener.
