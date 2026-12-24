# The Island: a Scene's timer

The site says Focus and Create start a 25 minute focus timer. Scenes are switched in the core, and a Scene can come on by itself, so no page is in that call. The core sends an event and the Island's page starts the timer, because it is the page that is always there.

## How a Scene asks

Where a Scene comes on, by hand or by itself, it calls one function (`start_timer` in `src-tauri/src/scenes/win.rs`; what it asks for is `Settings::scene_timer`):

    crate::island::start_timer(app, minutes, focus_widget)

A Scene that was still on when Kaleo quit asks for nothing at the next start.

- `minutes`: how long. 25 for Focus and Create.
- `focus_widget`: the id of that Scene's Focus widget, or `None` when the user took it off.

The ask is kept in the core until the Island's page has taken it once. A Scene can come on before that page has loaded, so the page asks for what waits (`island_take_timer`) both when it is told (the `IslandStartTimer` event) and when it loads. Whichever comes first starts the timer; the other finds nothing, so it never starts twice. An ask nobody took within two minutes is dropped: a timer that starts minutes late is not what the Scene asked for.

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

Only the Island's page takes the ask. If a build ever runs without that page, nothing starts the timer; the desktop widgets' page would then need to take it the same way.
