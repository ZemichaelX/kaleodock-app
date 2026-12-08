# Kaleo Dock architecture

Kept current with every PR. Last updated: step 1 (dock window and safe
taskbar hide/restore).

## The shape of it

```mermaid
flowchart LR
  subgraph app["kaleo-dock.exe (one process)"]
    direction TB
    shell["App shell (src-tauri)\nwindows, IPC, wiring"]
    core["kaleo-core services\ntaskbar · appbar · settings · diagnostics"]
    guard["taskbar-guard\nhide/restore, journal"]
    shell --> core --> guard
  end
  subgraph wv["WebView2 (shared profile)"]
    ui["Dock UI\nReact, thin view"]
  end
  wd["kaleo-watchdog.exe\n(detached)"]
  explorer["Explorer\ntaskbar, AppBars"]
  disk[("%LOCALAPPDATA%\\KaleoDock\njournal · settings · logs · WebView2")]

  ui <-- "typed IPC\ncommands up, events down" --> shell
  core -- "SHAppBarMessage, ShowWindowAsync" --> explorer
  explorer -- "ABN_*, TaskbarCreated,\nWinEvent show" --> core
  wd -- "waits on process handle" --> app
  app -- "waits on process handle" --> wd
  wd -- "restore on exit" --> explorer
  guard --- disk
  wd --- disk
```

Three crates of Rust and one thin UI:

| Part | Job | Depends on |
|---|---|---|
| `crates/taskbar-guard` | Hide and restore the Windows taskbar, the on-disk restore journal, crash-safe writes, rotating logs. Shared by the app and the watchdog so both restore with the same code. | `windows` only |
| `crates/watchdog` (`kaleo-watchdog.exe`) | Waits for the app to end, then restores the taskbar. Also `--restore` (uninstaller, sign-in safety net) and `--status` (CI, support). About 300 KB, about 1 MB of RAM. | `taskbar-guard` |
| `crates/core` (`kaleo-core`) | The system services. Each has its own module, error type and a seam (trait or pure function) so its logic is unit-tested on Linux CI. No UI code. | `taskbar-guard`, `windows` |
| `src-tauri` (`kaleo-dock.exe`) | The app shell: creates windows, owns the IPC contract, wires services to windows. No business logic. | `kaleo-core`, Tauri 2 |
| `src/` | React + TypeScript UI. Draws what the core says; never polls it. | generated IPC bindings, generated tokens |

## Window model

**Decision for v1: one WebView2 window per visible surface, all sharing one
WebView2 profile; heavy surfaces stay native.** See the measurements below for
why.

- **Dock**: one transparent, always-on-top WebView2 window covering the
  reserved band (dock plus its 20 px gap), registered as an AppBar.
- **Menus** (right-click): native Win32 menus through Tauri's menu API. No web
  view.
- **Island, toast** (steps 5): decided from the numbers below. Every web view
  in the same profile shares one browser and one GPU process; what each extra
  surface costs is a renderer process, unless renderers are shared.
- **Settings** (step 7): a web view created on open and destroyed on close, so
  it costs nothing while closed.

The window covers the whole band, not just the glass, so the drop shadow can
draw. Hover magnification (step 2) grows icons above the band; that will use a
temporary window resize while hovering rather than a taller window that would
block clicks on the app behind it.

### Measurements

MEASUREMENTS_PLACEHOLDER

## Event flow

Nothing polls. Every reaction starts from a Windows event:

