# Launch day: the app, the owner's list

There are two lists, and together they are one path. The site's list
(docs/launch-day.md in kaleodock-site) leads. It sends you here for the installer, and
the last step here sends you back. Nothing on this page is asked on the other one.

Steps have names, not numbers, on both lists. If you get stuck, stop there and send the
Lead chat the step's name and what you see. A picture of the screen is best.

| When | What to do |
|---|---|
| As early as you can, when you ask for **Paddle account and website approval** | **Order the certificate**, below. It takes one to two weeks, and you can launch without it |
| Any day before launch day, in any order with the site's steps | **Make the update key**, **Give the build its keys**, **Make the two client IDs** |
| When the site's **Redeploy, then check the public key** and **Upload the wallpaper pack** are both done | **Add the license key** and everything after it, to the end of **Check the download and the update** |
| Then | Back to the site's list, at **Set LAUNCH_AT** |

**What you need**

- A Windows PC.
- Node 20.6 or later, the same one the site's list uses. If you don't have it: nodejs.org,
  the button that says LTS, then Next until it's done. To check, press the Windows key,
  type `cmd`, press Enter, and in the black window type `node --version`. It should
  answer `v20.6.0` or a higher number.
- **Your password manager**, the one from the site's list. Every secret on this page goes
  in there, under its own name, and nowhere else. Never put one in a chat, a mail or
  a file in the repo.
- Your GitHub sign-in. Two addresses come back often:
  - the app's code: https://github.com/ZemichaelX/kaleodock-app
  - the downloads: https://github.com/ZemichaelX/kaleodock-releases

## Weeks before

### Order the certificate

The certificate puts your name on the installer. It costs about $310 to $370 for the
first year: an SSL.com individual (IV) certificate, about $129, and their eSigner cloud
signing, $15 to $20 a month.

1. Write to SSL.com's support first and ask whether they accept an Ethiopian
   passport for an individual code signing certificate. Wait for a yes before you pay.
2. Follow "What the owner does" in docs/code-signing.md: buy it, and pass the
   identity check (your passport and a short video call).
3. Put its four values in your password manager as you get them: `ES_USERNAME`,
   `ES_PASSWORD`, `ES_CREDENTIAL_ID` and `ES_TOTP_SECRET`.

**You should see** a mail from SSL.com that the certificate is issued, and you can sign in
to eSigner.

**If it isn't there on launch day**, launch without it. The next version is signed once
the four values are in, and nobody has to install anything again. Until then a buyer
sees this:

- The browser may say the file isn't commonly downloaded. They choose Keep.
- Windows says "Windows protected your PC", with "Unknown publisher". They click "More
  info", then "Run anyway".
- On some new Windows 11 PCs, Smart App Control blocks it. The only way past that is
  to turn it off in Windows Security, which we don't ask anyone to do.

With the certificate your name is there instead of "Unknown publisher". The blue window
can still show for the first weeks, until enough people have installed it.

## Any day before launch day

### Make the update key

This key proves to every installed copy that an update comes from you. You make it
once, on your own PC.

1. In your password manager, make a new entry called "Kaleo update key" and let it
   make a long password. Save it.
2. Press the Windows key, type `cmd` and press Enter. A black window opens.
3. Copy these three lines one at a time, paste each with a right-click, and press Enter:

   ```bat
   mkdir "%USERPROFILE%\kaleo-keys"
   ```

   ```bat
   cd /d "%USERPROFILE%\kaleo-keys"
   ```

   ```bat
   npx --yes @tauri-apps/cli@2 signer generate -w kaleo-update.key
   ```

4. It asks for a password, twice. Paste the one from your password manager with a
   right-click and press Enter. The window shows nothing while you paste. That's normal.

**You should see** "Your keypair was generated successfully". There are now two files in the
folder `kaleo-keys` in your user folder: `kaleo-update.key`, which is secret, and
`kaleo-update.key.pub`, which isn't.

**If not:**

- "npx is not recognized": Node isn't there. Install it (above), close the black window
  and open a new one.
- It says the file exists already: you have made the key before. Don't make another
  one, use that one.

Now keep it:

5. In the black window type `notepad kaleo-update.key` and press Enter. Press Ctrl+A, then
   Ctrl+C, and paste it into the same entry of your password manager, as a note. Do the
   same with `notepad kaleo-update.key.pub`.
6. Copy the file `kaleo-update.key` to a USB stick and put that in a drawer. Without its
   password nobody can use it.
7. Close your password manager, open it again, and look: the password and both texts
   have to be there.

**If the key or its password is lost, the copies people have installed can never update
again.** They would have to download the app by hand. This is the one thing on this
page that nobody can make again for you.

