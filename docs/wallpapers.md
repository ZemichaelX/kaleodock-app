# Wallpapers: what ships and what downloads

Status: decided by the owner on PR 6, and on 23 Dec 2026 for when a
wallpaper downloads, where a build gets them and how one reaches Windows.
The library, the user's own folder and the page are built, and the pack is in
the release: CI builds take the eight that ship and the 74 small pictures from
it (run 51793807572). Whether every full-size file is there too, only a
release build checks, and none has run yet. A build without the pack has no
library: the page says so and offers the user's own folder, and a Scene
without a picture changes nothing and says nothing.

## What Kaleo changes in Windows, and what goes back

Through Windows' documented `IDesktopWallpaper` only
(`crates/taskbar-guard/src/wallpaper.rs`, tested on every OS;
`wallpaper/windows.rs` makes the calls).

Windows takes a picture over about 300 ms after it accepted it, and until
then names the old one for each screen. Kaleo waits for that, up to two
seconds, before it reads or goes on, so a Scene's picture is never mistaken
for the user's.

- **In the size of the screens (KD-444).** The files are 5120 pixels wide.
  Windows gets a copy that just covers the largest screen, so a change has
  far less to read (`crates/core/src/wallpapers/copies.rs`). They are made
  once: 8 seconds after a start, at the lowest priority, for every wallpaper
  on this PC, the Scenes' first; for a download as it lands; and again when
  a larger screen comes, after which what is up in a smaller one comes up
  once more. They lie in `%LOCALAPPDATA%\KaleoDock\wallpapers\sized`, with
  `copies.json` saying what each was made from. Until there is one, or where
  a copy would save less than a fifth of the width, Windows gets the file
  itself. A picture from the user's own folder is always shown as it is.
- **Picked for the desktop**, from the library or the user's own folder: the
  user's change. It stays after quit, and Kaleo never sets one by itself. A
  library wallpaper is copied to `Pictures\Kaleo Dock` first (the copy in
  the size of the screens, once there is one), so Windows never points at a
  file the uninstaller deletes; the next pick deletes the copy before it.
- **Shown by a Scene**: Kaleo's change. Before the first one, a journal
  (`%LOCALAPPDATA%\KaleoDock\wallpapers\wallpaper-journal.json`) keeps each
  connected screen's file, the position, the background colour and the
  slideshow. It goes back at Alt+0, at quit and at the next start; after a
  crash, End task, a start that hung and at uninstall by the watchdog. Kaleo
  never changes the background colour, so that is kept but never written
  back.
- **From a Scene to a Scene** the user's own is never seen in between, and
  switching fast ends on the last one. A Scene that is still on when Kaleo
  starts again shows its picture again; the journal keeps the user's.
- **The taskbar never waits for it.** The watchdog brings that back first, then
  Do Not Disturb and the wallpaper side by side, each in a helper of its own
  that Explorer may keep waiting. The helper tries for a minute, and leaves
  it to a dock that started meanwhile. Each change holds a named turn
  (`Local\KaleoDock.WallpaperTurn`), so an old put-back never meets a new
  dock's change.
