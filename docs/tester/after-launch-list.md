# The after-launch list

Bugs and wishes the orchestrator or the owner has put off until after launch. None of them holds the launch up. Started on 25 December 2026.

| What | Severity | Where it shows | Decided |
| --- | --- | --- | --- |
| KD-379: in the dock's first second an app's name tooltip is lost, until the pointer moves to another app | S4 | Right after a start | 25 December |
| KD-290: an Outlook attachment, a link, a picture or a piece of text dragged over the dock does nothing. The documents say files and folders only | S4 | Dragging onto a dock icon | Before 25 December |
| KD-394: on the site's tablets (768 to 1279 wide) the hero's text, form, chips or cards lie over the sculpture in Game, Night, Code and Create, by up to about a third of it; smaller ones in Stream, Chill and others at 1280x800 and 1440x900 | S4 | After switching the Scene on the home page; the crop check in site #54 lists each one with its share and fails if it grows | 26 December |
| Line 58 of the [real PC list](real-pc-list.md): a mobile network, a VPN over Wi-Fi and over a cable | Not judged | Control Center, Network widget | 25 December |
| Moving a setup (pins, widgets, Scenes) to a new PC | Wish | The site says so in one line until then | 24 December, the owner |
| Quick note, a game's last day and a Bluetooth device's last day show no year | S4 | Those widgets | Before 25 December |
| Badges and progress on app icons | Wish | On the Roadmap | Before 25 December |
| KD-409: with 21 icons the last one slides over the hidden icons arrow while the pointer is on the icons. By the code: the growth of the icons under the pointer pushes every later one along, and nothing holds the last one back at the tray | S4 | A full dock | 26 December |
| KD-410: after a Scene change running apps stand between the pins of the new Scene. The code does this on purpose for a drag (docs/dock-behaviour.md: a running app that is not pinned can sit between pins); a Scene change goes the same way | S4 | Create, after a restart | 26 December |
| KD-412: going back to Desktop shows letters in place of some icons for about a second. The dock draws the app's first letter until Windows has given the icon | S4 | Scene change | 26 December |
| KD-415: for 2.4 seconds after Alt+Tab brought a dark window over it, the Island was still a light card; readable. By the code it looks again only half a second after a change, not when an app paints itself dark later | S4 | The Island over a window that has just come up | 26 December |
| KD-424: "Add to desktop" in the menu of a widget that is only in the dock could open its setting at once (the city, the alarm, the to-dos). Until then the row puts the widget on the desktop, where it is set up. Not little work: each of the three opens its own way | Wish | A widget only in the dock, right-click | 26 December |
| KD-435: the Weather widget of a city far away shows the hours of this PC's clock and doesn't say so (Nairobi: 72° at 7 AM while it is 3 PM there). Wanted: the hours of that city, or a word that says whose they are | Wish | Weather, a city in another time zone | Proposed 26 December |
| KD-468: the Island comes up right under a pointer that lies still, the pointer leaves and comes back to the very same spot within a few pixels: the Island does not open for it until it moves a little more. By the code (`came_to_it` in `src-tauri/src/island.rs`): leaving does not end "came up under it". A hand hardly ever does this; seen 9 times, always by a check | S4 | The Island over a browser's tabs as a song starts | 26 December |
| A setting "Show dock on" (Settings, Dock): the main screen, as now, or every screen. Details in the orchestrator's decisions | Wish, the owner's | Two or more screens | 26 December |
| Four places made safer, none seen to go wrong: pages told while a lock is held (`ipc.rs`, `search.rs`, `icon_drag.rs`), the drop target taken while its cell is open (`drop_target.rs`), the license window's link opened on the main thread (`license.rs`), the dock's shadow not redrawn when its tone changes in one step (`dock.rs`) | S4 | By reading only | 26 December |
| Locks that report themselves: a small wrapper that fails at once in test and bench builds when the same thread takes the same lock again, so every Windows run looks for a hang like KD-475 | Wish | The whole app; lane 4 | 26 December |
| KD-604: Settings says in one line that the dock can only show the tray icons Windows shows beside its clock, and where to turn the others on (the owner's sentence is in docs/tray-research.md). The guide on the site says it already | S3 | Windows 11, icons in Windows' own overflow | 27 December |
| KD-605: over a folder with big icons the dock's app icons stand on the pictures behind and look messy, all signs read. A proposal with a drawing first | S4 | The dock over a window | 27 December, the core chat |
| KD-538 and KD-606: Windows' own labels "Start" and "Show hidden icons" stay over the new dock until the pointer moves | S4 | Right after a start | 27 December |
| KD-610: 3 s after Sort by, the help behind the Island's words covers more of the icons than after a fresh start. Everything reads | S4 | The Island over icons, both tones | 27 December |
| From KD-601: the app's own look at a menu's blur calls a menu with no blur at all "real"; it only finds black. And a check that measures sharpness in the left, middle and right third of an open menu | S4 | Menus and panels | 27 December |
