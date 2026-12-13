# Kaleo Dock - Figma node index for the App Builder

File: https://www.figma.com/design/z9CWaJptH31WsgsGn3m8hi (page "App" 737:561 unless noted). Exported 13 Dec 2026.

Open a node with `?node-id=<id with - instead of :>`, e.g. 883:43119 -> `node-id=883-43119`.

## Start here (next steps)

| What | Node | Notes |
|---|---|---|
| Control Center, app panel (section) | 883:43119 | Approved 13 Dec. Component set 882:43423, Clock flyout 882:43448, 18 desks at 100% (Light, Dark, Busiest) and 12 scaled 125% clones. |
| Control Center component set | 882:43423 | State = Wi-Fi on 882:43124, Mixed 882:43224, Ethernet 882:43315, Wi-Fi networks 882:43362, Wi-Fi networks - connecting 882:43422. |
| Clock flyout | 882:43448 | Time and date, month calendar, next event (iCal), world clocks. Opens from the Clock tile. |
| Tray tiles, pressed state | 424:22780, 425:22690, 425:22871, 425:22900, 463:27308 | New variant property Panel = Closed or Open on every tray tile (Battery, Wi-Fi, Sound, Clock, Notifications). Open = solid accent/tile with accent/on-tile, shown on the tile that was clicked while its panel is open (Wi-Fi, Sound or Battery for the Control Center, Clock for the Clock flyout, the bell for the notification list). The Control Center desks show it on the Wi-Fi tile, the Clock flyout desks on the Clock. Tray overflow 462:27203 and Tray language 462:27428 already had State=Open with the same treatment. |
| Windows habits | 826:34375 | Jump lists, key hints, drag ghosts, dock menu, focus rings, clock seconds setting. |
| Auto-hide | 762:31371 | Setting, sample windows, the 5 bottom-edge steps and 2 left-edge steps, motion and rules frame 766:33048. |
| Island 2.0 | 729:74138 (set), section 728:113167 | Level = Compact, Hover, Panel, Split x 13 states. Motion specs in 392:21240. |
| Start search | 689:64611 | 8 states. Desks in 689:64072. |
| Alt+Tab | 689:64838 | Default, Filtering, No match. |
| License and trial | 640:46671 (set), 687:63579 (State=Trial - active) | Sections 640:46529 (first start and key) and 687:63642 (free trial: Trial toast 687:63708, License settings 687:63765). |

