# Kaleo Dock - Windows app kickoff brief (App Builder)

Updated 2026-12-08. If this brief and docs/decisions.md disagree, decisions.md wins.

## Goal
Ship v1 of the Kaleo Dock Windows app, stable before feature-rich. People pay $6.99 at launch ($9.99 later) and judge it in the first minute. Launch is roughly 2 to 3 weeks out, so v1 scope below is cut hard; everything else ships as free updates.

## Stack
- Tauri 2 (Rust core) + React + TypeScript + Vite for the UI. Small installer, built-in signed updater.
- Windows 10 and 11, x64 first. No admin rights.
- UI matches the site: Funnel Display + Funnel Sans (JetBrains Mono for code text only), Glass Clear default (Prism, Frost, Solid), Scene accent colours, no #FFFFFF. Design source: Figma file z9CWaJptH31WsgsGn3m8hi (Foundations, Widgets, Marketing site > Dock and Specs sections). Spacing rules: docs/widget-layout-rules.md.

## Non-negotiables
- Never leave the user without a taskbar: quit, crash, panic, kill, uninstall all restore the Windows taskbar (panic handler + a separate watchdog process). Test this first and keep testing it.
- No hidden or undocumented changes to Windows. Settings the user changes on purpose through Kaleo stay as they set them; changes Kaleo makes on its own are put back.
- No account, no telemetry. Only the license check and widgets the user turns on go online.
- Idle under 1% CPU and under 150 MB RAM. Event-driven over polling.
- Copy rules: short, specific, human. No exclamation marks, no em dashes, no "seamless", "unlock", "elevate". Never call a style "Liquid Glass" or "iOS".

