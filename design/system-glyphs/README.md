# Kaleo - F - System glyphs (revision 2)

Our own glyphs for the dock tray, Control Center, Island and the site docks. They replace the old tray icons and the Fluent icons that showed system status. Fluent UI System Icons stay everywhere else (menus, Settings, widgets).

Same zip for the App Builder and the Site Builder. Revision 2 adds the Tray weight for the dock tray.

## Two weights

| Weight | Where | Stroke | Folder |
|---|---|---|---|
| Tray | Dock tray only: the system tiles in the dock (battery, Wi-Fi, sound, notifications, privacy), horizontal and vertical, app and site | 1.25 px at 16, 1.5 px at 20, 1.75 px at 24 | `svg/<tone>/<size>-tray/` |
| Regular | Control Center, Island, Smart moments, flyouts, anywhere else a system glyph sits next to Fluent icons | 1 px at 16 and 20, 1.5 px at 24 (the Fluent UI System Icons weights) | `svg/<tone>/<size>/` |

Tray weight differences, besides the stroke:
- Battery: the level fill is bigger and sits 0.75 px inside the outline, so it reads as one solid shape.
- Wi-Fi: four solid fan segments, as in the Windows 11 tray. Active segments full ink, inactive at 35%. Off is the dim fan with a solid slash.
- Speaker: solid body, 1.5 px waves with clear gaps. Unused waves at 35%.
- Everything else (headphones, bell, Bluetooth, mic, Ethernet, airplane, night light) is the Regular drawing at the heavier stroke.

The dock tray draws at 20 px in a 40 px tile. At 125% and 150% display scaling use the 24 Tray file, or the 20 scaled by the system; never the 16 (that one is for the smaller site docks).

## How they are drawn
- Fluent UI System Icons grid, round caps and joins, 2.5 px box corners at 20.
- Every stroke is outlined, so each SVG is plain filled paths. No strokes, no transforms.
- Straight edges sit on the pixel grid at each size.

## Layers and colours
Each SVG has up to four paths, marked with `data-layer`:

| Layer | What it is | Token | Light | Dark |
|---|---|---|---|---|
| ink | The glyph | ink/primary (`--kd-ink-primary`) | #16181B | #F4F1EA |
| dim | Unused Wi-Fi segments and speaker waves, the Wi-Fi off fan, at 35% of ink (`fill-opacity="0.35"`) | ink/primary | #16181B at 35% | #F4F1EA at 35% |
| warn | Battery level at 20 | state/warn (`--kd-state-warn`) | #6A4208 | #FFD38A |
| crit | Battery level at 10 | state/down (`--kd-state-down`) | #9A2B18 | #FFAD9E |

On a selected or open tile (accent/tile), paint ink and dim with accent/on-tile, the same as text on that tile. In the dock battery tile, the low and critical fills use level/low and level/critical, as the Figma tile does.

## Which tone folder
- `svg/currentColor/`: for inline SVG in the app and the site. Ink and dim follow CSS `color`. Warn and crit use `var(--kd-state-warn)` and `var(--kd-state-down)` with the Light values as fallback. Use this one by default.
- `svg/Light/` and `svg/Dark/`: the same glyphs with fixed colours, for places that cannot style an SVG (an `<img>`, a native image list).

## Picking the state at runtime
- Battery: round the level to the nearest 10. 100 to 30 use the plain level files. 20 is `20-low`, 10 is `10-critical`, 0 is `0`. While charging use `charging-<level>` (no warning colour while charging). Battery saver on: `saver`.
- Wi-Fi: 4 bars from 75% signal quality, 3 from 50%, 2 from 25%, 1 below that. `0` (all dim) while searching with no network. `off` when the radio is off. While connecting, show `1`.
- Ethernet only: `ethernet-connected`.
- Speaker: `0` at 0% volume, `1` from 1 to 49%, `2` from 50%. Muted: `mute`. Output on headphones: `headphones-default`.
- Bell: `default`. Do not disturb on: `off` (the tray tile and the Control Center tile both use it). `badge-slot` is the bell with a notch for a small dot badge at its top right (badge radius 3 at 20 px, centred at 15.5, 4.5). The tray count badge does not need the slot.
- Bluetooth `on` and `off`, Mic `on` and `off`, Airplane mode, Night light, Bolt (the charging mark next to a level number or ring).

## Figma
- File z9CWaJptH31WsgsGn3m8hi.
- Component set "System glyph" 910:3603 on Foundations, section "System glyphs" 910:3203. Properties: Glyph, State, Size (16, 20, 24), Tone (Light, Dark), Weight (Regular, Tray). 540 variants.
- Dock tray before and after: section "Dock tray glyphs - before and after" 917:92685 on the App page. Old icons, round 1 (1 px) and Tray weight, Light, Dark and busy wall, 100% and 125%, zoomed 3x, plus a live-state row (weak Wi-Fi, low battery, muted).
- Control Center before and after: section "System glyphs - before and after" 915:48058.
- Tray weight is set on: every tray tile (Battery 424:22780, Wi-Fi 425:22690, Sound 425:22871, Tray notifications 463:27308, Tray privacy), the vertical dock, the site Scenes desk 142:5808 and Try it desk 145:6264 docks, and the dock in Home, Wallpapers, Home after launch and the Purchase pages.
- Regular weight stays on: Control Center 882:43423 and the site Control Center 135:1645, Island 2.0, Smart moments, flyouts.
- Not swapped on purpose: the "Windows 11 taskbar" 135:2307 on the site (it shows Windows itself) and the widgets (they keep Fluent).

## Glyphs and states

| Glyph | States |
|---|---|
| Battery | 100, 90, 80, 70, 60, 50, 40, 30, 20 low, 10 critical, 0, Charging 100, Charging 90, Charging 80, Charging 70, Charging 60, Charging 50, Charging 40, Charging 30, Charging 20, Charging 10, Charging 0, Saver |
| Wi-Fi | 4, 3, 2, 1, 0, Off |
| Ethernet | Connected |
| Speaker | 2, 1, 0, Mute |
| Headphones | Default |
| Bluetooth | On, Off |
| Bell | Default, Badge slot, Off |
| Airplane mode | Default |
| Night light | Default |
| Mic | On, Off |
| Bolt | Default |

## Every file (816)

