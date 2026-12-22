# Kaleo Dock - decisions (product facts for the app)

Updated 2026-12-08. Don't invent other facts; ask the owner.

- Name: Kaleo Dock. Site: kaleodock.com (repo ZemichaelX/kaleodock-site). Socials: @kaleodock.
- Platform: Windows 10/11, x64 first.
- Concept: a dock that replaces the taskbar, a live Island at the top, and Scenes.
- Scenes: seven. Focus (Alt+1), Game (Alt+2), Stream (Alt+3), Chill (Alt+4), Night (Alt+5), Code (Alt+6), Create (Alt+7); Alt+0 back to Desktop.
- Island v1 states: now playing, timer/pomodoro (incl. Timer done), charging, app launched, Do Not Disturb, next event (iCal). Build spec: docs/island-2.md. Notifications never use the Island.
- Notifications in v1 (owner, 2026-12-17): the bell reads Windows' notifications when it opens, only with the user's notification access on; Kaleo never changes that switch. Kaleo's own toasts always work. Live mirroring of other apps' notifications (Kaleo's toast for them) needs package identity, so it waits for signing and comes as a free update. The Island's sign-in code state is out of v1. Research: docs/research-system-features.md.
- Dock: edge bottom (default), top, left, right; nav-width or compact pill; size S, M, L (heights 48, 62, 76 px at 100%, final). Tray tiles: Battery (liquid, slosh on drag; Ring and Dots styles), Wi-Fi, Sound, Clock. Taskbar parts: tray overflow, privacy dots, language, toast, notification list, window previews, app right-click menu, badges/progress/attention, show desktop, calendar flyout, full-screen auto-hide. Multi-monitor later: in v1 the dock is on the primary screen only, and other screens keep their Windows taskbars.
- Control Center: Wi-Fi, Bluetooth, airplane mode (opens Windows Settings), volume and output switch, mic mute, brightness, Do Not Disturb (best effort: Windows' own; Kaleo-only quiet where it can't be switched. Owner, 2026-12-22: a switch the user makes by hand, with the Control Center tile, Windows' own button or Settings, is the user's setting and stays as they left it on Quit, crash, End task and uninstall. Only a change Kaleo made on its own, such as a Scene, Quiet hours or Focus when a meeting starts, is put back on exit, and only if the user hasn't switched it by hand since. Warm screen still ends on exit, since its tint lives in the dock), Warm screen (Kaleo's own warm tint, never called Night light); battery saver best effort.
- Smart moments, one switch each: Focus when a meeting starts, pause music on a call, AI limit warning, renewal reminder, quiet hours.
- Calendar: read-only iCal link (Google, Outlook, iCloud), kept on the PC.
- Widgets: 224 designed (121 at launch on the site, 103 coming soon). The app's v1 set is in docs/app-kickoff.md; the rest arrive as free updates. Sizes S, M, L. Spacing: docs/widget-layout-rules.md. Sample data on the site uses the fictional "Fieldnote".
- Wallpapers: original only, launch library plus "use my own" (folder, rotation). Live wallpapers later; they pause on maximised windows, games and battery.
- Wallpaper delivery: the installer carries Four petals and each Scene's 01. The rest download from one release of their own on the public GitHub repo ZemichaelX/kaleodock-releases, checked against hashes the installer brings (docs/wallpapers.md).
- Glass: default "Clear"; options Prism, Frost, Solid. Never "Liquid Glass" or "iOS". Clear is clear refraction with no blur. Frost may use the Windows Acrylic backdrop (blur), if it measures well (step 2).
- Light/dark: by default follows the active Scene and wallpaper tone. Setting: Auto (default), Light, Dark, Match Windows.
- "Keep windows clear of the dock" (on by default): the gap under the dock is 8 px and Windows reserves dock + gap, so maximised windows end at the dock's top. Off: the dock floats 20 px up and reserves nothing.
- Uninstall: always restores the taskbar. Keeps settings by default; the uninstaller has an "Also remove my settings" checkbox.
- First start after install: a one-time slower start is acceptable, but keep it as short as possible and measure it on a real PC.
- Fonts: Funnel Display + Funnel Sans; JetBrains Mono for code text only. Never #FFFFFF.
- Price: "$6.99 launch price. Goes up to $9.99 later." No dates. One-time, lifetime, all future updates. Sold through Paddle (merchant of record).
- Trial: 7 days, free, every feature, no card. It is tied to an anonymous device ID, nothing else. When it ends, the app restores the Windows taskbar and shows only the "Enter your license key" window until a key is activated. Refund: 14 days.
- Distribution at launch: our own NSIS installer, unsigned for now.
- License: 3 PCs per key. Keys look like KD-XXXX-XXXX-XXXX-XXXX. Activation, deactivation and validation through the site API (see docs/app-kickoff.md item 14). The check sends only the key and an anonymous device ID. Activation tokens are Ed25519-signed, valid 30 days offline; the app re-validates at least daily when online.
- Privacy: no account, no telemetry. Only the license check, the update check, the widgets the user turns on and wallpapers beyond the installer's eight (downloaded the first time they are wanted) go online.
- Update checks (owner, 22 Dec 2026): on by default once the update host and key are set. The check sends nothing about the user or the PC beyond what any download sends: no IDs, no usage. At most once a day. The user chooses when to restart. A Settings switch turns checks off.
- 2026-12-22 (owner): widgets that connect a user's own account (GitHub, say) keep its token in Windows Credential Manager, per user. Entries are named with a "KaleoDock/" prefix, deleted when the user disconnects that account and when Kaleo Dock is uninstalled, never logged, never written anywhere else, and only ever sent to the service they belong to.
- Build status widget (owner, 22 Dec 2026): it shows CI data, as the site promises ("Passing or failing, without opening the terminal") and the design draws (build number, branch, duration, the last 10 results). In v1 it reads GitHub Actions for a repo the user picks on their connected GitHub account: the latest run on the default branch, or on a branch they choose. No local command execution anywhere in the app: no widget runs a command the user typed.
- Support: support@kaleodock.com.
- Test machine: the owner's Windows 11 PC.
