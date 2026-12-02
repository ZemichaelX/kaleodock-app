# Kaleo Dock - Windows app kickoff brief

## Goal
Ship v1 of the Kaleo Dock Windows app in about 10 days of build time. It must be stable before it's feature-rich: people pay $6.99 and judge it in the first minute.

## Stack
- Tauri 2 (Rust core) + React + TypeScript + Vite for the UI. Small installer, built-in signed updater.
- Windows 10 and 11, x64 first (arm64 later). No admin rights needed.
- GitHub Actions on windows-latest builds the installer for every PR and uploads it as an artifact, so the owner can test without a dev setup.

## v1 scope (must ship)
1. Dock window: a borderless, transparent, always-on-top window reserved on the bottom edge (Windows AppBar API via SHAppBarMessage, so maximised windows don't go under it). Top edge as an option.
2. Taskbar: auto-hide the Windows taskbar while Kaleo runs (or hide fully, user's choice), and ALWAYS restore it on quit, crash or uninstall (panic handler + a small watchdog process).
3. Apps: pinned apps (user picks) plus open windows (EnumWindows, icons, active state, click to focus or launch, right-click: close, pin/unpin). Magnify on hover, open-app dots.
4. Widgets (owner decision 2026-12-02: 200+ widgets at launch, as the site claims; build a widget framework first so widgets are cheap to add, then ship the core set below at full quality and fill the catalogue in docs/widget-catalog from the site's src/lib/widgetCatalog.ts): clock, date/calendar (iCal URL), pomodoro, timer, now playing with controls (Windows media session, GlobalSystemMediaTransportControls), volume, battery, CPU, RAM, network, weather (Open-Meteo, no key), todos, notes, quick toggles where Windows allows. Drag to add and reorder in a Widgets panel.
5. Island: a floating pill at the top centre that morphs for live moments: now playing, timer/pomodoro, charging, and an "app launched" toast. Expands on hover.
6. Scenes: Focus, Game, Stream, Chill, Night, Code, Create (seven, decided 2026-12-02). Each scene stores wallpaper, dock layout, widget set, accent colour, glass style and Do Not Disturb (Focus Assist where possible). Global hotkeys Alt+1 to Alt+7 (configurable). Auto-switch: when a fullscreen game starts, switch to Game, and optionally by time of day.
7. Styles: Clear (default, clean clear glass), Frost, Solid dark, Solid light. Use Windows Acrylic/Mica backdrop as the base, plus our own highlight and rim drawn in the UI.
8. Fullscreen: the dock and Island step aside when a fullscreen app or game covers the display.
8b. Dock edge (bottom, left, right) and size S/M/L, and import/export of setup codes in the same format as the site's playground (the site promises both).
9. Settings window: general (start with Windows, edge, size), apps, widgets, scenes, styles, hotkeys, license, about.
10. Performance: under 1% CPU and under 150MB RAM when idle.
11. Privacy: no account, no telemetry.
12. License: activation screen with a license key. Keys are Ed25519-signed on our server (the site's Paddle webhook, built separately) and verified offline in the app with the public key. 7-day free trial with every feature, counted from first launch and stored per device; after it ends, the dock stays usable for setup only, with a clear "Buy" and "Activate" prompt. One license covers 3 PCs. All future updates included.
13. Updates: Tauri updater with signed release artifacts on GitHub Releases.
14. Installer: MSI/NSIS via the Tauri bundler. MSIX for the Microsoft Store later.

## Later (not v1)
Multi-monitor per-screen docks, Theme Studio, widget SDK, more widget packs (founder, trader, creator, gamer).

## Code signing and distribution (decide early)
Unsigned installers trigger the "Windows protected your PC" warning, which kills sales.
- Microsoft Store (MSIX): Microsoft signs Store apps and individual registration is free. Likely the strongest option for a seller in Ethiopia.
- Azure Artifact Signing (formerly Trusted Signing): check whether individual identity validation is available outside the US/Canada before relying on it.
- A traditional OV code-signing certificate as a fallback.

## Quality bar
- Must survive: Explorer restart, sleep/resume, DPI changes, display changes, Windows dark/light switch.
- Never leave the user without a taskbar.
- Test on the owner's Windows 11 PC; keep Windows 10 working.

## Build order (one PR per step, stop after each for the owner to test)
1. Skeleton: Tauri app, dock window as an AppBar on the bottom edge, taskbar hide/restore with watchdog, tray icon with Quit, CI installer build.
2. Apps in the dock (pinned + open windows).
3. Widgets core (clock, now playing, battery, CPU/RAM, weather, pomodoro).
4. Island.
5. Scenes + hotkeys + fullscreen detection.
6. Styles, settings, license screen, updater, installer polish.
