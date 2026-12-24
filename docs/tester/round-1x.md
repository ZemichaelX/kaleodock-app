**Round 1X.**
- **Commits:** app group 8 as its 37 PRs and branches stood (from `next` 82962948), merged in a local copy; [#268](https://github.com/ZemichaelX/kaleodock-app/pull/268) to [#273](https://github.com/ZemichaelX/kaleodock-app/pull/273) on top of that in a second copy. Site [#43](https://github.com/ZemichaelX/kaleodock-site/pull/43) at 766e8ece, site [#44](https://github.com/ZemichaelX/kaleodock-site/pull/44) at 4d1e4cb2 (its newer head ca9cad19 changes one check script only).
- **New bugs:** S1 0, S2 0, S3 2, S4 5.
- **Held back:** 5, listed at the end of the bugs.

I have no Windows PC and no screen reader. "Passed" means the real pages, the real Rust code or the real site, run here. Names and states come from the browser's accessibility tree, which is what Narrator is given.

## Bugs

**KD-181 | S3 | app | Week number mixes two years around New Year**
- **Steps:** Look at the Week number widget, any size, between 27 December and 3 January.
- **Expected (source: the widget's own words):** The week, the year and "% done" belong together.
- **Actual (8 of 8 regions):**
  - Regions that count from 1 January (US, Japan, Egypt, Thailand), 27 to 31 December: "Week 1, 2027, 100% done", and at L "2027, Day 365 of 365".
  - UK, Germany and New Zealand, 1 to 3 January: "Week 53" (New Zealand 52), "2026, 0% done", and at L "2026, Day 1 of 365".
- **Proof:** Pages with the clock moved, at all sizes.
- **Cause, known:** `weekFacts` in `src/widgets/WeekNumber.tsx` takes the year from the week, but the day count and "% done" from the calendar date.

**KD-185 | S3 | app | Activating a key by keyboard ends in silence**
- **Steps:** Open the license window, type a key, press Tab to "Activate", press Enter.
- **Expected (source: part d of this round):** The focus stays somewhere useful, and success is spoken.
- **Actual (8 of 8, trial and ended, four answers):**
  - The focus is gone the moment "Activate" is pressed, and it doesn't come back after an error.
  - After success the window says "You're all set", but nothing announces it and "Start Kaleo Dock" doesn't get the focus.
  - Enter inside the key field keeps the focus while it checks, then loses it on success too (1 of 1).
  - Errors are announced.
- **Proof:** Focus and accessibility tree, logged step by step.
- **Cause, known:** The button is switched off while it checks, and the form is taken away on success. `useRelease` already moves the focus properly for "Release this PC".

**KD-182 | S4 | app | Time until: the "New year" that comes with it stops at zero**
- **Steps:** Leave Time until as it came and keep Kaleo running over New Year.
- **Expected (source: after a restart it counts to the next New Year):** It goes on to the next one.
- **Actual (9 of 9):** "The wait is over" and 0 days until a restart, then 364 days.
- **Cause, known:** `fresh()` in `countdowns.ts` works out the date once, when the page loads.

**KD-183 | S4 | site | Shared links can show the old price after the switch**
- **Steps:** Run the site past `LAUNCH_AT` plus 14 days, then look at the share image of /download.
- **Expected (source: `src/lib/site.ts`):** The image follows within the hour.
- **Actual:** /download, /docs, /terms, /refund, /privacy, /changelog, /widgets and /wallpapers keep `og/launch.png`, which says "$6.99 launch price", while the pages say $9.99. By code, /thanks and /roadmap do the same. Home and the guides change.
- **Cause, known:** On those pages the metadata is worked out once per server process. A new process fixed it here. How long a process lives on the real host is unknown.

**KD-184 | S4 | app | Group 8 merged turns Checks red**
- **Steps:** Merge [#257](https://github.com/ZemichaelX/kaleodock-app/pull/257) and [#263](https://github.com/ZemichaelX/kaleodock-app/pull/263), run the page tests.
- **Expected (source: `ci.yml`):** Green.
- **Actual (3 of 3):** Three tests in `WeatherWidget.test.tsx`, "an answer with something missing", get "Set your city to see the weather". The step "Every text on glass is readable" fails with them.
- **Cause, known:** #263's tests count on New York as the default city, and #257 takes that away. With those tests left out, the readable step passes.

**KD-186 | S4 | app | Settings: three more places where the focus gets lost**
- **Steps:** By keyboard, press each of these.
- **Expected (source: part d of this round):** The focus goes on to what replaces the button.
- **Actual:**
  - About, "Check now": the focus is lost while it looks. The answer ("This is the latest version", "No answer") is never announced.
  - Smart moments, the Quiet hours times: lost when the fields open, and again on "Done".
  - "Let Scenes change your wallpaper?": lost after either answer.
- **Proof:** Focus log. Tab does go on from about the same place, so a sighted keyboard user can continue.
- **Cause, known:** The pressed button is removed or switched off, and nothing takes the focus.

**KD-187 | S4 | app | Settings: some spoken names say too little**
- **Steps:** Read the accessibility tree of each page.
- **Expected (source: the other rows, which do this right):** A name says what it is, and a switch has its sentence.
- **Actual:**
  - Wallpapers not downloaded yet are called "1.8 MB Ribbon": size first, and no word that it is a download.
  - The three switches in Smart moments have a name but not their sentence, not even "Needs a calendar". Every other switch in Settings has it.
  - The trial bar says only "1". "Day 1 of 7" isn't tied to it.
- **Cause, known:** Seen in `WallpapersPage.tsx`, `SmartMoments.tsx` and `pages.tsx`.

**Held back:**
- The page test "no kind can empty the desktop" ran out of its 1 second in two full runs on a busy machine, and passes alone.
- At 200% text the sidebar doesn't scroll to License or About when Settings opens there.
- At 200% text a long wallpaper name ends in an ellipsis with nothing to show the rest.
- The clock's calendar, open on another month, jumps a month at midnight (code only).
- Arabic's B key in Alt+Tab's filter, from 1W (code only).

## Rechecks

| Result | Numbers |
|---|---|
| **PASSED, page and rules; Windows run needed** | KD-177 on #273: a real button on all four edges, reached by keyboard, three seconds to get to the taskbar |
| **PASSED** | Lane 3's cut-name cases from 1W on #271: 0 new cuts in 11 languages. A name with U+202E, or made only of invisible letters, comes out right |
| **Not fixed yet** | KD-154, 155, 157, 158: #43 is still at 766e8ece. KD-180: no new code that I found |
| **Windows run needed** | KD-167, 171, 176, 200 |

## Part A: 24 December to 4 January
- **Cards:** 321 lived through midnight in 9 regions and were compared with a freshly opened page; in one region the PC also slept over midnight. Only KD-181 and KD-182 were wrong.
- **Alarms, to-dos, water and day counts:** 97,812 checks in each of 3 time zones, 0 wrong.
- **Calendar:** 2,828 repeating events over New Year against a second calendar library, 0 differences. Holidays are right in 11 regions, with the days off that move.
- **License:** A trial and a paid PC that is offline for weeks behave the same started on 26 or 31 December as in June: same day count, same reminders, same end.
- **Price:** The server changes at the exact moment, 14 days after `LAUNCH_AT`. A page left open changes by itself. A cached page is renewed at the first visit after 30 minutes. Only KD-183 is left behind.

## Part B: the first frame of the hero (#44)
- **58 page loads filmed:** light and dark, at 390, 1440 and 1920, on a fast and a slow line, with no pick, a saved pick, each of the three Windows classics, an unknown pick and a broken one. The wrong wallpaper never showed. No errors, no missing files.
- **A classics pick** shows Four petals, or Four petals at night on a dark system. The same goes for a Scene that had one.
- **24 picks made in the picker, then a hard reload:** the right wallpaper from the first frame, and no text or glass changed colour afterwards.
- **Worth knowing:** a pick saved before this change isn't shown on the first visit after it, only from the second. The PR says so. On that second visit the signup card and the chips change colour once.
- **Merging #43 and #44** conflicts in `src/app/globals.css`.

## Part C: group 8 as one app
- **Update paths:** From the owner's build, group 6 and group 7 to 8 and back, 8 ways, with over 1,000 changed settings and 192 widgets: 0 lost. Back to the owner's build drops three newer fields.
- **Saved classics pick:** All 3 in all 8 places fall back to that place's own wallpaper, with no error. The picture on the screen stays until the user picks one, and picking Four petals does set it (read in the code).
- **Use:** 912 docks, 875 license windows, 250 Settings layouts and 240 license answers had 0 faults.
- **Tests:** 1,195 Rust tests pass. 3,711 of 3,715 page tests pass; the others are KD-184 and the busy one held back.
- **Conflicts to expect when landing:**
  - #253 with #242: `ical.rs`, `zones.ts`
  - #263 with #253: `money.ts`; with #257: `forecast.ts`
  - #255 with #232: `ci.yml`; with #228: `English.nsh`
  - #249 with #248 and #222: `bench.rs`
  - #267 with #261: `scripts/release/wallpapers.mjs`. Keep #261's names and #267's release.
  - #270 with #251: `faces.mjs`
  - `texts.rs` is generated: measure it again after each landing.

## Part D: accessibility
- **Names:** Every control in Settings and the license window has one. What is missing is in KD-187.
- **Keyboard:** All 10 Settings pages and 8 license states can be walked with Tab alone. In Settings nothing is skipped or covered, and every stop I compared shows a focus ring, also in high contrast. Arrows, Space, Enter and Escape do what they should.
- **High contrast:** Which option is chosen, which switch is on and which page is open all stay visible. 0 of 2,480 texts on the widgets were under 4.5:1.
- **Contrast without it:** 0 of 714 texts in Settings and the license window under 4.5:1, light and dark, apart from the switched-off "Activate".
- **Text at 200%:** Nothing cut or overlapping apart from long wallpaper names, and every button can be reached.

## Suggestions
1. Announce the number of results while searching widgets. Now only "No widgets match" is marked to be spoken.
2. Let the arrow keys move through the widget library. Now it takes over 100 Tabs to reach the end without searching.
3. Say on a library card that the widget is already in the dock.

## Questions for the orchestrator
1. Reports now sit in a public repo, open bugs included. I assumed that is what you want. If not, tell me and I stop committing them.
2. The toast on the first Scene by key isn't in any branch I could find. I take it as still to come.

## What I could not test and why
- **Real Windows and Narrator:** Everything above is from the pages, the code and the accessibility tree. The Windows cases wait for group 8's full run.
- **The "Starting Kaleo Dock" card and the installer by keyboard:** Both are Windows' own windows. I read their text only.
- **How long the old share image stays on the real host (KD-183):** I ran the site here.
- **The real checkout and the Vercel preview:** I never complete a purchase, and the preview needs a login.

REPORT READY - ROUND 1X
