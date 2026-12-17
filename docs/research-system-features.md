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
  `scripts/ci/FeatureProbe/` on branch `claude/sharp-tesla-o2ndiz`, workflow
  "Features probe". The runner's account is an administrator with UAC off, so
  every switch was repeated from a **standard-user token** of the same user
  (Administrators deny-only, no admin privileges, medium integrity, the way a
  normal app runs), and package registration was also tried as a **separate
  standard user**.
- Not testable on the runner: Windows 10, a real GPU and display driver
  (night light needs one), and anything the user clicks. Those are marked
  "untested".

## The short answer

| Feature | Possible for us today? | Route | Recommendation |
|---|---|---|---|
| Windows Do Not Disturb | **Yes, best effort.** Switch and read both work from a standard user on build 26100. | Undocumented COM object (the one Windows' own toggle uses). No documented route: the documented one, `FocusSessionManager`, is a Limited Access Feature and refused us. | Ship it, guarded: check at start-up, put the user's setting back on every exit, fall back to Kaleo-only quiet if the route is missing. |
| Night light | **No** for Windows' Night light. **Yes** for a Kaleo-owned warm tint. | Night light: no API at all, only an undocumented stored blob. Tint: documented Magnification API; it ends when our process ends, even on a kill. | Night Scene uses our own warm tint (and a link to Windows' Night light settings). Don't call it Night light. |
| Reading Windows notifications | **No** without admin rights or a trusted signing certificate. | Needs package identity. An unsigned identity package is refused for a standard user; a self-signed one needs a machine-wide certificate (admin). | Ship v1 without mirroring; the bell opens Windows' own notification centre. Add mirroring in the first signed release. |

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
  Screenshots: `docs/screenshots/research/dnd-*.png`.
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
| Never change Windows permanently | Only if we restore. It is the user's own setting, saved by Windows. Same pattern as the taskbar: record the profile before the first switch in the journal, and put it back on quit, crash, kill (watchdog), sign-in (RunOnce safety net) and uninstall. Put back the **recorded** profile, not "off": switching to Unrestricted also ended the runner's automatic first-hour quiet time. |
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

Tested on the runner, from the standard-user token:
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

### What it needs

- The `userNotificationListener` capability in an app manifest, and the
  user's consent through `RequestAccessAsync` (a Windows prompt) or Settings
  (https://learn.microsoft.com/windows/apps/develop/notifications/app-notifications/notification-listener).
- Declaring a capability needs **package identity**. For an app with its own
  installer, that means an identity package ("packaging with external
  location"): a small MSIX holding only a manifest, registered against our
  install folder
  (https://learn.microsoft.com/windows/apps/desktop/modernize/grant-identity-to-nonpackaged-apps).
- That page: "the identity package must be signed with a certificate that is
  trusted on the target computer", and per-user registration
  (`Add-AppxPackage -ExternalLocation`) needs no admin once it is.

### Can our unsigned install get identity without admin? No.

Two unsigned routes, both tested:

**Unsigned package (special publisher OID).** Microsoft: "As of Windows 11,
you can install your app via PowerShell without needing to sign your
package ... Don't use this feature to distribute your app widely", and "an
unsigned package containing executable content must be installed for all
users. Since that can affect more than just the current user, it requires
administrator privilege"
(https://learn.microsoft.com/windows/msix/package/unsigned-package).
- As admin: registered, and the app got identity.
- As a **standard user**: refused, with Developer Mode on and off:
  `0x80073D19 ... an unsigned package cannot include Executable activations`.
- Also: an exe whose own manifest names the unsigned publisher won't start
  ("The msix publisher must be valid according to MSIX packaging rules"), so
  even an admin install gives identity only when the app is started through
  its package (by AUMID), not from its own exe.
- Windows 11 only, and Microsoft says not to distribute this way.

**Self-signed certificate.** Microsoft's tip says a self-signed certificate
imported into `Cert:\CurrentUser\TrustedPeople` is enough.
- Tested as a standard user: refused before and **after** trusting the
  certificate for that user (`0x800B0109`, root not trusted).
- With the certificate in `LocalMachine\TrustedPeople` (needs admin) the same
  standard user registered it.
- Adding our own certificate to the machine's trust store is a permanent,
  security-sensitive change to Windows. Breaks two rules.

With identity (admin-registered, started by AUMID), `GetCurrentPackageFullName`
returned our package and the listener answered `Denied` until consent was
given. RESULT-CONSENT

### Options

| Option | Admin | Permanent change | Cost and time | Notes |
|---|---|---|---|---|
| Wait for code signing (SSL.com IV, see code-signing.md) | No | No: per-user package, removed by our uninstaller | Already planned: about $310 to $370 a year | The documented path. The installer registers the signed identity package for the user; the uninstaller removes it. Also unlocks the Focus session request and other identity features. |
| MSIX through the Store | No | No | Free signing | Ruled out for now in msix-research.md: an MSIX uninstall runs none of our code, so the taskbar may not come back. |
| Unsigned package, installed by an elevated step | Yes | Package for all users | None | Breaks "no admin". Windows 11 only. Not recommended. |
| Self-signed certificate in the machine store | Yes | Adds a trusted certificate | None | Breaks two rules. Not recommended. |
| Ship v1 without mirroring | No | No | None | The bell opens Windows' own notification centre, the way the Wi-Fi chevron opens Windows' network flyout. Kaleo's own notifications still use the dock toast and bell list. |

**Recommendation.** Ship v1 without notification mirroring. The tray bell
shows Kaleo's own notifications and opens Windows' notification centre for
the rest. Add mirroring in the first signed release, when the installer can
register a signed identity package per user without admin. This changes a
promise ("a list from the tray bell" in decisions.md), so it is the owner's
call.

## What the owner can check on a real PC

Not needed for the decisions above, but they would turn "untested" into
"tested":
1. Windows 11 PC: Do Not Disturb on and off from a probe build, watching the
   bell next to the clock.
2. Windows 10 (VM is fine): the same, with Focus assist.
3. Night light: whether the warm tint stacks with Windows' Night light when
   both are on, and whether it looks right under HDR.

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
- Prototype: `scripts/ci/features-probe.ps1`, `scripts/ci/FeatureProbe/Program.cs`, workflow "Features probe", runs RUNS