### Give the build its keys

The build runs on GitHub, in a closed place called `release` that only you can open.

1. Open https://github.com/ZemichaelX/kaleodock-app/settings/environments and click New
   environment. Name it `release`, in small letters, and click Configure environment.
2. Tick Required reviewers, type your own GitHub name and pick it. Leave "Prevent
   self-review" off. Click Save protection rules.
3. Under Deployment branches and tags, choose Selected branches and tags. Click Add
   deployment branch or tag rule twice, once for each:
   - Ref type Branch, name `main`
   - Ref type Tag, name `v*`
4. Under Environment secrets, click Add environment secret for each of these:

   | Name | Value, from your password manager |
   |---|---|
   | `TAURI_SIGNING_PRIVATE_KEY` | The text of `kaleo-update.key` |
   | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |

5. If you have the certificate, add its four too: `ES_USERNAME`, `ES_PASSWORD`,
   `ES_CREDENTIAL_ID`, `ES_TOTP_SECRET`. All four or none.
6. Under Environment variables, click Add environment variable for each of these. They
   aren't secret:

   | Name | Value |
   |---|---|
   | `KALEO_UPDATE_PUBLIC_KEY` | The text of `kaleo-update.key.pub` |
   | `KALEO_UPDATE_URL` | `https://github.com/ZemichaelX/kaleodock-releases/releases/latest/download/latest.json` |

**You should see**, on the page of `release`, two secrets (six with the certificate) and two
variables. A third variable comes later, in **Add the license key**.

**If not:**

- You see a name but not its value: that's right for a secret, GitHub never shows one
  again. The build tries the update key first and says so if the key or its password is
  wrong.
- You put one in the wrong place, for example under the repository's own secrets:
  delete it there and add it here.

When both secrets are in, delete the folder `kaleo-keys` and empty the Recycle Bin. Your
password manager and the USB stick have the key.

### Make the two client IDs

Some widgets let people sign in to GitHub or Netlify. Each needs an ID that says it's
Kaleo Dock asking. They aren't secret. You don't need a client secret for either, so
don't make one.

**GitHub**, for the widgets GitHub PRs and GitHub CI:

1. Open https://github.com/settings/apps/new.
2. GitHub App name: `Kaleo Dock`. Homepage URL: `https://kaleodock.com`.
3. Tick Enable Device Flow.
4. Under Webhook, untick Active.
5. Under Permissions, open Repository permissions and set these five to Read-only: Actions,
   Checks, Commit statuses, Metadata, Pull requests.
6. Under "Where can this GitHub App be installed?" choose Any account. Click Create
   GitHub App.
7. On the page that opens, copy the **Client ID**. The App ID above it is another number.

**Netlify**, for the widget Netlify deploys:

1. On https://app.netlify.com, click your picture, then User settings, Applications, OAuth,
   New OAuth app.
2. Name: `Kaleo Dock`. If it asks for a redirect address, give `https://kaleodock.com`. The
   app doesn't use it. Save, and copy the **Client ID**.

**Put both in the repository**, not in `release`, so that test builds have them too:

1. Open https://github.com/ZemichaelX/kaleodock-app/settings/variables/actions and stay on
   the tab Variables.
2. Under Repository variables, click New repository variable: `KALEO_GITHUB_CLIENT_ID`, with
   the ID from GitHub. Then again: `KALEO_NETLIFY_CLIENT_ID`, with the one from Netlify.

**You should see** both names in the list under Repository variables.

**If not:**

- GitHub says the name Kaleo Dock is taken: use `Kaleo Dock for Windows`. People see this
  name when they sign in.
- There is a `KALEO_LICENSE_PUBLIC_KEY` in the same list: leave it as it is. It's the test
  key for test builds.

## The installer

Do all of this in one go, a day or more before launch day. First the site's **Redeploy, then
check the public key** and **Upload the wallpaper pack** have to be done.

### Add the license key

The app only accepts license keys from a site it knows. You tell it here which one.

1. Open https://kaleodock.com/api/license/public-key. It should show `"env":"live"` and
   a `"publicKey"`.
2. Copy the text of `publicKey`, without its quotes.
3. Open https://github.com/ZemichaelX/kaleodock-app/settings/environments, click `release`, and add
   an environment variable: `KALEO_LICENSE_PUBLIC_KEY`, with that text.

**You should see** three variables on the page of `release`.

**If not:** when the address shows an error, or something other than `live`, go back to the
site's **Redeploy, then check the public key**. Don't go on without it: the build asks the
same address and stops when it doesn't answer, because people could otherwise buy a
key that the app refuses.

### Build the installer

