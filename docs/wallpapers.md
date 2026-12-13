# Wallpapers: what ships and what downloads (proposal)

Status: a proposal for the owner. Nothing is built yet; it lands with the
Scenes step.

## What the installer carries

- Four petals (the default desktop) and each Scene's 01: eight
  wallpapers.
- AVIF only, at the pack's largest size. WebView2 and Windows 11 both
  draw AVIF; the JPEGs exist for Windows 10 builds without the AV1 codec,
  so they download only on those PCs (see below).
- The pack's `manifest.json`, trimmed to what the app needs: each
  wallpaper's id, Scene, tone, size in bytes and SHA-256 of each file.
  It is part of the build, so a downloaded file is checked against a hash
  the installer brought, never one the server sends.

Eight AVIFs at the pack's sizes should add about 6 to 10 MB to the
installer. The exact figure goes in the Scenes PR once the pack is here.

## What downloads, and when

- The rest of a Scene's wallpapers download the first time the user opens
  that Scene's wallpaper picker, one at a time, smallest first, with the
  thumbnail strip filling in as they land.
- A picked wallpaper that is not on disk yet downloads at once, with a
  progress ring on its thumbnail. Until it lands the Scene keeps its 01.
- Files go to `%LOCALAPPDATA%\Kaleo Dock\wallpapers\<id>.<ext>`. Uninstall
  removes the folder.
- No download in the background, on a metered connection or on battery
  saver unless the user picks a wallpaper.
- A file whose SHA-256 doesn't match is deleted and not shown.

## Where they are hosted

Recommended: **Cloudflare R2 behind `assets.kaleodock.com`**, a public
bucket with a custom domain.

- No egress fees, so a popular week costs nothing extra. Storage for
  330 MB is a few cents a month.
- Paths are immutable and versioned:
  `https://assets.kaleodock.com/wallpapers/v1/<id>.avif`. A changed
  wallpaper gets a new id, so files can be cached for a year
  (`Cache-Control: public, max-age=31536000, immutable`).
- It is on kaleodock.com, so the app's network allowlist stays one domain
  plus its subdomain, which is easy to explain in the privacy page.

Alternative: **GitHub Releases on a public `kaleodock-assets` repo.** Free
and simple, but downloads redirect through `objects.githubusercontent.com`
(a second domain to allow and explain), GitHub can rate-limit busy release
assets, and a public repo puts the whole pack one click from anyone. I'd
only pick it if a Cloudflare account is not wanted.

## Privacy

Downloads are plain HTTPS GETs with no cookies, no device ID, no license
key and no query string. The server learns only an IP address and which
wallpaper file was fetched, as with any web request. This is a new kind
of online access next to the license check and widgets, so the privacy
page and docs/decisions.md need a line for it once approved: "Wallpapers
beyond the defaults download from kaleodock.com the first time you pick
them."

## For the owner to decide

1. R2 on `assets.kaleodock.com`, or GitHub Releases.
2. The privacy line above.
3. Whether Windows 10 PCs without the AV1 codec get the JPEGs, or are
   asked to install the free AV1 extension from the Store.
