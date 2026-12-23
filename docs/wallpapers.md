# Wallpapers: what ships and what downloads

Status: decided by the owner on PR 6, and on 23 Dec 2026 for when a
wallpaper downloads and where a build gets them. The library, the user's own
folder and the page are built; the pack is not in the release yet. Until it
is, a build has no library: the page says so and offers the user's own
folder.

## What the installer carries

- Four petals (the default desktop) and each Scene's 01: eight
  wallpapers.
- A small picture of all 76 for the list in Settings, 0.9 MB together.
- The pack's `manifest.json`: each wallpaper's id, Scene, tone, file names,
  sizes in bytes and SHA-256. It is part of the build, so a downloaded file
  is checked against a hash the installer brought, never one the server
  sends.

The eight are the 16:9 JPEGs, 10.7 MB.

## Where a build gets them

This repository is public, so it has none: its list is empty, and its tests
have made-up pictures of their own (`scripts/gen-test-wallpapers.py`). `scripts/release/wallpapers.mjs` replaces
them, and the app's list with them, from the release below: the eight and
`wallpapers-small.zip`. Each is kept only if its size and SHA-256 fit the
owner's lists in `scripts/release/wallpapers/`. Until the owner has uploaded
them, a CI build has no library, and a release build fails.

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
- It shows a progress ring meanwhile, and the Scene keeps what it had until
  it lands.
- Files go to `%LOCALAPPDATA%\KaleoDock\wallpapers\<file>`. Uninstall
  removes the folder.
- A file whose size or SHA-256 doesn't match is deleted and not shown.

## Privacy

Downloads are plain HTTPS GETs with no cookies, no device ID, no license
key and no query string. GitHub learns an IP address and which file was
fetched, as with any web request. The owner adds the line to the site's
privacy page.

## The file format

JPEG, for the installer's eight and the downloads: Windows draws the
wallpaper itself, and it reads JPEG on every Windows 10 and 11 PC but AVIF
only with the AV1 extension.
