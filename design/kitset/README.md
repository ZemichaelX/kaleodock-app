# Kaleo Dock - Kitset handoff (round 42)

From Figma z9CWaJptH31WsgsGn3m8hi (Kitset section 980:2887) and the Kitset library l22S10rZlGrcU3TljN8u59.

## What's in here
- `svg/` - 2,070 SVGs: 230 icons x 3 styles (line, solid, twotone) x 3 sizes (16, 20, 24).
- `mapping.json` - 234 Fluent names. Site entries have `site_name`, `site_sizes` and `round` (40, or 42 for the three below). No entry is a placeholder.
- `clock-tile.tokens.json` - unchanged from round 39.

## Changed in round 42
- Redrawn after the library's keyline pass (same file names, replace the old files): bed, chats, cloud-sun, cloud-sun-rain, cloud-sun-snow, copy, devices, image, note, scan, sunrise, wind. copy is back to its approved drawing.
- New, replacing the round 40 stand-ins:
  - FPS 120 -> `fps` (was gauge)
  - PinOff -> `pin-off` (was pin)
  - TemperatureDegreeCelsius -> `temperature-celsius` (was temperature)
- Everything else is unchanged from round 40.

## File names
`kitset-<name>-<style>-<size>.svg`, for example `kitset-arrow-left-line-16.svg`.

## Drawing rules
- Strokes stay strokes; nothing is outlined. 1.25 at 16, 1.5 at 20 and 24, round caps and joins. Dots are 2x the line stroke.
- Every path uses `currentColor`. Set `color` to `var(--kd-icon-color)`.
- Open tray tiles use page/raised with a 2 px accent/tile ring, so glyphs stay in `--kd-icon-color`. Twotone level icons are always ink.

## Sizes below 16 and at 18
- 12, 13, 14: use the 16 file and keep the stroke at 1.25 px on screen. Set `stroke-width` in the file to 1.25 x 16 / size: 1.667 at 12, 1.538 at 13, 1.429 at 14. Double it for dots.
- 18: use the 20 file and keep 1.5 px on screen: `stroke-width` 1.667.
- Scaling without this drops the stroke to 0.94 px at 12, which reads grey next to 11 to 13 px text.
- Dense glyphs crowd below 14 with either stroke: ListBar at 12, CalendarLtr at 12, Grid at 14. Draw those at 16 where the layout allows.

## Site icons added in round 40

| Site name | Kitset | Sizes the site draws: file to use |
|---|---|---|
| ArrowLeft | arrow-left | 14: 16 (stroke-width 1.429), 16: 16, 20: 20 |
| ArrowShuffle | shuffle | 16: 16 |
| ArrowSort | arrow-up-down | 20: 20 |
| ArrowSortDownLines | sort-descending | 16: 16 |
| Board filled | kanban (solid) | 24: 24 |
| BrightnessLow | sun-low | 16: 16 |
| CalendarLtr | calendar | 12: 16 (stroke-width 1.667), 16: 16 |
| CalendarToday | calendar-today | 16: 16 |
| CellularData1 | signal | 13: 16 (stroke-width 1.538) |
| Chat filled | chat (solid) | 24: 24 |
| ChevronDown | chevron-down | 12: 16 (stroke-width 1.667), 16: 16 |
| Circle | circle | 16: 16 |
| ClipboardPaste | clipboard | 20: 20 |
| ClipboardTextLtr | clipboard-list | 16: 16 |
| Comment | comment | 16: 16 |
| Cursor | cursor | 16: 16 |
| Cut | scissors | 20: 20 |
| DesignIdeas filled | magic-wand (solid) | 24: 24 |
| DocumentText | file-text | 16: 16, 20: 20 |
| ErrorCircle | alert-circle | 13: 16 (stroke-width 1.538) |
| Filter | filter | 12: 16 (stroke-width 1.667) |
| Folder | folder | 16: 16, 24: 24 |
| FPS 120 | fps | 20: 20 |
| Frame | frame | 16: 16 |
| Grid | grid | 14: 16 (stroke-width 1.429), 20: 20, 24: 24 |
| Heart filled | heart (solid) | 14: 16 (stroke-width 1.429) |
| Info | info | 16: 16 |
| ListBar | list | 12: 16 (stroke-width 1.667), 14: 16 (stroke-width 1.429) |
| LockOpen | lock-open | 12: 16 (stroke-width 1.667) |
| MoreHorizontal | more-horizontal | 14: 16 (stroke-width 1.429), 16: 16, 20: 20 |
| MusicNote2 filled | music (solid) | 24: 24 |
| Notebook filled | notebook (solid) | 24: 24 |
| Pen | edit | 16: 16 |
| PinOff | pin-off | 16: 16 |
| PuzzlePiece | puzzle | 20: 20 |
| QuestionCircle | help | 18: 20 (stroke-width 1.667) |
| Rename | text-cursor | 20: 20 |
| Shapes | shapes | 16: 16 |
| Share | share | 16: 16, 20: 20 |
| SpeakerMute | volume-off | 14: 16 (stroke-width 1.429) |
| SplitVertical | sidebar-left | 14: 16 (stroke-width 1.429) |
| Square | checkbox-blank | 16: 16 |
| TaskListSquareLtr | list-check | 16: 16 |
| TemperatureDegreeCelsius | temperature-celsius | 16: 16 |
| TextFont | font | 16: 16 |
| TextT | text | 16: 16 |
| VehicleBus | bus | 16: 16 |
| WeatherSnow | cloud-snow | 20: 20 |
| WeatherThunderstorm | cloud-lightning | 20: 20 |
| WindowConsole | terminal | 20: 20 |

