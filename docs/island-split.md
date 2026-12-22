# The Island's split level and the "+N" chip

Lane 4. Design: Figma "Island 2.0" 729:74138, Level=Split (729:74122) and Level=Compact State=Three live (728:113220), motion note 730:78015. Behaviour: docs/island-2.md on the `spec-island-2` branch. Builds on docs/island-hover.md and docs/island-panel.md.

## What it does

What stays live is music, a running timer, the next event and Do Not Disturb. A plug-in, a launch and Timer done pass by in seconds and take the whole Island while they show.

- **One live**: the pill, as before.
- **Two live**: two capsules side by side, 6 apart, each with the state's shortest form. The one that became live first is on the left, the newer one on the right.
  - Music: the cover and the bars. Timer: the time left. Next event: "In 12 min". Do Not Disturb: its icon.
  - When one ends, they merge back into one pill.
- **Three or more live**: the pill shows the most urgent one and a chip with how many more: "+2".
- **Hovering** two capsules, or a pill with a chip, opens the panel instead of the hover level: it has them all. It closes when the pointer has left, like the hover level. A click turns it into the full panel that stays.
- Both capsules take the pointer. The gap between them does not.
- Narrator hears both states of a split, and "and 2 more live" for the chip.

## How it is built

`src/island/Island.tsx` and `Island.css` only. No change to the window, and nothing new is asked of the lead: the page already tells the core which parts take the pointer, and now gives it both capsules.

- The surface becomes the left capsule and moves left of the centre by transform. The second capsule is a pill of its own, made of two halves.
- **Split** (spring 340/34): the second capsule comes out of the first one's right end as a circle and grows to its width while the first narrows. Its content fades in from 80 ms.
- **Merge** (spring 380/37): the second capsule's content fades out, then it goes back into the seam and the first widens. The pill's content returns from 140 ms.
- **Reduced motion**: the second capsule fades in or out at its size. The first cross-fades between its two shapes.
- Both capsules move by whole screen pixels, so the seam inside each never shows.

## Measured

In Chromium with a fake core: split and three live in both tones, music with Do Not Disturb, music with an event, and frames of the split and the merge. No seam, no flash.

## Decisions

- With three or more live, the pill shows the most urgent one (the order in docs/island-2.md, section 2). Section 3 says "the newest". The urgent one keeps an event about to start on top.
- Hovering a split opens the panel. The spec says so for three or more and says nothing for two. The panel has both states with their controls.
- Do Not Disturb counts as live, so music with Do Not Disturb on is a split.

## The gap, checked on Windows

The 6 px between the two capsules is not the Island's: a press there must reach the window behind. The core guards it like the rest of the Island's window (docs/island-hover.md). The full tier's "Island pointer" job checks it on a real desktop with `-Gap` (the patch in the PR's description adds it to `scripts/ci/island-pointer.ps1`): at rest, as the pointer passes from a capsule into the gap, and the same with the core deaf to the page. The core logs where the capsules are when that changes (`island: surface spans=[...]`), which is what the script aims by. Like the rest of that script it is written blind and has not run.
