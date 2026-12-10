# Island 2.0 - build spec (app and site)

Owner goal: the smoothest Island on any desktop, with very few bugs. Smoothness and performance are release gates, not polish.

Design source (Figma file z9CWaJptH31WsgsGn3m8hi):
- Section "App - Island 2.0" 728:113167
- Component set "Island 2.0" 729:74138 (Level x State variants: Compact 728:113168 to 728:113220, Hover 728:113228 to 728:113324, Panel 729:74058, Split 729:74122)
- Motion note "Island 2.0 motion" 730:78015, storyboards next to it
- Level matrix 730:75406 to 730:76103, keyboard 730:76847 / 730:76982 / 730:77167 / 730:77352, edge cases 730:77488 to 730:77790
- Glass: Clear/Surface + Glass/Rim (Prism: Glass/Rim Prism), recipe 389:20361

If this document and Figma ever disagree, Figma wins for visuals and this document wins for behaviour and budgets. Ask the core chat if unsure.

## 1. What the Island is

One glass surface at the top centre of the work area (the screen minus the dock). It shows what's live and lets you act on it without opening anything.

- One surface. Width, height and corner radius morph together. Content is never a separate pill swapped in. Every change is a morph of the same surface.
- Primary screen only (v1). Hidden while a full-screen app or game is in front, back when it leaves.
- With the dock on the left or right, the Island centres on the work area and keeps 8 px from the dock.

## 2. States (7)

