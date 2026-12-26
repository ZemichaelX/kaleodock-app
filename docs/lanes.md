# Lanes

Five chats build Kaleo Dock at once. Each works in one lane and owns that lane's files. The lead (the App Builder chat) integrates: it owns the shared files, merges lane PRs into `next`, and keeps `next` green.

CLAUDE.md, docs/decisions.md and docs/app-kickoff.md bind every lane. This file says who changes what.

## How a lane works

1. Branch from `next`, named `lane-<n>/<topic>` (for example `lane-2/disk-widget`). One topic per branch and PR.
2. Open the PR against `next`, never `main`.
3. Change only your lane's files, below. A file you create for your lane's feature is yours: put it in your lane's folders, or name it after your feature.
4. Before you ask for a merge:
   - merge `next` into your branch (a merge, not a rebase or force-push);
   - the fast tier is green on the PR (Checks, the Windows build and installer, and the smoke test);
   - the PR description has the installer link (the `kaleo-dock-installer` artifact of the PR's run) and a short how-to-test: what to click, what should happen, what to try that might break it.
5. The lead merges it into `next` when the fast tier is green and it follows this file and CLAUDE.md, in batches, at most a few times a day, so each full-tier run covers a batch. A PR whose own code needs its shared-file request can't pass the fast tier alone; the lead then lands both together after running every check locally. It then runs the full tier on `next`. If your PR breaks the full tier, the lead fixes it or reverts it and tells you why.
6. Nobody merges into `main` but the owner.
7. Fixes come before new batches. When the lead sends review fixes, or your PRs wait on a fix of your own, push that fix before you start anything new.
8. `docs/third-party-data.md` is the one file two lanes touch. Keep it append-only, one section per lane: add to your lane's section, never change another's.
9. Keep a PR that waits on another (stacked, or waiting on review fixes) as a draft. A draft gets only the quality gates; the Windows build and smoke test run when you mark it ready. The runners are shared with `next`'s full tier, so push to a PR when it has something new, not to keep it current with `next`.

## Shared files: only the lead changes these

If you need a change here, open a draft PR into `next` that holds the request: the exact change as a patch in the description (or as commits on the branch), what it is for and why. Send it to the lead directly; no need to go through the owner. The lead reviews it, may ask for changes, and lands it on `next` in a batch. Then merge `next` into your branch.

| Area | Files |
|---|---|
| Widget registry | `crates/core/src/widgets.rs` (`WidgetKind`, sizes, which kinds dock), `src-tauri/src/widgets.rs`, `src-tauri/src/widget_data.rs`, `src/widgets/Desktop.tsx`, `src/dock/DockWidgets.tsx` |
| IPC types and permissions | `src-tauri/src/ipc.rs`, `src-tauri/build.rs` (`COMMANDS`), `src-tauri/capabilities/*`, `src-tauri/permissions/*`, `src/ipc/*` (generated `bindings.ts` included) |
| Tokens and icons | `design/tokens.json`, `design/app-tokens.json`, `design/kitset/*`, `scripts/gen-tokens.mjs`, `scripts/gen-kitset.mjs`, `src/styles/tokens.css`, `src/design/tokens.ts`, `src/design/icons.ts`, `crates/core/src/tokens.rs` |
| CI | `.github/**`, `scripts/ci/**`, `scripts/memory.ps1` |
| Window and taskbar core | `crates/taskbar-guard/**`, `crates/watchdog/**`, `crates/core/src/win/**`, `crates/core/src/{taskbar,taskband,appbar,autohide,shadow,tracker,hang,recycle,diagnostics,settings}.rs`, `src-tauri/src/{lib,main,app,dock,surfaces,popups,panel,recycle,memory,diagnostics,logging,bench,settings_write,solid,tone}.rs` |
| License | `crates/core/src/license.rs`, `src-tauri/src/license.rs`, `src/license/**` |
| Project files | `Cargo.toml` and `Cargo.lock` (root and every crate), `package.json`, `pnpm-lock.yaml`, `deny.toml`, `src-tauri/tauri.conf.json`, `CLAUDE.md`, `docs/decisions.md`, `docs/app-kickoff.md`, this file |

`crates/core/src/win/**` is shared because every lane's Windows calls sit next to the dock's. Ask for a new Windows call there; the lead adds it with its SAFETY notes and tests, and your code calls it.

A new widget needs a registry entry, IPC commands and a capability. Ask for them in one request: the kind's name, its sizes, whether it docks, the commands and events it needs (names, arguments, what they return). The lead adds those with stubs; you fill in the widget.

Lanes don't append to the shared lists either: `ipc.rs`, `build.rs`, `capabilities/*.json`, `src/ipc/*`, `icons.ts`, `Desktop.tsx`, `DockWidgets.tsx`, `widgets.rs`, the crates' `lib.rs` and `Cargo.toml`. Put the exact lines you need in the request (module lines, `windows` features, kinds, commands, events, permissions, icons). The lead lands requests in batches on `next`, so ask for a whole feature's needs at once rather than one line at a time.

Each lane may give itself one module folder, registered once by the lead: for example `crates/core/src/online/`, `src-tauri/src/online/` and `src/widgets/online/` for lane 3. Everything inside a lane's folders is the lane's.

## Lane 2: widgets on local and Windows data

Widgets that read only this PC: clock, date, week, memory, CPU, battery, keep awake, stopwatch, Recycle Bin, now playing, focus timer, and new ones like them (disk, network speed, clipboard, notes).

Owns:
- `src/widgets/{AnalogClock,BatteryWidget,CpuWidget,DateWidget,FocusWidget,KeepAwakeWidget,MemoryWidget,NowPlayingWidget,RecycleBinWidget,StopwatchWidget,WeekNumber}.tsx` and their tests, `src/widgets/{focus,stopwatch,useReading,useToday}.ts`, and new local widgets' files there.
- `src/widgets/widgets.css`, shared with lane 3: change only the rules for your own widgets, and keep each widget's rules together.
- `crates/core/src/{battery,cpu,ram,keep_awake,recycle_bin,media,end_task}.rs` and new readings beside them.
- `src-tauri/src/{keep_awake,now_playing}.rs` and new local readers beside them.

## Lane 3: widgets that need an online service or a connected account

Weather, Next event (calendar link), and any widget that needs a service or an account the user connects.

Owns:
- `src/widgets/{WeatherWidget,NextEventWidget}.tsx` and their tests, `src/widgets/{weather,agenda,calendar}.ts` and their tests, and new online widgets' files there.
- `crates/core/src/{weather,ical}.rs` and new service parsers beside them.
- `src-tauri/src/{weather,calendar}.rs` and new service clients beside them.
- `docs/third-party-data.md`.

Rules on top of CLAUDE.md:
- Nothing goes online until the user turns that widget on, and it stops when the last one goes.
- Use Windows' own HTTP stack (`crates/core/src/win/http.rs`, shared), no new HTTP crate.
- Never log a link, token, address or account name. Never ask for or handle secrets; an API key a service needs goes to the owner first.
- IPC is typed: one small set of commands (and events) per service, each with typed arguments and answers. No catch-all command that passes JSON text through.
- A user's own account tokens go in Windows Credential Manager, under the owner's conditions (docs/decisions.md): entries named `KaleoDock/<service>/...`, deleted when the user disconnects that account and on uninstall, never logged, never written anywhere else, and sent only to the service they belong to.
- Each service's terms (attribution, rate limits, user agent) go in `docs/third-party-data.md`.

Who owns which widget, where it isn't obvious:

| Widget | Lane | Why |
|---|---|---|
| Hourly forecast, 5-day forecast, UV index, Wind (MET Norway) | 3 | an online service |
| Build status | 3 | an online service or account |
| Latency | 3 | sends traffic to a host on the internet |
| Holidays | 2 if from a built-in list, 3 if from a service | goes by where the data comes from |
| Docker containers | 2 | reads the local Docker engine on this PC |

A widget that needs a service's terms or an account the owner hasn't cleared waits until the owner clears it; no registry entry until then.

## Lane 4: Island, notifications, File shelf, Smart moments

Owns:
- `src/island/**` and `src-tauri/src/island.rs`.
- New folders and files for the rest: `src/{notifications,shelf,moments}/**`, `src-tauri/src/{notifications,shelf,moments}.rs`, `crates/core/src/{island,notifications,shelf,moments}.rs`.
- `docs/research-system-features.md` (the notification listener part) and new docs for these features.

The Island shows other lanes' state (Now playing, Next event, Do Not Disturb). Read it through the IPC the owning lane or the lead provides; don't reach into their files.

## Lane 5: Settings, widget library, auto-update, installer and signing

Owns:
- The Settings window and the widget library window: `src/{settings,library}/**`, `src-tauri/src/{settings_window,library}.rs`. The settings store itself (`crates/core/src/settings.rs`, `src-tauri/src/settings_write.rs`) stays shared: ask for new settings keys.
- Auto-update: `crates/core/src/update.rs`, `src-tauri/src/update.rs`. Update checks follow the owner's rule in docs/decisions.md: on by default once the host and key are set, nothing about the user or the PC sent, at most once a day, the user chooses when to restart, a Settings switch turns them off.
- Installer: `src-tauri/nsis/**` (pages, hooks, language file, images).
- Signing: `docs/code-signing.md`, `docs/msix-research.md`. Signing keys and certificates are secrets: the owner sets them up; no lane handles them.

The installer must still restore the taskbar on uninstall and keep the "Also remove my settings" choice; the full tier checks both.

## v1 features with no owner until 23 Dec

These are in the v1 scope and on the site, and were not built. Assigned on 23 Dec 2026 (orchestrator's proposal, rebalanced by the lead so no lane holds more than one large part). Fixes still come first (rule 7): each lane's open review fixes and its tester bugs below go before these.

| Part | Lane | Size | Blocked by |
|---|---|---|---|
| KD-008: cut-off text in Analog clock M, Keep awake L, Now playing M and L | 2 | S | nothing |
| KD-008: cut-off text in Next event | 3 | S | nothing |
| KD-005: uninstall frees the PC's license spot when online (best effort, a few seconds at most, never blocks); the trial's day 5 reminder | 5 | M | whether the site API's deactivation is live; the reminder uses lane 4's toast |
| Bell in the tray and its list; a toast when a Timer or Focus session ends; File shelf's dock tile and flyout | 4 | M each | Focus is lane 2's widget: lane 2 adds the one call that says a session ended |
| Glass styles Prism, Frost and Solid next to Clear; the light or dark setting (Auto, Light, Dark, Match Windows) | 2 | M | Frost's blur must measure well (and plain blur is black on the CI runner); Auto's "follows the Scene and wallpaper" waits for those two |
| Wallpapers: the library, the user's own folder, rotation | 3 | L | the owner's ruling on how a wallpaper is applied (below); the wallpaper pack |
| Scenes: Alt+0 to Alt+7, each Scene's stored set, switching by app or by time, their Settings pages | 5 | XL | nothing to start; each stored part applies once its owner has built it |
| Dock on the top, left and right edges; "hide when a window is in the way" | lead | L and M | where the Island goes when the dock is on the top edge |
| KD-007 (pale bar on the dock's top edge) and the design job's text-fit check for KD-008 | lead | S each | nothing |

Rules for these parts:
- Wallpapers: until the owner gives the pack, use plain test pictures made in the repo (flat colours, gradients). Never put the real wallpapers in this public repo. Downloads come only from the release the owner named, checked against hashes (docs/wallpapers.md).
- A wallpaper is a Windows setting. Until the owner rules, build the library, folder and rotation behind a setting that applies nothing to Windows, so no lane ships a change Kaleo makes on its own that isn't put back.
- Settings pages: lane 5 owns the Settings window and its sidebar. Another lane writes its page as a component in its own folder (`src/glass/`, `src/wallpapers/`) and lane 5 mounts it.
- Each new folder below is the lane's. Anything in a shared file (registry, IPC, tokens, window and taskbar core, settings keys) is a request to the lead, as above.

New folders: lane 2 `src/glass/**`, `src-tauri/src/glass.rs`, `crates/core/src/glass.rs`; lane 3 `src/wallpapers/**`, `src-tauri/src/wallpapers.rs`, `crates/core/src/wallpapers.rs`; lane 5 `src/scenes/**`, `src-tauri/src/scenes.rs`, `crates/core/src/scenes.rs`. Lane 4's folders already cover the bell, toasts and the shelf. `src/styles/glass.css` stays the lead's: lane 2 asks for its changes.

## v1 gaps found by the tester (23 Dec, evening)

KD Tester compared everything promised for v1 with the code. All 109 launch widgets are drawn at S, M and L; what is missing is mostly the connections between parts that already exist. Assigned by the orchestrator on 23 Dec 2026. A lane's open review fixes and tester bugs still come first.

| Part | Lane | Can start tonight | Waits for |
|---|---|---|---|
| Alarms file: the settings rule. 3 s of tries; after that, the run writes nothing to `alarms.json`; one toast for both files; an alarm set in such a run rings but isn't kept | 5 | yes, first | nothing |
| Quit in Settings, General | 5 | yes | nothing |
| Send feedback in Settings, About: opens an email to support@kaleodock.com with the Kaleo and Windows versions filled in. The app itself sends nothing | 5 | yes | nothing |
| Each Scene's starting set, as the site says (`src/lib/scenes.ts` in the site repo): Game Steam and Discord, Night Notion and Spotify, Code VS Code, Create Figma, only apps that are installed, else the Desktop's; PRs and CI on Code's desk, a colour picker on Create's | 5 | yes | #134 and #139 on `next` |
| Focus and Create start the timer in the Island | 5 | the request | lane 4's Island timer, through IPC the lead lands |
| Each Scene sets its wallpaper | 5 with 3 | no | lane 3's wallpapers (#132, #141, #140) and v15 |
| The Wallpapers and Glass pages in Settings | 5 | no | lane 3's wallpapers and lane 2's glass styles on `next` |
| KD-070, the toast reads what's behind it | 4 | yes, first | #117 before #120 |
| The bell's tile and panel | 4 | yes | #129 |
| File shelf: registry entry, window, drop on the tile | 4 | yes | the registry line is a request to the lead |
| Mic, camera and location dots; the input language tile (Figma, Dock - taskbar parts). The hidden taskbar was the only place that showed them | 4 | yes | nothing |
| KD-069, menu and panel text over fine stripes | 2 | yes, first | the tester's pictures (through the orchestrator) |
| KD-072 (S2): apps that don't fit go behind a "More apps" button, on every edge; the tray and clock always stay. Seen as a side dock with 16 apps at 150% pushing the clock and tray off the end, where `Apps.tsx` stops shrinking at half size | 2 | yes | nothing |
| Show desktop: a strip at the dock's far end and a row in the dock menu | 2 | yes | the show-desktop command is a request to the lead |
| Kaleo's commands in the dock's search, the same list as the Commands widget | 2 | yes | nothing |
| KD-073 (S3): Remove while Connect still reads is undone; `connect()` saves after the read without looking | 3 | yes | nothing |
| KD-075: `USER_FILES` in `crates/core/src/update.rs` keeps `calendar.json` but not its "removed" mark | 3 | yes | the file is lane 5's: a commit marked "(request to lane 5)" |
| KD-076: a held `calendar.json` at start says "Add your calendar" | 3 | yes | nothing |
| The 20 made-up pictures out of the wallpaper list | 3 | yes | nothing |
| The watchdog puts a Scene's wallpaper back | 3 with the lead | no | v15 |
| "In the way" wired to the dock, with KD-066 to KD-068 | lead | yes | lane 3's `lane-3/in-the-way` |
| KD-064, KD-065 | lead | yes | nothing |
| KD-071, the solid surface where the popups' blur draws black | lead | yes | nothing |
| The dock's window on the top, left and right edges | lead | yes | lane 2's `lane-2/dock-edges` |

For KD-072, Show desktop and the search commands, lane 2 may change `src/dock/Apps.tsx`, the dock's search list and the dock menu's rows; the lead doesn't touch them until those parts land. Everything else in `src/dock/**` and `src/menu` stays the lead's.

After launch, not now: the compact pill, the battery's Ring and Dots, a Scene's own keys, a glass style per Scene, more Settings pages. Badges and progress on app icons stay out of v1.

## Not in a lane yet

The lead keeps these until the owner assigns them: the dock and its apps (`src/dock/**` other than the registry files above, `src/menu`, `src/preview`, Peek), the tray and Control Center (`src/tray`, `src/control`, `src/clock`, `src/flyout`), Do Not Disturb and Warm screen (`src-tauri/src/{quiet,warm,tray,tray_icons,flyout}.rs`), Start search, Alt+Tab, keyboard shortcuts and jump lists.

## CI tiers

- **Fast tier, on every PR:** Checks (fmt, clippy, Rust tests, cargo deny, TypeScript, ESLint, Vitest), the Windows build and installer (with Windows clippy and tests), and a smoke test on a real Windows desktop: install, start, the taskbar hides, quit, End task, uninstall, and the taskbar comes back each time.
- **Full tier, on pushes to `next` (or by hand):** everything else: the taskbar safety matrix, Do Not Disturb, apps, the behaviour matrix, drag, design shots, the glitch watchers, first start, performance, recycle and the installer pages.
- **Memory, by hand only** (the orchestrator, 23 Dec 2026, as the runners are the limit): no memory run is in a landing's run. "Also run the memory soaks and probes" (`memory`) runs the hour-long soaks and the probes, for a group that touches memory; "Also run every memory run" (`long_memory`) adds the four 5.5-hour runs. Without it those four show as skipped, never as green. Both have a queue of their own: landings never cancel them and never wait behind them. The 60-minute idle run's growth from minute 5 to 60 (at most 10 MB) stays the leak guard. All of them run on the night's last build and on the exact build that goes into main; the next-to-main PR names that run and the build it ran on.
- **Windows 10's kind of shell, by hand only** (the orchestrator, 24 Dec 2026): every job of a landing runs on `windows-2025`, which has Windows 11's shell. Started by hand with `windows10` set to the id of a finished run, the workflow takes that run's installer and tries it on `windows-2022` (Server 2022, build 20348, with Windows 10's kind of taskbar, tray, Action Center and Focus assist): smoke, both taskbar safety jobs, first start, apps, the tray and Hidden icons, corners, the Island's pointer, Do not disturb, and Design shots at 100% and 150%, each by the scripts of the landing's job (`scripts/ci/windows10.ps1`). It builds nothing, runs nothing else, and has a queue of its own, so it never holds a landing back. It is not Windows 10 itself: a red there is read and sorted (the check expects Windows 11, the app must do it another way there, or it can't be had there), and only a real Windows 10 PC settles the rest.
- **Installs, by hand only** (the orchestrator, 24 Dec 2026): started by hand with `installs` set to the id of a finished run, the workflow installs, checks and removes that run's installer 60 times on one `windows-2025` machine, then once more with Windows' page heap on (`scripts/ci/installs.ps1`). It builds nothing, runs nothing else and has a queue of its own. Every script installs through `Install-Dock` in `scripts/ci/Kaleo.ps1` (or `Confirm-Install`, for one that watches the installer itself): it says the exit code and the time, prints what is known when the program isn't there, and fails without a second try.
- **Look round, by hand only**: started by hand with `look_round` set to the id of a finished run, the workflow takes that run's own installer and photographs the whole screen after each event, in all seven Scenes and with none, in Light and Dark, more briefly on Auto and in each of the four glasses, once beside Windows' own taskbar and Alt+Tab, and once with every widget, the dock and the Island on desktop icons (`scripts/ci/look-round.ps1`, seven jobs). Before them comes the start check, one job that does judge (KD-475): five starts on that desk, each asked from outside for 60 seconds whether Kaleo still answers, with a Scene change and two Island hovers. Then one more start opens each panel once, from the dock and Edit dock from its menu: over 200 ms after the press is red (KD-480). If the build hangs, the seven don't start. `look_round_only` set to `start` runs that job alone, `pictures` the seven alone, `edit` one machine that opens Edit dock three times after each of four starts. The rest builds nothing, runs nothing else, has a queue of its own and judges nothing: KD Tester looks at every picture before a build is offered. Red means a picture could not be taken.
- **Alone, by hand only**: `without_webview2` set to the id of a finished run tries that run's installer on a PC without WebView2, offline and online (the last step of Installer pages); `update_only` runs the whole update from an older build, about 90 minutes; `design_only` runs the checks, the Windows build and Design shots, to try a change to design.ps1 without the whole set. Each runs nothing else and has a queue of its own.
- **On `next`, runs don't cancel each other:** a newer push waits for the full tier that is running, and only the newest waiting run is kept. Every other branch cancels its older run.
- A newer push cancels an older run on the same branch or PR.

## Tonight's landings (23 to 24 Dec)

The owner is asleep; the orchestrator gave its word for every landing on `next` that holds under these rules, nothing into main. Landings go in groups, one Windows run each; a PR that turns its group red comes out, and the group goes on without it.

1. #114, #136, #144, #152, #145, and the lead's KD-064, KD-065 and KD-080.
2. Everything that changes no settings version: #110, #117, #118, #120, #121, #125, #126, #127, #128, #130, #133, #137, #138, #142, #143, #148, #149, #153, #154, and Win+T from an open menu.
3. Lane 5's tolerant loader (KD-077, KD-078, KD-079, with settings.last-good.json) first, then #131, #146, #134, #139, #150.
4. #132, #141, #140, #147, #151 with the dock edges' window part, the hide wiring (KD-066 to 068), the bell #129 and the File shelf #135.

Settings versions: glass 13, Scenes 14, wallpapers 15, edges 16, in the way 17.

Second lists, for while a lane waits for a machine:
- **Lane 2:** every widget and dock tile by keyboard and with a screen reader's names, and in German, Arabic and Amharic text lengths, nothing cut off.
- **Lane 3:** every online widget with no network, a slow one, a server error and a wrong clock: it says what is wrong, tries again without hammering, and never shows old data as new.
- **Lane 4:** each Island state, toast and the shelf beside Figma at 100, 125 and 150%, light and dark; fix what differs.
- **Lane 5:** every Settings page beside Figma; the first start from install to the first widget; one update from an older build to a newer one with test keys, kept settings included.
- **Lead:** a build for the owner to try in the morning, from the newest `next` whose safety jobs are green, with a short list of what to try.
