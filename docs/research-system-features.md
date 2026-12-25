# Do Not Disturb, night light and notification mirroring: research

Researched 2026-12-17. Design's audit asked whether three promised features
are possible for our app as it ships today: unsigned, installed per user by
NSIS, no admin rights. The owner decides any change to a promise; this is
the evidence.

How the answers were reached:
- Microsoft's pages were read from their public sources on GitHub
  (MicrosoftDocs/msix-docs, windows-dev-docs, winrt-api, sdk-api), which hold
  the text learn.microsoft.com publishes. The published URL is given.
- A prototype ran on the CI runner (Windows Server 2025, build 26100, the
  Windows 11 24H2 shell): `scripts/ci/features-probe.ps1` and
  `scripts/ci/FeatureProbe/`, workflow "Features probe" (run by hand from
  the Actions tab). The runner's account is an administrator with UAC off, so
  every switch was repeated from a **standard-user token** of the same user
  (Administrators deny-only, no admin privileges, medium integrity, the way a
  normal app runs), and package registration was also tried as a **separate
  standard user**.
- Not testable on the runner: Windows 10, a real GPU and display driver
  (night light needs one), and anything the user clicks. Those are marked
  "untested".

## Owner's decisions (2026-12-17)

1. **Do Not Disturb:** use the undocumented quiet-hours route, best effort.
   - Record the user's own setting when Kaleo starts.
   - Restore that exact value on every exit: quit, crash, kill and
     uninstall, with the watchdog covering crash and kill, same as the
     taskbar rule.
   - Check the route at start-up. If it's missing, fall back to Kaleo-only
     quiet plus a link to Windows' settings (`ms-settings:notifications`).
2. **Night light:** Kaleo's own warm tint through the Magnification API.
   - Called "Warm screen" in all UI, never "Night light".
   - Shown with a link to Windows' Night light settings
     (`ms-settings:nightlight`).
3. **Notifications in v1:**
   - The bell reads Windows' notifications when it opens, and only with the
     user's notification access on. Kaleo never changes that switch.
   - If access is off, the bell shows one short line and a button to the
     Settings page (`ms-settings:privacy-notifications`).
   - Kaleo's own toasts always work.
   - Live mirroring of other apps' notifications waits for the signed
     release.

This document and these decisions land with the PR of the step that builds
the features, not as a separate PR.

### As built (step 6)

- Do Not Disturb: `crates/taskbar-guard/src/quiet.rs` (the rules, tested on
  any OS) and `crates/taskbar-guard/src/windows/quiet.rs` (the shell object
  and a change watcher on its saved key).
- Who owns the setting (owner, 2026-12-22, decisions.md): a switch by hand
  (the Control Center tile, Windows' own button or Settings) is the user's
  and stays on every exit. Only a change Kaleo makes on its own (a Scene,
  Quiet hours, Focus when a meeting starts) is put back, and only if the
  user hasn't switched it by hand since. Before 2026-12-22 every exit put
  the tile's switch back too, and Quit turned off a Do Not Disturb the
  owner had switched on in the Control Center.
- The journal, `%LOCALAPPDATA%\KaleoDock\quiet-journal.json` (version 2),
  records before each change who made it (`last`: `manual` or `auto`), the
  profile it set, and for an automatic change the profile from before
  Kaleo's first automatic change (`put_back`). A switch Windows reports
  that Kaleo didn't make (the dock reads each one through its watcher) is
  journaled as `manual`. Every exit applies the same rule from it: quit
  and panic (the dock), crash, End task and kill (watchdog), sign-in
  (RunOnce), uninstall (`kaleo-watchdog --restore`) and the next start.
  It puts `put_back` back only if `last` is `auto` and Windows still shows
  the profile Kaleo set; otherwise nothing changes and Windows is not even
  called. A journal it can't read (or a version 1 one, whose switches were
  all by hand) leaves the setting as it is. Logs name only the origin and
  on or off. "On" is Windows' own priority-only profile, or the user's own
  quiet profile if an automatic change still owes it.