| Windows event | Who hears it | What happens |
|---|---|---|
| Process ends (any reason) | watchdog, blocked in `WaitForSingleObject` | Restores the taskbar unless a new instance is running |
| Watchdog ends | app, blocked in `WaitForSingleObject` on a thread | Starts a new one (at most 5 a minute, then gives the taskbar back) |
| `ABN_POSCHANGED` | dock window subclass | Re-claims the band (rate-limited so two AppBars can't loop) |
| `ABN_FULLSCREENAPP` | dock window subclass | Dock steps behind the full-screen app, returns after |
| `TaskbarCreated` (Explorer restarted) | dock window subclass | Re-registers the AppBar, hides the new taskbar, re-hooks it |
| `EVENT_OBJECT_SHOW` on the taskbar | WinEvent hook (out of context) | Hides it again; stops if Windows fights back more than 10 times in 5 s |
| `WM_DISPLAYCHANGE`, `WM_DPICHANGED` | dock window subclass | Re-claims the band at the new size and scale |
| `PBT_APMRESUMEAUTOMATIC` | dock window subclass | Re-asserts the hide and the band after sleep |
| `WM_ENDSESSION` | dock window subclass | Restores the taskbar before sign-out or shutdown |
| Named event `Local\KaleoDock.Quit` | app, blocked on a thread | Clean exit (`kaleo-dock.exe --quit`, the installer) |

Messages that move windows are posted back to the window's own queue and
handled on their own turn, so handlers never run inside another window
message.

Core to UI: the core owns each domain's state and pushes changes as typed
events (step 1: `DockPlacementChanged`). The UI asks once on start
(`getDockPlacement`) and then listens.

## Never without a taskbar

Every exit path is covered by at least one layer, and all layers use the same
idempotent `restore`:

| How the app ends | What restores the taskbar |
|---|---|
| Quit from the dock menu, `--quit` | The app, on `RunEvent::Exit` |
| Panic (any thread) | Panic hook restores first, then logs (release builds abort on panic) |
| Crash, End task, End process tree, `taskkill /F` | The watchdog. It is started through a short-lived middle process, so it is not in the app's process tree and dies with neither |
| Watchdog killed | The app starts a new one |
| Both killed, power loss | Sign-in safety net: a per-user `RunOnce` value that runs `kaleo-watchdog --restore` at the next sign-in. It exists only while the taskbar is hidden |
| Sign-out, shutdown | `WM_ENDSESSION` restores before the session ends |
| Explorer restart | Explorer brings the taskbar back itself; the app hides the new one again |
| Install over, uninstall | Installer hooks ask the app to quit, kill it if needed, run `--restore`, then stop the watchdog |
| Watchdog can't start | The app never hides the taskbar; the dock sits above it |

The rules in `taskbar-guard`:

1. The original state goes to a journal on disk before anything changes.
2. A journal from an earlier run is never overwritten: after a crash the live
   state is ours, not the user's.
3. Restore shows the taskbar first, then puts auto-hide back, then deletes the
   journal. A failed restore keeps the journal for the next try.
4. A corrupt journal restores to a pinned, visible taskbar.
5. Restorers skip if a Kaleo Dock instance is running (it holds
   `Local\KaleoDock.Instance`), so a late watchdog can't undo a new instance.

What we change in Windows, all undone on every path above: taskbar auto-hide
(Explorer's own setting), the primary taskbar window's visibility, and the
`RunOnce` value. Secondary-monitor taskbars are never hidden (they follow the
global auto-hide setting); per-screen docks come later.

## IPC contract

- Declared once in `src-tauri/src/ipc.rs`: commands and events with typed
  payloads. `src/ipc/bindings.ts` is generated (`pnpm ipc`) and a test fails
  if it is stale.
- Each command must be listed in `src-tauri/build.rs` and granted per window in
  `src-tauri/capabilities/`. The dock window can call its three commands and
  listen to events; nothing else.
- Strict CSP, no remote content, `freezePrototype`, no global Tauri object.

## Design tokens

`design/tokens.json` was pulled from the Figma Foundations page (file
`z9CWaJptH31WsgsGn3m8hi`). `pnpm tokens` generates `src/styles/tokens.css`
(CSS variables, Light and Dark), `src/design/tokens.ts` and
`crates/core/src/tokens.rs` (the dock size the AppBar reserves). The generator
refuses `#FFFFFF`; a test scans the UI for it too.

## Files on disk

Everything lives in `%LOCALAPPDATA%\KaleoDock`, removed on uninstall:

| File | Written how |
|---|---|
| `settings.json` | Versioned, migrated on load, atomic write (temp file, flush, rename). A damaged file is kept as `settings.corrupt-<time>.json` and defaults are used. A file from a newer version is never overwritten. |
| `taskbar-journal.json` | Atomic write; exists only while the taskbar is hidden |
| `logs\kaleo.log`, `logs\watchdog.log` | Rotating, 1 MB x 4 and 128 KB x 2. Local only. "Copy diagnostics" in the dock menu copies the last 200 lines, versions and settings, with the user's profile path masked |
| `WebView2\` | The shared WebView2 profile |

## Quality gates (CI)

Linux: rustfmt, clippy `-D warnings` with pedantic, no `unwrap`/`expect`/
`panic` outside tests, one unsafe operation per block with a `SAFETY` comment,
`cargo test`, `cargo deny`, generated files current, `tsc` strict, ESLint
strict type-checked, Vitest.
Windows: clippy and tests for the Windows code, NSIS installer, the taskbar
safety tests on a real desktop, and the measurements above.
