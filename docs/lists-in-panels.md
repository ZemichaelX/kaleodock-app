# Lists in the dock's panels that can grow

Hidden icons, the bell's list, the File shelf and the language list can hold more than the screen has room for (KD-115, KD-081). They all follow one rule.

## The rule

- **No panel is taller than the room beside the dock.** The core tells the page the room (`PanelView.room`, in DIP, for every dock edge) and never sizes the window past it. The page sets it as `--panel-room` and the panel takes it as its `max-height`.
- **Only the list gives way.** The title, the switch, the caption and the actions keep their height and their place. The list scrolls inside, with the bar of the More apps list: 3 px, radius 2, the tertiary ink, no track.
- **Half of the next row shows where the list is cut**, so people see there is more. `src/notifications/halfRow.ts` measures the rows and sets the list's height to the middle of the last row whose upper half is in the room. A list always shows one whole row. When everything fits, nothing is cut.
- **The keyboard follows the focus.** Every row is a tab stop in its order, and the list scrolls so that the focused one is whole, focus ring included.
- **The panel opens at the size of the last time** while its answer is on the way (Hidden icons, the bell's list). `src/notifications/lastSize.ts` keeps a height and a count, for the app's run and in the page's own storage, nothing of what the list held. Until the answer comes no count is shown. The first opening ever has nothing to go by: the bell's list opens 480 px tall. A list whose answer needs another size goes there in one step (docs/windows.md, Panels); nothing is measured while the card is held at the old one (`src/control/held.ts`).

## Where it is

| List | Rows | Part |
| --- | --- | --- |
| Hidden icons | wells, three a row | `src/tray/HiddenIcons.tsx`, `.hidden-rows` |
| The bell's list | a group's head, a notification | `src/notifications/NotificationList.tsx`, `.note-groups` |
| The File shelf's flyout | a file | `src/shelf/ShelfFlyout.tsx`, `.shelf-rows` (room for six) |
| The language list | a keyboard layout | `src/language/LanguagePanel.tsx`, `.language-rows` (room for five) |

The last two have a height of their own besides the panel's room: with a seventh file or a sixth layout, five and a half rows (four and a half layouts) show.

## Not lists

- The Control Center has no Wi-Fi list of its own: the chevron on the Wi-Fi tile opens Windows' own.
- The sound devices are a segmented control in one row, not a list. It has no limit on how many it shows: by its styles each device gets about 45 px at six devices, which leaves its name little room. That is a question for the design, not for this rule.

## Two things the measure has to get right

- **When the rows come.** A list whose rows arrive after it is drawn (the language list) is measured in the same commit, before the caller's own effects. Otherwise the list first scrolls its active row into view and is cut afterwards, and that row ends up half hidden.
- **Where it is scrolled to.** To measure, the cut is taken off for a moment and the list is taller. A browser then moves a list that was scrolled to its end up, for good. The measure puts the scroll position back.

## How it was checked

Chromium, the real components, with 9, 40 and 90 hidden icons and with 100 notifications from one app and 18 from six, at the rooms of 1366x768 at 100% and 200%, 1080p at 100% and 150%, bottom and side dock: the panel is never taller than the room, the title and the caption stay 16 px from its edges, the wheel scrolls, exactly half of the next row shows at the cut (20 of 40 px, 26 of 52 px), and Tab reaches every icon with each one whole in view. With the answer 5 s late the panel has one height from opening to answer (224 px for nine icons). The File shelf's flyout with 12 and 7 files shows five rows and 22 of the sixth's 44 px, and all six with six files. The language list with seven layouts and the last one active shows that one whole, scrolled to its end.