- Nothing in the app switches it on its own yet. The bench build does on
  cue (`KALEO_BENCH=quiet-auto`, named events
  `Local\KaleoBench.QuietAuto.On` and `.Off`), so CI tests the put-back.
- No long-lived Kaleo process calls the shell object itself. Each read,
  switch and put-back runs in a short-lived `kaleo-watchdog --quiet-check |
  --quiet-read | --quiet-set on|off | --quiet-set-auto on|off |
  --quiet-restore` helper (the watchdog
  uses `--quiet-restore-after-end`) that prints
  one line of JSON and always finishes its call; the dock and the watchdog
  wait for it with a time limit and never stop it.
- Why a helper: the object is undocumented and served by another process,
  and a call can wait minutes (seen on the CI runner, below). A call that
  never returns then costs one helper process, never a dock thread, so the
  dock cannot freeze on it. Nothing else depends on the helper: no waits,
  holds or pauses are built around it.
- While Windows has not answered, the tile shows a pending look ("Waiting
  for Windows"), claims neither on nor off and takes no clicks. It shows
  the state Windows confirms once the answer comes.
- Helpers whose call may change the setting take turns (a named mutex,
  `Local\KaleoDock.QuietTurn`), so a put-back can never run before a
  switch that is still waiting. A switch that only reaches Windows after
  the dock has gone is dropped and the exit rule runs instead. A read
  doesn't wait for the turn; it journals a switch made in Windows only
  when it has the turn.
- The watchdog's put-back after the dock ended holds no lock while it waits
  on Windows, so a dock the user starts again meanwhile starts at once. The
  helper checks again once its turn comes and, if a dock is running, leaves
  the setting to that dock's start-up check, which is queued behind it.
  (Holding the dock's instance lock here made a dock started within 5 s of
  a quit during a stall exit as "already running": found by the design job,
  now a CI case in the quit stall.)
- Quit gives the Windows taskbar back first, then applies the rule beside
  putting back a Scene's wallpaper, both together waiting at most 2 seconds
  (owner, 2026-12-24: the taskbar comes back first on every way out); if
  Windows is slower, the helper keeps going and finishes the put-back on
  its own. Every other ending leaves it
  to the watchdog once the dock has gone. The uninstaller waits up to 150
  seconds for the put-back, and returns at once when there is nothing to
  put back.
- Proven in CI with a fake helper delay of 120 seconds (`quiet.ps1 -Stall
  start|quit|uninstall`, each on a fresh runner): the dock stays responsive, the tile shows
  pending and then the right state, quit returns at once, Kaleo's own
  change (the bench cue) is put back once the delay ends, and the
  uninstaller finishes in bounded time. `-Stall away` has the helper say
  that Windows can't be reached, as after a slow sign-in (KD-200): what is
  switched meanwhile is sent once Windows is there, as whoever switched it,
  and with nothing switched Windows' own state counts.
- Runner-only allowance (owner, 2026-12-22): on the owner's Windows 11 PC
  every helper call answered in 33 to 189 ms (11 dock switches, Read,
  Check, the put-back on Quit in 102 ms) and a fresh start after Quit
  checked Windows in 38 ms. So the `quiet` job's waits for "quiet ready",
  a helper's answer and the put-back, and the Design shot's wait for
  "quiet ready", may run up to 2 minutes longer on a CI runner only. Every
  check after them is as strict as before. The stall cases get none.
- Known runner stall, seen only on the CI runner (Windows Server 2025) so
  far, cause unknown: after some calls, Windows' notification service
  (`WpnUserService`, which serves the object) stops answering new
  processes for about two minutes (`CO_E_SERVER_EXEC_FAILURE`, or a call
  that returns after about 120 seconds), or until the next change.
  Processes that used the object before usually keep getting answers, but
  not always (in one run the CI script itself waited 87 s). It also
  happened where nothing had switched the setting since the previous
  answer. Ruled out by probes on the runner: killing the dock or another
  app, switching profiles, two put-backs at once, calls cut off mid-way,
  the dock's web views shutting down, reading while Windows saves a
  change, letting go of the object right after a switch, and holding it
  for 5 seconds. Not yet known: whether it happens on a home PC. The
  owner's log answers that (each helper call is logged with its time).
- The rhythm on the test machine, and the owner's PC beside it (25 Dec):
  on the test machine the switches answer in a steady rhythm, 0.1 s, then
  2.0 s, then 14.0 s, then a read of 121.6 s (run 51596017160, the
  full-screen job). The owner's PC answers in 33 to 189 ms. So the stall
  is the test machine's so far, and a check that waits for a switch of Do
  Not Disturb is red there for Windows' reason, not for the app's. The
  full-screen job waited for one as the Island's moment and was red in
  every run for it; it now uses a cue of the test build's own (the
  Island's timer). Do Not Disturb keeps its own jobs.
- How the app lives with that stall (CI run 51027694307): a helper that
  Windows doesn't hand the object to (`CO_E_SERVER_EXEC_FAILURE` after its
  two minutes, or `RPC_S_SERVER_UNAVAILABLE`) asks once more a second
  later, as the CI script's own client does; in that run every such retry
  was answered at once. Before, the helper gave up, so a start-up check
  fell back to Kaleo-only quiet until the next Control Center open, and a
  read left the clock stale until the next change. Nothing reached
  Windows in a failed request, so asking again is safe. The dock's quiet
  thread also drops reads queued behind a read: one read answers every
  change Windows reported while the last call waited.