- **A screen that isn't connected** when the others get theirs back holds up
  nothing: its entry stays in the journal. When it is back (two seconds after
  Windows' last display change, or at the next start) and shows a Scene's
  picture, or another screen's that Windows gave it, it gets what it is owed.
  Another picture on it is the user's and stays. Windows still names the
  picture of a screen that was connected once, so one that was away when the
  Scene came is remembered too. A screen that never comes back leaves a few
  lines in the journal; every put-back, the uninstaller's too, does what it
  can and ends.
- **It is owed what the user chose last for it.** A new Scene changes nothing
  about that. With two or more screens connected, a picture the user picks on
  only one of them is that one's, and the screen that is away still gets its
  own back. A picture picked with one screen connected, or on every connected
  one, is a choice for the whole desktop, like a colour, a slideshow or
  Windows Spotlight: what the screen had before is over (KD-140). With a slideshow or Spotlight on, Kaleo writes nothing, as any
  picture would end them. A Scene's picture that a screen brings back under
  Spotlight therefore stays until Spotlight changes it, or until the user
  picks something else.
- **A Scene's picture is never the user's own.** The journal lists every file
  a Scene has shown since it was begun (the last 200), so one that comes back
  with a screen a Scene or two later is still known, and the slideshow from
  before runs again (KD-141). The price: a picture from the user's own folder
  that a Scene has shown, picked in Windows while a Scene is on, counts as the
  Scene's and goes with it. Picked in Kaleo, or with no Scene on, it stays.
- **What Kaleo can't tell apart.** With Kaleo closed, a picture picked on one
  screen that Windows also gives to a screen coming back looks like one picked
  for both; it stays. A screen that Kaleo knew to be away gets its own then,
  also if the user did pick the picture for all. When a screen came back with
  Kaleo closed, nobody knows whether a picture picked meanwhile on the other
  is from before or after that. It then counts for that other one alone, and
  every missing screen gets its own (KD-180): a picture too many goes with one
  click, and one that is lost doesn't come back. While Kaleo runs it sees the
  screen return, so a picture picked before that is for both. Choices made one after the
  other before Kaleo looks again (at the next Scene, Alt+0 or display change)
  are seen as one, so a choice for the whole desktop with a picture on a
  single screen after it may count as pictures on single screens. Where Windows doesn't name the picture of a screen that
  is away, one picked on it just before it was unplugged isn't known until it
  is back, and one that went before the first Scene isn't known at all. The
  colour can't be put on one screen alone: beside a screen with a picture, it
  gets that picture.
- **When the journal can't be read**: a second file beside it,
  `wallpaper-before.json`, says the same and is written before it. A journal
  that another program holds is tried for a second. After that, and with one
  that is damaged or from a newer Kaleo, a Scene changes everything but the
  wallpaper; what goes back comes from the second file. A damaged or newer
  journal is kept as `wallpaper-journal.aside.json`. Both files are deleted
  only after Windows was seen to show the user's own again on every screen.
  If neither can be read, what is up stays. An unreadable journal never
  counts as "nothing was changed".
- **Changed by the user meanwhile**, in Windows or in Kaleo: it stays, screen
  by screen, and is what the next put-back returns to. A folder on the
  desktop stops turning once another wallpaper is picked in Windows.
- **A folder that is away**, on a NAS or a USB drive: the Scene shows its own
  01 meanwhile. Kaleo looks for the folder again after a minute, then after
  2, 4 and every 8, however often its pictures turn, and at once when the PC
  wakes (KD-221). Windows' wallpaper is left alone until the folder is there.
- **What can't go back**: Windows Spotlight, which `IDesktopWallpaper` has no
  call for (the slideshow has one), and a picture whose file is gone. Kaleo
  asks before the first Scene; "Keep mine" leaves the wallpaper out of all
  Scenes. It asks once, in a toast that also shows through Do Not Disturb,
  and the question stays on the Scenes and Wallpapers pages until it is
  answered, also with no Scene on and after a restart; until then Scenes leave the wallpaper alone. If the user goes on, the last
  Spotlight picture comes back, or for a file that is gone another screen's
  picture or the background colour. Windows stops naming a picture a moment
  after its file is gone, which then reads as a colour alone. So Kaleo also
  asks which picture Windows was given last (`SPI_GETDESKWALLPAPER`), and
  while the question is open, a screen without a picture is no answer to it
  unless the user chose a colour in Settings (`BackgroundType` 1).
  Windows documents no way to ask whether Spotlight is on, so Kaleo reads
  the choice Settings keeps (`BackgroundType` 3, in the user's
  `Explorer\Wallpapers` key) and writes nothing there.

## What the installer carries

- Four petals (the default desktop) and each Scene's 01: eight
  wallpapers.
- A small picture of all 74 for the list in Settings, 1.0 MB together.
- The pack's `manifest.json`: each wallpaper's id, Scene, tone, file names,
  sizes in bytes and SHA-256. It is part of the build, so a downloaded file
  is checked against a hash the installer brought, never one the server
  sends.

The eight are the 16:9 JPEGs, 10.7 MB.

The owner took the set "Windows classics" (Glass petals, Glass petals light,
Blue window) out on 24 Dec 2026, before anything was uploaded: too close to
Microsoft's own. A wallpaper that has left the list and is still in someone's
settings gives way to the Desktop's Four petals or the Scene's own 01. Nothing
downloads, and what is on the screen stays until they pick another.

Revision 3 of the pack (25 Dec 2026, 74 wallpapers): seven new abstract ones
are each Scene's 05 in place of the waves, and Lamplight, Stairs to the sea,
Shallow water, Clearing and Morning table came in. Out went the seven waves,
Dusk skyline, Fog towers, Alpine dawn and Pine mist. The signatures, each
Scene's 01, are the same files as before.

Revision 4 (29 Dec 2026, 74 wallpapers): Glass sunrise, Mountains and
Contours are made anew, at their full size. They have ids and file names of
their own (`...-2`), so the old files stay in the release as they are, and
the small pictures are `wallpapers-small-4.zip`.

## Where a build gets them

This repository is public, so it has none: its list is empty, and its tests
have made-up pictures of their own (`scripts/gen-test-wallpapers.py`). The
measurement build reads a list beside its pictures if there is one, which is
how `scripts/ci/wallpaper.ps1` has Scenes show the made-up ones on a real
Windows.
`scripts/release/wallpapers.mjs` fills the build, and the app's list, from
the release below: the eight and `wallpapers-small.zip`. Each is kept only if
its size and SHA-256 fit the owner's lists in `scripts/release/wallpapers/`.
Where one isn't there, a CI build has no library, and a release build fails
and names it.

## Where the rest come from

GitHub Releases on the public repo **ZemichaelX/kaleodock-releases**, in
one release of their own, separate from the installer's releases:

- Tag `wallpapers-v1`. Its assets are the pack's files under the names in
  the list (`desktop-01-four-petals-5120x2880.jpg`; an id has a slash in
  it), so a URL is
  `https://github.com/ZemichaelX/kaleodock-releases/releases/download/wallpapers-v1/<file>`.
- Assets in a release are never replaced. A changed wallpaper gets a new
  id; a new pack is a new release (`wallpapers-v2`) and an app update
  that brings its hashes.
- GitHub answers with a redirect to its file host
  (`release-assets.githubusercontent.com` today, `objects.githubusercontent.com`
  on older links). The app follows redirects only to those hosts, over
  HTTPS.
- A busy day can meet GitHub's rate limits. The app then keeps the
  Scene's 01, says the wallpaper could not download, and tries again only
  when the user picks it again.

## What downloads, and when

- A wallpaper downloads when the user picks it, and only that one. Opening
  the page or a set downloads nothing: the small pictures are on the PC.
- One the user picked and that is gone from the PC, as after an uninstall
  and a new install, downloads again when its Scene is on: one try each time
  the app starts. The Scene's 01 shows until then.
- Each wallpaper comes in 16:9 and 21:9, and the main screen's shape says
  which. It is read again each time a Scene comes on. If the user's pick for
  that Scene is on the PC only in the other shape, as after a wide screen was
  plugged into a laptop, the right one downloads the same way: one try each
  time the app starts, and the one that is there shows until then (KD-222).
  The Scenes' own 01 stay 16:9. A wide screen plugged in while a Scene is on
  gets its shape at the next Scene.
- It shows a progress ring meanwhile, and the Scene keeps what it had until
  it lands.
- Files go to `%LOCALAPPDATA%\KaleoDock\wallpapers\<file>`. Uninstall
  removes the folder.
- A file whose size or SHA-256 doesn't match is deleted and not shown: it
  is checked as it lands, and again before it is set if its length or its
  time is another than it was then. The page then has it as not downloaded,
  and it downloads again as above, or with a click. Kaleo checks and deletes only in that folder, never in the user's.

## Privacy

Downloads are plain HTTPS GETs with no cookies, no device ID, no license
key and no query string. GitHub learns an IP address and which file was
fetched, as with any web request. The owner adds the line to the site's
privacy page.

## The file format

JPEG, for the installer's eight and the downloads: Windows draws the
wallpaper itself, and it reads JPEG on every Windows 10 and 11 PC but AVIF
only with the AV1 extension.
