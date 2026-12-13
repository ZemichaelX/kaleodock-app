# Kaleo Dock - App icon, tray icon

The Fan, rendered from the brand SVGs in Chromium at each exact size (no resampling between sizes). Colours and construction as claude/brand.md: five bars from one pin, fixed order Focus, Stream, Night, Chill, Game; never recoloured to the active Scene.

## Which icon where
- Exe, installer, Start menu, shortcuts, taskbar button, Alt+Tab: `kaleo-dock.ico`.
- Tray icon: `tray/kaleo-tray-light.ico` when Windows uses a light taskbar (SystemUsesLightTheme = 1), `tray/kaleo-tray-dark.ico` when dark. Switch it live on the theme change.
- Notifications (toasts): Windows shows the app's icon from the Start shortcut, so `kaleo-dock.ico` covers it. If a toast needs its own small image, use the tray PNG that matches the toast's theme.
- Windows picks the size per DPI: 16 at 100%, 20 at 125%, 24 at 150%, 32 at 200%.

## Installer images
Unchanged. The Fan and the off-white installer pages haven't changed since the App Builder's step 1 and 2 installer, so nothing new is included here.

## Files

| File | Size | Bytes | What it is |
|---|---|---|---|
| kaleo-dock.ico |  | 101346 | App icon, 8 sizes in one file: 16, 20, 24, 32, 40, 48, 64 (32-bit BMP with alpha) and 256 (PNG). For the exe, installer, shortcuts and the taskbar. |
| app-icon/kaleo-dock-1024.png | 1024x1024 | 946962 | App icon PNG, large (Store listing, site, about box). |
| app-icon/kaleo-dock-16.png | 16x16 | 790 | App icon PNG. At 16 and 20 the bars are one colour (paper) on the tile: brand rule, below 24 px use ink or paper. |
| app-icon/kaleo-dock-20.png | 20x20 | 1101 | App icon PNG. At 16 and 20 the bars are one colour (paper) on the tile: brand rule, below 24 px use ink or paper. |
| app-icon/kaleo-dock-24.png | 24x24 | 1464 | App icon PNG, colour Fan on its dark tile. |
| app-icon/kaleo-dock-256.png | 256x256 | 83902 | App icon PNG, colour Fan on its dark tile. |
| app-icon/kaleo-dock-32.png | 32x32 | 2356 | App icon PNG, colour Fan on its dark tile. |
| app-icon/kaleo-dock-40.png | 40x40 | 3380 | App icon PNG, colour Fan on its dark tile. |
| app-icon/kaleo-dock-48.png | 48x48 | 4620 | App icon PNG, colour Fan on its dark tile. |
| app-icon/kaleo-dock-512.png | 512x512 | 280961 | App icon PNG, large (Store listing, site, about box). |
| app-icon/kaleo-dock-64.png | 64x64 | 7308 | App icon PNG, colour Fan on its dark tile. |
| tray/kaleo-tray-dark-16.png | 16x16 | 690 | Tray and notification icon for a Dark taskbar: paper Fan, no tile. |
| tray/kaleo-tray-dark-20.png | 20x20 | 855 | Tray and notification icon for a Dark taskbar: paper Fan, no tile. |
| tray/kaleo-tray-dark-24.png | 24x24 | 1051 | Tray and notification icon for a Dark taskbar: paper Fan, no tile. |
| tray/kaleo-tray-dark-32.png | 32x32 | 1418 | Tray and notification icon for a Dark taskbar: paper Fan, no tile. |
| tray/kaleo-tray-dark.ico |  | 9622 | Tray icon, 16/20/24/32 in one file, Dark taskbar (paper Fan). |
| tray/kaleo-tray-light-16.png | 16x16 | 718 | Tray and notification icon for a Light taskbar: ink Fan, no tile. |
| tray/kaleo-tray-light-20.png | 20x20 | 845 | Tray and notification icon for a Light taskbar: ink Fan, no tile. |
| tray/kaleo-tray-light-24.png | 24x24 | 1073 | Tray and notification icon for a Light taskbar: ink Fan, no tile. |
| tray/kaleo-tray-light-32.png | 32x32 | 1414 | Tray and notification icon for a Light taskbar: ink Fan, no tile. |
| tray/kaleo-tray-light.ico |  | 9622 | Tray icon, 16/20/24/32 in one file, Light taskbar (ink Fan). |
| source/kaleo-app-icon-small.svg |  | 1403 | Source: the tile with the paper Fan, used for 16 and 20. |
| source/kaleo-app-icon.svg |  | 3822 | Source: the app icon (Fan on its tile), from the site repo public/brand. |
| source/kaleo-mark-ink.svg |  | 994 | Source: one-colour ink Fan (tray, Light). |
| source/kaleo-mark-paper.svg |  | 994 | Source: one-colour paper Fan (tray, Dark). |