- The profile to put back is recorded right before Kaleo's first automatic
  change rather than at start: the value is the same unless the user
  changed it in Windows in between, and then the later value is theirs.
- Warm screen: `src-tauri/src/warm.rs`. The Control Center tile switches it.
  The "Windows Night light settings" link lives in the Warm screen widget
  (round 43 of the design handoff), built with the widgets.
- The bell (reading Windows' notifications): the rules are
  `crates/core/src/notifications.rs`, the list and the toast
  `src/notifications/`, the listener `crates/core/src/win/notifications.rs`.
  The list is read when it opens and only with access on; nothing read is
  kept, logged in words or sent anywhere. See docs/notifications.md.

## The short answer

| Feature | Possible for us today? | Route | Recommendation |
|---|---|---|---|
| Windows Do Not Disturb | **Yes, best effort.** Switch and read both work from a standard user on build 26100. | Undocumented COM object (the one Windows' own toggle uses). No documented route: the documented one, `FocusSessionManager`, is a Limited Access Feature and refused us. | Ship it, guarded: check at start-up, put the user's setting back on every exit, fall back to Kaleo-only quiet if the route is missing. |
| Night light | **No** for Windows' Night light. **Yes** for a Kaleo-owned warm tint. | Night light: no API at all, only an undocumented stored blob. Tint: documented Magnification API; it ends when our process ends, even on a kill. | Night Scene uses our own warm tint (and a link to Windows' Night light settings). Don't call it Night light. |
| Reading Windows notifications | **Partly.** Reading the list works without package identity, once the user has turned on Windows' notification access switch. Live updates need identity, and identity needs admin or a trusted signing certificate. | Documented API (`UserNotificationListener`), used unpackaged: this use is not documented. | v1: the bell list reads Windows' notifications when it opens. Live mirroring (our own toast for other apps' notifications) waits for the first signed release. |

## 1. Do Not Disturb (Windows 11) and Focus assist (Windows 10)

### What Microsoft documents

- **No API to switch it.** Nothing in the Win32 or WinRT reference turns Do
  Not Disturb or Focus assist on or off.
- **`SHQueryUserNotificationState` does not report it.** Its
  `QUNS_QUIET_TIME` is documented as something else: "the first hour after a
  new user logs into his or her account for the first time ... Quiet time
  also occurs for each user after an operating system upgrade or clean
  installation"
  (https://learn.microsoft.com/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state).
  On the runner it returned `QUNS_QUIET_TIME` before, during and after every
  switch below, so it can't be used as a read-back.
- **`Windows.UI.Shell.FocusSessionManager`** "Provides APIs that allow apps
  to manage the state of the Focus Session feature of Windows"
  (https://learn.microsoft.com/uwp/api/windows.ui.shell.focussessionmanager).
  It has `IsSupported`, `IsFocusActive`, `TryStartFocusSession`,
  `DeactivateFocus` and an `IsFocusActiveChanged` event. A Windows 11 Focus
  session turns on Do Not Disturb by default, so this would have been the
  honest route.
  - Tested: `IsSupported` is True on build 26100, but starting a session
    fails, from admin and standard tokens alike: `Access is denied. Feature
    com.microsoft.windows.focussessionmanager.1 is not available`.
  - That makes it a **Limited Access Feature**: "Windows platform features
    which require specific approval to be used in an application ... you
    need explicit permission from Microsoft. You cannot call the APIs needed
    to enable one of these features without a specific feature ID and use
    token" (https://learn.microsoft.com/uwp/api/windows.applicationmodel.limitedaccessfeatures).
    Microsoft issues the token through a request form; as far as we know it
    is issued for an app's package identity, which we don't have (see 3).
    Not a route for v1.

### What works: the shell's own quiet-hours setting (undocumented)

Windows' Do Not Disturb toggle stores a "quiet hours profile" through a COM
object of the shell (CLSID `f53321fa-34f8-4b7f-b9a3-361877cb94cf`, interface
`IQuietHoursSettings` `6bff4732-81ec-4ffb-ae67-b6c1bc29631f`). Its first two
methods read and set the profile by name:
`Microsoft.QuietHoursProfile.Unrestricted` (off), `.PriorityOnly`,
`.AlarmsOnly`. Neither the object nor the names are documented.

Tested on build 26100:
- Setting each profile returned S_OK and reading it back gave the same
  profile, from the admin token and from the standard-user token.
- **Windows' own UI followed.** The notification centre (Win+N) showed
  "Do not disturb is on. You'll only see banners for priority notifications
  and alarms" for PriorityOnly, "...you'll only see banners for alarms" for
  AlarmsOnly, and nothing, with its button off, after Unrestricted.
  Screenshots: `docs/screenshots/research/dnd-*.png` (the last one is the
  standard-user token's switch).
- The setting is saved by Windows in the user's CloudStore
  (`HKCU\...\CloudStore\Store\DefaultAccount\Current\default$windows.data.donotdisturb.quiethourssettings`),
  whose blob changed with each switch. So **a switch outlives our app** unless
  we put it back.
- A WNF state (`WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED`) changed with each
  switch, but its values did not map cleanly to profiles in our runs; the COM
  read is the read-back to use. For change notifications without polling,
  `RegNotifyChangeKeyValue` (documented) on that CloudStore key works for any
  change, including the user's own toggle. Untested.
- Windows 10's Focus assist used the same quiet-hours names (Focus assist was
  called "Quiet hours" until 1803). **Untested on Windows 10**: the owner's PC
  or a Windows 10 VM has to confirm it.

### Against our rules

| Rule | Status |
|---|---|
| No admin | Met: works from a standard-user token. |
| Never change Windows permanently | Only if we restore Kaleo's own changes. It is the user's own setting, saved by Windows. A switch the user makes by hand stays theirs (owner, 2026-12-22). For a change Kaleo makes on its own, the same pattern as the taskbar: record the profile before the first one in the journal, and put it back on quit, crash, kill (watchdog), sign-in (RunOnce safety net) and uninstall, unless the user switched it by hand since. Put back the **recorded** profile, not "off": switching to Unrestricted also ended the runner's automatic first-hour quiet time. |
| Every exit restores everything | Met with the restore above; the watchdog already does this for the taskbar. |
| Stable | Not guaranteed. An undocumented interface can change in any Windows update. We detect it at start-up (create the object, read the profile); if that fails, the feature falls back (below) instead of failing silently. |

### If Windows' own can't be switched

What we can honestly do on a PC where the route is missing (or if the owner
prefers not to depend on it):
- Hold Kaleo's own toasts and Island alerts while a Scene asks for quiet, and
  show them in the bell list afterwards.
- Mute the system's default output (documented Core Audio, restored on exit)
  only if the owner wants Scenes to go that far.
- One click to Windows' own switch: `ms-settings:notifications` opens the
  page with the Do Not Disturb toggle.
- Copy then says what happens: "Kaleo stays quiet" rather than "Do Not
  Disturb".

**Recommendation.** Use the quiet-hours route for Scenes and the Control
Center tile, as "best effort" (decisions.md already calls it best effort for
the Control Center). Guard it with the start-up check, journal and restore it
like the taskbar, and fall back to Kaleo-only quiet where it's missing. Confirm
on the owner's Windows 11 PC and on Windows 10 before launch. The promise
"Do Not Disturb with one key" can stay for Windows 11 if that test passes; the
owner decides the wording for Windows 10.

## 2. Night light

### What Microsoft documents

- **No API.** Nothing in the reference reads or switches Night light.
  Microsoft's only mention points the other way: in `SetDeviceGammaRamp`,
  "For blue light filtering, Windows now provides built-in support called
  Night Light. We recommend directing users to this feature"
  (https://learn.microsoft.com/windows/win32/api/wingdi/nf-wingdi-setdevicegammaramp).
- Night light keeps its state in an undocumented CloudStore blob
  (`...\Current\default$windows.data.bluelightreduction.bluelightreductionstate`),
  which some third-party tools rewrite. The format is not documented and has
  changed between releases. On the runner the key does not exist (Server, no
  display driver that supports it), so the write could not be tested here.
- Writing it would change the user's real setting, saved by Windows, with no
  documented way to read it back or know Windows applied it.

### What works: a Kaleo-owned warm tint

`MagSetFullscreenColorEffect` (documented, Windows 8 and later) "uses the
color transformation matrix to apply a color effect to the entire desktop"
(https://learn.microsoft.com/windows/win32/api/magnification/nf-magnification-magsetfullscreencoloreffect).

Tested on the runner, from the standard-user token
(`docs/screenshots/research/tint-before-on-after-kill.png`):
- An off-white card (247, 245, 240) read (247, 208, 144) with the tint on:
  exactly the matrix asked for (green 85%, blue 60%).
- **The process was killed mid-effect** (the way a crash ends it). The card
  read (247, 245, 240) again two seconds later, and a new process read the
  identity matrix. The tint can't outlive the app: nothing to restore, on any
  exit path.

Limits to know:
- Screenshots and screen recordings include the tint (the probe's own capture
  saw it). Real Night light doesn't show in captures.
- One full-screen colour effect at a time: it shares the mechanism with
  Windows Magnifier. Behaviour with Magnifier or Windows' colour filters on,
  and under HDR, is untested.
- It lives in our process, so it is on only while Kaleo runs.

`SetDeviceGammaRamp` also worked on the runner (set, read back, restored), but
Microsoft "strongly recommend[s] that you don't use this API": it fails
silently for some ramps, any app or a display change can reset it, and it is
undefined under HDR (same page). Not recommended.

### Against our rules

| Route | No admin | No permanent change | Restored on every exit |
|---|---|---|---|
| Windows Night light (blob) | Yes (HKCU) | No: changes a saved setting | Only with journal + watchdog; format unknown, untested |
| Kaleo warm tint (Magnification) | Yes, tested | Yes: nothing saved | Yes by construction, tested with a kill |

**Recommendation.** Night Scene uses the Kaleo warm tint, plus a button that
opens Windows' own Night light settings (`ms-settings:nightlight`). The copy
must not call it Night light: for example "Warm screen". If the owner wants
Windows' Night light itself, that is an undocumented, untested route that
writes a saved setting; we would need the owner's PC to test it, and it
couldn't be restored after a power cut until the next sign-in. The look of
the tint (strength, fade) is a design question for the owner.

## 3. Reading Windows notifications (UserNotificationListener)

### What Microsoft documents

- The app declares the `userNotificationListener` capability in its package
  manifest, and the user allows it through `RequestAccessAsync` (a Windows
  prompt) or Settings. "The user can revoke access at any time via Windows
  Settings", so the app checks `GetAccessStatus` first
  (https://learn.microsoft.com/windows/apps/develop/notifications/app-notifications/notification-listener).
- A manifest capability needs **package identity**. For an app with its own
  installer, that means an identity package ("packaging with external
  location"): a small MSIX holding only a manifest, registered against our
  install folder. It "must be signed with a certificate that is trusted on
  the target computer", and per-user registration needs no admin once it is
  (https://learn.microsoft.com/windows/apps/desktop/modernize/grant-identity-to-nonpackaged-apps).
- Nothing documents the API for an app without identity.

### Can our unsigned install get identity without admin? No.

**Unsigned package (special publisher OID).** "As of Windows 11, you can
install your app via PowerShell without needing to sign your package ...
Don't use this feature to distribute your app widely", and "an unsigned
package containing executable content must be installed for all users.
Since that can affect more than just the current user, it requires
administrator privilege"
(https://learn.microsoft.com/windows/msix/package/unsigned-package).
- As admin: registered, and the app had identity when started by its AUMID.
- As a **standard user** (a separate account, and a standard token of the
  runner's user): refused, with Developer Mode on and off: `0x80073D19` /
  `0x80073D2B`, "an unsigned package cannot include Executable activations".
- An exe whose own manifest names the unsigned publisher won't start ("The
  msix publisher must be valid according to MSIX packaging rules"), so even
  an admin install gives identity only when the app is started through its
  package, never from its own exe.

**Self-signed certificate.** Microsoft's troubleshooting table suggests a
self-signed certificate imported into `Cert:\CurrentUser\TrustedPeople` is
enough. Tested as a standard user: refused before and **after** trusting the
certificate for that user (`0x800B0109`, root not trusted). With the
certificate in `LocalMachine\TrustedPeople`, which needs admin, the same user
registered it. Adding our own certificate to the machine's trust store is a
permanent, security-sensitive change to Windows: it breaks two rules.

### What works without identity (tested, undocumented)

The listener answers an unpackaged app too. Tested from a standard-user token
on build 26100, probe started as a plain exe:
- With the user's notification access switch off (the runner's default:
  `HKCU\...\CapabilityAccessManager\ConsentStore\userNotificationListener`
  `Value=Deny`), `GetAccessStatus` is `Denied` and reading fails.
- With it on (`Value=Allow`, what the Settings switch writes),
  `GetAccessStatus` is `Allowed` and `GetNotificationsAsync` returned every
  notification in Windows' list, with app name and text, including one posted
  while the probe was running (2, then 3).
- The **change event fails** without identity (`NotificationChanged`:
  `0x80070490`). With no event, keeping a live mirror would mean polling,
  which our idle budget rules out. Reading the list when the user opens the
  bell costs nothing at idle.
- Kaleo can't ask for access itself: the prompt belongs to packaged apps
  (untested without identity), and writing the switch ourselves would change
  the user's privacy choice. Kaleo can only explain and open the page
  (`ms-settings:privacy-notifications`).
- The default of that switch on Windows 11 Home and Pro is unknown: it was
  Deny on the runner (Windows Server), and no source states the client
  default. The owner's PC answers this in a minute: Settings > Privacy &
  security > Notifications.
- With identity (admin-registered package) and consent, reading worked the
  same way. Whether the change event then works is **untested**: on both
  runners that tried it, Windows' notification platform was down ("The
  notification platform is unavailable"), on the same image where the
  earlier runs read notifications fine.

### Options

| Option | Admin | Permanent change | Cost | What the user gets |
|---|---|---|---|---|
| Read on demand, unpackaged (v1) | No | No | None | The bell list shows Windows' notifications when opened, if the user's switch is on. No live toast for other apps (Windows shows its own). Rests on undocumented behaviour of a documented API. |
| Code signing (SSL.com IV, see code-signing.md), then a signed identity package | No | No: per-user package, removed by our uninstaller | Already planned: about $310 to $370 a year | The documented path: the consent prompt, and very likely the change event for live mirroring (to test). Also lets us apply for Limited Access Features such as Focus sessions. |
| MSIX through the Store | No | No | Free signing | Ruled out for now in msix-research.md: an MSIX uninstall runs none of our code, so the taskbar may not come back. |
| Unsigned package from an install step run as admin | Yes | Package for all users | None | Breaks "no admin". Windows 11 only, and Microsoft says not to distribute this way. |
| Self-signed certificate in the machine store | Yes | Adds a trusted certificate | None | Breaks two rules. |

**Recommendation.** v1 reads Windows' notifications into the bell list when
it opens, beside Kaleo's own, and shows a short line with a button to the
Settings page when access is off. Kaleo's own toast from the dock stays for
Kaleo's notifications; other apps' toasts stay Windows' own until the signed
release, where we test the change event and add live mirroring. The promise
"a list from the tray bell" can stay; a promise of live toasts for other
apps would have to wait. The owner decides the wording.

## What the owner can check on a real PC

Not needed for the decisions above, but they would turn "untested" into
"tested":
1. Settings > Privacy & security > Notifications: is notification access on
   by default? (It decides how many users get the bell list without a step.)
2. Windows 11: Do Not Disturb on and off from a probe build, watching the
   bell next to the clock.
3. Windows 10 (a VM is fine): the same, with Focus assist.
4. Night light: whether the warm tint stacks with Windows' Night light, and
   how it looks under HDR.

## Sources

- Unsigned packages: https://learn.microsoft.com/windows/msix/package/unsigned-package
- Identity packages: https://learn.microsoft.com/windows/apps/desktop/modernize/grant-identity-to-nonpackaged-apps
- Notification listener: https://learn.microsoft.com/windows/apps/develop/notifications/app-notifications/notification-listener
- UserNotificationListener: https://learn.microsoft.com/uwp/api/windows.ui.notifications.management.usernotificationlistener
- FocusSessionManager: https://learn.microsoft.com/uwp/api/windows.ui.shell.focussessionmanager
- Limited Access Features: https://learn.microsoft.com/uwp/api/windows.applicationmodel.limitedaccessfeatures
- QUERY_USER_NOTIFICATION_STATE: https://learn.microsoft.com/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state
- MagSetFullscreenColorEffect: https://learn.microsoft.com/windows/win32/api/magnification/nf-magnification-magsetfullscreencoloreffect
- SetDeviceGammaRamp: https://learn.microsoft.com/windows/win32/api/wingdi/nf-wingdi-setdevicegammaramp
- Prototype: `scripts/ci/features-probe.ps1`, `scripts/ci/FeatureProbe/Program.cs`, workflow "Features probe" (first run on branch `claude/sharp-tesla-o2ndiz`). Runs: 50102275441 (Do Not Disturb screenshots), 50106501679 and 50107684676 (identity, standard user, certificates, consent), 50108667419 (standard-user token at Medium integrity: Do Not Disturb, tint, listener without identity), 50109696882 (notification platform down on both attempts).
