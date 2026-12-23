# Wallpapers: what ships and what downloads

Status: decided by the owner on PR 6; how one reaches Windows on 23 Dec
2026. The library, the user's own folder and the page are built, on made-up
pictures. No Scene changes the wallpaper until the watchdog can put it back.

## What Kaleo changes in Windows, and what goes back

Through Windows' documented `IDesktopWallpaper` only
(`crates/core/src/wallpapers/back.rs`, tested on every OS;
`back/windows.rs` makes the calls).

- **Picked for the desktop**, from the library or the user's own folder: the
  user's change. It stays after quit, and Kaleo never sets one by itself. A
  library wallpaper is copied to `Pictures\Kaleo Dock` first, so Windows
  never points at a file the uninstaller deletes; the next pick deletes the
  copy before it.
- **Shown by a Scene**: Kaleo's change. Before the first one, a journal
  (`%LOCALAPPDATA%\KaleoDock\wallpapers\wallpaper-journal.json`) keeps each
  connected screen's file, the position, the background colour and the
  slideshow. It goes back at Alt+0, at quit and at the next start; after a
  crash and at uninstall by the watchdog. Kaleo never changes the
  background colour, so that is kept but never written back.
- **Changed by the user meanwhile**, in Windows or in Kaleo: it stays, screen
  by screen, and is what the next put-back returns to. A folder on the
  desktop stops turning once another wallpaper is picked in Windows.
- **What can't go back**: Windows Spotlight, which `IDesktopWallpaper` has no
  call for (the slideshow has one), and a picture whose file is gone. Kaleo
  asks before the first Scene; "Keep mine" leaves the wallpaper out of all
  Scenes. If the user goes on, the last Spotlight picture comes back, or for
  a file that is gone another screen's picture or the background colour.
  Windows documents no way to ask whether Spotlight is on, so Kaleo reads
  the choice Settings keeps (`BackgroundType` 3, in the user's
  `Explorer\Wallpapers` key) and writes nothing there.

## What the installer carries

- Four petals (the default desktop) and each Scene's 01: eight
  wallpapers.
- The pack's `manifest.json`, trimmed to what the app needs: each
  wallpaper's id, Scene, tone, file name, size in bytes and SHA-256. It is
  part of the build, so a downloaded file is checked against a hash the
  installer brought, never one the server sends.

The added installer size goes in the Scenes PR once the pack is here.

## Where the rest come from

GitHub Releases on the public repo **ZemichaelX/kaleodock-releases**, in
one release of their own, separate from the installer's releases:

- Tag `wallpapers-v1`. Its assets are the pack's files, named
  `<id>.<ext>`, so a URL is
  `https://github.com/ZemichaelX/kaleodock-releases/releases/download/wallpapers-v1/<id>.<ext>`.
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

- The rest of a Scene's wallpapers download the first time the user opens
  that Scene's wallpaper picker, one at a time, smallest first, with the
  thumbnail strip filling in as they land.
- A picked wallpaper that is not on disk yet downloads at once, with a
  progress ring on its thumbnail. Until it lands the Scene keeps its 01.
- Files go to `%LOCALAPPDATA%\KaleoDock\wallpapers\<id>.<ext>`.
  Uninstall removes the folder.
- Nothing downloads in the background, on a metered connection or with
  battery saver on, unless the user picks a wallpaper.
- A file whose size or SHA-256 doesn't match is deleted and not shown.

## Privacy

Downloads are plain HTTPS GETs with no cookies, no device ID, no license
key and no query string. GitHub learns an IP address and which file was
fetched, as with any web request. The owner adds the line to the site's
privacy page.

## Still open

The file format, once the pack is here: Windows draws the desktop
wallpaper itself, and it reads JPEG on every Windows 10 and 11 PC but
AVIF only with the AV1 extension. The Scenes PR will propose JPEG or AVIF
for the installer's eight and for the downloads, with the measured sizes.