1. Write to the Lead chat: "Make version 1.0.0 ready for the release." It answers with
   a link to a pull request into `main`, with everything in it that 1.0.0 needs.
2. Open that link. All checks should be green. Click Merge pull request, then Confirm
   merge.
3. Write to the Lead chat: "It's merged. Put the tag v1.0.0 on main."
4. Open https://github.com/ZemichaelX/kaleodock-app/actions/workflows/release.yml. The newest run says
   it's waiting. Click it, then Review deployments, tick `release`, and click Approve and
   deploy.
5. Wait. The two builds of the rehearsal took 11 and 16 minutes, so count on 20. The page
   can be closed meanwhile.

**You should see** a green tick at the run, and on its page "Kaleo Dock 1.0.0: all set".

**If not:**

- It's red after a few minutes: something is missing or doesn't fit, and nothing was built.
  The run's page names all of it at once, each with where it belongs. Put it right, then
  click Re-run jobs, Re-run all jobs, and approve it again.
- It names wallpapers: go back to the site's **Upload the wallpaper pack**, add the ones it
  names, and re-run it.
- There is no run at all: click Run workflow on that same page, choose the branch `main`,
  and click the green Run workflow. That builds the same installer.
- It's red after a long time: send the Lead chat the link to the run.

### Take the files

1. On the page of the finished run, scroll down to Artifacts and click
   `kaleo-dock-release`. It downloads as a zip.
2. In your Downloads folder, right-click the zip, choose Extract All, then Extract.

**You should see** these five files. Don't rename any of them:

| File | What it's for |
|---|---|
| `KaleoDock-Setup.exe` | The Download button of the site |
| `KaleoDock_1.0.0_x64-setup.exe` | Updates. It's the same program |
| `KaleoDock_1.0.0_x64-setup.exe.sig` | Proves the update is yours |
| `latest.json` | Tells installed copies which version is the newest |
| `SHA256SUMS.txt` | Lets anyone check their download |

