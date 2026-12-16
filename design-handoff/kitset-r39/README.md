# Kaleo Dock - Kitset handoff (round 39)

From Figma z9CWaJptH31WsgsGn3m8hi, Kitset section 980:2887. Kitset library: l22S10rZlGrcU3TljN8u59.

## What's in here
- `svg/` - 1,701 SVGs: 189 icons x 3 styles (line, solid, twotone) x 3 sizes (16, 20, 24).
  - 183 icons are used somewhere in the file.
  - 6 more are included because the mapping, the tray states or the weather set need them: battery, bluetooth-off, location-arrow, file-pdf, cloud-sun-snow and cloud-moon-rain.
  - Every style is exported for every icon, so a later style switch needs no new export. `mapping.json` says which style to use where.
- `mapping.json` - Fluent name to Kitset name and style (184 entries), the tray state list and the style rules. No entry is a placeholder.
- `clock-tile.tokens.json` - dock clock tile: Text/Caps, Display/S, layout, and the hover and open states (open ring).

## File names
`kitset-<name>-<style>-<size>.svg`, for example `kitset-wifi-2-twotone-20.svg`.

## Drawing rules
- Strokes stay strokes; nothing is outlined. The stroke is 1.25 at 16 and 1.5 at 20 and 24, with round caps and joins.
- Dots are round-cap strokes at 2x the line weight: 2.5 at 16, 3 at 20 and 24.
- Every path uses `currentColor`. Set `color` to `var(--kd-icon-color)`.
- Open tray tiles use page/raised with a 2 px accent/tile ring, so the glyph stays in `--kd-icon-color` there too.
- Twotone level icons (Wi-Fi, volume) are always ink, never accent. The light layer is a `<g opacity="0.5">` around `currentColor` paths, and the full outline is always drawn.
- Line: a few line icons have a built-in light part at 0.5, for example the battery bodies. Keep it.
- file-pdf is for 20 px and up. Its PDF letters blur at 16, so 16 px uses file-text. `mapping.json` lists both under "Document pdf".

## New since round 38
The 12 placeholders are gone. Each Fluent name now maps to its own Kitset icon:

| Fluent | Kitset | Where |
|---|---|---|
| Tray item add | tray-add | File shelf |
| Document pdf | file-pdf (20, 24), file-text (16) | File shelf rows |
| Globe clock | globe-clock | World clock |
| Weather fog | cloud-fog | Weather alerts |
| Weather rain showers day | cloud-sun-rain | Weather and 5-day forecast, Tuesday |
| Water | water | Tides, Water |
| Ram | memory | Memory |
| Arrow sync, Arrow sync circle | sync | Windows Update, Uptime "Restart pending" chip |
| Currency dollar euro | currency-exchange | Currency converter |
| Window wrench | restore-point | Search, Restore points |
| Text word count | word-count | Word count goal |
| Person standing | person-standing | Stand up |

cloud-sun and cloud-moon are redrawn for small sizes. inbox, text and user are no longer used, so they're not in this export.