| File | What it is |
|---|---|
| README.md | This file |
| manifest.json | Every glyph and state with its file paths per tone and size (files = Regular, trayFiles = Tray), the layer tokens and the Figma node IDs |
| preview-light.png | Regular weight, every glyph at 16, 20 and 24 on a light background, shown at 2x |
| preview-dark.png | Regular weight on a dark background |
| preview-tray-light.png | Tray weight, every glyph at 16, 20 and 24 on a light background, shown at 2x |
| preview-tray-dark.png | Tray weight on a dark background |
| svg/Light/16/kd-glyph-battery-100-16.svg | Battery - 100 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-100-16.svg | Battery - 100 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-100-16.svg | Battery - 100 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-100-20.svg | Battery - 100 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-100-20.svg | Battery - 100 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-100-20.svg | Battery - 100 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-100-24.svg | Battery - 100 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-100-24.svg | Battery - 100 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-100-24.svg | Battery - 100 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-100-16-tray.svg | Battery - 100 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-100-16-tray.svg | Battery - 100 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-100-16-tray.svg | Battery - 100 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-100-20-tray.svg | Battery - 100 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-100-20-tray.svg | Battery - 100 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-100-20-tray.svg | Battery - 100 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-100-24-tray.svg | Battery - 100 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-100-24-tray.svg | Battery - 100 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-100-24-tray.svg | Battery - 100 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-90-16.svg | Battery - 90 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-90-16.svg | Battery - 90 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-90-16.svg | Battery - 90 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-90-20.svg | Battery - 90 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-90-20.svg | Battery - 90 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-90-20.svg | Battery - 90 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-90-24.svg | Battery - 90 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-90-24.svg | Battery - 90 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-90-24.svg | Battery - 90 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-90-16-tray.svg | Battery - 90 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-90-16-tray.svg | Battery - 90 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-90-16-tray.svg | Battery - 90 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-90-20-tray.svg | Battery - 90 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-90-20-tray.svg | Battery - 90 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-90-20-tray.svg | Battery - 90 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-90-24-tray.svg | Battery - 90 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-90-24-tray.svg | Battery - 90 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-90-24-tray.svg | Battery - 90 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-80-16.svg | Battery - 80 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-80-16.svg | Battery - 80 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-80-16.svg | Battery - 80 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-80-20.svg | Battery - 80 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-80-20.svg | Battery - 80 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-80-20.svg | Battery - 80 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-80-24.svg | Battery - 80 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-80-24.svg | Battery - 80 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-80-24.svg | Battery - 80 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-80-16-tray.svg | Battery - 80 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-80-16-tray.svg | Battery - 80 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-80-16-tray.svg | Battery - 80 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-80-20-tray.svg | Battery - 80 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-80-20-tray.svg | Battery - 80 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-80-20-tray.svg | Battery - 80 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-80-24-tray.svg | Battery - 80 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-80-24-tray.svg | Battery - 80 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-80-24-tray.svg | Battery - 80 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-70-16.svg | Battery - 70 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-70-16.svg | Battery - 70 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-70-16.svg | Battery - 70 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-70-20.svg | Battery - 70 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-70-20.svg | Battery - 70 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-70-20.svg | Battery - 70 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-70-24.svg | Battery - 70 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-70-24.svg | Battery - 70 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-70-24.svg | Battery - 70 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-70-16-tray.svg | Battery - 70 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-70-16-tray.svg | Battery - 70 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-70-16-tray.svg | Battery - 70 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-70-20-tray.svg | Battery - 70 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-70-20-tray.svg | Battery - 70 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-70-20-tray.svg | Battery - 70 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-70-24-tray.svg | Battery - 70 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-70-24-tray.svg | Battery - 70 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-70-24-tray.svg | Battery - 70 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-60-16.svg | Battery - 60 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-60-16.svg | Battery - 60 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-60-16.svg | Battery - 60 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-60-20.svg | Battery - 60 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-60-20.svg | Battery - 60 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-60-20.svg | Battery - 60 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-60-24.svg | Battery - 60 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-60-24.svg | Battery - 60 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-60-24.svg | Battery - 60 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-60-16-tray.svg | Battery - 60 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-60-16-tray.svg | Battery - 60 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-60-16-tray.svg | Battery - 60 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-60-20-tray.svg | Battery - 60 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-60-20-tray.svg | Battery - 60 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-60-20-tray.svg | Battery - 60 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-60-24-tray.svg | Battery - 60 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-60-24-tray.svg | Battery - 60 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-60-24-tray.svg | Battery - 60 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-50-16.svg | Battery - 50 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-50-16.svg | Battery - 50 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-50-16.svg | Battery - 50 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-50-20.svg | Battery - 50 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-50-20.svg | Battery - 50 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-50-20.svg | Battery - 50 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-50-24.svg | Battery - 50 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-50-24.svg | Battery - 50 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-50-24.svg | Battery - 50 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-50-16-tray.svg | Battery - 50 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-50-16-tray.svg | Battery - 50 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-50-16-tray.svg | Battery - 50 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-50-20-tray.svg | Battery - 50 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-50-20-tray.svg | Battery - 50 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-50-20-tray.svg | Battery - 50 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-50-24-tray.svg | Battery - 50 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-50-24-tray.svg | Battery - 50 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-50-24-tray.svg | Battery - 50 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-40-16.svg | Battery - 40 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-40-16.svg | Battery - 40 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-40-16.svg | Battery - 40 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-40-20.svg | Battery - 40 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-40-20.svg | Battery - 40 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-40-20.svg | Battery - 40 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-40-24.svg | Battery - 40 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-40-24.svg | Battery - 40 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-40-24.svg | Battery - 40 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-40-16-tray.svg | Battery - 40 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-40-16-tray.svg | Battery - 40 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-40-16-tray.svg | Battery - 40 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-40-20-tray.svg | Battery - 40 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-40-20-tray.svg | Battery - 40 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-40-20-tray.svg | Battery - 40 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-40-24-tray.svg | Battery - 40 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-40-24-tray.svg | Battery - 40 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-40-24-tray.svg | Battery - 40 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-30-16.svg | Battery - 30 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-30-16.svg | Battery - 30 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-30-16.svg | Battery - 30 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-30-20.svg | Battery - 30 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-30-20.svg | Battery - 30 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-30-20.svg | Battery - 30 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-30-24.svg | Battery - 30 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-30-24.svg | Battery - 30 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-30-24.svg | Battery - 30 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-30-16-tray.svg | Battery - 30 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-30-16-tray.svg | Battery - 30 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-30-16-tray.svg | Battery - 30 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-30-20-tray.svg | Battery - 30 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-30-20-tray.svg | Battery - 30 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-30-20-tray.svg | Battery - 30 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-30-24-tray.svg | Battery - 30 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-30-24-tray.svg | Battery - 30 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-30-24-tray.svg | Battery - 30 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-20-low-16.svg | Battery - 20 low - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-20-low-16.svg | Battery - 20 low - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-20-low-16.svg | Battery - 20 low - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-20-low-20.svg | Battery - 20 low - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-20-low-20.svg | Battery - 20 low - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-20-low-20.svg | Battery - 20 low - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-20-low-24.svg | Battery - 20 low - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-20-low-24.svg | Battery - 20 low - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-20-low-24.svg | Battery - 20 low - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-20-low-16-tray.svg | Battery - 20 low - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-20-low-16-tray.svg | Battery - 20 low - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-20-low-16-tray.svg | Battery - 20 low - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-20-low-20-tray.svg | Battery - 20 low - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-20-low-20-tray.svg | Battery - 20 low - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-20-low-20-tray.svg | Battery - 20 low - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-20-low-24-tray.svg | Battery - 20 low - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-20-low-24-tray.svg | Battery - 20 low - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-20-low-24-tray.svg | Battery - 20 low - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-10-critical-16.svg | Battery - 10 critical - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-10-critical-16.svg | Battery - 10 critical - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-10-critical-16.svg | Battery - 10 critical - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-10-critical-20.svg | Battery - 10 critical - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-10-critical-20.svg | Battery - 10 critical - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-10-critical-20.svg | Battery - 10 critical - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-10-critical-24.svg | Battery - 10 critical - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-10-critical-24.svg | Battery - 10 critical - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-10-critical-24.svg | Battery - 10 critical - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-10-critical-16-tray.svg | Battery - 10 critical - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-10-critical-16-tray.svg | Battery - 10 critical - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-10-critical-16-tray.svg | Battery - 10 critical - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-10-critical-20-tray.svg | Battery - 10 critical - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-10-critical-20-tray.svg | Battery - 10 critical - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-10-critical-20-tray.svg | Battery - 10 critical - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-10-critical-24-tray.svg | Battery - 10 critical - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-10-critical-24-tray.svg | Battery - 10 critical - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-10-critical-24-tray.svg | Battery - 10 critical - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-0-16.svg | Battery - 0 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-0-16.svg | Battery - 0 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-0-16.svg | Battery - 0 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-0-20.svg | Battery - 0 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-0-20.svg | Battery - 0 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-0-20.svg | Battery - 0 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-0-24.svg | Battery - 0 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-0-24.svg | Battery - 0 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-0-24.svg | Battery - 0 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-0-16-tray.svg | Battery - 0 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-0-16-tray.svg | Battery - 0 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-0-16-tray.svg | Battery - 0 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-0-20-tray.svg | Battery - 0 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-0-20-tray.svg | Battery - 0 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-0-20-tray.svg | Battery - 0 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-0-24-tray.svg | Battery - 0 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-0-24-tray.svg | Battery - 0 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-0-24-tray.svg | Battery - 0 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-100-16.svg | Battery - Charging 100 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-100-16.svg | Battery - Charging 100 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-100-16.svg | Battery - Charging 100 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-100-20.svg | Battery - Charging 100 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-100-20.svg | Battery - Charging 100 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-100-20.svg | Battery - Charging 100 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-100-24.svg | Battery - Charging 100 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-100-24.svg | Battery - Charging 100 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-100-24.svg | Battery - Charging 100 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-100-16-tray.svg | Battery - Charging 100 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-100-16-tray.svg | Battery - Charging 100 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-100-16-tray.svg | Battery - Charging 100 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-100-20-tray.svg | Battery - Charging 100 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-100-20-tray.svg | Battery - Charging 100 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-100-20-tray.svg | Battery - Charging 100 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-100-24-tray.svg | Battery - Charging 100 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-100-24-tray.svg | Battery - Charging 100 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-100-24-tray.svg | Battery - Charging 100 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-90-16.svg | Battery - Charging 90 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-90-16.svg | Battery - Charging 90 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-90-16.svg | Battery - Charging 90 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-90-20.svg | Battery - Charging 90 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-90-20.svg | Battery - Charging 90 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-90-20.svg | Battery - Charging 90 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-90-24.svg | Battery - Charging 90 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-90-24.svg | Battery - Charging 90 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-90-24.svg | Battery - Charging 90 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-90-16-tray.svg | Battery - Charging 90 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-90-16-tray.svg | Battery - Charging 90 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-90-16-tray.svg | Battery - Charging 90 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-90-20-tray.svg | Battery - Charging 90 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-90-20-tray.svg | Battery - Charging 90 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-90-20-tray.svg | Battery - Charging 90 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-90-24-tray.svg | Battery - Charging 90 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-90-24-tray.svg | Battery - Charging 90 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-90-24-tray.svg | Battery - Charging 90 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-80-16.svg | Battery - Charging 80 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-80-16.svg | Battery - Charging 80 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-80-16.svg | Battery - Charging 80 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-80-20.svg | Battery - Charging 80 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-80-20.svg | Battery - Charging 80 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-80-20.svg | Battery - Charging 80 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-80-24.svg | Battery - Charging 80 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-80-24.svg | Battery - Charging 80 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-80-24.svg | Battery - Charging 80 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-80-16-tray.svg | Battery - Charging 80 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-80-16-tray.svg | Battery - Charging 80 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-80-16-tray.svg | Battery - Charging 80 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-80-20-tray.svg | Battery - Charging 80 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-80-20-tray.svg | Battery - Charging 80 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-80-20-tray.svg | Battery - Charging 80 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-80-24-tray.svg | Battery - Charging 80 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-80-24-tray.svg | Battery - Charging 80 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-80-24-tray.svg | Battery - Charging 80 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-70-16.svg | Battery - Charging 70 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-70-16.svg | Battery - Charging 70 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-70-16.svg | Battery - Charging 70 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-70-20.svg | Battery - Charging 70 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-70-20.svg | Battery - Charging 70 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-70-20.svg | Battery - Charging 70 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-70-24.svg | Battery - Charging 70 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-70-24.svg | Battery - Charging 70 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-70-24.svg | Battery - Charging 70 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-70-16-tray.svg | Battery - Charging 70 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-70-16-tray.svg | Battery - Charging 70 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-70-16-tray.svg | Battery - Charging 70 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-70-20-tray.svg | Battery - Charging 70 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-70-20-tray.svg | Battery - Charging 70 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-70-20-tray.svg | Battery - Charging 70 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-70-24-tray.svg | Battery - Charging 70 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-70-24-tray.svg | Battery - Charging 70 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-70-24-tray.svg | Battery - Charging 70 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-60-16.svg | Battery - Charging 60 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-60-16.svg | Battery - Charging 60 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-60-16.svg | Battery - Charging 60 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-60-20.svg | Battery - Charging 60 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-60-20.svg | Battery - Charging 60 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-60-20.svg | Battery - Charging 60 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-60-24.svg | Battery - Charging 60 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-60-24.svg | Battery - Charging 60 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-60-24.svg | Battery - Charging 60 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-60-16-tray.svg | Battery - Charging 60 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-60-16-tray.svg | Battery - Charging 60 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-60-16-tray.svg | Battery - Charging 60 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-60-20-tray.svg | Battery - Charging 60 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-60-20-tray.svg | Battery - Charging 60 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-60-20-tray.svg | Battery - Charging 60 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-60-24-tray.svg | Battery - Charging 60 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-60-24-tray.svg | Battery - Charging 60 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-60-24-tray.svg | Battery - Charging 60 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-50-16.svg | Battery - Charging 50 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-50-16.svg | Battery - Charging 50 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-50-16.svg | Battery - Charging 50 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-50-20.svg | Battery - Charging 50 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-50-20.svg | Battery - Charging 50 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-50-20.svg | Battery - Charging 50 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-50-24.svg | Battery - Charging 50 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-50-24.svg | Battery - Charging 50 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-50-24.svg | Battery - Charging 50 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-50-16-tray.svg | Battery - Charging 50 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-50-16-tray.svg | Battery - Charging 50 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-50-16-tray.svg | Battery - Charging 50 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-50-20-tray.svg | Battery - Charging 50 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-50-20-tray.svg | Battery - Charging 50 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-50-20-tray.svg | Battery - Charging 50 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-50-24-tray.svg | Battery - Charging 50 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-50-24-tray.svg | Battery - Charging 50 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-50-24-tray.svg | Battery - Charging 50 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-40-16.svg | Battery - Charging 40 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-40-16.svg | Battery - Charging 40 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-40-16.svg | Battery - Charging 40 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-40-20.svg | Battery - Charging 40 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-40-20.svg | Battery - Charging 40 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-40-20.svg | Battery - Charging 40 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-40-24.svg | Battery - Charging 40 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-40-24.svg | Battery - Charging 40 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-40-24.svg | Battery - Charging 40 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-40-16-tray.svg | Battery - Charging 40 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-40-16-tray.svg | Battery - Charging 40 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-40-16-tray.svg | Battery - Charging 40 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-40-20-tray.svg | Battery - Charging 40 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-40-20-tray.svg | Battery - Charging 40 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-40-20-tray.svg | Battery - Charging 40 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-40-24-tray.svg | Battery - Charging 40 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-40-24-tray.svg | Battery - Charging 40 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-40-24-tray.svg | Battery - Charging 40 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-30-16.svg | Battery - Charging 30 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-30-16.svg | Battery - Charging 30 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-30-16.svg | Battery - Charging 30 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-30-20.svg | Battery - Charging 30 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-30-20.svg | Battery - Charging 30 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-30-20.svg | Battery - Charging 30 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-30-24.svg | Battery - Charging 30 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-30-24.svg | Battery - Charging 30 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-30-24.svg | Battery - Charging 30 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-30-16-tray.svg | Battery - Charging 30 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-30-16-tray.svg | Battery - Charging 30 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-30-16-tray.svg | Battery - Charging 30 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-30-20-tray.svg | Battery - Charging 30 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-30-20-tray.svg | Battery - Charging 30 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-30-20-tray.svg | Battery - Charging 30 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-30-24-tray.svg | Battery - Charging 30 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-30-24-tray.svg | Battery - Charging 30 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-30-24-tray.svg | Battery - Charging 30 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-20-16.svg | Battery - Charging 20 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-20-16.svg | Battery - Charging 20 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-20-16.svg | Battery - Charging 20 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-20-20.svg | Battery - Charging 20 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-20-20.svg | Battery - Charging 20 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-20-20.svg | Battery - Charging 20 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-20-24.svg | Battery - Charging 20 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-20-24.svg | Battery - Charging 20 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-20-24.svg | Battery - Charging 20 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-20-16-tray.svg | Battery - Charging 20 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-20-16-tray.svg | Battery - Charging 20 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-20-16-tray.svg | Battery - Charging 20 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-20-20-tray.svg | Battery - Charging 20 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-20-20-tray.svg | Battery - Charging 20 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-20-20-tray.svg | Battery - Charging 20 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-20-24-tray.svg | Battery - Charging 20 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-20-24-tray.svg | Battery - Charging 20 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-20-24-tray.svg | Battery - Charging 20 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-10-16.svg | Battery - Charging 10 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-10-16.svg | Battery - Charging 10 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-10-16.svg | Battery - Charging 10 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-10-20.svg | Battery - Charging 10 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-10-20.svg | Battery - Charging 10 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-10-20.svg | Battery - Charging 10 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-10-24.svg | Battery - Charging 10 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-10-24.svg | Battery - Charging 10 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-10-24.svg | Battery - Charging 10 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-10-16-tray.svg | Battery - Charging 10 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-10-16-tray.svg | Battery - Charging 10 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-10-16-tray.svg | Battery - Charging 10 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-10-20-tray.svg | Battery - Charging 10 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-10-20-tray.svg | Battery - Charging 10 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-10-20-tray.svg | Battery - Charging 10 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-10-24-tray.svg | Battery - Charging 10 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-10-24-tray.svg | Battery - Charging 10 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-10-24-tray.svg | Battery - Charging 10 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-charging-0-16.svg | Battery - Charging 0 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-charging-0-16.svg | Battery - Charging 0 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-charging-0-16.svg | Battery - Charging 0 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-charging-0-20.svg | Battery - Charging 0 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-charging-0-20.svg | Battery - Charging 0 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-charging-0-20.svg | Battery - Charging 0 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-charging-0-24.svg | Battery - Charging 0 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-charging-0-24.svg | Battery - Charging 0 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-charging-0-24.svg | Battery - Charging 0 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-charging-0-16-tray.svg | Battery - Charging 0 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-charging-0-16-tray.svg | Battery - Charging 0 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-charging-0-16-tray.svg | Battery - Charging 0 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-charging-0-20-tray.svg | Battery - Charging 0 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-charging-0-20-tray.svg | Battery - Charging 0 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-charging-0-20-tray.svg | Battery - Charging 0 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-charging-0-24-tray.svg | Battery - Charging 0 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-charging-0-24-tray.svg | Battery - Charging 0 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-charging-0-24-tray.svg | Battery - Charging 0 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-battery-saver-16.svg | Battery - Saver - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-battery-saver-16.svg | Battery - Saver - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-battery-saver-16.svg | Battery - Saver - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-battery-saver-20.svg | Battery - Saver - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-battery-saver-20.svg | Battery - Saver - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-battery-saver-20.svg | Battery - Saver - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-battery-saver-24.svg | Battery - Saver - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-battery-saver-24.svg | Battery - Saver - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-battery-saver-24.svg | Battery - Saver - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-battery-saver-16-tray.svg | Battery - Saver - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-battery-saver-16-tray.svg | Battery - Saver - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-battery-saver-16-tray.svg | Battery - Saver - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-battery-saver-20-tray.svg | Battery - Saver - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-battery-saver-20-tray.svg | Battery - Saver - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-battery-saver-20-tray.svg | Battery - Saver - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-battery-saver-24-tray.svg | Battery - Saver - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-battery-saver-24-tray.svg | Battery - Saver - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-battery-saver-24-tray.svg | Battery - Saver - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-wi-fi-4-16.svg | Wi-Fi - 4 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-wi-fi-4-16.svg | Wi-Fi - 4 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-wi-fi-4-16.svg | Wi-Fi - 4 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-wi-fi-4-20.svg | Wi-Fi - 4 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-wi-fi-4-20.svg | Wi-Fi - 4 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-wi-fi-4-20.svg | Wi-Fi - 4 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-wi-fi-4-24.svg | Wi-Fi - 4 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-wi-fi-4-24.svg | Wi-Fi - 4 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-wi-fi-4-24.svg | Wi-Fi - 4 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-wi-fi-4-16-tray.svg | Wi-Fi - 4 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-wi-fi-4-16-tray.svg | Wi-Fi - 4 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-wi-fi-4-16-tray.svg | Wi-Fi - 4 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-wi-fi-4-20-tray.svg | Wi-Fi - 4 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-wi-fi-4-20-tray.svg | Wi-Fi - 4 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-wi-fi-4-20-tray.svg | Wi-Fi - 4 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-wi-fi-4-24-tray.svg | Wi-Fi - 4 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-wi-fi-4-24-tray.svg | Wi-Fi - 4 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-wi-fi-4-24-tray.svg | Wi-Fi - 4 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-wi-fi-3-16.svg | Wi-Fi - 3 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-wi-fi-3-16.svg | Wi-Fi - 3 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-wi-fi-3-16.svg | Wi-Fi - 3 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-wi-fi-3-20.svg | Wi-Fi - 3 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-wi-fi-3-20.svg | Wi-Fi - 3 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-wi-fi-3-20.svg | Wi-Fi - 3 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-wi-fi-3-24.svg | Wi-Fi - 3 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-wi-fi-3-24.svg | Wi-Fi - 3 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-wi-fi-3-24.svg | Wi-Fi - 3 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-wi-fi-3-16-tray.svg | Wi-Fi - 3 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-wi-fi-3-16-tray.svg | Wi-Fi - 3 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-wi-fi-3-16-tray.svg | Wi-Fi - 3 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-wi-fi-3-20-tray.svg | Wi-Fi - 3 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-wi-fi-3-20-tray.svg | Wi-Fi - 3 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-wi-fi-3-20-tray.svg | Wi-Fi - 3 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-wi-fi-3-24-tray.svg | Wi-Fi - 3 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-wi-fi-3-24-tray.svg | Wi-Fi - 3 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-wi-fi-3-24-tray.svg | Wi-Fi - 3 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-wi-fi-2-16.svg | Wi-Fi - 2 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-wi-fi-2-16.svg | Wi-Fi - 2 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-wi-fi-2-16.svg | Wi-Fi - 2 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-wi-fi-2-20.svg | Wi-Fi - 2 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-wi-fi-2-20.svg | Wi-Fi - 2 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-wi-fi-2-20.svg | Wi-Fi - 2 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-wi-fi-2-24.svg | Wi-Fi - 2 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-wi-fi-2-24.svg | Wi-Fi - 2 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-wi-fi-2-24.svg | Wi-Fi - 2 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-wi-fi-2-16-tray.svg | Wi-Fi - 2 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-wi-fi-2-16-tray.svg | Wi-Fi - 2 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-wi-fi-2-16-tray.svg | Wi-Fi - 2 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-wi-fi-2-20-tray.svg | Wi-Fi - 2 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-wi-fi-2-20-tray.svg | Wi-Fi - 2 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-wi-fi-2-20-tray.svg | Wi-Fi - 2 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-wi-fi-2-24-tray.svg | Wi-Fi - 2 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-wi-fi-2-24-tray.svg | Wi-Fi - 2 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-wi-fi-2-24-tray.svg | Wi-Fi - 2 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-wi-fi-1-16.svg | Wi-Fi - 1 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-wi-fi-1-16.svg | Wi-Fi - 1 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-wi-fi-1-16.svg | Wi-Fi - 1 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-wi-fi-1-20.svg | Wi-Fi - 1 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-wi-fi-1-20.svg | Wi-Fi - 1 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-wi-fi-1-20.svg | Wi-Fi - 1 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-wi-fi-1-24.svg | Wi-Fi - 1 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-wi-fi-1-24.svg | Wi-Fi - 1 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-wi-fi-1-24.svg | Wi-Fi - 1 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-wi-fi-1-16-tray.svg | Wi-Fi - 1 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-wi-fi-1-16-tray.svg | Wi-Fi - 1 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-wi-fi-1-16-tray.svg | Wi-Fi - 1 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-wi-fi-1-20-tray.svg | Wi-Fi - 1 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-wi-fi-1-20-tray.svg | Wi-Fi - 1 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-wi-fi-1-20-tray.svg | Wi-Fi - 1 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-wi-fi-1-24-tray.svg | Wi-Fi - 1 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-wi-fi-1-24-tray.svg | Wi-Fi - 1 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-wi-fi-1-24-tray.svg | Wi-Fi - 1 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-wi-fi-0-16.svg | Wi-Fi - 0 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-wi-fi-0-16.svg | Wi-Fi - 0 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-wi-fi-0-16.svg | Wi-Fi - 0 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-wi-fi-0-20.svg | Wi-Fi - 0 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-wi-fi-0-20.svg | Wi-Fi - 0 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-wi-fi-0-20.svg | Wi-Fi - 0 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-wi-fi-0-24.svg | Wi-Fi - 0 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-wi-fi-0-24.svg | Wi-Fi - 0 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-wi-fi-0-24.svg | Wi-Fi - 0 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-wi-fi-0-16-tray.svg | Wi-Fi - 0 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-wi-fi-0-16-tray.svg | Wi-Fi - 0 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-wi-fi-0-16-tray.svg | Wi-Fi - 0 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-wi-fi-0-20-tray.svg | Wi-Fi - 0 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-wi-fi-0-20-tray.svg | Wi-Fi - 0 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-wi-fi-0-20-tray.svg | Wi-Fi - 0 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-wi-fi-0-24-tray.svg | Wi-Fi - 0 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-wi-fi-0-24-tray.svg | Wi-Fi - 0 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-wi-fi-0-24-tray.svg | Wi-Fi - 0 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-wi-fi-off-16.svg | Wi-Fi - Off - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-wi-fi-off-16.svg | Wi-Fi - Off - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-wi-fi-off-16.svg | Wi-Fi - Off - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-wi-fi-off-20.svg | Wi-Fi - Off - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-wi-fi-off-20.svg | Wi-Fi - Off - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-wi-fi-off-20.svg | Wi-Fi - Off - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-wi-fi-off-24.svg | Wi-Fi - Off - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-wi-fi-off-24.svg | Wi-Fi - Off - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-wi-fi-off-24.svg | Wi-Fi - Off - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-wi-fi-off-16-tray.svg | Wi-Fi - Off - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-wi-fi-off-16-tray.svg | Wi-Fi - Off - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-wi-fi-off-16-tray.svg | Wi-Fi - Off - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-wi-fi-off-20-tray.svg | Wi-Fi - Off - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-wi-fi-off-20-tray.svg | Wi-Fi - Off - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-wi-fi-off-20-tray.svg | Wi-Fi - Off - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-wi-fi-off-24-tray.svg | Wi-Fi - Off - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-wi-fi-off-24-tray.svg | Wi-Fi - Off - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-wi-fi-off-24-tray.svg | Wi-Fi - Off - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-ethernet-connected-16.svg | Ethernet - Connected - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-ethernet-connected-16.svg | Ethernet - Connected - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-ethernet-connected-16.svg | Ethernet - Connected - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-ethernet-connected-20.svg | Ethernet - Connected - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-ethernet-connected-20.svg | Ethernet - Connected - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-ethernet-connected-20.svg | Ethernet - Connected - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-ethernet-connected-24.svg | Ethernet - Connected - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-ethernet-connected-24.svg | Ethernet - Connected - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-ethernet-connected-24.svg | Ethernet - Connected - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-ethernet-connected-16-tray.svg | Ethernet - Connected - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-ethernet-connected-16-tray.svg | Ethernet - Connected - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-ethernet-connected-16-tray.svg | Ethernet - Connected - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-ethernet-connected-20-tray.svg | Ethernet - Connected - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-ethernet-connected-20-tray.svg | Ethernet - Connected - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-ethernet-connected-20-tray.svg | Ethernet - Connected - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-ethernet-connected-24-tray.svg | Ethernet - Connected - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-ethernet-connected-24-tray.svg | Ethernet - Connected - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-ethernet-connected-24-tray.svg | Ethernet - Connected - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-speaker-2-16.svg | Speaker - 2 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-speaker-2-16.svg | Speaker - 2 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-speaker-2-16.svg | Speaker - 2 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-speaker-2-20.svg | Speaker - 2 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-speaker-2-20.svg | Speaker - 2 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-speaker-2-20.svg | Speaker - 2 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-speaker-2-24.svg | Speaker - 2 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-speaker-2-24.svg | Speaker - 2 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-speaker-2-24.svg | Speaker - 2 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-speaker-2-16-tray.svg | Speaker - 2 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-speaker-2-16-tray.svg | Speaker - 2 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-speaker-2-16-tray.svg | Speaker - 2 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-speaker-2-20-tray.svg | Speaker - 2 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-speaker-2-20-tray.svg | Speaker - 2 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-speaker-2-20-tray.svg | Speaker - 2 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-speaker-2-24-tray.svg | Speaker - 2 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-speaker-2-24-tray.svg | Speaker - 2 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-speaker-2-24-tray.svg | Speaker - 2 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-speaker-1-16.svg | Speaker - 1 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-speaker-1-16.svg | Speaker - 1 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-speaker-1-16.svg | Speaker - 1 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-speaker-1-20.svg | Speaker - 1 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-speaker-1-20.svg | Speaker - 1 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-speaker-1-20.svg | Speaker - 1 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-speaker-1-24.svg | Speaker - 1 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-speaker-1-24.svg | Speaker - 1 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-speaker-1-24.svg | Speaker - 1 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-speaker-1-16-tray.svg | Speaker - 1 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-speaker-1-16-tray.svg | Speaker - 1 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-speaker-1-16-tray.svg | Speaker - 1 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-speaker-1-20-tray.svg | Speaker - 1 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-speaker-1-20-tray.svg | Speaker - 1 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-speaker-1-20-tray.svg | Speaker - 1 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-speaker-1-24-tray.svg | Speaker - 1 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-speaker-1-24-tray.svg | Speaker - 1 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-speaker-1-24-tray.svg | Speaker - 1 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-speaker-0-16.svg | Speaker - 0 - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-speaker-0-16.svg | Speaker - 0 - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-speaker-0-16.svg | Speaker - 0 - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-speaker-0-20.svg | Speaker - 0 - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-speaker-0-20.svg | Speaker - 0 - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-speaker-0-20.svg | Speaker - 0 - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-speaker-0-24.svg | Speaker - 0 - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-speaker-0-24.svg | Speaker - 0 - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-speaker-0-24.svg | Speaker - 0 - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-speaker-0-16-tray.svg | Speaker - 0 - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-speaker-0-16-tray.svg | Speaker - 0 - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-speaker-0-16-tray.svg | Speaker - 0 - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-speaker-0-20-tray.svg | Speaker - 0 - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-speaker-0-20-tray.svg | Speaker - 0 - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-speaker-0-20-tray.svg | Speaker - 0 - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-speaker-0-24-tray.svg | Speaker - 0 - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-speaker-0-24-tray.svg | Speaker - 0 - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-speaker-0-24-tray.svg | Speaker - 0 - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-speaker-mute-16.svg | Speaker - Mute - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-speaker-mute-16.svg | Speaker - Mute - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-speaker-mute-16.svg | Speaker - Mute - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-speaker-mute-20.svg | Speaker - Mute - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-speaker-mute-20.svg | Speaker - Mute - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-speaker-mute-20.svg | Speaker - Mute - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-speaker-mute-24.svg | Speaker - Mute - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-speaker-mute-24.svg | Speaker - Mute - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-speaker-mute-24.svg | Speaker - Mute - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-speaker-mute-16-tray.svg | Speaker - Mute - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-speaker-mute-16-tray.svg | Speaker - Mute - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-speaker-mute-16-tray.svg | Speaker - Mute - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-speaker-mute-20-tray.svg | Speaker - Mute - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-speaker-mute-20-tray.svg | Speaker - Mute - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-speaker-mute-20-tray.svg | Speaker - Mute - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-speaker-mute-24-tray.svg | Speaker - Mute - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-speaker-mute-24-tray.svg | Speaker - Mute - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-speaker-mute-24-tray.svg | Speaker - Mute - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-headphones-default-16.svg | Headphones - Default - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-headphones-default-16.svg | Headphones - Default - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-headphones-default-16.svg | Headphones - Default - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-headphones-default-20.svg | Headphones - Default - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-headphones-default-20.svg | Headphones - Default - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-headphones-default-20.svg | Headphones - Default - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-headphones-default-24.svg | Headphones - Default - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-headphones-default-24.svg | Headphones - Default - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-headphones-default-24.svg | Headphones - Default - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-headphones-default-16-tray.svg | Headphones - Default - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-headphones-default-16-tray.svg | Headphones - Default - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-headphones-default-16-tray.svg | Headphones - Default - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-headphones-default-20-tray.svg | Headphones - Default - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-headphones-default-20-tray.svg | Headphones - Default - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-headphones-default-20-tray.svg | Headphones - Default - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-headphones-default-24-tray.svg | Headphones - Default - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-headphones-default-24-tray.svg | Headphones - Default - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-headphones-default-24-tray.svg | Headphones - Default - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-bluetooth-on-16.svg | Bluetooth - On - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-bluetooth-on-16.svg | Bluetooth - On - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-bluetooth-on-16.svg | Bluetooth - On - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-bluetooth-on-20.svg | Bluetooth - On - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-bluetooth-on-20.svg | Bluetooth - On - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-bluetooth-on-20.svg | Bluetooth - On - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-bluetooth-on-24.svg | Bluetooth - On - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-bluetooth-on-24.svg | Bluetooth - On - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-bluetooth-on-24.svg | Bluetooth - On - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-bluetooth-on-16-tray.svg | Bluetooth - On - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-bluetooth-on-16-tray.svg | Bluetooth - On - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-bluetooth-on-16-tray.svg | Bluetooth - On - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-bluetooth-on-20-tray.svg | Bluetooth - On - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-bluetooth-on-20-tray.svg | Bluetooth - On - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-bluetooth-on-20-tray.svg | Bluetooth - On - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-bluetooth-on-24-tray.svg | Bluetooth - On - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-bluetooth-on-24-tray.svg | Bluetooth - On - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-bluetooth-on-24-tray.svg | Bluetooth - On - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-bluetooth-off-16.svg | Bluetooth - Off - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-bluetooth-off-16.svg | Bluetooth - Off - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-bluetooth-off-16.svg | Bluetooth - Off - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-bluetooth-off-20.svg | Bluetooth - Off - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-bluetooth-off-20.svg | Bluetooth - Off - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-bluetooth-off-20.svg | Bluetooth - Off - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-bluetooth-off-24.svg | Bluetooth - Off - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-bluetooth-off-24.svg | Bluetooth - Off - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-bluetooth-off-24.svg | Bluetooth - Off - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-bluetooth-off-16-tray.svg | Bluetooth - Off - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-bluetooth-off-16-tray.svg | Bluetooth - Off - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-bluetooth-off-16-tray.svg | Bluetooth - Off - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-bluetooth-off-20-tray.svg | Bluetooth - Off - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-bluetooth-off-20-tray.svg | Bluetooth - Off - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-bluetooth-off-20-tray.svg | Bluetooth - Off - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-bluetooth-off-24-tray.svg | Bluetooth - Off - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-bluetooth-off-24-tray.svg | Bluetooth - Off - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-bluetooth-off-24-tray.svg | Bluetooth - Off - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-bell-default-16.svg | Bell - Default - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-bell-default-16.svg | Bell - Default - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-bell-default-16.svg | Bell - Default - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-bell-default-20.svg | Bell - Default - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-bell-default-20.svg | Bell - Default - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-bell-default-20.svg | Bell - Default - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-bell-default-24.svg | Bell - Default - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-bell-default-24.svg | Bell - Default - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-bell-default-24.svg | Bell - Default - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-bell-default-16-tray.svg | Bell - Default - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-bell-default-16-tray.svg | Bell - Default - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-bell-default-16-tray.svg | Bell - Default - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-bell-default-20-tray.svg | Bell - Default - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-bell-default-20-tray.svg | Bell - Default - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-bell-default-20-tray.svg | Bell - Default - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-bell-default-24-tray.svg | Bell - Default - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-bell-default-24-tray.svg | Bell - Default - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-bell-default-24-tray.svg | Bell - Default - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-bell-badge-slot-16.svg | Bell - Badge slot - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-bell-badge-slot-16.svg | Bell - Badge slot - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-bell-badge-slot-16.svg | Bell - Badge slot - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-bell-badge-slot-20.svg | Bell - Badge slot - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-bell-badge-slot-20.svg | Bell - Badge slot - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-bell-badge-slot-20.svg | Bell - Badge slot - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-bell-badge-slot-24.svg | Bell - Badge slot - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-bell-badge-slot-24.svg | Bell - Badge slot - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-bell-badge-slot-24.svg | Bell - Badge slot - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-bell-badge-slot-16-tray.svg | Bell - Badge slot - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-bell-badge-slot-16-tray.svg | Bell - Badge slot - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-bell-badge-slot-16-tray.svg | Bell - Badge slot - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-bell-badge-slot-20-tray.svg | Bell - Badge slot - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-bell-badge-slot-20-tray.svg | Bell - Badge slot - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-bell-badge-slot-20-tray.svg | Bell - Badge slot - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-bell-badge-slot-24-tray.svg | Bell - Badge slot - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-bell-badge-slot-24-tray.svg | Bell - Badge slot - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-bell-badge-slot-24-tray.svg | Bell - Badge slot - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-bell-off-16.svg | Bell - Off - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-bell-off-16.svg | Bell - Off - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-bell-off-16.svg | Bell - Off - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-bell-off-20.svg | Bell - Off - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-bell-off-20.svg | Bell - Off - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-bell-off-20.svg | Bell - Off - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-bell-off-24.svg | Bell - Off - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-bell-off-24.svg | Bell - Off - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-bell-off-24.svg | Bell - Off - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-bell-off-16-tray.svg | Bell - Off - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-bell-off-16-tray.svg | Bell - Off - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-bell-off-16-tray.svg | Bell - Off - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-bell-off-20-tray.svg | Bell - Off - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-bell-off-20-tray.svg | Bell - Off - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-bell-off-20-tray.svg | Bell - Off - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-bell-off-24-tray.svg | Bell - Off - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-bell-off-24-tray.svg | Bell - Off - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-bell-off-24-tray.svg | Bell - Off - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-airplane-mode-default-16.svg | Airplane mode - Default - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-airplane-mode-default-16.svg | Airplane mode - Default - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-airplane-mode-default-16.svg | Airplane mode - Default - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-airplane-mode-default-20.svg | Airplane mode - Default - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-airplane-mode-default-20.svg | Airplane mode - Default - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-airplane-mode-default-20.svg | Airplane mode - Default - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-airplane-mode-default-24.svg | Airplane mode - Default - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-airplane-mode-default-24.svg | Airplane mode - Default - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-airplane-mode-default-24.svg | Airplane mode - Default - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-airplane-mode-default-16-tray.svg | Airplane mode - Default - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-airplane-mode-default-16-tray.svg | Airplane mode - Default - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-airplane-mode-default-16-tray.svg | Airplane mode - Default - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-airplane-mode-default-20-tray.svg | Airplane mode - Default - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-airplane-mode-default-20-tray.svg | Airplane mode - Default - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-airplane-mode-default-20-tray.svg | Airplane mode - Default - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-airplane-mode-default-24-tray.svg | Airplane mode - Default - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-airplane-mode-default-24-tray.svg | Airplane mode - Default - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-airplane-mode-default-24-tray.svg | Airplane mode - Default - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-night-light-default-16.svg | Night light - Default - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-night-light-default-16.svg | Night light - Default - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-night-light-default-16.svg | Night light - Default - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-night-light-default-20.svg | Night light - Default - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-night-light-default-20.svg | Night light - Default - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-night-light-default-20.svg | Night light - Default - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-night-light-default-24.svg | Night light - Default - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-night-light-default-24.svg | Night light - Default - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-night-light-default-24.svg | Night light - Default - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-night-light-default-16-tray.svg | Night light - Default - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-night-light-default-16-tray.svg | Night light - Default - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-night-light-default-16-tray.svg | Night light - Default - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-night-light-default-20-tray.svg | Night light - Default - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-night-light-default-20-tray.svg | Night light - Default - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-night-light-default-20-tray.svg | Night light - Default - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-night-light-default-24-tray.svg | Night light - Default - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-night-light-default-24-tray.svg | Night light - Default - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-night-light-default-24-tray.svg | Night light - Default - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-mic-on-16.svg | Mic - On - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-mic-on-16.svg | Mic - On - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-mic-on-16.svg | Mic - On - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-mic-on-20.svg | Mic - On - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-mic-on-20.svg | Mic - On - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-mic-on-20.svg | Mic - On - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-mic-on-24.svg | Mic - On - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-mic-on-24.svg | Mic - On - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-mic-on-24.svg | Mic - On - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-mic-on-16-tray.svg | Mic - On - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-mic-on-16-tray.svg | Mic - On - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-mic-on-16-tray.svg | Mic - On - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-mic-on-20-tray.svg | Mic - On - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-mic-on-20-tray.svg | Mic - On - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-mic-on-20-tray.svg | Mic - On - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-mic-on-24-tray.svg | Mic - On - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-mic-on-24-tray.svg | Mic - On - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-mic-on-24-tray.svg | Mic - On - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-mic-off-16.svg | Mic - Off - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-mic-off-16.svg | Mic - Off - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-mic-off-16.svg | Mic - Off - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-mic-off-20.svg | Mic - Off - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-mic-off-20.svg | Mic - Off - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-mic-off-20.svg | Mic - Off - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-mic-off-24.svg | Mic - Off - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-mic-off-24.svg | Mic - Off - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-mic-off-24.svg | Mic - Off - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-mic-off-16-tray.svg | Mic - Off - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-mic-off-16-tray.svg | Mic - Off - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-mic-off-16-tray.svg | Mic - Off - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-mic-off-20-tray.svg | Mic - Off - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-mic-off-20-tray.svg | Mic - Off - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-mic-off-20-tray.svg | Mic - Off - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-mic-off-24-tray.svg | Mic - Off - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-mic-off-24-tray.svg | Mic - Off - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-mic-off-24-tray.svg | Mic - Off - 24 px - Tray - currentColor |
| svg/Light/16/kd-glyph-bolt-default-16.svg | Bolt - Default - 16 px - Regular - Light |
| svg/Dark/16/kd-glyph-bolt-default-16.svg | Bolt - Default - 16 px - Regular - Dark |
| svg/currentColor/16/kd-glyph-bolt-default-16.svg | Bolt - Default - 16 px - Regular - currentColor |
| svg/Light/20/kd-glyph-bolt-default-20.svg | Bolt - Default - 20 px - Regular - Light |
| svg/Dark/20/kd-glyph-bolt-default-20.svg | Bolt - Default - 20 px - Regular - Dark |
| svg/currentColor/20/kd-glyph-bolt-default-20.svg | Bolt - Default - 20 px - Regular - currentColor |
| svg/Light/24/kd-glyph-bolt-default-24.svg | Bolt - Default - 24 px - Regular - Light |
| svg/Dark/24/kd-glyph-bolt-default-24.svg | Bolt - Default - 24 px - Regular - Dark |
| svg/currentColor/24/kd-glyph-bolt-default-24.svg | Bolt - Default - 24 px - Regular - currentColor |
| svg/Light/16-tray/kd-glyph-bolt-default-16-tray.svg | Bolt - Default - 16 px - Tray - Light |
| svg/Dark/16-tray/kd-glyph-bolt-default-16-tray.svg | Bolt - Default - 16 px - Tray - Dark |
| svg/currentColor/16-tray/kd-glyph-bolt-default-16-tray.svg | Bolt - Default - 16 px - Tray - currentColor |
| svg/Light/20-tray/kd-glyph-bolt-default-20-tray.svg | Bolt - Default - 20 px - Tray - Light |
| svg/Dark/20-tray/kd-glyph-bolt-default-20-tray.svg | Bolt - Default - 20 px - Tray - Dark |
| svg/currentColor/20-tray/kd-glyph-bolt-default-20-tray.svg | Bolt - Default - 20 px - Tray - currentColor |
| svg/Light/24-tray/kd-glyph-bolt-default-24-tray.svg | Bolt - Default - 24 px - Tray - Light |
| svg/Dark/24-tray/kd-glyph-bolt-default-24-tray.svg | Bolt - Default - 24 px - Tray - Dark |
| svg/currentColor/24-tray/kd-glyph-bolt-default-24-tray.svg | Bolt - Default - 24 px - Tray - currentColor |