## Rules the frames follow
- Selected, on and active states: solid accent/tile with accent/on-tile (never a translucent tint). Primary buttons: action/fill + action/on (Context collection, App mode).
- Control Center tiles: the whole tile is the toggle (Wi-Fi, Bluetooth, Battery saver). Airplane mode, Do not disturb and Night light open Windows Settings (Open glyph). The Wi-Fi tile's chevron opens the network list. The gear opens Windows Settings.
- Big panels (Control Center, Clock flyout, Start search, Alt+Tab, Settings, License): Clear/Panel effect (glass/blur-panel 24) with surface/cover on top. Set Surface = Guard when any 48 px patch of wallpaper under the panel is mixed (dark ink fails if the blurred patch's 5th percentile luminance is under 0.215; light ink fails if the 95th percentile is over 0.183). Surface = Solid when Windows Transparency effects are off.
- Panels open 12 px above the dock (dock/flyout-gap). One big blurred surface at a time; the dock and Island stay.
- 125% frames are scaled clones; in the app Windows does the scaling.


## Dock - full dock at each screen size - section 498:30010

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Dock | 391:20959 | 6 | Screen=1920 / 1440 / 1366 / 1280 / 390; Search=Closed / Open  |

## Dock - system tiles - section 423:59734

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Dock tile/Battery | 424:22780 | 360 | Level=100 / 82 / 64 / 22 / 8; Charging=No / Yes; Tone=Light / Dark / Auto; Layout=Full / Icon; Style=Liquid / Ring / Dots; Panel=Open / Closed  |
|  Dock tile/Wi-Fi | 425:22690 | 48 | State=Strong / Weak / Connecting / Off; Tone=Light / Dark / Auto; Layout=Full / Icon; Panel=Open / Closed  |
|  Dock tile/Sound | 425:22871 | 60 | State=Playing / Idle / Muted; Output=Speakers / Headphones; Tone=Light / Dark / Auto; Layout=Full / Icon; Panel=Open / Closed  |
|  Dock tile/Clock | 425:22900 | 24 | Tone=Light / Dark / Auto; Layout=Full / Compact; Seconds=Off / On; Panel=Open / Closed  |

Frames: Dock tiles - states 425:22901; Dock tiles - in the dock at 1440 429:23293; Dock tiles - battery in the tray 429:23940; Dock tiles - hover and tap 431:24357; Dock tiles - battery drag 433:24446

## Dock - taskbar parts - section 461:27193

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Tray overflow | 462:27203 | 4 | State=Closed / Open; Tone=Light / Dark  |
|  Hidden icons | 462:27334 | 4 | State=Default / Dragging; Tone=Light / Dark  |
|  Tray privacy | 462:27378 | 8 | State=Mic / Camera / Camera and mic / Location; Tone=Light / Dark  |
|  Privacy flyout | 462:27415 | 2 | State=Default; Tone=Light / Dark  |
|  Tray language | 462:27428 | 4 | State=Default / Open; Tone=Light / Dark  |
|  Language flyout | 462:27482 | 2 | State=Default; Tone=Light / Dark  |
|  Tray notifications | 463:27308 | 12 | State=None / Unread / Do not disturb; Tone=Light / Dark; Panel=Open / Closed  |
|  Toast | 463:27394 | 4 | State=Default / Hover; Tone=Light / Dark  |
|  Notification list | 463:27651 | 6 | State=Default / Do not disturb / Empty; Tone=Light / Dark  |
|  Window previews | 464:27495 | 8 | Windows=1 / 3; Hover=On / Off; Tone=Light / Dark  |
|  App menu | 464:27614 | 4 | State=Pinned and running / Not pinned; Tone=Light / Dark  |
|  Dock app | 464:27671 | 16 | State=Default / Running / Attention / In front / Lifted / Lifted outside / Drag over / Drop target; Tone=Light / Dark  |
|  Show desktop | 464:27682 | 4 | State=Default / Hover; Tone=Light / Dark  |
|  Calendar flyout | 464:28077 | 2 | State=Default; Tone=Light / Dark  |
|  Dock tooltip | 682:56978 | 4 | Content=Name / Name and windows; Tone=Light / Dark  |

Frames: Taskbar - toast at 1440 466:27477; Taskbar - notification list at 1440 466:27737; Taskbar - hidden icons at 1440 466:28035; Taskbar - window previews and app states at 1440 466:28317; Taskbar - app menu at 1440 466:28666; Taskbar - calendar at 1440 466:28932; Multi-monitor and full-screen 467:30612; Taskbar - app wants attention at 1440 646:46920; Dock tooltip - not running - Light - 100% 683:57237; Dock tooltip - running, 2 windows - Light - 100% 683:57425; Dock drag - lifted - Light - 100% 683:57614; Dock drag - gap opening - Light - 100% 683:57799; Dock drag - drop - Light - 100% 683:57984; Dock drag - outside, drop cancels - Light - 100% 683:58167; Dock drag - running unpinned app between pins - Light - 100% 683:58354; Dock drag - gap at the start - Light - 100% 683:58533; Dock drag - gap at the end - Light - 100% 683:58718; Dock tooltip - not running - Dark - 100% 683:58902; Dock tooltip - running, 2 windows - Dark - 100% 683:59090; Dock drag - lifted - Dark - 100% 683:59279; Dock drag - gap opening - Dark - 100% 683:59464; Dock drag - drop - Dark - 100% 683:59649; Dock drag - outside, drop cancels - Dark - 100% 683:59832; Dock drag - running unpinned app between pins - Dark - 100% 683:60019; Dock drag - gap at the start - Dark - 100% 683:60198; Dock drag - gap at the end - Dark - 100% 683:60383; Dock tooltip - right edge dock - Light - 100% 683:66473; Dock tooltip - not running - Light - 125% scaled clone 683:66754; Dock tooltip - running, 2 windows - Light - 125% scaled clone 683:66766; Dock drag - lifted - Light - 125% scaled clone 683:66778; Dock drag - gap opening - Light - 125% scaled clone 683:66788; Dock drag - drop - Light - 125% scaled clone 683:66798; Dock drag - outside, drop cancels - Light - 125% scaled clone 683:66806; Dock drag - running unpinned app between pins - Light - 125% scaled clone 683:66817; Dock drag - gap at the start - Light - 125% scaled clone 683:66825; Dock drag - gap at the end - Light - 125% scaled clone 683:66835; Dock tooltip - not running - Dark - 125% scaled clone 683:66845; Dock tooltip - running, 2 windows - Dark - 125% scaled clone 683:66857; Dock drag - lifted - Dark - 125% scaled clone 683:66869; Dock drag - gap opening - Dark - 125% scaled clone 683:66879; Dock drag - drop - Dark - 125% scaled clone 683:66889; Dock drag - outside, drop cancels - Dark - 125% scaled clone 683:66897; Dock drag - running unpinned app between pins - Dark - 125% scaled clone 683:66908; Dock drag - gap at the start - Dark - 125% scaled clone 683:66916; Dock drag - gap at the end - Dark - 125% scaled clone 683:66926

## Dock - placement, Smart moments and calendar - section 475:28474

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Dock vertical | 475:28721 | 4 | Side=Left / Right; Tone=Light / Dark  |
|  Dock pill | 475:28875 | 2 | Tone=Light / Dark  |
|  Dock placement setting | 475:30120 | 8 | Position=Bottom / Top / Left; Shape=Full width / Pill; Tone=Light / Dark  |
|  Smart moments settings | 476:30609 | 2 | Tone=Light / Dark  |
|  Smart moment toast | 476:30686 | 4 | Kind=Meeting starts / AI limit; Tone=Light / Dark  |
|  Calendar connect | 478:30087 | 14 | State=Choose / Paste / Checking / Connected / Error; Provider=Google / Outlook / iCloud; Tone=Light / Dark  |

Frames: Dock top at 1440 475:28950; Dock left at 1440 475:29278; Dock right at 1440 475:29572; Dock pill at 1440 475:29772; Home - 1440 - Goes further 478:30104

## Island 2.0 - section 728:113167

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Island 2.0 | 729:74138 | 20 | Level=Compact / Hover / Panel / Split; State=Music / Timer / Charging / App launched / Do Not Disturb / Next event / Sign-in code / Three live / Music volume / All live / Music and Timer / Timer done / Sign-in code copied  |

Frames: Island - Open - 0 ms 730:74070; Island - Open - 80 ms 730:74108; Island - Open - 160 ms 730:74146; Island - Open - 300 ms 730:74184; Island - Open - Settled 730:74222; Island - Close - 0 ms 730:74247; Island - Close - 80 ms 730:74285; Island - Close - 160 ms 730:74323; Island - Close - 300 ms 730:74361; Island - Close - Settled 730:74399; Island - State change - 0 ms 730:74417; Island - State change - 80 ms 730:74441; Island - State change - 160 ms 730:74465; Island - State change - 300 ms 730:74489; Island - State change - Settled 730:74513; Island - Full panel - 0 ms 730:74524; Island - Full panel - 80 ms 730:74605; Island - Full panel - 160 ms 730:74686; Island - Full panel - 300 ms 730:74767; Island - Full panel - Settled 730:74848; Island - Split - 0 ms 730:74961; Island - Split - 80 ms 730:74988; Island - Split - 160 ms 730:75020; Island - Split - 300 ms 730:75052; Island - Split - Settled 730:75084; Island - Merge - 0 ms 730:75104; Island - Merge - 80 ms 730:75136; Island - Merge - 160 ms 730:75168; Island - Merge - 300 ms 730:75200; Island - Merge - Settled 730:75232; Island - Reduced motion - 0 ms 730:75250; Island - Reduced motion - 75 ms 730:75287; Island - Reduced motion - 150 ms 730:75324; Island - Reduced motion - Settled 730:75361; Island - Compact - Light - 100% 730:75406; Island - Compact - Dark - 100% 730:75421; Island - Compact - Light on a dark wallpaper - 100% 730:75436; Island - Compact - Dark on a light wallpaper - 100% 730:75451; Island - Compact - Light - 125% scaled clone 730:75466; Island - Compact - Dark - 125% scaled clone 730:75481; Island - Hover - Light - 100% 730:75496; Island - Hover - Dark - 100% 730:75518; Island - Hover - Light on a dark wallpaper - 100% 730:75540; Island - Hover - Dark on a light wallpaper - 100% 730:75562; Island - Hover - Light - 125% scaled clone 730:75584; Island - Hover - Dark - 125% scaled clone 730:75606; Island - Panel - Light - 100% 730:75628; Island - Panel - Dark - 100% 730:75693; Island - Panel - Light on a dark wallpaper - 100% 730:75758; Island - Panel - Dark on a light wallpaper - 100% 730:75823; Island - Panel - Light - 125% scaled clone 730:75888; Island - Panel - Dark - 125% scaled clone 730:75953; Island - Split - Light - 100% 730:76018; Island - Split - Dark - 100% 730:76035; Island - Split - Light on a dark wallpaper - 100% 730:76052; Island - Split - Dark on a light wallpaper - 100% 730:76069; Island - Split - Light - 125% scaled clone 730:76086; Island - Split - Dark - 125% scaled clone 730:76103; Island - Keyboard 1 - Tab into the Island 730:76847; Island - Keyboard 2 - Enter opens the full panel 730:76982; Island - Keyboard 3 - Arrow keys move between tiles 730:77167; Island - Keyboard 4 - Esc closes and returns focus to the dock 730:77352; Island - Edge - Long title - Compact 730:77488; Island - Edge - Long title - Hover 730:77504; Island - Edge - 8-digit code - Compact 730:77527; Island - Edge - 8-digit code - Hover 730:77538; Island - Edge - Three live - Compact 730:77549; Island - Edge - Three live - Hover opens the full panel 730:77560; Island - Edge - Dock on the left - full panel open 730:77626; Island - Edge - Dock on the right - full panel open 730:77790

## Specs - dock width, motion and Island 2.0 motion - section 392:21240


Frames: Dock: width and collapse rules 392:21241; Motion spec 392:21289; Island 2.0 motion 730:78015

## License - first start and key - section 640:46529

| Component | Node | Variants | Properties |
|---|---|---|---|
|  License window | 640:46671 | 7 | State=Default / Error - wrong key / Error - 3 PCs / Error - offline / Success / Trial - active / Trial - ended  |

Frames: App - First start - 1440 640:46680; App - First start - wrong key - 1440 640:46785

## License - free trial - section 687:63642

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Trial toast | 687:63708 | 2 | Tone=Light / Dark  |
|  License settings | 687:63765 | 2 | State=Trial / Licensed  |

Frames: Settings - License - Trial - Light - 100% 687:63766; Settings - License - Trial - Dark - 100% 687:63913; App - Trial - day 5 toast - Light - 1440 687:64060; App - Trial - License window - Light - 1440 687:64217; App - Trial - day 5 toast - Dark - 1440 687:64379; App - Trial - License window - Dark - 1440 687:64536; App - Trial ended - Light - 1440 687:64698; App - Trial ended - Dark - 1440 687:64828

## Start search and Alt+Tab - section 689:64072

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Start search | 689:64611 | 8 | State=Empty / Typing / Keyboard selection / Several windows / No results / Quick action - calculation / Quick action - timer / Quick action - Scene  |
|  Alt+Tab switcher | 689:64838 | 3 | State=Default / Filtering / No match  |

Frames: Start search - Empty - Light - 100% 689:64841; Start search - Typing - Light - 100% 689:65104; Start search - Keyboard selection - Light - 100% 689:65324; Start search - Several windows - Light - 100% 689:65531; Start search - No results - Light - 100% 689:65757; Start search - Quick action - calculation - Light - 100% 689:65903; Start search - Quick action - timer - Light - 100% 689:66077; Start search - Quick action - Scene - Light - 100% 689:66247; Start search - Empty - Dark - 100% 689:66432; Start search - Typing - Dark - 100% 689:66695; Start search - Keyboard selection - Dark - 100% 689:66915; Start search - Several windows - Dark - 100% 689:67122; Start search - No results - Dark - 100% 689:67348; Start search - Quick action - calculation - Dark - 100% 689:67494; Start search - Quick action - timer - Dark - 100% 689:67668; Start search - Quick action - Scene - Dark - 100% 689:67838; Start search - Typing - Light on a dark wallpaper - 100% 689:68023; Start search - Typing - Dark on a light wallpaper - 100% 689:68243; Alt+Tab - Default - Light - 100% 689:68463; Alt+Tab - Filtering - Light - 100% 689:68714; Alt+Tab - No match - Light - 100% 689:68891; Alt+Tab - Default - Dark - 100% 689:69031; Alt+Tab - Filtering - Dark - 100% 689:69282; Alt+Tab - No match - Dark - 100% 689:69459; Start search - Empty - Light - 125% scaled clone 690:72902; Start search - Typing - Light - 125% scaled clone 690:72907; Start search - Several windows - Light - 125% scaled clone 690:72912; Start search - No results - Light - 125% scaled clone 690:72917; Start search - Empty - Dark - 125% scaled clone 690:72922; Start search - Typing - Dark - 125% scaled clone 690:72927; Start search - Several windows - Dark - 125% scaled clone 690:72932; Start search - No results - Dark - 125% scaled clone 690:72937; Alt+Tab - Default - Light - 125% scaled clone 690:72942; Alt+Tab - Default - Dark - 125% scaled clone 690:72945

## Settings - window, navigation and Send feedback - section 651:47047

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Notice | 651:47091 | 3 | Kind=Error / Warning / Recording  |
|  Attachment item | 651:47131 | 4 | Kind=Screenshot / Recording / File / Capturing  |
| Attach menu | 651:47132 | 1 | - |
|  Feedback form | 652:47817 | 8 | State=Empty / Filled / Attaching / Recording / Sending / Sent / Failed / Offline  |
|  Settings nav item | 653:47346 | 2 | Selected=True / False  |
| Settings window | 653:47347 | 1 | - |
| Recording indicator | 654:52304 | 1 | - |
| Dock log dialog | 654:52317 | 1 | - |

Frames: Send feedback - Empty - Light - 100% 653:47497; Send feedback - Filled - Light - 100% 653:47636; Send feedback - Attaching - Light - 100% 653:47870; Send feedback - Recording - Light - 100% 653:48123; Send feedback - Sending - Light - 100% 653:48363; Send feedback - Sent - Light - 100% 653:48601; Send feedback - Failed - Light - 100% 653:48757; Send feedback - Offline - Light - 100% 653:49006; Send feedback - Empty - Dark - 100% 653:49251; Send feedback - Filled - Dark - 100% 653:49390; Send feedback - Attaching - Dark - 100% 653:49624; Send feedback - Recording - Dark - 100% 653:49877; Send feedback - Sending - Dark - 100% 653:50117; Send feedback - Sent - Dark - 100% 653:50355; Send feedback - Failed - Dark - 100% 653:50510; Send feedback - Offline - Dark - 100% 653:50759; Send feedback - Empty - Light - 125% scaled clone 653:51004; Send feedback - Filled - Light - 125% scaled clone 653:51143; Send feedback - Attaching - Light - 125% scaled clone 653:51377; Send feedback - Recording - Light - 125% scaled clone 653:51630; Send feedback - Sending - Light - 125% scaled clone 653:51870; Send feedback - Sent - Light - 125% scaled clone 653:52108; Send feedback - Failed - Light - 125% scaled clone 653:52263; Send feedback - Offline - Light - 125% scaled clone 653:52512; Send feedback - Empty - Dark - 125% scaled clone 653:52757; Send feedback - Filled - Dark - 125% scaled clone 653:52896; Send feedback - Attaching - Dark - 125% scaled clone 653:53130; Send feedback - Recording - Dark - 125% scaled clone 653:53383; Send feedback - Sending - Dark - 125% scaled clone 653:53623; Send feedback - Sent - Dark - 125% scaled clone 653:53861; Send feedback - Failed - Dark - 125% scaled clone 653:54016; Send feedback - Offline - Dark - 125% scaled clone 653:54265; Send feedback - Recording - desktop - Light 654:52345; Send feedback - Dock log - Light 654:52473; Send feedback - Recording - desktop - Dark 654:52732; Send feedback - Dock log - Dark 654:52860

## Request a widget - app and site - section 656:52925

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Widget request form | 656:53580 | 18 | Surface=App / Site / Phone; State=Empty / Filled / Sending / Sent / Failed / Offline  |
|  Request a widget entry | 657:53159 | 5 | Kind=Tile / Band / Band phone / No results / No results phone  |
|  Widget library page | 657:92455 | 2 | Tone=Light / Dark  |

Frames: Request a widget - App - Library end - Light 657:92456; Request a widget - App - Empty - Light 657:92740; Request a widget - App - Filled - Light 657:92919; Request a widget - App - Sending - Light 657:93098; Request a widget - App - Sent - Light 657:93277; Request a widget - App - Failed - Light 657:93437; Request a widget - App - Offline - Light 657:93633; Request a widget - App - Library end - Dark 657:93825; Request a widget - App - Empty - Dark 657:94109; Request a widget - App - Filled - Dark 657:94288; Request a widget - App - Sending - Dark 657:94467; Request a widget - App - Sent - Dark 657:94646; Request a widget - App - Failed - Dark 657:94805; Request a widget - App - Offline - Dark 657:95001; Widgets - Search no results - 1440 657:95216; Widgets - Search no results - 390 657:95403; Widgets - Request a widget - Filled - 1440 657:95499; Widgets - Request a widget - Sent - 1440 657:95585; Widgets - Request a widget - Failed - 1440 657:95651; Widgets - Request a widget - Filled - 390 657:95754; Widgets - Request a widget - Sent - 390 657:95828; Widgets - Request a widget - Failed - 390 657:95882

## Dock - Auto-hide - section 762:31371

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Dock hide setting | 762:31409 | 3 | Value=Never / Always / In the way  |
| Settings page - Dock | 762:31410 | 1 | - |
|  Sample window | 762:34818 | 2 | Size=Maximised / Restored  |
| Pointer | 762:34819 | 1 | - |

Frames: Settings - Dock - Hide the dock - Never - Light - 100% 762:31586; Settings - Dock - Hide the dock - Never - Dark - 100% 762:31747; Settings - Dock - Hide the dock - Always - Light - 100% 762:31908; Settings - Dock - Hide the dock - In the way - Dark - 100% 762:32079; Auto-hide - Bottom - 1 Hidden 762:34827; Auto-hide - Bottom - 2 Pointer on the edge 762:34854; Auto-hide - Bottom - 3 Dock over the window 762:34883; Auto-hide - Bottom - 4 Pointer leaves 762:35029; Auto-hide - Bottom - 5 Attention peek 762:35175; Auto-hide - Left - 1 Pointer on the left edge 762:35329; Auto-hide - Left - 2 Dock over the window 762:35358; In the way - 1 Empty desktop 764:32345; In the way - 2 Dragging a window down 764:32466; In the way - 3 Window reaches the dock 764:32634; In the way - 4 Dock away 764:32802; In the way - 5 Window moves off 764:32851; Edge hint - A Clean edge - picked 764:33019; Edge hint - A Clean edge - picked - bottom-left corner at 3x 764:33065; Edge hint - B Thin line 764:33071; Edge hint - B Thin line - bottom-left corner at 3x 764:33118; Auto-hide - motion and rules 766:33048

## Panels - glass over busy walls - section 809:57752


Frames: Start search - Night - Amber crescent 809:57762; Alt+Tab - Night - Amber crescent 809:57850; Settings - Night - Amber crescent 809:57973; License - Night - Amber crescent 809:58112; Start search - Game - Red blades 809:58141; Alt+Tab - Game - Red blades 809:58229; Settings - Game - Red blades 809:58352; License - Game - Red blades 809:58491; Start search - Busiest - Circuit city 809:58520; Alt+Tab - Busiest - Circuit city 809:58608; Settings - Busiest - Circuit city 809:58731; License - Busiest - Circuit city 809:58870; Transparency effects off - Light 811:102608; Transparency effects off - Dark 811:102613

## Dock tiles - one anatomy - before and after - section 818:77074


Frames: Before - Light 818:77080; Before - Dark 818:77231; After - Light - Four petals 819:77835; After - Dark - Four petals at night 819:77949; After - Dark - busy wall (Circuit city), Code 819:78063; After - Light - 125% 819:78177; After - Dark - 125% 819:78291

## Dock - Windows habits - section 826:34375

| Component | Node | Variants | Properties |
|---|---|---|---|
|  App menu - jump list | 826:35045 | 8 | App=Chrome / VS Code / Spotify / Chrome - long list; Tone=Light / Dark  |
|  Key hint | 827:34463 | 2 | Tone=Light / Dark  |
|  Drag ghost | 827:34472 | 2 | Tone=Light / Dark  |
|  Dock menu | 827:34561 | 2 | Tone=Light / Dark  |
|  Window preview - thumbnail buttons (optional) | 827:34634 | 2 | Tone=Light / Dark  |
|  Sample window | 827:34699 | 2 | Tone=Light / Dark  |
|  Clock seconds setting | 827:43706 | 2 | Value=Off / On  |
|  Focus ring | 831:38163 | 2 | Size=App / Tray  |
|  Tray drag ghost | 831:38176 | 2 | Tone=Light / Dark  |

Frames: Jump list - Chrome - Light - Four petals 829:34541; Jump list - Chrome - Dark - Four petals at night 829:34708; Jump list - Chrome - Dark - Circuit city - busy, Guard 829:34875; Jump list - VS Code - Light - Four petals 829:35043; Jump list - VS Code - Dark - Four petals at night 829:35199; Jump list - VS Code - Dark - Circuit city - busy, Guard 829:35355; Jump list - Spotify - Light - Four petals 829:35512; Jump list - Spotify - Dark - Four petals at night 829:35646; Jump list - Spotify - Dark - Circuit city - busy, Guard 829:35780; Jump list - Chrome - long list - Light - Four petals 829:35915; Jump list - Chrome - long list - Dark - Four petals at night 829:36116; Jump list - Chrome - long list - Dark - Circuit city - busy, Guard 829:36317; Previews - close on hover - Light - Four petals 830:36479; Previews - close on hover - Dark - Four petals at night 830:36648; Previews - close on hover - Dark - Circuit city - busy, Guard 830:36817; Previews - Peek - Light - Four petals 830:36987; Previews - Peek - Dark - Four petals at night 830:37252; Previews - Peek - Dark - Circuit city - busy, Guard 830:37517; Previews - thumbnail buttons (optional) - Light - Four petals 830:37783; Previews - thumbnail buttons (optional) - Dark - Four petals at night 830:37922; Previews - thumbnail buttons (optional) - Dark - Circuit city - busy, Guard 830:38061; Drag a file - over Chrome - Light - Four petals 831:38178; Drag a file - over Chrome - Dark - Four petals at night 831:38305; Drag a file - over Chrome - Dark - Circuit city - busy, Guard 831:38432; Drag a file - drop on Figma - Light - Four petals 831:38560; Drag a file - drop on Figma - Dark - Four petals at night 831:38687; Drag a file - drop on Figma - Dark - Circuit city - busy, Guard 831:38814; Win held - number hints - Light - Four petals 833:38920; Win held - number hints - Dark - Four petals at night 833:39142; Win held - number hints - Dark - Circuit city - busy, Guard 833:39364; Win+T - focus on VS Code - Light - Four petals 833:39587; Win+T - focus on VS Code - Dark - Four petals at night 833:39704; Win+T - focus on VS Code - Dark - Circuit city - busy, Guard 833:39821; Win+B - focus on Hidden icons - Light - Four petals 833:39939; Win+B - focus on Hidden icons - Dark - Four petals at night 833:40145; Win+B - focus on Hidden icons - Dark - Circuit city - busy, Guard 833:40351; Tray drag - into the tray - Light - Four petals 834:40080; Tray drag - into the tray - Dark - Four petals at night 834:40325; Tray drag - into the tray - Dark - Circuit city - busy, Guard 834:40570; Tray drag - into Hidden icons - Light - Four petals 834:40816; Tray drag - into Hidden icons - Dark - Four petals at night 834:41059; Tray drag - into Hidden icons - Dark - Circuit city - busy, Guard 834:41302; Clock with seconds - Light - Four petals 834:41546; Clock with seconds - Dark - Four petals at night 834:41662; Clock with seconds - Dark - Circuit city - busy, Guard 834:41778; Dock menu - Task View - Light - Four petals 834:41895; Dock menu - Task View - Dark - Four petals at night 834:42025; Dock menu - Task View - Dark - Circuit city - busy, Guard 834:42155; Jump list - long list - 125% - Light - Four petals 835:41302; Jump list - long list - 125% - Dark - Four petals at night 835:41503; Previews - Peek - 125% - Light - Four petals 835:41704; Previews - Peek - 125% - Dark - Four petals at night 835:41969; Win held - number hints - 125% - Light - Four petals 835:42234; Win held - number hints - 125% - Dark - Four petals at night 835:42452; Tray drag - into the tray - 125% - Light - Four petals 835:42670; Tray drag - into the tray - 125% - Dark - Four petals at night 835:42915; Dock menu - Task View - 125% - Light - Four petals 835:43160; Dock menu - Task View - 125% - Dark - Four petals at night 835:43290

## Control Center - app panel - section 883:43119

| Component | Node | Variants | Properties |
|---|---|---|---|
|  Control Center | 882:43423 | 5 | State=Wi-Fi on / Mixed / Ethernet / Wi-Fi networks / Wi-Fi networks - connecting  |
| Clock flyout | 882:43448 | 1 | - |

Frames: Control Center - Wi-Fi on - Light - 100% 883:43129; Control Center - Mixed - Light - 100% 883:43340; Control Center - Ethernet - Light - 100% 883:43557; Control Center - Wi-Fi networks - Light - 100% 883:43765; Control Center - Wi-Fi networks - connecting - Light - 100% 883:43940; Control Center - Clock flyout - Light - 100% 883:44127; Control Center - Wi-Fi on - Dark - 100% 883:44456; Control Center - Mixed - Dark - 100% 883:44667; Control Center - Ethernet - Dark - 100% 883:44884; Control Center - Wi-Fi networks - Dark - 100% 883:45092; Control Center - Wi-Fi networks - connecting - Dark - 100% 883:45267; Control Center - Clock flyout - Dark - 100% 883:45454; Control Center - Wi-Fi on - Busiest - Circuit city 883:45783; Control Center - Mixed - Busiest - Circuit city 883:46078; Control Center - Ethernet - Busiest - Circuit city 883:46379; Control Center - Wi-Fi networks - Busiest - Circuit city 883:46671; Control Center - Wi-Fi networks - connecting - Busiest - Circuit city 883:46930; Control Center - Clock flyout - Busiest - Circuit city 883:47201; Control Center - Wi-Fi on - Light - 125% scaled clone 893:46996; Control Center - Mixed - Light - 125% scaled clone 893:46999; Control Center - Ethernet - Light - 125% scaled clone 893:47002; Control Center - Wi-Fi networks - Light - 125% scaled clone 893:47005; Control Center - Wi-Fi networks - connecting - Light - 125% scaled clone 893:47008; Control Center - Clock flyout - Light - 125% scaled clone 893:47011; Control Center - Wi-Fi on - Dark - 125% scaled clone 893:47014; Control Center - Mixed - Dark - 125% scaled clone 893:47017; Control Center - Ethernet - Dark - 125% scaled clone 893:47020; Control Center - Wi-Fi networks - Dark - 125% scaled clone 893:47023; Control Center - Wi-Fi networks - connecting - Dark - 125% scaled clone 893:47026; Control Center - Clock flyout - Dark - 125% scaled clone 893:47029

## Elsewhere in the file
- Foundations page 57:2: Icons 57:4 (Fluent UI System Icons as components, incl. the Control Center glyphs 879:45571 to 879:45579), Controls 59:2 (Button set 59:44: Primary 59:12, Secondary 59:28), Colour and Scene accents 68:29, Type 68:198, Spacing and radii 69:68, Glass recipe 389:20358, Glass rim 723:74098, Widget sizes and dock tile 67:72.
- Widgets page 238:2: one section per category (Builders 238:5, Utilities 238:6, Time 238:9342, Weather 238:9343, Music 238:9344, Calendar 238:9345, System 238:9346, Productivity 238:9347, Gaming 245:18452, Streaming 245:18453, Social 259:24783, Creative 259:24784, Code 267:26560, Health 267:26561, Home 286:29788, Money 286:29789, Trading 297:31142, Travel 297:31143, News 329:35121, Payments, links, email, chat and tools 471:38441), Guard over the sculpture 803:111270.
- Variable collections: Kaleo - Primitives 56:2, Kaleo - Scene 56:38, Kaleo - Tone 56:46, Kaleo - Space 56:68, Surface 803:75828, Kaleo - Context 823:34377 (all exported in tokens.json, the tokens zip).
- Effect styles: Clear/Panel (big panels), Clear/Surface (tiles, dock, widgets). Paint style Glass/Rim.

