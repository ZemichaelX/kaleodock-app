# Kaleo Dock - Kitset handoff (round 43)

From Figma z9CWaJptH31WsgsGn3m8hi (Kitset section 980:2887) and the Kitset library l22S10rZlGrcU3TljN8u59.

This is a small add-on to round 42. Keep the round 42 files and add these.

## What's in here
- `svg/` - 9 SVGs: sunset x 3 styles (line, solid, twotone) x 3 sizes (16, 20, 24).
- `mapping.json` - the full mapping, round 43. 234 Fluent names, unchanged from round 42, none marked placeholder. New in this round:
  - `tray_states.other`: "Night light" (moon-star) is replaced by "Warm screen" (sunset).
  - `kaleo_controls`: "Warm screen", with where it shows and what it replaces.
  - `renamed`: Night light to Warm screen.

## Warm screen
Kaleo's own warm screen tint. Windows Night light can't be switched by apps, so Kaleo never calls its control Night light.
- Icon: sunset, line style. It shows on the Control Center tile, the Quick settings tile, the Warm screen widget (S, M, L, Dock) and the Brightness widget line.
- moon-star is no longer used for this control. Its files stay in round 42.
- The only place "Night light" appears is the "Windows Night light settings" link in the Warm screen widget (M and L). That link uses external-link.

## File names
`kitset-<name>-<style>-<size>.svg`, for example `kitset-sunset-line-20.svg`. Drawing rules, sizes and colour are the same as round 42 (see `rules` in mapping.json).
