Round 1Y | group 8 in `next` at 10389aec; site #43 at 69c4b829 (#44 isn't in it, so I also tested both merged); group 9: ten PRs, merged by me | 7 new bugs: S2 1, S3 5, S4 1. None held back.

Short version:
- KD-154, 155, 157, 158, 177, 180, 183 and 184 pass. For KD-177 that means the page and the code; its Windows check hasn't run.
- The refund step of the support tool can't work with the Paddle key our own setup guide describes (KD-188).
- Group 9 merges into one app, and its own tests pass.
- There is no PR yet for KD-181, 182, 185, 186 and 187. The first-Scene toast is half there (#277).

## Bugs

**KD-188 | S2 | site, support | `refund` can't work with the Paddle key we tell the owner to make**
- **Steps:** Make the Paddle key as `docs/launch-day.md` step 3 and `docs/claude/checkout-setup.md` say: "only Customers: Read and Transactions: Read". Run `license.mjs refund <email> --reason "..."`.
- **Expected (source: docs/support.md, mail 4 step 3):** "It should say the license is marked refunded, or that it already was."
- **Actual (1 of 1, a stand-in Paddle that refuses as the real one would):** "Stopped: Paddle adjustments API 403".
- **Cause, known:** The command reads Paddle's adjustments. [Paddle's permission list](https://developer.paddle.com/api-reference/about/permissions) wants `adjustment.read` for that. The comment above `adjustmentsFor` in `paddleWebhook.ts` says so too; the two guides don't.
- **Not affected:** The refund notice from Paddle turns the key off without this permission. Only the support tool is hit, so it shows up on the first refund that needs checking.

**KD-189 | S3 | site, support | The support tool's values can't be taken from Vercel**
- **Steps:** Follow "Once" in `docs/support.md`: "Take the values from Vercel".
- **Expected (source: the same line):** The values can be copied there.
- **Actual (read, not tried in Vercel):** `docs/launch-day.md` step 7 saves them all as Sensitive, and [Vercel never shows a Sensitive value again](https://vercel.com/docs/environment-variables/sensitive-environment-variables). Only LICENSE_KEY_SECRET has "Keep a copy" beside it.
- **Way around:** Write the support file at the moment the keys are made, or make new keys later.

**KD-190 | S3 | site | "Move to a new PC" waits for a window that doesn't open**
- **Steps:** Follow the guide on a new PC.
- **Guide:** "When Kaleo Dock opens, paste the key from your email and press Activate."
- **App:** A new PC starts its 7 free days, with no place to paste a key. The way is Settings, License, **Enter license key**.
- **Also:** Support answer 2 has the same gap: "You can enter the same key on your new PC now."
- **Proof:** Code and pages of group 8. The page /thanks and the Install guide say it right.

**KD-191 | S3 | site | Guides and legal pages scroll sideways at 200% text on a phone**
- **Steps:** Set the browser's text to 200% and open the pages at 390 and 320 px.
- **Expected (source: part c, and KD-155's fix, "the guides and legal pages grow"):** Text wraps, nothing is cut.
- **Actual:**
  - At 390 px, 10 of 22 pages scroll sideways, up to 55 px (/refund). At 320 px, 13 of 22, up to 125 px.
  - The long word is support@kaleodock.com, which doesn't break.
  - On all 22 pages the last tab ("Roadmap" or "Refund policy") runs off the screen, and that bar doesn't scroll.
- **Proof:** Measured twice, on #43 alone and with #44. At normal text size all 22 pages are fine at 320 and 390, and at 200% on 768 and 1366 too.

**KD-192 | S3 | app, #274 | A faint tray icon is still faint in Hidden icons**
- **Steps:** Take a white one-colour tray icon on a light desktop, and open Hidden icons.
- **Expected (source: #274, icons that can't be seen get a backing at 3:1):** It can be seen there too.
- **Actual (light and dark, 1 of 1 each):** White on the light tile is 1.21:1, black on the dark tile 1.63:1. In the dock the same icons get their backing and are clear.
- **Cause, known:** #274 leaves this list out on purpose ("Icons there look as before"), but its tile is almost the same tone as the panel. Most tray icons live there.

**KD-193 | S3 | site, support | Three support answers leave the buyer or you stuck**
1. **Refund asked on day 13, read on day 15.** The runbook says "Check it's within 14 days of buying (`find` shows the date)". The policy says "Ask within 14 days". The day of the mail should count, and the runbook doesn't say so.
2. **Refund still waiting at Paddle.** The tool answers "Not changed. Paddle has 1 adjustment for it, none a full refund … Refund it in Paddle first." The refund is already made and only waits for approval. Someone could think it failed.
3. **Key lost together with the old mail address.** Mail 1 says to ask them to "write from the address they paid with". That is the address they no longer have. There is no other step, and `find` knows only the full address or a `txn_` number.

**KD-194 | S4 | site | Six smaller places where a guide and the app differ**

| Guide | Guide says | App says or does |
|---|---|---|
| Do not disturb | "The tile says Kaleo quiet." | "Kaleo Dock quiet" |
| Move to a new PC | "press Release this PC. It's freed straight away." | Asks first: "Release this PC?", with Release and Keep |
| Uninstall, If it doesn't work | "Kaleo Dock is running. Quit it from its menu, then try again." | First comes "Kaleo Dock is running. Click OK to close it. Your taskbar comes back." The other line only follows Cancel |
| Uninstall, What stays | Widgets, Start with Windows, wallpapers | The license key stays too, also when the PC is online |
| Scene wallpapers | "The message under it says why" | Under it only "Didn't download". The reason is at the top of the list |
| Keep awake, small (widgets page) | "Keeps your PC awake until you stop." | The first press keeps it awake for 1 hour |

## Rechecks

| Bug | Result | Proof |
|---|---|---|
| KD-154 | **PASSED** | Dark system, no scripts, 1366 and 390: light picture, dark text, and the Buy sentence is readable |
| KD-155 | **PASSED** | Home at 125, 150 and 200% text, widths from 320 to 1920: nothing overlaps or is cut. Home stays at its normal size, as decided; the browser's zoom still works |
| KD-157 | **PASSED** | Three browser setups, ten keys each: the spoken text follows every time |
| KD-158 | **PASSED** | At 320 "Solid" ends at 300 px. No sideways scroll. The roadmap link is free |
| KD-177 | **PASSED** for the page and the code, Windows check open | The tile is a real button, reached by Tab on all four edges. Enter, Space and a tap pass in its own page tests |
| KD-180 | **PASSED** | 3,200 made-up evenings of my own: 1,140 wrong before, 160 after. All 160 are the case #278 names, where Windows itself puts the new picture on the returning screen |
| KD-183 | **PASSED** | One server, clock moved from an hour before the switch to an hour after: all 13 pages change words and share image |
| KD-184 | **PASSED** | #263 with #257 in it: all page tests pass |

KD-154, 155, 157 and 158 were also checked with #44 merged in; same result.

## Part A: guides, FAQ and buyer-words

- I went through all 16 guides and the FAQ line by line against group 8. The differences are KD-190 and KD-194. The rest fits: button names, places, the order things step aside in, keyboard keys, file shelf, bell, and license messages.
- **Left out of a guide:** Install doesn't mention the Welcome page or the installer's last page. File shelf doesn't know "Drive not connected".
- **buyer-words.md:** every app sentence still holds. One row is old: for a refunded key it says "New words for this page are being written", and the page now says "This key is no longer active."

## Part B: site-claims.md

- **"Not true" rows:** 1, 4, 10, 12, 44, 59, 61 and 62 are true now, because the app does it. The others were reworded on the site and match, except row 28 (Keep awake, in KD-194).
- **"True on next" rows:** I found nothing in group 8 that contradicts one.
- **Row 83 is old:** "72 wallpapers in 14 sets". The app has 73 in 14 sets. #43 alone still shows the three Windows classics that were taken out; with #44 the page says 69 in 13. That is right for the page, which leaves out the four Desktop pictures.
- **Widgets:** the site's 109 names are the app's names.

## Part C: site

- **#43 and #44 don't merge by themselves:** `globals.css` and `site-checks.yml` conflict. Both sides are needed in each. Merged that way it builds and works.
- **320, 390 and 200% text:** see KD-191.

## Part D: group 9

- **Merged on 10389aec:** #192, #235, #263, #267, #271, #272, #273, #274, #277, #278. #223 and #276 are already in `next` in substance. 1,206 Rust tests and 3,731 page tests pass. No card is newly cut in the 11 regional formats I ran.
- **Places to watch when landing:**
  - #277 needs `locale` and `hour12` in its test note, or the type check fails. It also conflicts with `next` in `ipc.rs` and `bindings.ts`.
  - #271 and #263 both change `dayText` in `money.ts`. Keep #271's version with #263's 6 days.
  - #276 conflicts with #275 in `faces.mjs`, and #275 already does the same.
- **#272, the Scenes row:** right place, one row, opens the Scenes page.
- **#273:** The page side works. Two things from reading only:
  - While Enter holds the taskbar up, Esc belongs to Kaleo, so it leaves the taskbar instead of closing an open icon menu.
  - With the mouse resting on the tile, nothing checks when to let go. The taskbar and Esc stay held after you moved on by keyboard.
- **#274:** the backing works in the dock. See KD-192 for the list.
- **#263 and #271:** no new faults.
- **#277:** the double toast looks right in light, dark and high contrast. Nothing calls it yet, so the first-Scene hint itself isn't testable.
- **Checks sometimes red:** the "readable" step failed with one unnamed widget test on #273, #274 and #267. The same commit of #274 passed in its other run. I couldn't make it fail, also not on a busy machine. From #275 on, the log names the test.
- **No PR yet:** KD-181, 182, 185, 186, 187. I saw 181 again on the merge.

## Part E: three buyers

I used only the tool and the runbook, on a test shop with made-up buyers.

| Buyer | How it went |
|---|---|
| Lost key | Good. Found at once, capital letters don't matter, key sent again. Stuck if the old address is gone (KD-193) |
| New PC, all three spots used | Works. The old PC is easy to spot by its last date. The new one then activates, and the released one stays off. Weak: no sentence on where to type the key (KD-190), and with PCs used on the same day only the buyer's memory helps. A wrong pick is put right by typing the key in again on that PC |
| Refund on day 13 | Works once Paddle has approved it: key off, a new PC is refused, a second try is harmless. Weak: KD-188 and KD-193 |

- **Slow:** nothing in the tool. The waiting is all on Paddle's approval.
- **Missing answers:** "I already asked for a refund at paddle.net", and what happens to the taskbar after a refund. The refund page has that sentence, the mail doesn't.

## Suggestions

1. Let `find` search by the last 4 characters of the key.
2. Add to mail 4: "Quit Kaleo Dock and uninstall it, and your normal taskbar is back."
3. Give the double toast more than 6 seconds. It has two questions and four buttons.

## Questions for the orchestrator

1. In the double toast, "Go back" also closes the wallpaper question without an answer. You ruled that this question stays after Alt+0. Should it be asked again later? I take it as yes.

## What I could not test and why

- Real Windows: KD-177's taskbar hold, #274 on Windows 10, two real screens, and #272's menu on screen. The installer builds of #273 and #274 were still running.
- Real Paddle, Loops and Vercel. The 403 is from Paddle's own documentation and a stand-in.
- The first-Scene hint: not written yet.

REPORT READY - ROUND 1Y