**If not:** when `latest.json` or the `.sig` file is missing, stop and tell the Lead chat. With
such a version, nobody who installs it would ever get an update. (Windows may hide the
endings `.exe` and `.json`. In the folder's menu View, Show, tick File name extensions.)

### Try it on your own PC

1. Double-click `KaleoDock-Setup.exe`. Without the certificate, Windows says "Windows
   protected your PC": click More info, then Run anyway.
2. Right-click the dock's empty glass, choose Settings, and look at About.
3. Right-click the dock's empty glass again and choose Quit Kaleo Dock. Then start Kaleo Dock again from the Start menu, and leave
   it installed. The test purchase needs it.

**You should see** the dock come up and the Windows taskbar go. About says 1.0.0. After Quit
Kaleo Dock the Windows taskbar is back.

**If not:**

- A window says "Enter your license key" instead of the dock: this PC has used up its 7 free
  days with the test builds. That's right, and the Windows taskbar is there. Go on. The
  key from your test purchase opens it.
- Anything else: don't upload. Tell the Lead chat what you see.

### Upload the five files

1. Open https://github.com/ZemichaelX/kaleodock-releases/releases/new.
2. Click Choose a tag, type `v1.0.0`, and click Create new tag. Title: `Kaleo Dock 1.0.0`.
3. Drag **all five files** from the folder into the box that says "Attach binaries". Wait
   until every one has finished.
4. Leave "Set as a pre-release" off, tick "Set as the latest release", and click Publish release.

**You should see** the release with a green Latest label and your five files under Assets.
GitHub adds two of its own, both called "Source code".

**If not:**

- A file is missing: click the pencil at the release, drop it in, and click Update release.
- The Latest label is at `wallpapers-v1`: click the pencil at Kaleo Dock 1.0.0, tick "Set as
  the latest release", and click Update release.

### Send the installer to Microsoft

Do this for every version, because the file is a new one each time. On this page software
makers have Microsoft check their file, and correct it when Windows takes it for something
harmful. The page asks for no money and names no time for the answer, so don't wait for it:
go on with the list.

1. Open https://www.microsoft.com/en-us/wdsi/filesubmission and sign in with your Microsoft
   account. Without it you can't look up the answer later.
2. Under "Submit file as a", choose **Software developer**, then Continue.
3. Fill in the form:
   - The file: `KaleoDock-Setup.exe`, the one you uploaded.
   - The Microsoft product: Microsoft Defender Smartscreen.
   - The company: your own name.
   - Priority, if it asks: not High. That one is for attacks going on right now.
   - Additional information, with the right version number in it:

     ```
     I am the developer of Kaleo Dock, a dock that replaces the Windows taskbar and puts it
     back when it quits. This is the installer of version 1.0.0. It is not signed yet, so
     Windows shows it as an unrecognized app. No program has reported malware in it that I
     know of. Please check it, and correct any detection. Website: https://kaleodock.com
     ```

4. Where it asks what you believe the file is, answer what is true. If nothing fits, take
   "Incorrectly detected as malware/malicious": the text above says what really happened.
5. Send it.

**You should see** the submission in your list on that page when you are signed in. Look again
after a few days.

**If not:**

- The form asks for the name of a detection and Windows never gave you one: write `none`.
- The answer says the file is harmful: tell the Lead chat, with the name it gives. If you
  think the answer is wrong, Microsoft's developer contact form comes with it.
- The blue window "Windows protected your PC" still shows: that's expected. Microsoft doesn't
  promise that this step takes it away. It stays until Windows has seen the file on enough
  PCs.

### Check the download and the update

1. Open a private window (Ctrl+Shift+N) and paste
   https://github.com/ZemichaelX/kaleodock-releases/releases/latest/download/KaleoDock-Setup.exe
2. In the same window, paste
   https://github.com/ZemichaelX/kaleodock-releases/releases/latest/download/latest.json
3. If the dock is there on your PC: Settings, About, Check now. Then Settings, Wallpapers, and
   pick one you haven't used.

**You should see** the installer download; a short text with `"version": "1.0.0"`; "This is the
latest version." in About; and the wallpaper on your desktop after a moment.

**If not:** when an address says 404, a file has another name or the release isn't the latest
one. Look at **Upload the five files** again.

**The app is ready. Now go back to the site's list, at Set LAUNCH_AT.** From there it takes you
through **Merge the launch PR**, the check **When the deploy is Ready** and **The test purchase**. The
key from that purchase goes into Settings, License, on the PC where you installed 1.0.0.

## The day after: a bug needs a 1.0.1 within the hour

**If the bug came with an update, stop it from spreading first.** It takes two minutes. On
https://github.com/ZemichaelX/kaleodock-releases/releases, click the pencil at the version before, tick
"Set as the latest release", and click Update release. From then on the site's button and
"Check now" give that version again. A copy that has already downloaded the bad one still
offers it until the next one is out. With 1.0.0 there is no version before, so go straight
on.

Then:

| What | Who | Minutes |
|---|---|---|
| Write to the Lead chat: what happens, on which Windows, "1.0.1 from the tag v1.0.0, this fix only" | You | 2 |
| The fix with a test, on a branch from `v1.0.0`, so nothing unfinished comes with it. Version 1.0.1 in the same pull request | Lead | 15 |
| **Build the installer**, with 1.0.1 and `v1.0.1` | You | 2 |
| The build itself | GitHub | 20. The rehearsal's two took 11 and 16 |
| **Take the files**, then install `KaleoDock-Setup.exe` over your 1.0.0. Your pins, widgets and license are still there, and the bug is gone | You | 5 |
| **Upload the five files**, into a new release `v1.0.1` | You | 4 |
| **Send the installer to Microsoft**, the new file. It can wait until 1.0.1 is out and works | You | 3 |
| On a PC that still has 1.0.0: Settings, About, Check now. It says "Version 1.0.1 is ready". Click Restart to update | You | 3 |

That's a little under an hour, if nothing gets in the way. The fix itself is the part nobody
can time beforehand. Stopping the spread is what helps people meanwhile.

What people get: a running copy looks once a day, so most have 1.0.1 ready within 24
hours, and take it when they click Restart to update. Anyone who writes to support can
click Check now, or download from the site again. If 1.0.1 doesn't start on someone's PC,
it goes back to 1.0.0 by itself, with their settings.

Never replace a file in a release that is out, and never use a version number twice.

**If the build fails** although nothing is missing, it's most likely one of these:

- GitHub itself. Look at githubstatus.com, wait, then Re-run all jobs.
- SSL.com doesn't answer. Delete the four `ES_` secrets in `release` and re-run it. That
  version is unsigned, and updates still work, as they have their own key. Put the four back
  afterwards, from your password manager.
- kaleodock.com is down, so the build can't compare the license key. Get the site back first,
  then Re-run all jobs.

## If a key gets out

- **The update key:** tell the Lead chat at once. A new key only reaches people with an
  update signed by the old one, so that update has to go out before anything else.
- **The license signing key:** the site's docs/claude/checkout-setup.md, under "Signing keys". A new
  pair, the new public half in `KALEO_LICENSE_PUBLIC_KEY`, and a new version of the app.
  Customers' keys stay as they are.
- **The certificate:** SSL.com cancels it. Then the four `ES_` secrets get new values.
