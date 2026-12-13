# MSIX through the Microsoft Store: research

Researched 2026-12-09. Question from the owner: can Kaleo Dock ship as an
MSIX through the Microsoft Store, for free signing and no SmartScreen prompt?
This adds detail to the MSIX row in [code-signing.md](code-signing.md). The
owner decides.

How the sources were read: learn.microsoft.com, devblogs.microsoft.com and
v2.tauri.app could not be fetched from the research session. Microsoft Learn
and Tauri pages were read from their public source repositories on GitHub
(MicrosoftDocs, tauri-docs), which hold the text those sites publish; the
published URL is given. One Inside MSIX blog post was read only through
search snippets, and is marked. Anything marked "untested" needs a check on
real Windows.

## Verdict

- **Technically possible.** A Tauri 2 app can ship as a full-trust MSIX built
  in GitHub Actions, and a Tauri taskbar replacement that hides the taskbar
  (Seelen UI) is on the Store today.
- **Not for launch.** Under MSIX nothing guarantees the taskbar comes back if
  the user uninstalls (or the Store updates the app) while the dock runs: the
  uninstall runs none of our code, the watchdog is killed with the app, and
  the sign-in safety net can't work. That breaks our first rule.
- **Later, only with a different hide.** It becomes acceptable if a Store
  build hides the taskbar in a way that a hard kill leaves recoverable (for
  example only covering it with the dock and never hiding its window), and
  tests on real Windows show what a forced removal leaves on screen.
- **A Store listing without MSIX keeps every rule:** policy 10.2.9 lets us
  list our signed NSIS installer. It needs our own code-signing certificate
  (see code-signing.md), so it doesn't save that cost, but it adds Store
  discovery and the Store web installer.

## 1. Can a Tauri 2 app be a full-trust MSIX, built by GitHub Actions?

Yes, but not with Tauri's own bundler.

