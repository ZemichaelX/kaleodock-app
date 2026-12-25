# Updates

How Kaleo Dock updates itself, and what the owner sets up. Code:
`crates/core/src/update.rs` (checking, installing, going back) and
`src-tauri/src/update.rs` (looking, downloading, the Settings window).

## Off until the owner turns it on

A build has updates only if both of these are set when it is built. Without
them nothing goes online and the Settings window doesn't mention updates.

| Variable of the environment `release` (both are public) | What it is |
|---|---|
| `KALEO_UPDATE_URL` | The https address of `latest.json` |
| `KALEO_UPDATE_PUBLIC_KEY` | The public half of the update key |

A release build has to have them: `release.yml` stops without. With both set,
"Check for updates" is on until the user turns it off (the
owner's ruling, docs/decisions.md). The address can't hold the updater's
placeholders, such as `{{current_version}}`: a build with one has no updates.

## What the owner creates

1. The update key, made on his own PC, with a password. A lost key means
   installed copies can never update themselves again.
2. In the repository's `release` environment, the secrets
   `TAURI_SIGNING_PRIVATE_KEY` (the content of `kaleo-update.key`) and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and the two variables above. Not as the
   repository's own: test builds would then look for updates too.
   `KALEO_UPDATE_PUBLIC_KEY` is the content of `kaleo-update.key.pub`.
3. A public https folder for `latest.json` and the installers: the releases of
   ZemichaelX/kaleodock-releases, whose newest is always at
   `https://github.com/ZemichaelX/kaleodock-releases/releases/latest/download/`.

How he does each of them, click by click: docs/launch-day-app.md.

CI never sees that key on pull requests. It makes a key of its own for each
run, signs the installer with it, checks the result and throws the key away.

## What happens on a PC

1. While "Check for updates" is on, the app asks for `latest.json` at most once
   a day: two minutes after a start or 24 hours after the last look, whichever
   is later. The time of the last look is kept in `update\looked.json`, so
   restarts don't add looks, and a clock set back starts the 24 hours over.
   "Check now" works at any time, also with the switch off, and counts as the
   day's look. The request says nothing about the user, the PC or the version
   that runs.
2. A newer version downloads quietly. It is kept only if the signature fits
   the key in the app and the signed file name has the version it is offered
   as, so an old installer can't be passed off as new.
3. Settings > About and the dock's menu offer "Restart to update". Nothing
   installs before the user picks it.
4. Before anything closes, the installer is asked whether it could install now
   (`/S /CHECK`, `src-tauri/nsis/replace.nsh`): room for the new version beside
   the one that is there, with 50 MB to spare, and every program file free to be
   replaced. If not, the dock runs on, and Settings > About says how many MB are
   missing or that another program holds a file.
5. The dock starts a guard (a copy of itself in
   `%LOCALAPPDATA%\KaleoDock\update`) and quits the normal way, so the Windows
   taskbar is back before any file changes. If the dock doesn't quit within
   30 s, the guard changes nothing; if it quits after that, the guard starts
   it again.
6. The guard runs the installer and starts the new version, which has 90 s to
   get its dock on screen.
7. If it crashes, hangs or never shows a dock, the guard ends it, restores the
   taskbar with the old watchdog, puts the old programs back with the settings,
   license and linked calendar as they were, and starts the old version. Settings > About says so, and that version isn't
   offered again. An installer that failed can be tried again.

The installer puts the old files aside (`.old`), lets a second, silent run of
itself (`/S /COPY`) copy the new ones, and takes the old ones away once the new
version is whole. If anything goes wrong in between, the old files go back in
their place. An update then ends with exit code 2 and never shows a box; the
guard has the old version on screen within a minute. By hand, the same check
comes when Install is pressed and says what is missing, and if a copy fails the
dock that ran is started again.

The guard and the new version talk through `update\trying.json`, which goes
when the new version is on screen. Another program can hold that file (a virus
scanner, a backup), and held is never taken for gone or for missing:

- Held as the new version comes up: it writes `update\started.json` at once,
  which counts as much, and tries for 10 s to take the held file away. If it
  can't, it tries again two minutes later and at the next start.
- Held as the guard starts: it is tried for 10 s. If it still can't be read,
  nothing is installed, the old version starts again and offers the update as
  before.
- A version is only marked as one that didn't start when it said nothing in
  either file.

Known limits: after going back, Windows' list of installed apps can show the
newer number until the next update. If the PC loses power while the installer
runs, nothing goes back by itself; the Windows taskbar is there, and running
the installer again repairs it.

## Tested in CI

The "Update" job (`scripts/ci/update-path.ps1`) runs by hand only: dispatch CI
with "Also run a whole update from an older build". It does one whole update
on a real desktop: a build from 23 Dec 2026 finds this one by itself, "Restart
to update" installs it, and every setting is as it was. Then an update that
doesn't start is undone. A program file held by another program, a small virtual
disk with too little room and one that fills up during the copy each have to end
with the version before whole and running. It uses a key made for the run and a host on the runner
itself.

## Making a release

The owner's steps, in order, are in docs/launch-day-app.md.

Push a version tag, for example `v0.2.0`, once `src-tauri/tauri.conf.json` and
`Cargo.toml` have that version. `.github/workflows/release.yml` first looks at
everything a release needs (`scripts/release/check.mjs`) and stops in its first
minutes with the name of each thing that is missing or doesn't fit. Then it
builds the installer, signs what it has secrets for and checks the result the
way the app does. Its artifact `kaleo-dock-release` has:

- `KaleoDock-Setup.exe`, for the site's download link. The name is the same
  for every version.
- `KaleoDock_<version>_x64-setup.exe`, the same file for updates, with its
  `.sig` and `latest.json`. No space in the name: GitHub turns one into a dot
  on upload, and `latest.json` would name a file that isn't there.
- `SHA256SUMS.txt`.

They go up together: into one release that is still a draft, then published.
`latest.json` must never be there without the installer it names. Before an update
goes to everyone, install the previous version and update it that way once.
