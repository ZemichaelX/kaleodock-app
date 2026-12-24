Round 1Z | site #43 at d21e742c; app `next` at 10389aec plus 17 open PRs of group 9, merged by me | 13 new bugs here: S2 6, S3 7. 1 held back. One more went to the orchestrator only.

Short version:
- **Two things stop key delivery after launch without any warning:** the Paddle key expires (KD-195), and Neon's free plan runs out (KD-196).
- **In the order the launch list is written, the installer is built before its license key exists** (KD-197).
- **The rehearsed first hour works:** ten orders, ten keys, one mail each, also with Neon asleep and Loops down.
- **The owner's view is weak:** nothing tells him when something fails, and the support tool can say "Done" or list nothing when a buyer is stuck (KD-198, KD-199).
- **KD-181, 182, 185, 186 and 187 pass.** KD-192 still fails. The Site Builder has no follow-up PR yet.

## Bugs

**KD-195 | S2, S1 on the day it happens | site, docs | The live Paddle key expires, and then no buyer gets a key**
- **Steps:** Make the API key as `docs/launch-day.md` step 3 and `docs/claude/checkout-setup.md` step 4 say. Neither mentions an end date.
- **Expected (source: docs/launch-day.md, "a half-set launch can't go live"):** A key that lasts, or a date to renew it by.
- **Actual:** [Paddle's keys expire after 90 days unless another date is chosen](https://developer.paddle.com/api-reference/about/api-keys). The date can't be changed later. With a refused key, 3 of 3 orders on the stand-ins got no license, no key on /thanks and no mail (webhook 500, page 503).
- **Warning:** Only as a [webhook event 7 days before](https://developer.paddle.com/webhooks/api-keys/api-key-expiring/), and our destination doesn't ask for that event.
- **Cause, known:** The step leaves out the expiry field. The key is also shown in full only once.

**KD-196 | S2 | site, docs | Neon's free plan can run out before the month ends**
- **Steps:** Set up the database as `checkout-setup.md` step 1 says: "Plan: Free".
- **Expected:** The shop has a database all month.
- **Actual (Neon's limits read, the rest worked out, not tried):**
  - [Free gives 100 compute hours a month](https://neon.com/docs/introduction/plans), which is 400 hours awake at the smallest size. A month has 730. It falls asleep only after 5 quiet minutes.
  - Every licensed PC checks in once a day. If they are spread over the day, about 230 PCs keep it awake enough to use everything up.
  - Then [it is suspended until the next month or an upgrade](https://neon.com/faqs/free-plan-limits-and-quotas): no keys, no activations.
- **Cause, known:** No step says when to move to a paid plan. Previews use the same hours.

**KD-197 | S2 | docs | The launch list builds the installer before its license key exists**
- **Steps:** Do the steps of `docs/launch-day.md` in the order given.
- **Expected (source: its own title, "The owner's list, in order"):** The order works.
- **Actual (read against `release.yml`):**
  1. Step 2 publishes the installer. Step 4 makes the signing pair whose public half must be inside it, and step 7 puts the other half on the site.
  2. In that order the installer holds the test key or none, so no buyer can activate.
  3. On `next` nothing stops this. [PR 254](https://github.com/ZemichaelX/kaleodock-app/pull/254) stops a missing key and compares it with the site, but goes on when the site doesn't answer. Today that address answers 503.
- **Right order:** pair, Vercel values, redeploy, check that `/api/license/public-key` answers, build the installer with PR 254 landed, publish.
- **Also missing:** Vercel uses new values only after a redeploy, and the list has no redeploy before step 9.

**KD-198 | S2 | site, support | `resend` mails a key that doesn't work and says "Done"**
- **Steps:** Put another LICENSE_KEY_SECRET in the support file (the preview's, or a new one, since Vercel can't show the real one: KD-189). Run `resend`.
- **Expected (source: docs/support.md, "Sends the key email again"):** The buyer's own key, or a stop.
- **Actual (3 of 3):** "Done. The key email is on its way". I tried one of those keys: the site refuses it (404), while the key from the first mail works.
- **Cause, known:** The tool works the key out anew and doesn't compare it with the stored one. The site does that check on /thanks.

**KD-199 | S2 | site, support | `unsent` lists nothing while no buyer gets a key**
- **Steps:** Save a wrong PADDLE_WEBHOOK_SECRET in Vercel. Let people buy. Run `unsent`, then `find <txn_...>`.
- **Expected (source: docs/support.md, "Lists every purchase … whose key email Loops hasn't confirmed"):** The purchases are listed.
- **Actual (3 of 3):** Paddle gets 401. `unsent` doesn't list them, and `find` says "No license". Support answer 1 then sends the owner looking for a wrong transaction ID.
- **Cause, known:** The tool only knows orders that reached the database, not what Paddle sold. The build checks that the secret exists, not that it's right, and the test purchase that would show it is optional in step 10.
- **Way around:** Paddle's notification log shows the 401s.

**KD-212 | S2 | app, docs | `docs/launch-day-app.md` doesn't exist**
- **Steps:** Follow the pointers to it from PR 254 (its stop messages, its check script and `docs/updates.md`).
- **Expected:** The owner's list for the app.
- **Actual:** It is on no branch and in no PR of either repo. The parts are spread over `updates.md` and `code-signing.md`:
  - the `release` environment and its five values
  - the update signing key and its password
  - the version, still 0.1.0, which must equal the tag
  - `latest.json` and the installer with the version in its name
- **Why it matters:** `launch-day.md` never mentions the update files. If they are left out, buyers never get an update. PR 254 has to land before the release too: without it updates don't arrive, by its own text.

**KD-203 | S3, S2 if confirmed | site, docs | The license mail can't be pasted into Loops as the guide says**
- **Steps:** `checkout-setup.md`, step 3: "Paste the HTML from `emails/license-key.html`".
- **Actual (read, not tried in Loops):** Loops describes its own-code mails as [a ZIP with an `index.mjml` and an `img` folder](https://loops.so/docs/creating-emails/uploading-custom-email). The repo has no MJML. The widget request mail has the same step.
- **Also:** A mail that isn't published is refused with 400, and the free plan adds a "Powered by Loops" footer.

**KD-204 | S3 | site, support | After a Paddle fault, `unsent` recommends a command that can't work**
- **Steps:** Take an order while Paddle's API refuses. Run `unsent`, then the `resend <txn_...>` it names.
- **Expected (source: its own advice, "send each one with: resend <txn_...>"):** The mail goes out.
- **Actual (3 of 3, Paddle fine again):** "Send the key email again to null." Then "Stopped: no email on this license".
- **Cause, known:** The mail address was never read from Paddle, and `resend` doesn't ask for it.
- **Way around:** Send the notice again from Paddle's log.

**KD-205 | S3 | app, #282 | After "Go back" the wallpaper question doesn't come again**
- **Steps:** With Windows Spotlight on, press Alt+1 for the first time, press **Go back** in the toast with four buttons, then start another Scene.
- **Expected (source: your answer 1 of this round):** The wallpaper question comes again.
- **Actual (read in the code; the app's own test `the_question_comes_once` holds it that way):** It never comes as a toast again. It only stays on the Wallpapers page.
- **Cause, known:** Showing the question marks it as asked, whatever button is pressed. The PR is older than your answer.

**KD-206 | S3 | CI | The "readable" step is red on four PRs, and the log cuts off the reason**
- **Steps:** Open Checks on [#273](https://github.com/ZemichaelX/kaleodock-app/pull/273) (15f48ddb), [#274](https://github.com/ZemichaelX/kaleodock-app/pull/274) (8eea8fbc), [#279](https://github.com/ZemichaelX/kaleodock-app/pull/279) (85e056e1) or [#283](https://github.com/ZemichaelX/kaleodock-app/pull/283) (6fd92fa7).
- **Expected (source: PR 270, "names one that fails"):** The failed test's name.
- **Actual (4 of 4):** Only coloured dots, cut at the same byte, 65,536. The name would come after them.
- **Cause, known for the cut:** The text is thrown as one error and the program ends before the rest is written. Which test fails is unknown. All 3,431 tests of that step passed here, 3 of 3 runs of group 9 merged.

**KD-207 | S3 | docs | The launch-day test purchase won't show that a refund turns the key off**
- **Steps:** Step 10: buy, then "refund it in Paddle afterwards … the refund should turn the key off".
- **Actual (Paddle's rule read, the conclusion is mine):** Paddle [approves a refund by itself only if it's smaller than the balance](https://developer.paddle.com/changelog/2024/automatic-refunds-sandbox/). After one first sale the balance is $6.99 minus fees. The refund waits, and the key stays on, correctly.
- **Risk:** The owner thinks the launch is broken.

**KD-208 | S3 | docs | The launch list names no Vercel plan**
- **Actual (read):** [Vercel's free Hobby plan is for personal, non-commercial use](https://vercel.com/legal/terms). It also [keeps logs for 1 hour](https://vercel.com/docs/limits), so a key that failed last night can't be looked up.
- **Unknown to me:** which plan the owner has. If it's Pro, only a line in the list is missing.

**KD-209 | S3 | docs | Five gaps where the owner gets stuck in the lists**

| Where | What's missing |
|---|---|
| Launch goes wrong | No way back. [Vercel's Instant Rollback](https://vercel.com/docs/instant-rollback) helps, but it stops later merges from going live until one is promoted by hand. The list should say so |
| Build stopped by a missing value | No "then press Redeploy" |
| Paddle: "kaleodock.com approved" | No path, no time. It's [Website approval, and it can take days](https://www.paddle.com/help/start/account-verification/what-is-domain-verification). Verifying the account is a second step the list doesn't name |
| LAUNCH_AT | A wrong year is accepted silently: 2028 keeps $6.99 for a year, and `12.01.2027 15:00Z` counts as 1 December. Only a missing time zone stops the build |
| Support tool, first use | "Cannot find package 'jiti'". `npm install` and Node 20.6 or later aren't mentioned, and the other guide says Node 18 |

**Held back, 1:** Week number at M cuts "27 de dez. to 2 de jan." in the Brazilian format. It was so before these PRs too.

## Part A: every step of the launch lists

| Step | Can the value be read again? | How he sees it worked | Problem |
|---|---|---|---|
| Neon database | Yes, in Neon | Vercel shows DATABASE_URL | KD-196 |
| LICENSE_KEY_SECRET | No. Changing it after launch can't be undone | Nothing shows it | KD-198 |
| Signing pair | No, but a new pair is possible with an app update | `/api/license/public-key` answers | KD-197 |
| Loops key and mail | Make a new key | A test mail, not in the list | KD-203 |
| Paddle webhook | Yes, under Edit destination | 200 in Paddle's log | KD-199 |
| Paddle API key | No, make a new one | A real purchase only | KD-188, KD-195 |
| Vercel values | No, saved as Sensitive | The build names missing ones, not wrong ones | KD-189, KD-197 |
| Wallpaper pack | Yes | The release build checks size and hash | none found |
| Installer | Yes | It downloads in a private window | KD-197, KD-212 |
| LAUNCH_AT | It's a date | The site shows $6.99, but not when that ends | KD-209 |
| Launch PR | Undo with Instant Rollback | Step 10's checks | KD-209 |

- **Done twice:** A second Paddle destination brings 401s for its copies, because each has its own secret. A second LICENSE_KEY_SECRET before launch is harmless.
- **KD-188 is still in both guides at d21e742c:** the key gets no permission to read refunds.
- **Names of menus and buttons:** the Paddle ones I could compare are right.

## Part B: the first hour, on stand-ins

One full run at ten times the speed, ten orders. Everything ran on this machine: no real mail, no real purchase.

| Order | Buyer | What the owner sees |
|---|---|---|
| 1, Neon asleep (0.6 s) | Key on the page and mail, after about 1 s | Nothing unusual |
| Two plain ones | Key and mail within about 0.5 s | Nothing unusual |
| Mistyped address | Key only on /thanks. The mail goes to nobody | `find` and `unsent` both say it was sent |
| Paid twice | Two licenses, two mails | `find` shows both |
| Disputed | Key works, then off after the dispute | `find` says CHARGEBACK |
| Paddle's notice twice at once | One key, one mail | One 500 in Paddle's log, then 200 |
| Notice 8 minutes late | The page says "on its way by email" after 30 s, the mail comes later | Nothing |
| During Loops' ten minutes | Key on the page at once, mail about 11 minutes after buying | `unsent` lists it until then |

- **Neon needs longer to wake:** 3 s is fine. At 7 s the first try fails and the next one works, because Paddle tries again.
- **Loops accepts but never answers:** the key is on the page, and the mail comes with Paddle's next try.
- **The mistyped address:** nobody is told, and `resend` would use the same dead address. Your answer 2 covers what the owner does when the buyer writes.
- **No alert exists.** The owner learns of any fault only by running `unsent`, reading Paddle's log or getting a mail.

## Part C: rechecks

| Number | Result | How |
|---|---|---|
| KD-181 | PASSED | [#280](https://github.com/ZemichaelX/kaleodock-app/pull/280) at ad030329. US and UK pages lived through midnight. "2026, 100% done" beside week 1 of 2027, "2027, 0% done" beside week 53 of 2026. 288 cards in 8 formats, nothing newly cut |
| KD-182 | PASSED | Same PR. Goes from 2 minutes to 364 days 23 hours, at S, M and L, without a restart |
| KD-185 | PASSED | [#279](https://github.com/ZemichaelX/kaleodock-app/pull/279) at 85e056e1. 8 of 8 answers keep the focus. Success goes to "Start Kaleo Dock" and is spoken with it. Tabbing away while it checks stays where you went, 4 of 4. Three Enters ask the server once |
| KD-186 | PASSED | Check now, the Quiet hours times and the wallpaper question all keep the focus, and answers are announced |
| KD-187 | PASSED | "Ribbon, download, 1.8 MB". The three switches have their sentence. The trial bar says "Day 1 of 7" |
| KD-192 | STILL FAILING | [#274](https://github.com/ZemichaelX/kaleodock-app/pull/274) at 8eea8fbc only changes its check. The PR still says "Hidden icons … look as before", and the code leaves that list out |
| KD-188 to 191, 193, 194 | Not there yet | No follow-up PR. #43 is unchanged apart from #44 merged in |
| KD-177 | Not passed on Windows | [#273](https://github.com/ZemichaelX/kaleodock-app/pull/273) got a new head, 2043ab35, while I was finishing. Its Windows run is waiting. I tested 328e29b2 |

- **First-Scene toast, [#282](https://github.com/ZemichaelX/kaleodock-app/pull/282):** by code it comes once per PC, waits while another app has Alt+0, and both buttons do what they say. The four-button toast looks right in light, dark and high contrast. See KD-205.
- **Group 9 as one app:** 1,210 Rust tests and 3,751 page tests pass.
- **Conflicts to expect when landing:**
  - #271 with #279 in `WallpapersPage.tsx`: keep all imports, and `spoken()` now needs the `locale` for `size()`, or the type check fails.
  - #271 with #263 in `texts.rs`, which is generated: measure it again.
  - #267 in `scripts/release/wallpapers.mjs`, as in round 1X.

## Suggestions

1. Make the test purchase a must on launch day. It's the only thing that proves the webhook secret, the Paddle key and Loops together.
2. Add a second Paddle destination of the type "email". The owner then hears of disputes and of a key that is about to expire.
3. Let `unsent` ask Paddle for the day's sales and list those without a license.
4. Let `resend` take a new address, for the mistyped one, with the same `yes` and log line.
5. Put the end date of the Paddle key into the owner's calendar on the day it's made.

## Questions for the orchestrator

1. Which Vercel plan does the owner have? I assumed it isn't known (KD-208).
2. Is a paid Neon plan wanted from day one, or at a number of buyers? I assumed the list should name the moment.
3. Should the wallpaper question also come again after "Turn these keys off"? I assumed yes, since it goes back to the desktop too.

## What I could not test and why

- **The real dashboards:** I have no accounts there, so menus, fields and limits are from the services' own pages. Loops' editor and Vercel's plan are the two to look at.
- **A real purchase, refund or mail:** not allowed. All of part B ran against stand-ins.
- **Neon's limit:** worked out, not reached.
- **Anything of group 9 on real Windows:** keys, toasts, tray icons and the saved Do not disturb name ([#281](https://github.com/ZemichaelX/kaleodock-app/pull/281)) are judged from code and pages. The full-disk case of [#283](https://github.com/ZemichaelX/kaleodock-app/pull/283) I only ran through its own tests.
- **[#255](https://github.com/ZemichaelX/kaleodock-app/pull/255):** only merged and built, since it needs a PC without WebView2.

REPORT READY - ROUND 1Z