## v1 scope (must ship)
1. Dock window: borderless, transparent, always-on-top, reserved as a Windows AppBar (SHAppBarMessage) so maximised windows don't go under it. Bottom edge default; top, left and right as options. Nav-width or compact pill. Sizes S, M, L.
2. Taskbar: auto-hide or fully hide the Windows taskbar while Kaleo runs, always restored (see non-negotiables).
3. Apps: pinned plus open windows (icons, active state, open-app dots), click to focus or launch, right-click menu (pin/unpin, close window, recent files where Windows exposes them), magnify on hover, badges and progress where Windows exposes them, window previews on hover.
4. Tray: Wi-Fi, Sound, Battery (liquid tile), Clock tiles; hidden tray icons in an overflow chevron; mic/camera/location in-use dots; input language. Click opens the Control Center (Wi-Fi, Bluetooth, airplane mode, volume and output, mic mute, brightness, Do Not Disturb; night light and battery saver best effort).
5. Search: inline in the dock (apps, files, settings, web), keyboard first.
6. Widgets, v1 set (quality over count, the rest as free updates): clock, calendar (read-only iCal link), now playing with controls (GlobalSystemMediaTransportControls), volume, battery, CPU, RAM, network, weather (Open-Meteo, no key), focus/pomodoro, timer, stopwatch, to-dos, notes, clipboard history, screen time (local), keep awake, downloads, screenshots, recycle bin, Claude Code usage (local files). Desktop placement and dock pinning, S/M/L, drag to add and reorder.
7. Island 2.0 (docs/island-2.md): now playing, timer/pomodoro (incl. Timer done), charging, app launched, Do Not Disturb, next event (iCal). Notifications never use the Island.
8. Notifications (after signing, a free update): a Kaleo toast from the dock's right end and a notification list from the tray bell, fed by the Windows notification listener, which needs package identity. The Island's sign-in code state comes with it.
9. Scenes: Focus, Game, Stream, Chill, Night, Code, Create (seven). Each stores wallpaper, dock layout, widget set, accent, glass style and Do Not Disturb. Hotkeys Alt+1 to Alt+7, Alt+0 back to Desktop (configurable). Auto-switch to Game on a fullscreen game.
10. Smart moments (one switch each): Focus when a calendar meeting starts, pause music on a call, quiet hours. (AI limit warning and renewal reminder can follow.)
11. Fullscreen: dock and Island step aside on fullscreen apps and games.
12. Wallpapers: the launch library plus "use my own" (folder, rotation). Live wallpapers later.
13. Settings window: general (start with Windows, edge, size, pill), apps, widgets, scenes, styles, hotkeys, notifications, smart moments, license, about.
14. License and trial: a 7-day free trial with every feature, no card, tied only to an anonymous device ID. When it ends, the app restores the Windows taskbar and shows only an "Enter your license key" window until a key is activated. Settings > License has "Release this PC" (deactivate). Activation calls the site API (POST https://kaleodock.com/api/license/activate, /deactivate, /validate with JSON {"key","deviceId"}, nothing else). Max 3 devices per key. The app stores the Ed25519-signed activation token (base64url(payload).base64url(signature), payload {v, lic, dev, env, max, iat, exp}), checks it offline with the public key (the owner supplies it), requires env "live", and re-validates online at least daily when connected. A "revoked" or "invalid_key" answer turns the license off; network errors don't. Errors: 400 invalid_request, 404 invalid_key / not_activated, 403 revoked, 409 device_limit, 429 rate_limited, 503 unavailable.
15. Updates: Tauri updater with signed artifacts on GitHub Releases.
16. Installer: NSIS via the Tauri bundler, built by GitHub Actions on every PR so the owner can test without a dev setup. At launch this is how the app ships: our own NSIS installer, unsigned for now.

## Later (free updates)
Multi-monitor per-screen docks, Theme Studio, setup codes, widget SDK, more widget packs, live wallpapers, the remaining coming-soon widgets, AI limit and renewal smart moments.

## Code signing and distribution
Decided for launch: our own NSIS installer, unsigned for now. Unsigned installers show "Windows protected your PC" (SmartScreen) until they build a reputation. Options for later:
- Microsoft Store (MSIX): Microsoft signs Store apps, individual registration is free. Being researched in docs/msix-research.md.
- Azure Artifact Signing (formerly Trusted Signing): check whether individual identity validation is available outside the US/Canada.
- A traditional OV code-signing certificate as a fallback.
Research and recommend; the owner decides.

## Quality bar
- Survives: Explorer restart, sleep/resume, DPI changes, display changes, Windows dark/light switch, RDP.
- Test on the owner's Windows 11 PC; keep Windows 10 working.
- Every PR has a short "how to test" list: what to click, what should happen, what might break.

## Build order (one branch and one PR per step; the owner tests each on his PC before merging)
1. Skeleton: Tauri app, dock window as an AppBar on the bottom edge, taskbar hide/restore with watchdog and panic restore, GitHub Actions building the installer.
2. Apps in the dock (pinned + open windows, right-click, previews).
3. Memory room (105 MB or less on the owner's PC), app display names, TranslucentTB alongside.
4. Windows "Transparency effects" off: every surface solid page/raised.
5. Tray tiles and Control Center, tray drag to and from the overflow, clock seconds option.
6. Scenes: Alt+1 to Alt+7 and Alt+0, wallpapers, fullscreen detection, switch by app or by time.
7. Widgets core (clock, now playing, battery, CPU/RAM, weather, focus), Display/Dock numerals.
8. Island 2.0 part 1, plus next event.
9. Trial, license, "Release this PC", updater, Settings > License.
10. Auto-hide.
11. Shortcut takeover.
12. Windows habits 1: clicks, jump lists, End task.
13. Windows habits 2: preview close button, Peek. Thumbnail toolbar buttons only if Windows offers a supported way; never patch Explorer.
14. Start search and Alt+Tab (opt-in).
Settings pages grow with each step. Every step reports memory as Task Manager shows it on the owner's PC (scripts/memory.ps1), at start and after 10 minutes, under 150 MB.
