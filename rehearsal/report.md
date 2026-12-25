# Rehearsal of launch day: the app

As of 25 December 2026, on the third wave (`be772329`). Throwaway keys and made-up
pictures. Nothing was published.

## Where it stands

| Part | State |
|---|---|
| From the tag to the first check: keys, address, client IDs, tag, wallpapers | Gone through on 25 December, on Linux, with the scripts `release.yml` runs |
| The build, its five files, what the program holds | Not yet. It needs a Windows run |
| Install 1.0.0, take 1.0.1, go back from one that doesn't start | Not yet. It needs that build |
| A PC without WebView2, with the release's installer | Not yet with this build. Proven on Windows with a test build (run 51777594914) |

To start the rest: push a commit to `lane-5/launch-rehearsal` whose message begins with
`[rehearse]`. It takes two Windows builds and two test jobs. The Lead says when.

## What was tried, and what it said

| Tried | What happened |
|---|---|
| Nothing set at all | It stops and names all seven names, and that the site doesn't give its key yet (it answers 503) |
| Tag v1.0.2 on version 1.0.0 | It stops: "the tag has to be v1.0.0" |
| Wrong password for the update key | It stops: the key is damaged, or its password is another one |
| No wallpaper release | It stops, says which release is missing 149 files, and lists them |
| A pack with another size | It stops and names the file |
| Everything set | "1.0.0 has all it needs", and that it will be unsigned without a certificate |
| Microsoft's and SSL.com's downloads | CodeSignTool is still there with the SHA-256 the build expects |

## Faults found

| Fault | State |
|---|---|
| The update's file name had a space, so the update address gave 404 | Fixed |
| Nothing stopped a release without license key, update key, address or client IDs | Fixed |
| The license key as the site's guide makes it couldn't be read | Fixed |
| The test key of the test builds would have been used without a word | Fixed |
| A wrong tag, key pair or password showed only after the whole build | Fixed, now in the first minutes |
| Missing wallpapers were named one at a time | Fixed, all at once |
| A site that doesn't answer stopped nothing | Fixed (KD-212) |
| WebView2 was fetched unprotected, with no Retry | Fixed |
| The app without WebView2 said nothing useful | Fixed, proven on Windows |
| The site's list made the key pair after the installer | Fixed |
| `release.yml` isn't on `main` | Open. The pull request into `main` that the Lead makes for 1.0.0 brings it. Until then no tag builds anything |

The two lists fit: every step of the site's list that the app's list names is there under
that title.

## Changed since the first rehearsal

The owner's wallpaper pack is uploaded: all 149 files are in the release `wallpapers-v1` with
the right sizes, and the zip and the eight pictures of the installer have the right
SHA-256.

## A slow line, without WebView2

WebView2 is 275 to 308 MB. On a test machine it took 58 to 73 seconds. Worked out, not
timed:

| Line | Time for 308 MB | What the person sees |
|---|---|---|
| 50 Mbit/s | about 1 minute | "Getting WebView2 from Microsoft. It can take a few minutes." |
| 10 Mbit/s | about 4 minutes | The same line counts the minutes |
| 2 Mbit/s | about 21 minutes | After 15 minutes it asks once: "Keep waiting?" |
| 1 Mbit/s | about 41 minutes | It asks twice, after 15 and 30 minutes |

Yes goes on. No stops, and nothing was installed. With no internet it says what is missing
and offers Retry. In all of these the Windows taskbar stays, because nothing of Kaleo's has
been touched yet.

The site's "about 30 seconds" doesn't hold for a PC without WebView2.

## Still to fill in

- Minutes of the release build, in `docs/launch-day-app.md` ("Not timed yet, count on 60").