- Tauri makes NSIS and MSI only: "Currently Tauri only generates EXE and MSI
  installers" (https://v2.tauri.app/distribute/microsoft-store/). The MSIX
  request has been open since 2022; a maintainer in January 2026: "No
  explicit plans, we do want it, but it's not the highest priority."
  (https://github.com/tauri-apps/tauri/issues/4818)
- Tools that work today:
  - `makeappx pack` and a hand-written `AppxManifest.xml` (Windows SDK). Seelen
    UI packs its Tauri build this way (`scripts/bundle.msix.ts` in
    https://github.com/eythaann/Seelen-UI).
  - Microsoft's `winapp` CLI (public preview) has a Tauri guide: `tauri build`,
    then `winapp pack`
    (https://learn.microsoft.com/windows/apps/dev-tools/winapp-cli/guides/tauri).
  - MSIX Packaging Tool (captures an installer; awkward in CI) or Advanced
    Installer (paid).
- GitHub Actions: yes. The Windows runners have the Windows SDK (`makeappx`,
  `signtool`). Seelen builds on GitHub Actions.
- The manifest declares `EntryPoint="Windows.FullTrustApplication"` and the
  restricted `runFullTrust` capability
  (https://learn.microsoft.com/windows/uwp/packaging/app-capability-declarations).
- Signing: "If you publish your app as an MSIX package through the Microsoft
  Store, code signing is free and handled for you automatically", and
  "Microsoft re-signs the package after certification"
  (https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options).
- WebView2: an MSIX can't run the WebView2 bootstrapper at install. Windows 11
  includes the runtime, and "The vast majority of Windows 10 devices have the
  WebView2 Runtime installed already"
  (https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution).
  The app would check for it at launch and explain what to do when it is
  missing (policy 10.4.1 asks for that kind of check anyway).

## 2. What still works under full-trust MSIX

| What we use | Under MSIX | Notes |
|---|---|---|
| AppBar (`SHAppBarMessage`) | Works | A plain Win32 call at medium integrity, like Explorer. Seelen does the same from its Store package. |
| Hiding the taskbar window | Works | Same integrity level as Explorer, so nothing blocks it. Store review risk under policy 10.2.8, see below. |
| Watchdog | Starts, but is not independent | A child of a packaged app runs inside the package. Its exe lives in the package folder, so updates and uninstall close it along with the app. It does keep running when the app is simply closed. |
| Panic hook | Works | In-process code, unaffected. |
| RunOnce safety net | Does not work | Writes to HKCU go to a private per-package copy. Details below. |
| One copy at a time (`Local\KaleoDock.*`) | Works | Named objects are shared unless the package opts into isolation (`BaseNamedObjectsIsolation`); the default is not isolated, though the docs don't say so outright. |
| Settings and logs in `%LOCALAPPDATA%` | Work, redirected | New files go to "a per-user, per-package private location" and are removed on uninstall (https://learn.microsoft.com/windows/msix/desktop/desktop-to-uwp-behind-the-scenes). Fine for settings and the license cache. |
| Start at sign-in | Needs a manifest entry | A `StartupTask` extension replaces the Run key; the user must start the app once or enable it in Settings (https://learn.microsoft.com/uwp/api/windows.applicationmodel.startuptask). |
| Taskband read, DWM thumbnails, shell hooks, WinEvents, `SendInput` | Work | Reads of HKCU see the real hive merged with the private one. |

**RunOnce in detail.**
- "All writes under HKCU are copied on write to a private per-user, per-app
  location" (desktop-to-uwp-behind-the-scenes), and "Keys in the virtualized
  hive are only visible to the app"
  (https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization).
  So a RunOnce value written by the app is never seen by Windows. No exception
  for RunOnce is documented.
- The escape hatch is the restricted capability `unvirtualizedResources`.
  Microsoft says it "is designed for certain types of desktop PC games ... It
  is not intended to be used for other scenarios, because it could compromise
  the system's ability to uninstall cleanly" (app-capability-declarations).
  Seelen declares it and was approved, so approval is possible but not
  certain.
- Even if allowed, the RunOnce command would point into the versioned
  `WindowsApps` folder, which changes on update and is gone after uninstall:
  exactly when the safety net matters most.

## 3. Uninstall while the dock is running

**No guarantee is possible under MSIX.**

What happens:
- MSIX runs no code of ours at uninstall: there is no uninstall hook.
- Removing a package in use closes its processes: "Running processes using
  the package may be shut down or terminated so the servicing operation can
  proceed." The app is asked to close, then terminated if it doesn't (Inside
  MSIX, "Servicing While In Use and ERROR_PACKAGES_IN_USE",
  https://devblogs.microsoft.com/insidemsix/msix-servicing-while-in-use/,
  read through search snippets).
- How a desktop app is "asked to close" is not documented (likely
  `WM_QUERYENDSESSION`/`WM_ENDSESSION` or `WM_CLOSE`). Untested.
- The watchdog is in the same package, so it is closed or killed in the same
  pass.
- `PackageCatalog.PackageUninstalling` reports a package's own uninstall
  (https://learn.microsoft.com/uwp/api/windows.applicationmodel.packagecatalog.packageuninstalling),
  but nothing says it arrives before the processes are terminated. Untested.
- Store updates take the same path, so an auto-update can also kill the dock
  and the watchdog.

What a hard kill would leave (undocumented; needs a test on real Windows):
- A taskbar hidden with `ShowWindow(SW_HIDE)`: nothing in Windows is
  documented to show it again when the hiding process dies. Expected: hidden
  until Explorer restarts or the user signs out and back in.
- Auto-hide set through the AppBar API: that is the user's real taskbar
  setting, so it stays on after uninstall. The taskbar is still reachable at
  the screen edge, but the setting has changed for good.
- The reserved AppBar space: Explorer's cleanup of a dead AppBar is
  undocumented; a gap may remain until the next work-area change.

The safest design I can see under MSIX, and why it still falls short:
1. Restore on every graceful signal: `WM_CLOSE`, `WM_QUERYENDSESSION`,
   `WM_ENDSESSION`, `PackageUninstalling`, and before update restarts.
2. Hide only in a way a kill leaves recoverable: the dock covers the taskbar
   area and the taskbar window itself is never hidden, so a kill leaves the
   normal taskbar visible.
3. A watchdog copied outside the package could outlive a removal, but it
   leaves files behind (policy 10.2.7 asks for a clean uninstall) and its
   survival is untested. Not recommended.

None of these closes the gap between "Windows terminates the app" and
"taskbar visible again". Option 2 avoids needing to close it, at the cost of
how the dock hides the taskbar today; that is a product decision.

## 4. A free Store download that needs our Paddle key

**Allowed for a non-game PC app.** Current text: Microsoft Store Policies
version 7.19, effective 14 October 2025
(https://learn.microsoft.com/windows/apps/publish/store-policies).

10.8.1:
> "Non-game products made available on PC devices may either use a secure
> third-party purchase API or the Microsoft Store in-product purchase API for
> in-app purchases of digital items or services that are consumed or used
> within the product."

Games and Xbox products must use the Store's own purchase API; we are
neither.

10.8.2, when using a third-party purchase API:
> "At the time of the transaction or when you collect any payment or financial
> information from the customer, your product must identify the commerce
> transaction provider, authenticate the user, and obtain the user's
> confirmation of the transaction."

> "If your product requires user registration or payment transaction
> experience at install, it must take place in the product's in-app
> experience. After installation of your product is completed, users may be
> directed to a browser to complete registration or transactions."

> "You must note the use of a secure third-party purchase API in Partner
> Center during the submission process."

Also relevant:
- 10.8.4: the listing must say what is sold and the price range.
- 10.1.1: "The value proposition of your product must be clear during the
  first run experience."
- 10.3: certification must be able to test the product; we would give them a
  working license key in the certification notes.
- The change that allowed third-party payment for non-game apps came in
  policy 7.14 (June 2021)
  (https://learn.microsoft.com/windows/apps/publish/store-policies-change-history).

Risk at review: with no trial, a first start that shows only the "Enter your
license key" window gives a reviewer nothing to try without a key. Nothing
in the policy forbids that, but it could draw a question under 10.1.1 (value
clear on first run) or 10.1.2 (fully functional). A key in the certification
notes and a first-run window that says what the app does and where to buy
lower that risk.

## 5. The Store web installer on our website

**Yes.** "The Microsoft Store Web Installer is a standalone installer for
Store applications. It helps you download and install apps from websites
such as apps.microsoft.com and the Microsoft Store badge on developers'
websites."
(https://learn.microsoft.com/windows/apps/distribute-through-store/how-to-use-store-web-installer-for-distribution)

- Make the badge at https://apps.microsoft.com/badge with the launch mode
  set to "Direct": the site then serves a small installer exe.
- It covers "Free packaged MSIX content" and "Win32 apps published on the
  Microsoft Store", but not "Paid content". A free listing with a Paddle key
  works with it; a listing priced in the Store does not.
- Admins can block it (`get.microsoft.com`); then it opens the Store app.

## The other Store path: list the NSIS installer

Policy 10.2.9 lets a non-game app submit an HTTPS link to an EXE or MSI
instead of an MSIX. It must be signed "with a code signing certificate that
chains up to a certificate issued by a Certificate Authority (CA) that is
part of the Microsoft Trusted Root Program", have a versioned URL, install
silently, and not be a downloader stub. Our NSIS installer already installs
silently with `/S`; Tauri's Store guide says the WebView2 mode must then be
`offlineInstaller`.

- Keeps the uninstall hooks, the independent watchdog and the RunOnce net:
  every safety rule holds as today.
- Needs our own certificate (the Store doesn't re-sign EXEs), so it doesn't
  remove the SmartScreen cost. It adds Store discovery and the web installer
  badge.

## Safety rules at risk under MSIX

1. **Never leave the user without a taskbar, on uninstall.** No uninstall
   hook, and the app and watchdog are both terminated. Can't be guaranteed.
2. **The same, after a kill or power loss.** The RunOnce sign-in net is
   virtualised and invisible to Windows; un-virtualising it needs a
   capability Microsoft says is "not intended" for this, and its target exe
   disappears on uninstall.
3. **The same, on Store updates.** An update can close the app and watchdog
   the same way.
4. **Never modify Windows permanently.** If the dock is killed after turning
   auto-hide on, the setting stays changed. Anything written outside the
   package (registry or files) would outlive the app.
5. **Store review, not a safety rule.** Policy 10.2.8: "You are required to
   use supported methods and must obtain user consent to change any user's
   Windows settings ... Unsupported methods include ... undocumented or
   unsupported APIs in unsupported ways." The AppBar API is documented;
   hiding Explorer's taskbar window is not a documented method. Seelen passes
   review doing both, so this is a risk rather than a blocker.

Not affected: no admin rights (MSIX installs per user), no telemetry or
account, the idle budget, and one copy at a time.
