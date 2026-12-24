# Tester report, round 1W (24 December 2026)

**Round 1W.**
- **Commits:** app `claude/land-7` at 4c3da84d, then 82962948 (now also `next`; only three widget files differ). Fix branches were tested merged together in a local copy. Site #43 was tested at a7886e7b and 766e8ece.
- **New bugs:** S1 0, S2 0, S3 1, S4 3 (one already fixed).
- **Held back:** 1. In Alt+Tab's filter, Arabic's B key types two letters and `typed_on` keeps only the first. I only saw this in the code.

I have no Windows PC. "Passed" means the real pages, the real Rust code or the real site routes, run here.

## Bugs

**KD-177 | S3 | app | "Windows taskbar" tile is hard to use (Windows 10 kind of shell)**
- **Steps:** Put the dock on the top, left or right. Point at the tile, then move to the taskbar.
- **Expected (source: the tile's own text in `WindowsTaskbarTile.tsx`):** The taskbar stays up long enough to reach.
- **Actual (24 docks measured):**
  - From a top dock the pointer must cross about 1,000 px (1080p) or 1,360 px (1440p) within the 700 ms grace. From left or right it is 220 to 346 px.
  - The tile has no keyboard or touch way in.
- **Proof:** Page measurements and code.
- **Cause:** Known for the above. My guess on top: Kaleo turns auto-hide on, so the taskbar may come back slid off the screen. `windows-tray.ps1` would show this, but I saw no run of it.
- **Note:** [#249](https://github.com/ZemichaelX/kaleodock-app/pull/249) turns the tile into a fallback, which makes this much rarer.

**KD-178 | S4 | app | The merge turned Checks red; already fixed**
- **Steps:** Run `readable.mjs --contrast-only` on 4c3da84d.
- **Expected (source: `ci.yml`):** Exit 0.
- **Actual (3 of 3):** Exit 1 on Clipboard history, though [#221](https://github.com/ZemichaelX/kaleodock-app/pull/221) and [#225](https://github.com/ZemichaelX/kaleodock-app/pull/225) were each green alone.
- **Proof:** The check's own output.
- **Cause, known:** `data-tile` was read as an on/off state. **PASSED on 82962948** (2 of 2) with [#246](https://github.com/ZemichaelX/kaleodock-app/pull/246).

**KD-179 | S4 | app | Checks is red on `next` 82962948, and the log doesn't name the test**
- **Steps:** Read run 51529172648, step "Every text on glass is readable".
- **Expected (source: `ci.yml`):** Green.
- **Actual:** 1 of 2,862 page tests failed there, 1 of 1. Here it passed 5 of 5, three of those on a busy machine.
- **Proof:** Job log 159256121633.
- **Cause, unknown:** Probably an unsteady test. [#251](https://github.com/ZemichaelX/kaleodock-app/pull/251) says it names the failing test.

**KD-180 | S4 | app | A screen can lose its own picture if it comes back while Kaleo is closed**
- **Steps:** Use two screens with different pictures. Unplug one around a Scene and close Kaleo. Plug it back in and pick a new picture on the other screen in Windows. Start Kaleo with a Scene on, then end the Scene.
- **Expected (source: your ruling, a screen must not lose its own picture):** Only the picked screen changes.
- **Actual (8 of the 12 variants of this case):** Both screens show the new picture.
- **Proof:** The real wallpaper code with a stand-in Windows. It also happens on 4c3da84d without the new fix.
- **Cause, guess:** The first Scene after the start forgets what it still owed that screen.

## Rechecks

| Result | Numbers |
|---|---|
| **PASSED, app** | KD-140 (the wallpaper ruling), 159, 160, 161 (with site 766e8ece), 162, 163, 164, 165, 168, 169, 170, 172, 173, 174, 175 |
| **PASSED, site** | KD-152, 153, 156 |
| **STILL FAILING, site** | KD-154, 155, 157, 158, each in part |
| **Code right, Windows run needed** | KD-167, 171, 176, 200 (`away` case) |

KD-141 still holds.

**What still fails on the site:**
- **KD-157:** By keyboard the value moves (56 to 62, Home 0, End 100), but the spoken text stays "56 percent Windows 11", 3 of 3. Known cause: `BeforeAfter.tsx:247` returns early, because the key already changed the input's value.
- **KD-155:** The guides now grow well. Home still breaks:
  - At 150%, Edit is gone on a PC and "Solid" is cut on a phone.
  - At 200%, the headline sits under the top bar on a PC and under the Island on a phone.
- **KD-154:** The empty screens are gone and Buy explains itself. In dark mode the hero is still dark text on dark, including that new sentence.
- **KD-158:** The sideways scroll is gone and the roadmap link is clear. At 320 px, "Solid" still runs 3 px off the screen.

**Proof for the bigger ones:**
- **KD-161:**
  - Nine lives with two accounts on one PC all stayed licensed.
  - 140 random lives (1,960 events) had 0 wrong.
  - A PC released with the support script stays off until its key is typed again.
- **KD-163:** 3,048 restarts on a really full disk. No saved note was lost, no older text came back, and it never failed silently.
- **KD-140:** 9,852 of 10,000 evenings were right. I sorted the other 148 by type and opened about 20:
  - 115 are cases where Windows never names the missing screen, the written limit.
  - 15 had both files gone.
  - 18 are other cases, mostly a crash at the moment of a pick, or KD-180.
- **KD-169:** 21 of 25 ways to paste a key work. The other four are a small hyphen, a Japanese long mark, quotes, and a full stop or words around it.
- **Small leftovers:**
  - "めも" doesn't find メモ帳.
  - A title made only of a zero-width space stays blank.
  - `WallpapersPage.tsx:79` still writes MB in the display language.

## Part A: group 7 as one app
- **Update paths:** From the owner's build 2530f598 and from group 6, with over 1,000 changed settings and 192 widgets, 0 values were lost. Going from 7 back to 6 also lost nothing. Going back to the owner's build drops three newer fields.
- **License file:** Kept whole in both directions, except two small newer fields (`refunded`, `offSinceMs`) when going back.
- **Use:** 912 docks, 875 license windows, 250 Settings layouts and a simulated week had 0 faults.
- **Tests:** 3,110 page tests pass on 82962948, and 1,142 Rust tests on 4c3da84d.

## Part B: the merge
No rule was lost inside group 7. Things to watch when landing the rest:
1. **[#242](https://github.com/ZemichaelX/kaleodock-app/pull/242) and [#253](https://github.com/ZemichaelX/kaleodock-app/pull/253)** conflict in `ical.rs make_event`. Keep both rules, the 500-letter cut and "No title". Together they pass my test.
2. **[#234](https://github.com/ZemichaelX/kaleodock-app/pull/234)** brings a test that expects "Do Not Disturb". Group 7 writes "Do not disturb", so that test and the readability check fail until it is changed. All other tests pass on the full merge (3,198 of 3,199 page, 1,168 Rust).
3. **[#235](https://github.com/ZemichaelX/kaleodock-app/pull/235)** needs the site first, with migration 0004 applied. With an older site, a PC that support released takes its spot back at the next check (seen 1 of 1).
4. **The uninstall guide** on [site #43](https://github.com/ZemichaelX/kaleodock-site/pull/43) describes [#228](https://github.com/ZemichaelX/kaleodock-app/pull/228), which isn't on `next` yet.
5. **`docs/site-claims.md` row 90** says "Close Kaleo Dock", but the window says "Quit".

## Part C: a stranger's first ten minutes
This is judged from the pages, texts and code, not from a real first start.

**What happens**
- **Install:** Windows shows its blue warning first, because the installer isn't signed. The installer then says it is only for you, changes nothing in Windows, and gives the taskbar back.
- **First dock:** Your pinned apps are already there. The trial starts with no word about it.
- **First widget:** Five clicks, with search and live previews.
- **First Scene:** The dock's menu doesn't mention Scenes. You find them in Settings, or by pressing Alt+1 by accident. Then your apps are swapped, and nothing says that Alt+0 goes back.
- **Quit:** Clear, and it says when the taskbar returns.

**The good review, 4 stars**
> "Looks far better than the Windows taskbar and took over my pinned apps by itself. The widgets are real, not adverts. Quitting gave me my old taskbar back at once. One payment, no account."

**The bad review, 2 stars**
> "Windows warned me about it. Then I pressed Alt+2 in Excel and my whole dock changed. I had no idea why or how to undo it. Nobody told me about Scenes or that a trial had started. The normal taskbar never surprises me."

**Compared with the Windows taskbar:** Kaleo wins on looks, widgets and calm. It loses on trust at install, on surprise, and on the other screens, which keep the Windows taskbar. The first Scene is the weakest moment and the cheapest to fix.

## Cases for lane 3
Lane 3 asked me for these. I may not message other chats, so please pass them on. The clock was 23 Sep 2026, 22:48 Berlin. "Now" means the full merge with #244, #247 and #253.

| Case | Now |
|---|---|
| Exchange rates S: de, ru, ja, zh, ar, am | Fixed |
| Time until S zh-TW; Time zones L zh-TW, ar, am; UV index S zh-TW | Fixed |
| Clock L zh-TW, am; Currency converter S tr; Stand up M and L ar | Fixed |
| 59 Arabic lines at the right edge | Fixed, 0 left. Weekdays in Weather L stick out 11 px left |
| World clock S: "Los Angeles" in zh-TW, am-ET | Still cut |
| Holidays tr L, "National Sovereignty and Children's Day" | Still cut |
| Holidays ar-SA S and M, "Founding Day Holiday" | Still cut |
| Holidays ar-EG S "Coptic Christmas Day", L "January 25th Revolution…" | Still cut |
| Week agenda am-ET: M "ሐሙስ 24", L "Call with Alex Morgan" | Still cut |
| U+202E in a name turns the words after it: Quick note, Session timer, Recent files, Join meeting, Download queue, Port monitor, Next event | Still |
| zh-TW Clock "10:48 下午"; Timer M with a long name; File shelf on a drive that is away | Changed or open, not run again |
| KD-165: windows "Übersicht", "İstanbul", "café", typed "ubersicht", "istanbul", "cafe"; keys ü ö ж, space, number pad | Fixed |
| KD-168 and 174: tr-TR, "inst" finds Instagram; full width, NFD, елка/Ёлка, µTorrent | Fixed, but "めも" for メモ帳 |
| KD-170: SUMMARY missing, empty, spaces, tabs, `\n`, no-break space | Fixed |
| KD-171: a small window with an empty title, minimised | Needs Windows |
| KD-167: Documents on D: or in OneDrive; a path over 259 characters | First fixed by code, second still open |

## Suggestions
1. Put Scenes in the dock's right-click menu.
2. On the first Scene by key, say "Alt+0 goes back to your desktop".
3. Mention Scenes on the installer's last page.
4. Say once, quietly, that the 7 free days have started.
5. Hide the two "Coming soon" rows in Smart moments until they work.

## Questions for the orchestrator
1. After the landings, may one full Windows run include `two-accounts.ps1` (KD-176), `windows-tray.ps1` (KD-177), the untitled case in `apps.ps1` (KD-171), `license-path.ps1` 3, 3b and 3c, and the KD-200 `away` case? I assumed yes and started nothing.
2. Can this environment allow `productionresultssa4.blob.core.windows.net`? Without it I read logs but can't open CI artifacts.

## What I could not test and why
- **Real Windows:** Run 51529172648 on `next` was still building the installer at my last look, so I saw no Windows result for group 7.
- **KD-176:** Tried only under Wine.
- **KD-162's error boundary:** Read and covered by its own tests. I didn't break a card myself.
- **The wallpaper question staying after a restart:** Read in the code only.
- **Newer PRs:** I didn't test [#228](https://github.com/ZemichaelX/kaleodock-app/pull/228), #252, #254, #255 or the branch `lane-2/first-minute`, which may already answer part of Part C.
- **The real checkout and the Vercel preview:** I never complete a purchase, and the preview needs a login. I used stand-ins and ran the site here.

REPORT READY - ROUND 1W