| State | Source (app) | Compact | Hover expanded | Leaves when |
|---|---|---|---|---|
| Music | Windows media session (SMTC), any app that reports playback | cover, title, artist, live bars | cover, title, scrubber with times, previous / play-pause / next; scroll on it = volume (shows the volume row) | playback stops for 30 s or the session ends |
| Timer | Kaleo timer / focus timer | ring + time left | time left, +1 min, pause/resume | timer ends (then "Timer done" with Dismiss, 10 s) |
| Charging | power events (plug in) | % | %, "Full at hh:mm, in X min" | 6 s after plug-in (transient) |
| App launched | shell hook, app started from the dock or Start | app icon + name + "Launched" | "Opened just now" | 2.5 s, then settles back (transient) |
| Do Not Disturb | Kaleo quiet hours / Scene DND | bell-off + "Until hh:mm" | until when + Turn off | DND ends |
| Next event | iCal calendar (read-only link) | title + "in 12 min" countdown | time, place or link, Join (when there's a meeting link) | event starts (shows "Now" for its first 5 min) |
| Sign-in code | Windows notifications, read locally, opt-in | code (grouped 4 and 4 if 8 digits) + source app + countdown ring | big digits, Copy; after Copy: "Copied, paste it in" + Done | code expires, Done, or 2 min |

Nothing else ever uses the Island. Notifications in general use the toast from the dock, never the Island.

Priority when several are live (highest first): Sign-in code, Timer done, Next event within 5 min, Timer running, Music, Next event (30 to 5 min), Do Not Disturb. Transients (Charging, App launched) show for their few seconds, then the Island returns to the highest live state. If the Figma priority note differs, Figma wins.

## 3. Levels

- Compact: the state's short form (Figma Compact variants).
- Hover expanded: the state's controls (Figma Hover variants). Charging and App launched only show more detail.
- Full panel (click): every live activity stacked, plus quick tiles: Do Not Disturb, Scene switch (shows the current Scene and Alt + n), Timer (5, 10 or 25 min). 340 px wide. Built from existing parts.
- Split: exactly two live activities show as two joined capsules side by side, the newer one on the right. They merge back into one when one ends.
- Three or more live: compact shows the newest with a "+N" chip; hover opens the full panel instead of the hover level.

## 4. Interactions

- Hover intent: open after 150 ms of hover. Close after 250 ms of grace when the pointer leaves; re-entering cancels the close. A quick pass-over never opens it and never flickers.
- Click: opens the full panel. Click outside or Esc closes it.
- Controls inside hover and panel act at once (play/pause, skip, +1 min, Join, Copy, Turn off) and never close the Island by themselves, except Done and Dismiss.
- Scroll on Music (hover): volume, in 2% steps, with the volume row visible while scrolling.
- Drag on the scrubber: seeks; no seeking while the source app doesn't support it (show the scrubber read-only).
- Join opens the meeting link in the default browser or app. Copy puts only the code on the clipboard.
- Keyboard: Tab into the Island from the dock (after the last dock item). Enter opens the full panel, arrow keys move between tiles and controls, Space/Enter activate, Esc closes and returns focus to the dock.
- Narrator: the Island is a group named for its current state ("Music, Low Tide Study by Mara Ilse, playing"); each control has a name and its state; live changes are announced politely (codes are announced as "Sign-in code from Microsoft, 4 52 left", never read twice).
- Touch and pen: tap = hover level, second tap = full panel.

## 5. Motion (exact values from Figma 730:78015)

Springs, mass 1, retargetable (an interrupted move keeps its velocity and reverses from where it is):

| Move | Stiffness | Damping | Settles | Overshoot |
|---|---|---|---|---|
| Open | 380 | 36 | 283 ms | 0.04% |
| Close | 640 | 50 | 257 ms | none |
| State change | 380 | 36 | 283 ms | 0.04% |
| Split | 340 | 34 | 297 ms | 0.05% |
| Merge | 380 | 37 | 303 ms | none |
| Full panel open | 260 | 30 | 348 ms | 0.03% |
| Full panel close | 420 | 40 | 308 ms | none |
| Content in (opacity) | 900 | 60 | 223 ms | none |
| Content out (opacity) | 1600 | 80 | 168 ms | none |

Choreography:
- Open and state change: the shape starts; content fades in 80 ms later.
- Close and merge: content fades out first; the shape follows 60 ms later; the compact content returns from 140 ms.
- Text never scales. Size changes are a clip (or clip-path/radius) on a fixed-size layer. Content moves by opacity and a few px of translate at most.
- Only transform, opacity and clip/radius animate. Never width/height/padding/font-size/layout during motion.
- Reduced motion (Windows "Show animations" off, or prefers-reduced-motion on the site): a 150 ms cross-fade (200 ms for the panel), no springs, no size change.

Put these numbers in ONE shared file (island-motion.json) that the app and the site both import, so they can never drift apart.

## 6. Look

- Glass exactly as the recipe: Clear/Surface fill, Glass/Rim gradient rim (Dark 22% top, 10% sides from 45% down, 3% bottom; Light 55%), Prism uses Glass/Rim Prism. Same shadow as other glass.
- Tone follows the wallpaper behind the Island (Auto). Contrast guard: a page/raised backing at 80% turns on only when the Island's tone doesn't match the wall behind it (e.g. the user forced Light over a dark wall). Text is 4.5:1 at every level.
- Long titles end in an ellipsis (120 px in compact; in hover, the space left of the controls). Never clipped mid-letter.

## 7. Performance (release gate, measured on the owner's PC)

Architecture:
- The Island surface and its expanded layouts exist from startup (warm, hidden), so opening never creates a web view, never waits on layout, fonts or images. Cover art is decoded before it's shown.
- One animation clock for the Island, driven by requestAnimationFrame, synced to the display's refresh (60 or 120 Hz). When nothing moves, no rAF loop, no timers, no polling.
- State updates are event-driven only: media session events, timer ticks only while a timer is visible (1 per second, not per frame), power events, shell hook, calendar fetch on schedule, notification events.
- Countdown text updates once per second via a single timer, never per frame. Live music bars are a GPU animation (transform), paused when the Island is hidden or the media is paused.
- Nothing animates while the Island is hidden (full-screen app), and on battery saver only the minimum (no bars animation).

Budgets:
- Input to first moving frame: under 16 ms.
- 100 open/close cycles plus 50 interrupted ones: no frame over 16.7 ms at 60 Hz (8.3 ms at 120 Hz); log max and p99 frame time per morph.
- Idle CPU stays under 1% and total RAM under 150 MB with the Island showing a live state.
- No added CPU while the Island is compact and static (no animation running).
- No layout or style recalculation during a morph (verify with the frame log).

## 8. Robustness (low bugs)

- Every source can fail: media app crashes, notification access denied, calendar offline, timer cleared from Settings. The Island must drop that state cleanly, never show stale data, never freeze.
- State changes arriving during a morph retarget the spring; they never queue a second animation or jump.
- Rapid events (three songs skipped in 1 s, codes arriving back to back) coalesce: the Island shows the latest, animates once.
- The Island never steals focus or activation from the app in front (same rule as the dock: no activation on click unless the panel needs keyboard input, and then it gives focus back on close).
- Explorer restart, sleep/wake, display change, DPI change, dock moving edges: the Island re-places itself correctly.
- Privacy: codes are read on the PC only, never logged in full (log "code from Microsoft, 6 digits"), never sent anywhere.

## 9. Tests (App Builder CI, real Windows desktop, each scenario 20 runs)

hover open and close; quick pass-over (no open, no flicker); interrupt mid-open; state change while expanded; split and merge; three live (+N chip, hover opens panel); panel open and close by mouse and by keyboard; scroll volume; Copy a code and Done; Join; reduced motion; full-screen app hides it; Explorer restart; DPI change. Plus the frame-time run (budgets above) logged per morph, and the contrast check at every level on light and dark walls.

## 10. Site parity

The site shows the same Island, built from the same spec and the same island-motion.json:
- Hero Island: real states cycling (music, timer, next event, a code), hover expands it with the real controls, click opens the full panel, all with the same springs and choreography.
- "More than a taskbar" Island card: an animated loop of the states, the hover level and a split.
- Island demos run only while on screen, use compositor-only animation, and stay still under reduced motion. The site's 16-switch test stays at 0 forced layout and the contrast test covers every Island level.
- Copy on the site describes only what v1 really does.

## 11. Keep everything at the same level

When the Island changes in the app, the same round updates: the site Island and feature card, the Docs (keyboard shortcuts, privacy for codes), the Figma file, decisions.md and the social copy.
