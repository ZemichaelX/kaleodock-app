# App wallpapers - handoff list

Revision 2 of the owner's pack, checked 23 Dec 2026: 76 wallpapers, each in 16:9 (5120x2880) and 21:9 (5120x2194), as AVIF and JPEG. 304 pictures, every one opens at its stated size.

The pictures are not here and must never be committed: this repo is public. `manifest.json` has each picture's file name, size in bytes and SHA-256, taken from the real files.

- Totals: JPEG 283 MB, AVIF 50 MB.
- The eight the installer carries (Four petals and each Scene's 01), 16:9 only: JPEG 10.7 MB, AVIF 0.9 MB.
- Windows sets JPEG on every PC; AVIF only with the AV1 extension.
- An `id` has a slash in it (`focus/sage-stones`), so use `file` for names on disk and in a release, not the id.
- Prefer `upscaled: false` for any default. `focal` is the point to keep in view when cropping.

## Small pictures

`small.json` lists the 76 pictures for the Settings list: 480x270 JPEG, 0.9 MB together, named as the app asks for them (`focus-sage-stones.jpg`). They travel as one file, `wallpapers-small.zip`.

## Where a build gets the real ones

From the release `wallpapers-v1` on ZemichaelX/kaleodock-releases, the same place the app downloads from: the eight 16:9 JPEGs and `wallpapers-small.zip`, each kept only if size and SHA-256 fit these lists. The owner uploads them; until then only made-up pictures exist. A release build fails if a made-up picture is still in it.
