# Code signing: recommendation

Researched 2026-12-08 for a seller based in Ethiopia, selling an NSIS
installer through Paddle. The owner decides. Items marked "check" could not be
confirmed from the provider's own page and should be confirmed with them
before paying.

## The short answer

**Primary: an SSL.com individual (IV) code signing certificate with eSigner
cloud signing, used from GitHub Actions on release builds.**
Around $310 to $370 for the first year. About 1 to 2 weeks to the first signed
build, most of it identity checks.

**Start in parallel: a free Microsoft Store developer account.** We don't ship
to the Store yet (see the taskbar problem below), but having the account
verified keeps that door open.

## Why not the others

| Option | Verdict | Reason |
|---|---|---|
| Azure Artifact Signing (was Trusted Signing) | Not available | Public certificates only for individuals in the USA and Canada, organisations in the USA, Canada, EU and UK. No date for other countries. |
| Microsoft Store, MSIX | Not for v1 | Microsoft signs it and there is no SmartScreen prompt, but an MSIX uninstall runs none of our code, and the package's registry writes are virtualised, so our sign-in safety net can't work either. A user uninstalling while the dock runs could be left with a hidden taskbar until they sign out. That breaks our first rule. Revisit with a Store-only build that never hides the taskbar window. |
| Microsoft Store, EXE listing | Doesn't help | The Store does not re-sign EXE installers: we would still need our own certificate. |
| EV certificate | Not worth it | Since 2024 EV no longer skips SmartScreen; OV/IV and EV both build reputation over time. EV is also only for companies. |
| SignPath (free) | Not eligible | Open source projects only. |
| Certum Standard Code Signing (cloud) | Cheaper fallback | About EUR 49 to 165 a year and it issues to private persons, but cloud signing needs their desktop app and a TOTP, so CI signing needs unofficial tools. Fine if the owner signs releases by hand. |

## What the owner does (primary path)

1. Email SSL.com support and confirm they issue IV code signing to an
   individual with an Ethiopian passport. (check)
2. Buy the IV code signing certificate (about $129 a year) and the eSigner
   cloud signing plan (about $15 to $20 a month for a small number of
   signatures; a release signs about nine files). (check current prices)
3. Pass the identity check: government photo ID and a short video call.
   Address may be checked by post.
4. Enrol in eSigner and keep the TOTP secret safe.
5. Put the four values in the build's own place: docs/launch-day-app.md, Give
   the build its keys. `ES_USERNAME`, `ES_PASSWORD`, `ES_CREDENTIAL_ID` and
   `ES_TOTP_SECRET`. Nobody else needs to see them.

## How it plugs into the build

It is ready and waits for those four values. Until then releases are unsigned, and the
run's summary says so.

- `.github/workflows/release.yml` runs for a version tag (`v0.2.0`), or by
  hand once it is on `main` (GitHub offers that button only then). It compiles the programs with no secret in reach, then
  `scripts/release/bundle.mjs` makes the installer.
- With all four secrets, Tauri's `signCommand` runs
  `scripts/release/sign.mjs` on every program: `kaleo-dock.exe`,
  `kaleo-watchdog.exe`, the uninstaller, the installer and the five small
  NSIS plugins inside it. That is about nine signatures a release, so pick
  the eSigner plan with that in mind. (check)
- Each file is checked with Windows after signing. A file that can't be
  signed stops the release. So does having only some of the four secrets.
- Pull requests stay unsigned: they never see the secrets and use up no
  signatures.
- Updates have their own free signing key (minisign), separate from this
  certificate: docs/updates.md.

The first signed run is the real test: nobody has run this with a
certificate yet.

## What stays true after signing

- The first downloads still show SmartScreen's "Windows protected your PC",
  but with our name as publisher instead of "Unknown publisher". The warning
  fades as clean downloads build reputation, usually within weeks.
- Each release also goes to Microsoft's file submission page, signed or not:
  docs/launch-day-app.md, Send the installer to Microsoft. That page is about
  wrong detections. It doesn't promise that the warning goes sooner.
- Renewing the certificate with the same identity keeps most reputation; a
  new identity starts over.
- Smart App Control (Windows 11 clean installs) may block the app until
  reputation exists.

## Sources

- Azure Artifact Signing eligibility: https://learn.microsoft.com/azure/artifact-signing/quickstart
- Store signing options: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options
- Store developer registration (free for individuals): https://storedeveloper.microsoft.com
- SmartScreen reputation: https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation
- SSL.com IV code signing: https://www.ssl.com/products/software-integrity/code-signing/iv/
- SSL.com eSigner in GitHub Actions: https://github.com/SSLcom/esigner-codesign
- Certum documents for individuals: https://www.support.certum.eu/en/required-documents/
- Tauri Windows signing: https://v2.tauri.app/distribute/sign/windows/
