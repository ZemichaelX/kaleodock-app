# Widget layout rules (Kaleo Dock)

Strict spec, tightened 2026-12-08 (round 19) for rings, visuals, text stacks and header chips. Sizes S, M and L. The same spec is drawn in Figma: Foundations page, section "Widget spacing" (blocks "Rules" and "Visuals and text stacks").

## Three slots
- Header, pinned to the top: 16 to 20 px Fluent icon, Text/Label title, at most one chip on the right.
- Body, right under the header, aligned to the top. It fills the height, so spare space collects at its bottom as one calm area.
- Footer, pinned to the bottom: caption, chips or controls. Optional.
- Rows are never spread with space-between.

## Per size
| Size | Tile | Inset | Header to body | Inside the body | Hero | Value in a ring | Phrase as hero | Ring, gauge, dial |
|---|---|---|---|---|---|---|---|---|
| S | 164 x 164 | 16 | 12 | 8 | Display/L 36 | Display/M 26 | Display/S 18 | 88 |
| M | 344 x 164 | 16 | 12 | 8 | Display/L 36 | Display/M 26 | Display/S 18 | 88 |
| L | 344 x 344 | 16 | 16 | 12 | Display/XL 48 | Display/L 36 | Display/M 26 | 120 |

- Inset is measured from the outer edge. The 1 px rim sits inside the tile, so content starts at 17.
- Nothing comes closer than 16 to the glass edge. Art that bleeds is clipped by a frame that keeps the inset.
- Dock tiles follow the dock sheet, not this table.

## Gap scale: 0, 4, 8, 12, 16, 24, 32. Nothing else.
- 0 only for a label stacked over a small value. A label over a hero value gets 4. A caption over a value with a tall glyph ($, #) gets 8.
- The header-to-body gap is never smaller than any gap inside the body.

## Hero
- One hero style per size.
- Phrase as hero: three or more words, or a phrase that needs two lines, uses the phrase style.

## Visuals and text stacks
- Rings, gauges and dials: 88 at S and M, 120 at L, in every widget.
- A ring sits at least 12 below the header (16 at L) and 16 above the bottom edge.
- Every visual (ring, art, map, chart) keeps the header gap, measured from its painted edge, strokes and shadows included.
- The value in a ring uses the ring style. A time like 18:24 that doesn't fit drops to Display/S 18.
- A text stack beside a ring or image: title to caption 4, caption to the next row 8 or more. The stack is centred on the visual's vertical centre. Repeated title and caption pairs are 4 inside each pair and 8 between pairs.
- Chips under text get 8 above them, never 4.
- At most one chip in the header. When the Coming soon pill shows, the data chip is hidden ("Header chip" off).
- At S a ring stands alone: a caption under it moves inside the ring (Trip: "$1,240") or is left out (Countdown, Focus blocks, Word count goal, Sleep timer, Breathing).
- Subscriptions: M footer "Total $81.47 a month, 5 active"; L hero line "$81.47 a month, 5 active". Linear L shows 3 tickets.

## Spare space
One more fact, a bigger hero, or one calm area at the bottom of the body. Never decoration, never repeated data.

## Type ramp
11, 12, 13, 14, 18, 26, 36, 48, 64. Funnel Display and Funnel Sans only, plus the code exception.

## Written exceptions
- Clock, Date, Analog clock, World clock: Display/Hero 64 or a dial.
- Calculator: the result keeps a larger size.
- Word of the day: set as a type specimen.
- Headphone battery, Device batteries: several small rings in one tile.
- Chart row (Steps, Sleep, Water, Network speed, Stripe revenue, Sunrise and sunset, Week number): number and chart sit on the chart baseline; the calm area sits above them.
- Code text: JetBrains Mono for ports, hashes, regex, JSON and terminal lines (approved by the owner).

## Sample data
Ticket ids use Fieldnote's prefix FN- everywhere (Linear, Jira). GitHub uses #numbers. No KAL- or KD-.

## Detail view
The widget shows at its true S, M or L size, scaled uniformly, never stretched.

## Figma audits
Round 18: 3,606 variants, 3,590 failed before, 0 after. Round 19: 3,846 variants, 766 + 384 failed before, 0 after.
