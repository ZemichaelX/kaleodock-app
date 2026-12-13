# Kaleo Dock - tokens

Every variable collection in the Figma file (z9CWaJptH31WsgsGn3m8hi), with every mode's value, aliases kept, and the CSS variable name for each, plus all text, effect and paint styles. Exported 13 Dec 2026, after Round 30b and the Control Center.

## Files

| File | What it is |
|---|---|
| tokens.json | The source of truth. collections[] -> variables[] with name, cssVar, type, scopes, description and values per mode. A value is either {value} or {alias, value} (alias inside the same collection or to a primitive) or {alias, byMode, aliasCollection} (alias into another collection whose mode you pick separately, e.g. Tone values that follow the Scene). textStyles[] with family, weight, size, line height, tracking and CSS names; effectStyles[] and paintStyles[] as Figma has them. |
| tokens.css | The same values as CSS custom properties, generated from tokens.json and checked in Chromium. Modes are attribute selectors: data-scene, data-tone, data-surface, data-context. :root carries the defaults (Desktop, Light, Glass, App). |
| README.md | This file. |

## Collections

- **Kaleo - Primitives** (38 variables). Modes: Value. Raw values. Use the semantic variables, not these, in UI.
- **Kaleo - Scene** (11 variables). Modes: Focus, Game, Stream, Chill, Night, Code, Create, Desktop. Pick one mode per Scene (Desktop when no Scene is on). Sets the accent family.
- **Kaleo - Tone** (45 variables). Modes: Light, Dark. Light or Dark: the tone of the surface the element sits on (follows the wallpaper behind it, not the Scene). Values that alias a Scene variable are listed per Scene under byMode.
- **Kaleo - Space** (26 variables). Modes: 100%. Spacing, radii and sizes in px at 100% scale. Windows scales them at 125% and up.
- **Surface** (2 variables). Modes: Glass, Guard, Solid. Glass (default), Guard (glass over a mixed 48 px wallpaper patch) or Solid (Windows Transparency effects off). surface/cover is the top fill on every glass surface.
- **Kaleo - Context** (2 variables). Modes: App, Site. App for everything in the app, Site for the marketing site. action/fill and action/on are the primary button pair.

## Text styles

34 styles. Each has CSS names --kd-type-<style>-family, -weight, -size, -line, -tracking (e.g. Display/Dock -> --kd-type-display-dock-size: 17px). Fonts: Funnel Display and Funnel Sans only.

| Style | Font | Size | Line | Tracking |
|---|---|---|---|---|
| Display/Hero | Funnel Display Medium | 64 | 60px | -3% |
| Display/XL | Funnel Display Medium | 48 | 48px | -3% |
| Display/L | Funnel Display Medium | 36 | 38px | -2% |
| Display/M | Funnel Display Medium | 26 | 30px | -1.5% |
| Display/S | Funnel Display SemiBold | 18 | 22px | -1% |
| Text/Title | Funnel Sans SemiBold | 14 | 18px | -0.5% |
| Text/Body | Funnel Sans Regular | 13 | 18px | 0% |
| Text/Label | Funnel Sans Medium | 12 | 16px | 0% |
| Text/Caption | Funnel Sans Medium | 11 | 14px | 1% |
| Site/Hero | Funnel Display Medium | 84 | 80px | -3.5% |
| Site/H2 | Funnel Display Medium | 56 | 58px | -3% |
| Site/H3 | Funnel Display Medium | 28 | 32px | -1.5% |
| Site/Hero phone | Funnel Display Medium | 46 | 46px | -3% |
| Site/H2 phone | Funnel Display Medium | 36 | 38px | -2.5% |
| Site/Lead | Funnel Sans Regular | 19 | 28px | -0.5% |
| Site/Body | Funnel Sans Regular | 16 | 24px | 0% |
| Site/Small | Funnel Sans Regular | 14 | 20px | 0% |
| Site/Nav | Funnel Sans Medium | 14 | 20px | 0% |
| Site/Button | Funnel Sans SemiBold | 15 | 20px | -0.5% |
| Site/Price | Funnel Display Medium | 96 | 92px | -4% |
| Code/XL | JetBrains Mono Medium | 18 | 24px | 0% |
| Code/L | JetBrains Mono Medium | 13 | 20px | 0% |
| Code/M | JetBrains Mono Regular | 12 | 18px | 0% |
| Code/S | JetBrains Mono Regular | 11 | 16px | 0% |
| Site/Body long | Funnel Sans Regular | 17 | 28px | 0% |
| Site/Display S | Funnel Display SemiBold | 18 | 22px | -1% |
| Site/Display M | Funnel Display Medium | 26 | 30px | -1.5% |
| Site/Display Hero | Funnel Display Medium | 64 | 60px | -3% |
| Site/Display L | Funnel Display Medium | 36 | 38px | -2% |
| Canvas/Cover title | Funnel Display Medium | 112 | 110px | -3% |
| Canvas/Cover description | Funnel Display Medium | 30 | 38px | -1.5% |
| Canvas/Title | Funnel Display Medium | 64 | auto | 0% |
| Canvas/Description | Funnel Sans Regular | 24 | auto | 0% |
| Display/Dock | Funnel Display Regular | 17 | 22px | -1% |

## Notes for the Builders
- Put data-scene on the same element as data-tone, or on an ancestor of it. Tone values that point at Scene values (accent/tile, accent/on-tile, accent/mark, accent/text) are resolved where data-tone sits.
- Selected, on and active states: accent/tile + accent/on-tile. Primary buttons: action/fill + action/on (Context App = accent/tile pair; Site = accent/base + accent/on).
- Glass surfaces: glass/<style> body, surface/cover on top (Surface mode Glass, Guard or Solid), Clear/Surface or Clear/Panel effect. Big panels blur at glass/blur-panel (24).
- Badges: badge/fill + badge/text, picked by the tone of the surface under the badge.
- Two names exist in two collections: state/up and state/down are primitives (Kaleo - Primitives) and also Tone variables with the same CSS name (--kd-state-up, --kd-state-down). The Tone ones win where data-tone is set; in tokens.css the primitive alias is written out as a value so there's no loop.
- level/charge, level/low and level/critical use --level-* (no kd- prefix), as in Figma's code syntax and the site.
- No #FFFFFF anywhere; the lightest value is paper/50 #FBFAF7.

## Counts
124 variables, 34 text styles, 16 effect styles, 13 paint styles.
