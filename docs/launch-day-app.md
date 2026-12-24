# Launch day: the app, the owner's list

This is the app's half. The site's half is docs/launch-day.md in kaleodock-site.
Follow this page from top to bottom: it says when to go to the site's list and
which step to do there, so nothing is done twice.

You need a Windows PC with Node 18 or later (nodejs.org, the LTS button), a password
manager, and a second place for copies (a USB stick in a drawer is fine). Keys are
made on your own PC. Never paste a secret into a chat, a commit or an email.

Each step ends with **It worked when**. If that isn't what you see, stop there and
write the step's letter and what you see to the Lead chat.

**The order across both lists.** Each line needs the one before it.

| | What | Where |
|---|---|---|
| 1 | The license keys (signing pair) | Step B here, step 4 of the site's list |
| 2 | Two of them into Vercel, then Redeploy | Step C here, part of the site's step 7 |
| 3 | The site's public-key address answers | Step C, its check |
| 4 | The app's own keys, client IDs, wallpapers | Steps D to F, the site's step 1 |
| 5 | The installer is built | Steps G to I |
| 6 | It is published | Step J, the site's step 2 |
| 7 | Everything else of the site, then launch | The site's steps 3, 5 to 10 |

The certificate (step A) runs beside all of this and can come later.

## This week

### A. Order the certificate first (it's the only thing with a wait)

One to two weeks, about $310 to $370 for the first year: an SSL.com individual
(IV) certificate, about $129, and their eSigner cloud signing, $15 to $20 a month.
Ask SSL.com before you pay whether they accept an Ethiopian passport.
docs/code-signing.md has the steps.

**Without it you can still launch.** The buyer then sees:

- The browser may say the file isn't commonly downloaded. They have to choose Keep.
- Windows says "Windows protected your PC", with "Unknown publisher". They have to
  click "More info", then "Run anyway".
- On some new Windows 11 PCs, Smart App Control blocks it. The only way past it is to
  turn that off in Windows Security, which we don't ask anyone to do.

With it, your name is there instead of "Unknown publisher". The blue window can
still show for the first weeks, until enough people have installed it.

If it isn't here on launch day, launch without. The next version is signed as soon
as the four secrets in step D are set. Nobody has to install anything again.

**It worked when** SSL.com says the certificate is issued and you can sign in to
eSigner.

### B. Make the keys on your PC

**1. The update key.** It proves to every installed copy that an update is yours.
Open PowerShell in a folder of its own and run:

```bash
npx @tauri-apps/cli@2 signer generate -w kaleo-update.key
```

If PowerShell says that running scripts is disabled, type `npx.cmd` instead of `npx`.
If it asks whether to install the package, answer y.

It asks for a password twice. Take a long one from your password manager. You get
`kaleo-update.key` (secret) and `kaleo-update.key.pub` (public).

Keep the secret file and its password in your password manager, and both again in
the second place. **If either is lost, the copies people have installed can never
update again.** They would have to download the app by hand.

**2. The license keys.** Do step 4 of the site's list now (LICENSE_KEY_SECRET and
the signing pair). Keep all of its lines like the update key. You need the line
that starts with PUBLIC in step D.

**It worked when** the folder has both files, and your password manager has the
secret file's text, its password and the license lines. Close the password manager,
open it again and look: this is the one thing nobody can make again for you.

### C. Put the license signing key on the site

From step 7 of the site's list, set LICENSE_KEY_SECRET and LICENSE_SIGNING_KEY in
Vercel now, for Production, then choose Redeploy on the newest production
deployment. Nothing changes on the site. The rest of step 7 can wait.

**It worked when** https://kaleodock.com/api/license/public-key says `"env":"live"` and
a `publicKey`. Before this step it says `unavailable`.

Don't go on without it. The app's build asks this address, and stops if it doesn't
answer or gives another key than yours: otherwise people could buy a key that the
app refuses.

### D. Give the app's build its keys

On github.com, open ZemichaelX/kaleodock-app > Settings > Environments > New
environment. Name it `release`, in small letters.

It gets **five values**: two secrets and three variables. The certificate's four
secrets come on top when you have it. To copy "everything in" a file, open it with
Notepad, press Ctrl+A, then Ctrl+C.

1. Tick Required reviewers and add yourself. Leave "Prevent self-review" off.
2. Under Deployment branches and tags choose "Selected branches and tags" and add
   two rules: a branch rule `main` and a tag rule `v*`.
3. Add these **environment secrets**:

   | Name | What goes in |
   |---|---|
   | `TAURI_SIGNING_PRIVATE_KEY` | Everything in `kaleo-update.key` |
   | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |
   | `ES_USERNAME`, `ES_PASSWORD`, `ES_CREDENTIAL_ID`, `ES_TOTP_SECRET` | From SSL.com, all four or none. Without the certificate leave them out. |

4. Add these **environment variables** (they aren't secret):

   | Name | What goes in |
   |---|---|
   | `KALEO_UPDATE_PUBLIC_KEY` | Everything in `kaleo-update.key.pub` |
   | `KALEO_UPDATE_URL` | `https://github.com/ZemichaelX/kaleodock-releases/releases/latest/download/latest.json` |
   | `KALEO_LICENSE_PUBLIC_KEY` | The PUBLIC line from step B, or the `publicKey` from step C. Both work. |

Put these three in the environment, not under the repository's own variables. The
repository already has a `KALEO_LICENSE_PUBLIC_KEY`: that is the test key for test
builds. Leave it as it is.

**It worked when** the page of `release` lists two secrets and three variables, or six
and three with the certificate. GitHub never shows a secret again, so it can't tell
you whether the text is right. The build does: it signs a small file with the update
key first, and says so if the key or its password is wrong.

### E. The two client IDs

Some widgets sign people in to their own accounts, and need a public ID each. A
build without one leaves its widgets out, and the release stops and names it. Both
go under Settings > Secrets and variables > Actions > Variables, as **repository
variables**, so test builds have them too. No client secret is needed. Don't make one.

1. **`KALEO_GITHUB_CLIENT_ID`**, for GitHub PRs and GitHub CI. On github.com: your picture
   > Settings > Developer settings > GitHub Apps > New GitHub App.
   - Name: Kaleo Dock. Homepage: https://kaleodock.com.
   - Tick Enable Device Flow. Untick Active under Webhook.
   - Repository permissions, all Read-only: Actions, Checks, Commit statuses,
     Metadata, Pull requests.
   - Where can it be installed: Any account.
   - Copy the Client ID (not the App ID).
2. **`KALEO_NETLIFY_CLIENT_ID`**, for Netlify deploys. On app.netlify.com: your
   picture > User settings > Applications > OAuth > New OAuth app. Name: Kaleo Dock.
   If it asks for a redirect address, give https://kaleodock.com; the app doesn't use
   it. Copy the Client ID.

**It worked when** the repository's Variables tab lists both names.

### F. Upload the wallpaper pack

This is step 1 of the site's list. Do it now: the app's build looks for every one of
its files, and names what is missing. The installer carries 8 wallpapers, the small
pictures of all 73 come from `wallpapers-small.zip`, and the rest download from this
release when someone picks one.

**It worked when** the release `wallpapers-v1` is there, isn't marked Latest, and has
`wallpapers-small.zip` among its files. The build checks each one.

## The build

### G. Tag it

The app's version and the tag have to be the same: version `1.0.0`, tag `v1.0.0`. Today
the app says 0.1.0. The build stops if they differ.

1. Ask the Lead chat for version 1.0.0: the pull request that sets the version, and
   the merge into `main` ready for you. Merge it yourself.
2. Ask the Lead chat to put the tag `v1.0.0` on `main`.
3. On ZemichaelX/kaleodock-app > Actions > Release, the run waits for you. Choose
   Review deployments, tick `release`, Approve and deploy.

It can take most of an hour; it hasn't been timed yet. If something is missing or
doesn't fit, it stops in its first minutes, before anything is built, and the run's
page names all of it at once. Put it right, then choose Re-run all jobs.

**It worked when** the run has a green tick and its page says "Kaleo Dock 1.0.0: all set".

### H. Take the files

At the bottom of the finished run's page, under Artifacts, download
`kaleo-dock-release` and unzip it:

| File | For |
|---|---|
| `KaleoDock-Setup.exe` | The site's Download button |
| `KaleoDock_1.0.0_x64-setup.exe` | Updates. The same program. |
| `KaleoDock_1.0.0_x64-setup.exe.sig` | Its signature, which `latest.json` has too |
| `latest.json` | Tells installed copies which version is newest |
| `SHA256SUMS.txt` | Lets anyone check their download |

Don't rename anything. The site's button only finds the name `KaleoDock-Setup.exe`, and
`latest.json` holds the exact name and the signature of the second file.

**It worked when** all five are in the folder. If `latest.json` or the `.sig` file isn't
there, the update key wasn't used: stop, or nobody who installs this version ever
gets an update.

### I. Try it before anyone else

Double-click `KaleoDock-Setup.exe` on your PC.

**It worked when** the dock comes up and the Windows taskbar goes, Settings > About
says 1.0.0, and Quit in the dock's menu brings the Windows taskbar back.

### J. Upload it

This is step 2 of the site's list, with two things to add:

1. ZemichaelX/kaleodock-releases > Releases > Draft a new release. Tag `v1.0.0`,
   title "Kaleo Dock 1.0.0".
2. Drop in **all five files** and wait until every one has finished.
3. Tick "Set as the latest release" and Publish.

All together, because `latest.json` must never be there without the installer it
names. The site's list only names the installer. If the other files are left out, the
download works and updates never do.

**It worked when** the release says Latest and lists five files, besides the two "Source
code" lines GitHub adds by itself.

### K. Check it

**It worked when**, in a private window:

- https://github.com/ZemichaelX/kaleodock-releases/releases/latest/download/KaleoDock-Setup.exe
  downloads.
- https://github.com/ZemichaelX/kaleodock-releases/releases/latest/download/latest.json
  says `"version": "1.0.0"`.

and in the app Settings > About > Check now says "This is the latest version.", and a wallpaper you haven't used downloads when you
pick it.

Now go on with the site's list: step 3, 5, 6, what is left of 7, then launch day, 8 to
10. When Buy works, put your own key from the email into Settings > License on your
PC. It has to say it's licensed before you refund the purchase.

## The day after: a bug needs a 1.0.1 within the hour

**First, stop it from spreading** if the bug came with an update (two minutes).
In ZemichaelX/kaleodock-releases open the version before, choose Edit, tick "Set as
the latest release", Update release. From then on the site's button and "Check now"
give that version again. A copy that has already downloaded the bad one still offers
it until the next one is out. With 1.0.0 there is no version before: go straight on.

Then:

| | What | Who | Minutes |
|---|---|---|---|
| 1 | Write to the Lead chat: what happens, on which Windows, "1.0.1 from the tag v1.0.0, this fix only" | You | 2 |
| 2 | The fix with a test, on a branch from `v1.0.0`, so nothing unfinished comes with it. Version 1.0.1 in the same pull request | Lead | 15 |
| 3 | Merge into `main`, tag `v1.0.1`, approve the run (step G) | You | 2 |
| 4 | The build | GitHub | Not timed yet, up to 60 |
| 5 | Install `KaleoDock-Setup.exe` over your 1.0.0: your pins, widgets and license are still there, and the bug is gone | You | 5 |
| 6 | All five files into a release `v1.0.1`, latest, publish (step J) | You | 4 |
| 7 | On a PC that still has 1.0.0: Settings > About > Check now, "Version 1.0.1 is ready", Restart to update | You | 3 |

About half an hour of work, plus the build. If the build turns out to take most of an
hour, 1.0.1 won't be out within the hour: stopping the spread (above) is what helps
people in the meantime.

What people get: a running copy looks once a day, so most have 1.0.1 ready within 24
hours, and take it when they choose Restart to update. Anyone who writes to support
can press Check now, or download from the site again. If 1.0.1 doesn't start on
someone's PC, it goes back to 1.0.0 by itself, with their settings.

Never replace a file in a release that is out, and never reuse a version number.

**If the build is what fails:** the run's page says why in its first lines. The two
that can happen on a bad day are GitHub itself (githubstatus.com, then Re-run all
jobs) and SSL.com not answering. For the second you can remove the four `ES_` secrets
and build unsigned: updates still work, as they have their own key. If kaleodock.com
itself is down, the build stops too, because it can't compare the license key: get the
site back first, then Re-run all jobs.

## If a key gets out

- **The update key:** tell the Lead chat at once. A new key only reaches people with an
  update signed by the old one, so that update has to go out before anything else.
- **The license signing key:** the site's docs/claude/checkout-setup.md, step 2. A new pair,
  the new public half in `KALEO_LICENSE_PUBLIC_KEY`, and a new version of the app.
  Customers' keys stay as they are.
- **The certificate:** SSL.com cancels it. Then the four `ES_` secrets get new values.
