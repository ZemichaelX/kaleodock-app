# The look round on Windows: pictures of the whole screen, one after each
# thing that happens, on a desk like a real one, for every build before it
# is offered to the owner. Nothing here says whether a picture is right: KD
# Tester looks at each one and judges it (docs/tester/look-round.md). This
# script only fails where a picture could not be taken.
#
# The desk: 1920 x 1200 at 125 %, or the nearest this machine has (it says
# which); icons with names down to the lowest row, so that names lie behind
# the dock; twelve windows of several apps, nine of them minimised; music
# playing; the installer's own wallpapers. "Hide the dock" stands on Always,
# since only then the dock keeps no room and names can lie behind it, so the
# pointer rests at the screen's edge in every picture that shows the dock.
#
# A state is a Scene, or the Desktop with none on, in Kaleo's Light or Dark
# (Windows' own mode set to the same). In each: the start; the dock away and
# back three times; a light window full of words opened, then a dark one;
# both closed; Win+D (KD-447: the widgets stay); every window minimised; the
# wallpaper changed (KD-460); the dock away and back; the next Scene and
# back; the Island hovered, opened, closed, and its second pill too where a
# Scene gives it two.
#
# On Auto, which most buyers have, a state is the start, the first time the
# dock comes back, an app's menu, its previews and the calendar opened from
# the dock (KD-448: they have the dock's tone), and the light window. After
# those: the Desktop in each of the four glasses, Clear, Prism, Frost and
# Solid, in Light and Dark.
#
# With -Beside, instead: the wallpaper alone, which is what Clear is held
# against, then the same desk and the same Alt+Tab, once as Windows has them
# and once as Kaleo does, and one picture with the widgets put on icons.
# Everywhere else they stand top right, where new ones go and the desktop
# has no icons. Last, the wallpaper changed in four ways, and for each a line
# that says whether Kaleo read it again, and after how long (KD-460).
#
# With -OverIcons, instead: a desktop full of files up to its right edge, so
# that widgets, dock and Island all lie on icons and their names, with every
# window minimised. Each of $Scenes in Light and in Dark: the dock there, the
# dock away with the Island closed, then hovered, then open. Then the dock
# on the left, right and on top, on the Desktop. Last, on Auto, a wallpaper
# that is half light and half dark (KD-506).
#
# With -Starts, instead: the start check, which comes before all of the above
# (KD-475: a build hung about a second after every start, with both taskbar
# jobs green). Five starts on this desk, each asked from outside, once a
# second for 60 seconds, whether the dock's, the Island's and the widgets'
# windows answer, with a Scene change and two hovers on the Island in
# between. This part does judge: a window that takes over a second, an "ui
# stall" line, no "panels ready", a crash, a log that stops, a Quit that
# fails or a taskbar that stays away is WRONG, and a Scene change or a hover
# that didn't happen is NOT JUDGED, which is red too. After the five, one
# more start opens each panel once: over 200 ms from the press is WRONG, and
# so is a panel whose page never said that it was drawn (KD-480).
#
# Beside each picture's name stands the look the dock, the Island and the
# widgets logged last. The pictures are in $OutDir as PNG, with looks.txt,
# and in the log as JPEG (KALEO_SHOT, base64 that begins with /9j/).
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir,
    # Which states: the Scenes by name and "desktop", with commas between.
    [string]$Scenes = 'desktop,focus,game,stream,chill,night,code,create',
    [ValidateSet('light', 'dark', 'auto')] [string]$Tone = 'light',
    [switch]$Beside,
    [switch]$OverIcons,
    [switch]$Starts,
    # Only Edit dock, opened three times after each of four starts.
    [switch]$EditDock,
    # Only the dock's tone after a Scene change on Auto, 32 of them.
    [switch]$SceneTones,
    # Only the bar's own colours after ten starts in Dark (KD-514).
    [switch]$PatchStarts,
    # Only Chill in Dark, all of its steps: a try of the round itself.
    [switch]$OneState,
    # Only the pointer's jumps from Start to an app without a window (KD-517).
    [switch]$NameJumps,
    # Only the colours of the patches over a window (KD-520).
    [switch]$PatchColours,
    # Only the hand that moves over the icons while a window comes (KD-520).
    [switch]$MovingHand,
    # Only windows dragged under a dock that never hides (KD-524).
    [switch]$NeverHides,
    # Only every Scene on its own wallpaper, for the launch table.
    [switch]$SceneWalls,
    # Only what opens from the dock and the Island, in every tone, over five
    # grounds.
    [switch]$PanelTexts,
    # Only the dock on the sides and on top and over half and half wallpapers.
    [switch]$SideTexts,
    # Only a minimised window, which stays so when a panel or a menu closes.
    [switch]$StaysMinimised,
    # Only the widgets in every size in a tone against the wallpaper, and on
    # Auto, with films of a song's change, a drag and a new size (KD-484).
    [switch]$WidgetSizes,
    # Only the dock, the widgets and the closed Island over half and half
    # wallpapers in every tone, and in the other glasses over plain ones.
    [switch]$MoreTexts,
    # Only tooltip, toast, Alt+Tab, Settings and the license window, in every
    # tone over wallpapers and windows, and the dock and the closed Island
    # over a light and a dark window in Prism, Frost and Solid.
    [switch]$RestTexts,
    # The panels, menus, previews, Alt+Tab, a toast, the tooltip and the dock on
    # the sides in this glass.
    [ValidateSet('', 'frost', 'prism', 'solid', 'mild', 'tips')][string]$Glass = '',
    # KD-548: the picked blue in Settings and Alt+Tab in every Scene, and
    # Settings' Wallpapers page of the installed app.
    [switch]$SceneBlue,
    # Only how Windows' bar and the dock change places: the first start after
    # the install, six starts over a full-size window on Never, and starts
    # with the pointer resting on Windows' Start (KD-532, KD-538).
    [switch]$BarChange,
    # KD-579: the Island starts before the desktop's icons are there, as at
    # sign-in, and Explorer restarts under it.
    [switch]$LateIcons,
    [switch]$WordPlaces,
    [switch]$FrostWords,
    # The small words on Auto over three plain greys, at four places (KD-510).
    [switch]$GreyWords,
    # The same over Kaleo's own pictures, where lane 4 reckons them worst.
    [switch]$OwnWords,
    # The widgets' words at the edge of a half and half wallpaper, at four places.
    [switch]$EdgeWords,
    [switch]$NameRoom,
    [switch]$NameGrid,
    # #548, widgets over icons without boxes: the field you type in, a song
    # that plays, a drag and a tone picked by hand; and processor time.
    [switch]$WidgetCases,
    [switch]$TypedWords,
    [switch]$PageDraws,
    [switch]$NameDock,
    [switch]$DarkSmall,
    [switch]$WidgetCpu,
    # KD-538 alone: Windows' label of Start at five starts, and its other popups.
    [switch]$StartLabel,
    [switch]$TenStarts,
    [switch]$PanelTimes,
    [switch]$NameCloses,
    [switch]$LoneDialog,
    # KD-570: no second shape inside the Island over the desktop's icons.
    [switch]$IslandShape,
    # KD-462: the same for every widget in S, M and L.
    [switch]$WidgetIcons,
    # KD-576: every widget with an icon just beside it.
    [switch]$WidgetBeside,
    # KD-485, 501, 502, 496 and 497, each in the state that had the fault.
    [switch]$Mended,
    # KD-571: the Island's page listens late, over a window in the other tone.
    [switch]$LateIsland,
    [switch]$BellPresses,
    [switch]$MixedWindow,
    [switch]$SetupTexts,
    [switch]$AutoClear,
    # Only the very first start after the install and the very first Edit dock.
    [switch]$FirstStart
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Walls.cs')
Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs'), (Join-Path $PSScriptRoot 'Film.cs')
Add-Type -Path (Join-Path $PSScriptRoot 'Bars.cs')
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
public static class LookDesk {
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }
    delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd, uint which);
    [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr hwnd, int index);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
    public static string TitleOf(IntPtr hwnd) { var title = new StringBuilder(256); GetWindowTextW(hwnd, title, 256); return title.ToString(); }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint processId);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int attribute, out int value, int size);
    [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr hwnd, out RECT box);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr hwnd, int x, int y, int width, int height, bool repaint);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr SendMessageTimeoutW(IntPtr hwnd, uint message, UIntPtr wParam, string lParam, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
    static extern IntPtr SendNumbers(IntPtr hwnd, uint message, UIntPtr wParam, IntPtr lParam, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW", CharSet = CharSet.Unicode)]
    static extern bool SetParameter(uint what, uint number, string value, uint flags);
    // SPI_SETDESKWALLPAPER, saved and told to every window, as Settings does.
    public static bool Wallpaper(string file) { return SetParameter(0x0014, 0, file, 3); }
    [DllImport("shell32.dll")] static extern void SHChangeNotify(int what, uint flags, IntPtr first, IntPtr second);

    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr hwnd, EnumProc proc, IntPtr data);
    // How many letters stand in a window's field for writing, -1 when it has
    // none. The number only, never the words.
    public static int Letters(IntPtr hwnd) {
        int most = -1;
        EnumChildWindows(hwnd, (child, data) => {
            var name = new StringBuilder(128);
            GetClassNameW(child, name, 128);
            UIntPtr count;
            if (name.ToString().IndexOf("Edit", StringComparison.OrdinalIgnoreCase) >= 0 && SendNumbers(child, 0x000E, UIntPtr.Zero, IntPtr.Zero, 2, 1000, out count) != IntPtr.Zero) most = Math.Max(most, (int)count.ToUInt32());
            return true;
        }, IntPtr.Zero);
        return most;
    }

    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW", CharSet = CharSet.Unicode)]
    static extern IntPtr SendForText(IntPtr hwnd, uint message, UIntPtr wParam, StringBuilder lParam, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", EntryPoint = "IsWindowVisible")] static extern bool PieceShown(IntPtr hwnd);
    [DllImport("user32.dll", EntryPoint = "GetWindowRect")] static extern bool PieceBox(IntPtr hwnd, [Out] int[] box);
    [StructLayout(LayoutKind.Sequential)] public struct Piece { public IntPtr Hwnd; public string Class, Text; public int Left, Top, Right, Bottom; }
    // The parts of a plain Windows window that show words: its texts and its
    // buttons, which tell UI Automation of nothing in our installer.
    public static List<Piece> Pieces(IntPtr hwnd) {
        var found = new List<Piece>();
        EnumChildWindows(hwnd, (child, data) => {
            if (!PieceShown(child)) return true;
            var name = new StringBuilder(128);
            GetClassNameW(child, name, 128);
            var text = new StringBuilder(1024);
            UIntPtr count;
            SendForText(child, 0x000D, (UIntPtr)1024u, text, 2, 1000, out count);
            var box = new int[4];
            if (text.ToString().Trim().Length > 0 && PieceBox(child, box) && box[2] > box[0] && box[3] > box[1])
                found.Add(new Piece { Hwnd = child, Class = name.ToString(), Text = text.ToString(), Left = box[0], Top = box[1], Right = box[2], Bottom = box[3] });
            return true;
        }, IntPtr.Zero);
        return found;
    }

    // The windows Alt+Tab would list, Kaleo's own and the shell's left out:
    // the handle, the process and the title's length, never the title.
    public static List<KeyValuePair<IntPtr, uint>> Apps() {
        var found = new List<KeyValuePair<IntPtr, uint>>();
        EnumWindows((hwnd, data) => {
            int cloaked;
            if (!IsWindowVisible(hwnd) || GetWindow(hwnd, 4) != IntPtr.Zero) return true;
            if ((GetWindowLongW(hwnd, -20) & 0x80) != 0) return true; // WS_EX_TOOLWINDOW
            if (DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) == 0 && cloaked != 0) return true;
            var title = new StringBuilder(256);
            GetWindowTextW(hwnd, title, 256);
            var name = new StringBuilder(128);
            GetClassNameW(hwnd, name, 128);
            string of = name.ToString(), says = title.ToString();
            if (says.Length == 0 || says.StartsWith("Kaleo Dock") || of == "Progman" || of == "WorkerW" || of == "Shell_TrayWnd") return true;
            uint id;
            GetWindowThreadProcessId(hwnd, out id);
            found.Add(new KeyValuePair<IntPtr, uint>(hwnd, id));
            return true;
        }, IntPtr.Zero);
        return found;
    }
    // Every popup window on the screen, whoever's: class, its program, owner
    // and parent by class, style bits, size and place, never a text.
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint which);
    static string ClassOf(IntPtr hwnd) { if (hwnd == IntPtr.Zero) return "none"; var name = new StringBuilder(128); GetClassNameW(hwnd, name, 128); return name.ToString(); }
    public static List<string> Popups() {
        var found = new List<string>();
        EnumWindows((hwnd, data) => {
            RECT at;
            int cloaked;
            if (!IsWindowVisible(hwnd) || GetFrame(hwnd, 9, out at, 16) != 0) return true;
            if (DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) == 0 && cloaked != 0) return true;
            int style = GetWindowLongW(hwnd, -16), more = GetWindowLongW(hwnd, -20);
            string of = ClassOf(hwnd);
            if ((style & unchecked((int)0x80000000)) == 0 && of != "Xaml_WindowedPopupClass") return true;
            if (of == "Progman" || of == "WorkerW" || of == "Shell_TrayWnd") return true;
            uint id;
            GetWindowThreadProcessId(hwnd, out id);
            string who = "?";
            try { who = System.Diagnostics.Process.GetProcessById((int)id).ProcessName; } catch (Exception) { }
            found.Add(string.Format("{0} of {1}, owner {2}, parent {3}, style {4:X8}, ex {5:X8}, {6} x {7} at {8},{9}", of, who, ClassOf(GetWindow(hwnd, 4)), ClassOf(GetAncestor(hwnd, 1)), style, more, at.Right - at.Left, at.Bottom - at.Top, at.Left, at.Top));
            return true;
        }, IntPtr.Zero);
        return found;
    }
    // Small windows of the shell's own, a button's label for one, that lie
    // on a place: class, process id and where, never the text.
    public static List<string> Labels(int left, int top, int right, int bottom) {
        var found = new List<string>();
        uint shell;
        GetWindowThreadProcessId(FindBar("Shell_TrayWnd", null), out shell);
        EnumWindows((hwnd, data) => {
            RECT at;
            int cloaked;
            uint id;
            if (!IsWindowVisible(hwnd) || GetFrame(hwnd, 9, out at, 16) != 0) return true;
            if (DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) == 0 && cloaked != 0) return true;
            GetWindowThreadProcessId(hwnd, out id);
            int wide = at.Right - at.Left, high = at.Bottom - at.Top;
            if (id != shell || wide < 8 || high < 8 || wide > 500 || high > 120) return true;
            if (at.Right <= left || at.Left >= right || at.Bottom <= top || at.Top >= bottom) return true;
            var name = new StringBuilder(128);
            GetClassNameW(hwnd, name, 128);
            found.Add(name + " " + wide + " x " + high + " at " + at.Left + "," + at.Top);
            return true;
        }, IntPtr.Zero);
        return found;
    }
    [DllImport("user32.dll", EntryPoint = "FindWindowW", CharSet = CharSet.Unicode)] static extern IntPtr FindBar(string name, string title);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
    [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")] static extern int GetFrame(IntPtr hwnd, int attribute, out RECT value, int size);
    // Which of those windows lie in a rectangle of the screen (the dock's
    // glass), and how much of it they fill together, in percent. Minimised
    // ones don't. Each as "process id: what it fills of the rectangle".
    public static int Behind(int left, int top, int right, int bottom, List<string> which) {
        const int across = 100, down = 5;
        var filled = new bool[across * down];
        foreach (var app in Apps()) {
            RECT at;
            if (IsIconic(app.Key) || GetFrame(app.Key, 9, out at, 16) != 0) continue; // DWMWA_EXTENDED_FRAME_BOUNDS
            int count = 0;
            for (int i = 0; i < filled.Length; i++) {
                double x = left + (right - left) * (i % across + 0.5) / across, y = top + (bottom - top) * (i / across + 0.5) / down;
                if (x < at.Left || x >= at.Right || y < at.Top || y >= at.Bottom) continue;
                filled[i] = true;
                count++;
            }
            if (count > 0) which.Add(app.Value + ":" + 100 * count / filled.Length);
        }
        int all = 0;
        foreach (bool one in filled) if (one) all++;
        // Any at all is at least 1, so that 0 means none.
        return all == 0 ? 0 : Math.Max(1, 100 * all / filled.Length);
    }
    // The strip a hidden dock keeps is 2 px (autohide.rs, STRIP_PX): its
    // window is clipped to it. 0 where the window has no clip.
    public static int ClipDepth(IntPtr hwnd) {
        RECT box;
        return GetWindowRgnBox(hwnd, out box) < 2 ? 0 : Math.Min(box.Bottom - box.Top, box.Right - box.Left);
    }
    // Windows' own mode changed, told to every window as Settings does.
    public static void TellMode() {
        UIntPtr result;
        SendMessageTimeoutW((IntPtr)0xFFFF, 0x001A, UIntPtr.Zero, "ImmersiveColorSet", 2, 5000, out result);
    }
    // The desktop's icons set out anew in the room there is (LVM_ARRANGE).
    public static void Arrange(IntPtr icons) {
        UIntPtr result;
        SendNumbers(icons, 0x1016, UIntPtr.Zero, IntPtr.Zero, 2, 5000, out result);
    }
    // Every icon at a place of ours, row by row, off Windows' grid: its rows
    // `first`, `first` + `down` and so on from the screen's top.
    public static int SetOut(IntPtr icons, int first, int across, int down, int inRow) {
        UIntPtr result;
        // LVM_SETEXTENDEDLISTVIEWSTYLE: no LVS_EX_SNAPTOGRID.
        SendNumbers(icons, 0x1036, (UIntPtr)0x80000, IntPtr.Zero, 2, 5000, out result);
        SendNumbers(icons, 0x1004, UIntPtr.Zero, IntPtr.Zero, 2, 5000, out result);
        int count = (int)result.ToUInt32();
        for (int n = 0; n < count; n++) {
            int x = 20 + n % inRow * across, y = first + n / inRow * down;
            // LVM_SETITEMPOSITION
            SendNumbers(icons, 0x100F, (UIntPtr)n, (IntPtr)((y << 16) | (x & 0xFFFF)), 2, 5000, out result);
        }
        return count;
    }
    // One icon at a place of ours.
    public static void SetOne(IntPtr icons, int n, int x, int y) {
        UIntPtr result;
        SendNumbers(icons, 0x100F, (UIntPtr)n, (IntPtr)((y << 16) | (x & 0xFFFF)), 2, 5000, out result);
    }
    [DllImport("user32.dll")] static extern void NotifyWinEvent(uint what, IntPtr hwnd, int thing, int child);
    // EVENT_OBJECT_LOCATIONCHANGE of the list's first item, OBJID_CLIENT.
    public static void SayMoved(IntPtr icons) { NotifyWinEvent(0x800B, icons, -4, 1); }
    // How Windows' own means measure an icon's name, as Kaleo does it.
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct LogFont { public int Height, Width, Escapement, Orientation, Weight; public byte Italic, Underline, StrikeOut, Letters, OutPrecision, ClipPrecision, Quality, PitchAndFamily; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string FaceName; }
    [StructLayout(LayoutKind.Sequential)] public struct Room { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SystemParametersInfoForDpi(uint action, uint size, ref LogFont font, uint flags, uint dpi);
    [DllImport("gdi32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateFontIndirectW(ref LogFont font);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr thing);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr thing);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int DrawTextW(IntPtr dc, string words, int count, ref Room at, uint how);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint flags);
    [DllImport("user32.dll")] static extern IntPtr GetWindowDpiAwarenessContext(IntPtr hwnd);
    [DllImport("user32.dll")] static extern int GetAwarenessFromDpiAwarenessContext(IntPtr context);
    [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr monitor, int kind, out uint across, out uint down);
    // The scale Windows gives for the icons' own window, and for its screen.
    public static string IconsScale(IntPtr icons) {
        uint across, down;
        GetDpiForMonitor(MonitorFromWindow(icons, 2), 0, out across, out down);
        IntPtr top = GetAncestor(icons, 2);
        return "the icons' list " + GetDpiForWindow(icons) + ", the window it is in " + GetDpiForWindow(top) + ", its screen " + across + " dpi; awareness " + GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(icons)) + " (0 none, 1 the system's, 2 each screen's)";
    }
    public static string NameRoom(IntPtr icons, uint dpi, string name) {
        UIntPtr result;
        SendNumbers(icons, 0x1033, UIntPtr.Zero, IntPtr.Zero, 2, 5000, out result);
        int across = (int)(result.ToUInt32() & 0xFFFF), down = (int)(result.ToUInt32() >> 16);
        var font = new LogFont();
        bool has = SystemParametersInfoForDpi(0x1F, (uint)Marshal.SizeOf(typeof(LogFont)), ref font, 0, dpi);
        IntPtr made = CreateFontIndirectW(ref font), dc = CreateCompatibleDC(IntPtr.Zero), before = SelectObject(dc, made);
        var says = new StringBuilder("spacing " + across + " x " + down + ", font " + has + " " + font.FaceName + " " + font.Height);
        foreach (int room in new[] { 0, across - (int)(8 * dpi / 96), across })
            foreach (uint how in room == 0 ? new uint[] { 0x20 } : new uint[] { 0x10 | 0x2000, 0x10 }) {
                var at = new Room { Right = room };
                int high = DrawTextW(dc, name, name.Length, ref at, how | 0x400 | 0x1 | 0x800);
                says.Append(room == 0 ? "; in one line " : (how & 0x2000) != 0 ? "; as Kaleo asks in " + room + ": " : "; plain in " + room + ": ").Append(at.Right - at.Left).Append(" x ").Append(high);
            }
        SelectObject(dc, before); DeleteObject(made); DeleteDC(dc);
        return says.ToString();
    }
    [DllImport("user32.dll")] static extern int SetWindowRgn(IntPtr hwnd, IntPtr region, bool redraw);
    [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int left, int top, int right, int bottom);
    // There, visible and with every icon in its place, and nothing of it drawn.
    public static int Draws(IntPtr icons, bool on) { return SetWindowRgn(icons, on ? IntPtr.Zero : CreateRectRgn(0, 0, 0, 0), true); }
    public static void DesktopChanged() { SHChangeNotify(0x08000000, 0x1000, IntPtr.Zero, IntPtr.Zero); }
    public static void Key(byte key, bool up) { keybd_event(key, 0, up ? 2u : 0u, UIntPtr.Zero); }
}
// Asks one window of a program once a second whether it answers: WM_NULL,
// which does nothing, with a second to come back. On a thread of its own, so
// that no act of the script and no other window's silence holds it up.
// How long one window left a question open, at its longest.
public class Silence {
    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
    static extern IntPtr SendNumbers(IntPtr hwnd, uint message, UIntPtr wParam, IntPtr lParam, uint flags, uint timeout, out UIntPtr result);
    readonly IntPtr hwnd;
    readonly System.Diagnostics.Stopwatch since = System.Diagnostics.Stopwatch.StartNew();
    readonly System.Threading.Thread thread;
    volatile bool stop;
    volatile int longest, at, asked;
    public int Longest { get { return longest; } }
    public int At { get { return at; } }
    public int Asked { get { return asked; } }
    public Silence(IntPtr hwnd) {
        this.hwnd = hwnd;
        thread = new System.Threading.Thread(Run);
        thread.IsBackground = true;
        thread.Start();
    }
    public void Stop() { stop = true; thread.Join(35000); }
    void Run() {
        while (!stop) {
            long began = since.ElapsedMilliseconds;
            UIntPtr result;
            if (SendNumbers(hwnd, 0, UIntPtr.Zero, IntPtr.Zero, 0, 30000, out result) != IntPtr.Zero) asked = asked + 1;
            int took = (int)(since.ElapsedMilliseconds - began);
            if (took > longest) { longest = took; at = (int)began; }
            System.Threading.Thread.Sleep(25);
        }
    }
}
public class Asker {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string name, string title);
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsHungAppWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint processId);
    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
    static extern IntPtr SendNumbers(IntPtr hwnd, uint message, UIntPtr wParam, IntPtr lParam, uint flags, uint timeout, out UIntPtr result);
    readonly string title;
    readonly uint process;
    readonly System.Diagnostics.Stopwatch since = System.Diagnostics.Stopwatch.StartNew();
    readonly List<string> silent = new List<string>();
    readonly System.Threading.Thread thread;
    volatile bool stop;
    volatile int asked, inRow, absent, longest;
    public string Title { get { return title; } }
    public int Asked { get { return asked; } }
    public int Absent { get { return absent; } }
    public int Longest { get { return longest; } }
    public int InRow { get { return inRow; } }
    public string[] Silent { get { lock (silent) return silent.ToArray(); } }
    public Asker(string title, uint process) {
        this.title = title;
        this.process = process;
        thread = new System.Threading.Thread(Run);
        thread.IsBackground = true;
        thread.Start();
    }
    public void Stop() { stop = true; thread.Join(3000); }
    void Run() {
        while (!stop) {
            long began = since.ElapsedMilliseconds;
            uint of = 0;
            IntPtr hwnd = FindWindowW(null, title);
            if (hwnd != IntPtr.Zero) GetWindowThreadProcessId(hwnd, out of);
            if (hwnd == IntPtr.Zero || of != process) absent = absent + 1;
            else {
                UIntPtr result;
                bool answered = SendNumbers(hwnd, 0, UIntPtr.Zero, IntPtr.Zero, 0, 1000, out result) != IntPtr.Zero;
                int took = (int)(since.ElapsedMilliseconds - began);
                // Gone while it was asked is no silence.
                if (answered || IsWindow(hwnd)) {
                    asked = asked + 1;
                    if (took > longest) longest = took;
                    inRow = answered ? 0 : inRow + 1;
                    if (!answered) lock (silent) silent.Add((began / 1000.0).ToString("0.0", System.Globalization.CultureInfo.InvariantCulture) + " s" + (IsHungAppWindow(hwnd) ? " (hung, says Windows)" : ""));
                }
            }
            long rest = 1000 - (since.ElapsedMilliseconds - began);
            if (rest > 0) System.Threading.Thread.Sleep((int)rest);
        }
    }
}
}
'@

$Numbers = [ordered]@{ desktop = 0; focus = 1; game = 2; stream = 3; chill = 4; night = 5; code = 6; create = 7 }
$Other = @{ light = 'dark'; dark = 'light' }
# On Auto the dock takes its ink from the wallpaper: a light one, as the
# app's own.
$script:paper = if ($Tone -eq 'dark') { 'dark' } else { 'light' }
$SettingsFile = Join-Path $script:DataDir 'settings.json'
$desk = Join-Path $env:RUNNER_TEMP 'look-round-desk'
New-Item -ItemType Directory -Force -Path $OutDir, $desk | Out-Null
$sheet = Join-Path $OutDir 'looks.txt'

$script:taken = 0
$missing = [Collections.Generic.List[string]]::new()
$unseen = [Collections.Generic.List[string]]::new()
$wrong = [Collections.Generic.List[string]]::new()
# The app itself says that something doesn't work: red, whatever the pictures.
function Write-Wrong([string]$What) {
    Write-Host "::error::WRONG $What"
    $wrong.Add($What)
}
# Not a pass: red, with its name in the last line.
$unjudged = [Collections.Generic.List[string]]::new()
function Write-NotJudged([string]$What) {
    Write-Host "::error::NOT JUDGED $What"
    $unjudged.Add($What)
}
function Write-NotTaken([string]$Name, [string]$Why) {
    Write-Host "::error::NOT TAKEN $Name : $Why"
    $missing.Add($Name)
}
function Write-NotSeen([string]$What) {
    if ($unseen.Contains($What)) { return }
    Write-Host "  NOT SEEN: $What"
    $unseen.Add($What)
}

# --- the looks, from the dock's log

# The last word on each part since the dock started, as the log had it.
function Reset-Looks { $script:looksAt = Get-LogLength; $script:dockSays = '-'; $script:islandSays = '-'; $script:widgetsSay = [ordered]@{} }
function Update-Looks {
    $now = Get-LogLength
    foreach ($line in ((Read-LogSince $script:looksAt) -split "`r?`n")) {
        if ($line -match "glass: the dock's look (.+)$") { $script:dockSays = $Matches[1] }
        elseif ($line -match 'island: look (.+)$') { $script:islandSays = $Matches[1] }
        # From KD-443 on: a surface on the desktop with more glass than its
        # style's own, how much, and which of its texts asked for it.
        elseif ($line -match "glass: more than the style's own on the desktop shows=(.+?) (percent=.+)$") { $script:widgetsSay["$($Matches[1]), more than the style's own"] = "$($Matches[2]) (at $script:step)" }
        elseif ($line -match "glass: a widget's look in each tone .*?Widget\((\w+), (\w+)\).*?looks=(.+)$") { $script:widgetsSay["$($Matches[1]) $($Matches[2]), in each tone"] = "$($Matches[3]) (at $script:step)" }
    }
    $script:looksAt = $now
}
# What Windows itself has behind the dock, not what the app thinks: a sign may
# have the soft backing only where something lies right behind that sign, a
# window's words, a name or a picture (KD-563, decided 27 December in place of
# "all together over a window" of KD-479).
function Get-BehindDock {
    # The place of the glass comes from the page, and there the dock may hang.
    if ($Starts) { return 'not asked in the start check' }
    try {
        if (Test-DockAway) { return 'the dock is away' }
        $glass = Get-DockGlassRect
        if ($null -eq $glass) { return 'not known: no dock was found' }
        $which = [Collections.Generic.List[string]]::new()
        $percent = [KaleoCi.LookDesk]::Behind($glass.Left, $glass.Top, $glass.Right, $glass.Bottom, $which)
        if ($percent -eq 0) { return 'desktop' }
        $named = $which | ForEach-Object { $id, $part = $_ -split ':'; "$((Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName) $part %" }
        return "window, $percent % of the dock ($($named -join ', '))"
    } catch { return "not known: $_" }
}
function Write-Looks([string]$Name) {
    Update-Looks
    $lines = @("$Name", "  behind  $script:behind", "  dock    $script:dockSays", "  Island  $script:islandSays")
    # The core logs what each widget would take in Light and in Dark, when
    # it works it out anew: the step's number says when. A Scene left keeps
    # its widgets in this list. The one tone they all get together isn't in
    # the log.
    $lines += if ($script:widgetsSay.Count) { $script:widgetsSay.GetEnumerator() | ForEach-Object { "  widget  $($_.Key): $($_.Value)" } } else { '  widget  -' }
    $lines | ForEach-Object { Write-Host "  $_" }
    Add-Content -Path $sheet -Value $lines -Encoding utf8NoBOM
}

# --- pictures

$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
$quality = New-Object Drawing.Imaging.EncoderParameters 1
$quality.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), ([long]80)
# Nothing on it at all: every place looked at has one colour.
function Test-Blank($Bitmap) {
    $first = $Bitmap.GetPixel(0, 0).ToArgb()
    for ($y = 0; $y -lt $Bitmap.Height; $y += 40) {
        for ($x = 0; $x -lt $Bitmap.Width; $x += 40) { if ($Bitmap.GetPixel($x, $y).ToArgb() -ne $first) { return $false } }
    }
    return $true
}
# Windows' own label of its Start button once stayed on the dock in 48
# pictures and three starts (run 52076865051), after the bar under it was
# hidden. Said once in each state.
function Test-NoLabel([string]$Name) {
    if ($Starts -or $script:behind -match '^(the dock is away|not known)' -or $script:labelled -eq $script:state) { return }
    try {
        $glass = Get-DockGlassRect
        if (-not $glass) { return }
        $labels = @([KaleoCi.LookDesk]::Labels($glass.Left, $glass.Top, $glass.Right, $glass.Bottom))
        if (-not $labels.Count) { return }
        $script:labelled = $script:state
        Add-Type -AssemblyName System.Windows.Forms
        Write-Wrong "LABEL ${Name}: something of Windows' own lies on the dock: $($labels -join '; '); the pointer at $([System.Windows.Forms.Cursor]::Position), the dock started $([int]([DateTime]::UtcNow - $script:run.Process.StartTime.ToUniversalTime()).TotalSeconds) s ago"
    } catch { Write-Host "  whether a label of Windows lies on the dock: $_" }
}
function Save-Picture([string]$Name) {
    $bitmap = Get-ScreenBitmap 0 0 ([KaleoCi.Native]::GetSystemMetrics(0)) ([KaleoCi.Native]::GetSystemMetrics(1))
    try {
        $script:behind = Get-BehindDock
        Write-Host "  BEHIND THE DOCK ${Name}: $script:behind"
        if (Test-Blank $bitmap) { throw 'the picture is one colour all over' }
        Save-Bitmap $bitmap $Name
        Test-NoLabel $Name
    } finally { $bitmap.Dispose() }
}
# One place of a picture already taken, three times as large, to be looked at.
function Save-Close([string]$Name, $Place) {
    try {
        $whole = [Drawing.Bitmap]::new((Join-Path $OutDir "$Name.png"))
        $edge = 12
        $from = [Drawing.Rectangle]::new([Math]::Max(0, $Place.Left - $edge), [Math]::Max(0, $Place.Top - $edge), $Place.Width + 2 * $edge, $Place.Height + 2 * $edge)
        $close = [Drawing.Bitmap]::new(3 * $from.Width, 3 * $from.Height)
        $on = [Drawing.Graphics]::FromImage($close)
        $on.InterpolationMode = 'NearestNeighbor'
        $on.PixelOffsetMode = 'Half'
        $on.DrawImage($whole, [Drawing.Rectangle]::new(0, 0, $close.Width, $close.Height), $from, [Drawing.GraphicsUnit]::Pixel)
        $on.Dispose()
        $whole.Dispose()
        Save-Bitmap $close "$Name-close"
        $close.Dispose()
    } catch { Write-Host "  no close picture of ${Name}: $_" }
}
function Save-Bitmap($Bitmap, [string]$Name) {
    $Bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $memory = New-Object IO.MemoryStream
    $Bitmap.Save($memory, $jpeg, $quality)
    $data = [Convert]::ToBase64String($memory.ToArray())
    $script:taken++
    $size = 12000
    $count = [Math]::Ceiling($data.Length / $size)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))"
    }
}
# One step: what is done, then its picture and the looks. A step that fails
# costs its own picture and no other.
# Where each button of the dock begins, from the left.
$script:tiles = @{}
function Get-TileLefts {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.BoundingRectangle.Width -gt 0 } | ForEach-Object { [int]$_.Current.BoundingRectangle.Left } | Sort-Object
}
function Step([string]$Name, [scriptblock]$Do) {
    $full = '{0}-{1:d2}-{2}' -f $script:state, (++$script:step), $Name
    $script:lastStep = $null
    $began = Get-LogLength
    Write-Host "== $full"
    try {
        & $Do
        Save-Picture $full
        $script:lastStep = $full
        if ($Name -in 'start', 'away-and-back-1', 'away-and-back-3', 'both-closed') { $script:tiles[$full] = @(Get-TileLefts) }
        Write-Looks $full
    } catch {
        Write-NotTaken $full "$_"
        (Read-LogSince $began) -split "`n" | Select-Object -Last 30 | ForEach-Object { Write-Host "  log: $("$_".Trim())" }
    }
}

# --- the dock

function Get-Dock { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-Island { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island') }
function Test-DockAway { [KaleoCi.LookDesk]::ClipDepth((Get-Dock)) -in 1, 2 }
function Test-DockAtRest {
    $shadow = Get-ShadowWindow
    -not (Test-DockAway) -and $shadow -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($shadow)
}
# At the screen's right edge, past the desktop's files: resting on one
# brings up its tip.
function Send-PointerAside {
    Send-PointerTo ([KaleoCi.Native]::GetSystemMetrics(0) - 3) ([int]([KaleoCi.Native]::GetSystemMetrics(1) * 0.55))
}
function Hide-Dock {
    Send-PointerAside
    Wait-Until -TimeoutMs 15000 -What 'the dock away past the edge' -Condition { Test-DockAway } | Out-Null
    Start-Sleep -Milliseconds 500
}
# A dock that does not come to the pointer at the edge is red (three of 128
# first hides after a start, 2026-12-26). This says what there is to say:
# where the pointer is, whose window lies there, how deep the dock's clip is,
# and whether one more pixel of the pointer's way brings it, as a hand would.
function Get-WhyAway([int]$X, [int]$Y) {
    try {
        Add-Type -AssemblyName System.Windows.Forms
        $at = [System.Windows.Forms.Cursor]::Position
        $there = Get-WindowAtPoint $at.X $at.Y
        $class = [Text.StringBuilder]::new(128)
        [void][KaleoCi.Layers]::GetClassNameW($there, $class, 128)
        $whose = if ($there -eq (Get-Dock)) { "the dock's own window" } else { "a window of class '$class'" }
        $said = "(pointer at $($at.X), $($at.Y), asked for $X, $Y; under it $whose; the dock's clip $([KaleoCi.LookDesk]::ClipDepth((Get-Dock))) px"
        Send-PointerTo ($X + 1) $Y
        $came = try { Wait-Until -TimeoutMs 2000 -What 'the dock' -Condition { Test-DockAtRest } | Out-Null; 'brought it' } catch { 'did not bring it' }
        return "$said; one more pixel $came)"
    } catch { return "(why is not known: $_)" }
}
# The pointer rests at the edge below the clock, the end of the dock where
# no icon grows under it.
function Show-Dock {
    $screen = [KaleoCi.Native]::GetSystemMetrics(1)
    $x = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)
    Send-PointerTo $x ($screen - 1)
    try { Wait-Until -TimeoutMs 10000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null }
    catch { throw "$_ $(Get-WhyAway $x ($screen - 1))" }
    $glass = Get-DockGlassRect
    if ($glass) { Send-PointerTo ($glass.Right - [int](40 * (Get-DisplayScale))) ($screen - 1) }
    Start-Sleep -Milliseconds 1500
    if (-not (Test-DockAtRest)) { throw 'the dock did not stay while the pointer was at the edge' }
}
function Read-Settings { try { Get-Content $SettingsFile -Raw | ConvertFrom-Json } catch { $null } }
function Edit-Settings([scriptblock]$Change) {
    $settings = Get-Content $SettingsFile -Raw | ConvertFrom-Json
    & $Change $settings
    Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
}
function Start-LookDock([string]$Bench = '') {
    # Off the Island: one that comes to where the pointer already lies takes
    # it for a resting hand until it has moved (KD-419).
    Send-PointerAside
    Reset-Looks
    $at = Get-LogLength
    $script:startedAt = $at
    $script:run = Start-Dock $script:Dock $Bench
    Wait-Until -TimeoutMs 20000 -What 'the keys' -Condition { (Read-LogSince $at) -match 'scenes: Alt\+1' } | Out-Null
    Wait-Until -TimeoutMs 20000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
    $said = @((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'transparency effects.*surfaces (solid|glass)' }) | Select-Object -Last 1
    $want = if ($script:style -eq 'solid') { 'solid' } else { 'glass' }
    if ($said -notmatch "surfaces $want\b") { throw "the dock has to start $want here, and says: '$("$said".Trim())'" }
}
function Stop-LookDock {
    # KD-473: a throw to the edge that only Windows saw. It is the one proof
    # that the mend was needed and held, so it is said wherever it happens.
    if ($script:run) {
        $told = [regex]::Matches([string](Read-LogSince $script:startedAt), "Windows said that the pointer is at the edge, the page didn't").Count
        if ($told) { Write-Host "  KD-473, ${script:state}: the page had missed the pointer $told times, Windows told" }
        # The whole log of a start whose thread stood still: at the round's end
        # only the last start's is there.
        $its = [string](Read-LogSince $script:startedAt)
        if (@([regex]::Matches($its, 'ui stall: [^\r\n]+') | Where-Object Value -notmatch "before the dock's first show").Count) {
            Write-Host "::group::${script:state}: a stall, so the whole log of this start"
            $its -split "`r?`n" | ForEach-Object { Write-Host "    $_" }
            Write-Host '::endgroup::'
        }
    }
    if ($script:run -and -not $script:run.Process.HasExited) { Stop-Dock $script:Dock $script:run.Process }
    $script:run = $null
}
# However a state ended, the next one starts from the Desktop with no dock
# running. A dock that had to be ended by force is brought back by its
# watchdog, so that one is asked to quit too.
function Reset-Dock {
    if (-not $script:run) { return }
    try { if ((Read-Settings).scenes.on) { Switch-Scene 'desktop' } } catch { Write-Host "  still in its Scene: $_" }
    try { Stop-LookDock } catch {
        Write-Host "  the dock did not quit: $_"
        $script:run.Process | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 5
        Stop-LeftDocks
        Start-Sleep -Seconds 2
        $script:run = $null
    }
}
function Send-SceneKey([string]$Scene) {
    $key = [byte](0x30 + $Numbers[$Scene])
    [KaleoCi.LookDesk]::Key(0x12, $false)
    [KaleoCi.LookDesk]::Key($key, $false)
    Start-Sleep -Milliseconds 30
    [KaleoCi.LookDesk]::Key($key, $true)
    [KaleoCi.LookDesk]::Key(0x12, $true)
}
function Switch-Scene([string]$Scene) {
    Send-SceneKey $Scene
    $wanted = if ($Scene -eq 'desktop') { $null } else { $Scene }
    Wait-Until -TimeoutMs 10000 -What "the Scene $Scene saved" -Condition {
        $now = Read-Settings
        $null -ne $now -and $now.scenes.on -eq $wanted
    } | Out-Null
    # Its wallpaper fades in, and the look follows it.
    Start-Sleep -Seconds 4
}

# --- the desk

function Set-Desk {
    foreach ($size in @(1920, 1200), @(1920, 1080), @(1680, 1050)) {
        $answer = Set-DisplayResolution $size[0] $size[1]
        $now = Get-DisplayResolution
        if ($now.Width -eq $size[0] -and $now.Height -eq $size[1]) { break }
        Write-Host "  $($size -join ' x '): Windows says $answer, the screen has $($now.Width) x $($now.Height)"
    }
    Set-DisplayScale 125
    Start-Sleep -Seconds 3
    # Explorer goes on telling others of the icons at the scale it began with
    # (KD-576, run 52161334375). On a PC that signed in at its scale the two
    # are one; what a scale changed later does is the round's name-room.
    if (-not $NameRoom) { Restart-Explorer }
    $dpi = [KaleoCi.Native]::GetDpiForWindow([KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value))
    # GetDpiForSystem says what it was when this script began.
    $script:scale = $dpi / 96
    Write-Host "The screen: $($now.Width) x $($now.Height) at $([int]($dpi / 0.96)) %"
    if ($now.Width -ne 1920 -or $now.Height -ne 1200 -or $dpi -ne 120) { Write-NotSeen "1920 x 1200 at 125 %: this machine gave $($now.Width) x $($now.Height) at $([int]($dpi / 0.96)) %" }
}
function Get-Icons {
    foreach ($class in 'Progman', 'WorkerW') {
        $top = [IntPtr]::Zero
        while (($top = [KaleoCi.Native]::FindWindowExW([IntPtr]::Zero, $top, $class, [NullString]::Value)) -ne [IntPtr]::Zero) {
            $view = [KaleoCi.Native]::FindWindowExW($top, [IntPtr]::Zero, 'SHELLDLL_DefView', [NullString]::Value)
            if ($view -ne [IntPtr]::Zero) { return [KaleoCi.Native]::FindWindowExW($view, [IntPtr]::Zero, 'SysListView32', [NullString]::Value) }
        }
    }
    return [IntPtr]::Zero
}
# With the dock shown. Windows' taskbar, back while no dock runs, takes the
# lowest row's room: the icons are set out anew. Windows names none of them
# to other programs, so whether names lie under the dock is in the picture.
# A build that helps its texts over names (KD-462) asks Explorer where the
# icons are: the picture waits for its answer, and the line says what it was.
function Set-Icons {
    $since = Get-LogLength
    if (-not (Set-IconsOut)) { return }
    Confirm-Icons $since
}
# The icons alone, with the dock running and away: as on a user's PC they
# lie still when it comes out (KD-509 is about the ones that move under it).
function Set-IconsOut {
    $icons = Get-Icons
    if ($icons -eq [IntPtr]::Zero) { Write-NotSeen "$script:state, names behind the dock: the desktop has no icons"; return $false }
    [KaleoCi.LookDesk]::Arrange($icons)
    Start-Sleep -Seconds 2
    return $true
}
function Confirm-Icons([long]$since) {
    if ((Read-LogSince $script:startedAt) -notmatch 'desktop icons: ') { Write-Host '  this build does not ask where the icons are'; return }
    $asked = 'desktop icons: (asked where they are|where they were).*'
    for ($i = 0; $i -lt 24 -and (Read-LogSince $since) -notmatch $asked; $i++) { Start-Sleep -Milliseconds 250 }
    Start-Sleep -Seconds 1
    # Not asked again where no icon moved: then its last answer holds.
    $said = [regex]::Matches((Read-LogSince $script:startedAt), $asked) | Select-Object -Last 1
    Write-Host "  $(if ($said) { $said.Value.Trim() } else { 'desktop icons: no answer in the log' })"
    # KD-471: then a patch lies behind every text, and Clear isn't clear.
    if (-not $said -or $said.Value -match 'count=None') { Write-Wrong "$script:state, the icons: Kaleo does not learn where they are, so it covers behind every text" }
}
# Icons put somewhere by a message: Windows says nothing of it to anyone, and
# Kaleo went on with the places it had (seen on 2026-12-27: soft lines in the
# Island for icons that had gone). A person's drag does say so. So it is said
# here, and Kaleo has to have asked anew before a picture counts.
function Send-IconsMoved {
    if ((Read-LogSince $script:startedAt) -notmatch 'desktop icons: ') { Write-Host '  this build does not ask where the icons are'; return }
    $since = Get-LogLength
    $heard = { param([int]$Ms) for ($i = 0; $i -lt $Ms / 100; $i++) { if ((Read-LogSince $since) -match 'desktop icons: (asked where they are|where they were)') { return $true }; Start-Sleep -Milliseconds 100 }; $false }
    [KaleoCi.LookDesk]::SayMoved((Get-Icons))
    $by = 'told'
    if (-not (& $heard 3000)) {
        # The end of a press on the empty desktop, at its right edge.
        $by = 'a press on the desktop'
        Send-Click ([KaleoCi.Native]::GetSystemMetrics(0) - 3) ([int](480 * $script:scale))
        Send-PointerAside
        if (-not (& $heard 4000)) { throw 'Kaleo did not ask where the icons are after they were moved' }
    }
    Start-Sleep -Milliseconds 1200
    $said = [regex]::Matches((Read-LogSince $since), 'desktop icons: (asked where they are|where they were).*') | Select-Object -Last 1
    Write-Host "  the icons are elsewhere ($by): $($said.Value.Trim())"
}
function New-DeskFiles([int]$Count) {
    $names = 'Fieldnote draft', 'Release notes', 'Budget', 'Invoice', 'Reading list', 'Trip plan', 'Meeting notes', 'Photo order'
    foreach ($n in 1..$Count) {
        $path = Join-Path ([Environment]::GetFolderPath('Desktop')) "$($names[$n % $names.Count]) $n"
        if ($n % 5) { Set-Content -Path "$path.txt" -Value 'A file for the look round.' } else { New-Item -ItemType Directory -Force -Path $path | Out-Null }
    }
    [KaleoCi.LookDesk]::DesktopChanged()
    Start-Sleep -Seconds 3
}
# Pictures of the user's own, copied out of Kaleo's library: Kaleo takes one
# in there for its own. Never into $OutDir.
function Copy-Wallpaper([string]$From, [string]$Name) {
    $file = Get-ChildItem (Join-Path (Split-Path $script:Dock) 'wallpapers') -Filter "$From-01-*.jpg" -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $file) {
        Write-NotSeen "the real wallpapers: this installer has none for $From"
        $file = Get-Item (Join-Path $PSScriptRoot "..\..\crates\core\src\wallpapers\test\$From-01-test-1-1920x1080.jpg")
    }
    $to = Join-Path $desk "$Name.jpg"
    Copy-Item $file.FullName $to -Force
    return $to
}
function Set-Mode([string]$Tone) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    $light = [int]($Tone -eq 'light')
    Set-ItemProperty -Path $key -Name AppsUseLightTheme -Value $light -Type DWord
    Set-ItemProperty -Path $key -Name SystemUsesLightTheme -Value $light -Type DWord
    Set-ItemProperty -Path $key -Name EnableTransparency -Value 1 -Type DWord
    [KaleoCi.LookDesk]::TellMode()
}
# Opens an app and returns its new window, or nothing if none came.
function Open-App([string]$File, [string[]]$Arguments = @()) {
    $before = @([KaleoCi.LookDesk]::Apps() | ForEach-Object Key)
    try { if ($Arguments.Count) { Start-Process $File -ArgumentList $Arguments } else { Start-Process $File } }
    catch { Write-Host "  $File isn't here"; return }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 12000) {
        $new = @([KaleoCi.LookDesk]::Apps() | Where-Object { $_.Key -notin $before })
        if ($new.Count) {
            Write-Host "  $File, $($clock.ElapsedMilliseconds) ms"
            $script:windows.Add($new[0].Key)
            return
        }
        Start-Sleep -Milliseconds 150
    }
    Write-Host "  $File opened no window"
}
function Open-Windows {
    Write-Host '== twelve windows'
    $script:windows = [Collections.Generic.List[IntPtr]]::new()
    # The machine's own consoles, out of the pictures.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Seconds 1
    $known = @([KaleoCi.LookDesk]::Apps() | ForEach-Object Key)
    $folders = 'Fieldnote', 'Pictures', 'Invoices' | ForEach-Object { New-Item -ItemType Directory -Force -Path (Join-Path $desk $_) }
    $note = Join-Path $desk 'Notes.txt'
    Set-Content -Path $note -Value (@('Fieldnote, notes for the week', '') + (1..40 | ForEach-Object { "$_. The quick brown fox jumps over the lazy dog, then reads the release notes twice." }))
    Open-App 'charmap'
    Open-App 'explorer' "`"$($folders[0])`""
    Open-App 'mspaint'
    Open-App 'cmd' '/k', 'title Build'
    Open-App 'taskmgr'
    Open-App 'explorer' "`"$($folders[1])`""
    Open-App 'control'
    Open-App 'regedit'
    Open-App 'notepad'
    Open-App 'msedge' '--no-first-run', '--new-window', 'about:blank'
    Open-App 'explorer' "`"$($folders[2])`""
    Open-App 'notepad' "`"$note`""
    # What this machine doesn't have is made up for by plain windows.
    foreach ($n in 1..12) {
        if ($script:windows.Count -ge 12) { break }
        Open-App (Get-Process -Id $PID).Path '-NoProfile', '-WindowStyle', 'Hidden', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', '#EDE6DA', '-Ink', '#1C1C20', '-Title', "`"Plan $n`"", '-Box', '500,200,700,460'
    }
    # One that came later than it was waited for has given its place to the
    # next, and the last of them stood open over the widgets (run 52155957735).
    Start-Sleep -Seconds 3
    foreach ($late in [KaleoCi.LookDesk]::Apps() | Where-Object { $_.Key -notin $known -and $_.Key -notin $script:windows }) {
        Write-Host "  a late one, kept minimised: $([KaleoCi.LookDesk]::TitleOf($late.Key))"
        $script:windows.Insert(0, $late.Key)
        [void][KaleoCi.Native]::ShowWindow($late.Key, 6)
    }
    $apps = [KaleoCi.LookDesk]::Apps()
    $processes = @($apps | Where-Object { $_.Key -in $script:windows } | ForEach-Object { (Get-Process -Id $_.Value -ErrorAction SilentlyContinue).Name } | Select-Object -Unique)
    Write-Host "  $($script:windows.Count) windows of $($processes.Count) apps: $($processes -join ', ')"
    if ($script:windows.Count -lt 12) { Write-NotSeen "twelve windows: only $($script:windows.Count) opened" }
}
# Nine minimised, the last three open and clear of the dock's place.
function Set-Windows {
    $scale = Get-DisplayScale
    $open = [Math]::Max(0, $script:windows.Count - 3)
    foreach ($i in 0..($script:windows.Count - 1)) {
        $hwnd = $script:windows[$i]
        if ($i -lt $open) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6); continue }
        [void][KaleoCi.Native]::ShowWindow($hwnd, 9)
        $n = $i - $open
        [void][KaleoCi.LookDesk]::MoveWindow($hwnd, [int]((470 + 230 * $n) * $scale), [int]((110 + 120 * $n) * $scale), [int](560 * $scale), [int](380 * $scale), $true)
        [void][KaleoCi.LookDesk]::SetForegroundWindow($hwnd)
        Start-Sleep -Milliseconds 200
    }
    Start-Sleep -Milliseconds 800
}
function Open-Words([string]$Colour, [string]$Ink, [string]$Title, [string[]]$More = @()) {
    $window = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList (@('-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $Colour, '-Ink', $Ink, '-Title', "`"$Title`"") + $More)
    $script:words += $window
    Wait-Until -TimeoutMs 20000 -What "the window $Title" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title) -ne [IntPtr]::Zero } | Out-Null
    Start-Sleep -Seconds 1
}
function Close-Words {
    foreach ($window in $script:words) { if (-not $window.HasExited) { $window | Stop-Process -Force } }
    $script:words = @()
}
# songs.ps1's player: a song in Windows' media session, no sound. A build
# from before it was there gets the silent track of media-player.ps1.
function Start-Music {
    if (-not (Test-Path (Join-Path $BenchDir 'song-player.exe'))) {
        $state = Join-Path $desk 'player.txt'
        $script:player = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $PSScriptRoot 'media-player.ps1')`"", '-State', "`"$state`""
        Wait-Until -TimeoutMs 30000 -What 'the silent track playing' -Condition { (Test-Path $state) -and (Read-FileFrom $state 0) -match 'Playing' } | Out-Null
        return
    }
    $log = Join-Path $desk 'player.txt'
    $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $BenchDir 'song-player.exe'))
    $start.ArgumentList.Add($log)
    $start.RedirectStandardInput = $true
    $start.UseShellExecute = $false
    $script:player = [Diagnostics.Process]::Start($start)
    Wait-Until -TimeoutMs 10000 -What 'the player' -Condition { (Test-Path $log) -and (Read-FileFrom $log 0) -match '(?m) ready\s*$' } | Out-Null
    foreach ($line in 'open', 'at 60000 3600000', 'song 7', 'play') { $script:player.StandardInput.WriteLine($line) }
    $script:player.StandardInput.Flush()
}

# --- the round

# A Scene is come to by its key, as a user does, which gives it its widgets
# and apps, and then the dock starts in it.
function Start-State([string]$Scene) {
    [KaleoCi.Walls]::Set($script:own[$script:paper], 4)
    Set-Windows
    if ($Scene -ne 'desktop') {
        Start-LookDock
        Switch-Scene $Scene
        Stop-LookDock
    }
    Start-LookDock
}
function Get-IslandPoint([switch]$Second) {
    $island = Get-Island
    if ($island -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($island)) { throw 'the Island is not on screen' }
    $rect = Get-WindowRect $island
    # Beside the middle: with two things on, the Island is two pills and its
    # middle is the gap between them.
    $aside = if ($Second) { 50 } else { -50 }
    return @([int](($rect.Left + $rect.Right) / 2 + $aside * $script:scale), [int]($rect.Top + 20 * $script:scale))
}
# Onto the Island as a hand comes, over a point beside it, and until its
# larger card rests: compact it is 44 high. One that stays closed is no
# picture of a hovered Island, so the step is NOT TAKEN.
function Open-IslandHover([switch]$Second) {
    $since = Get-LogLength
    $at = Get-IslandPoint -Second:$Second
    $beside = if ($Second) { 20 } else { -20 }
    Send-PointerTo ($at[0] + $beside) $at[1]
    Start-Sleep -Milliseconds 60
    Send-PointerTo $at[0] $at[1]
    Wait-Until -TimeoutMs 5000 -What 'the hovered Island to open' -Condition {
        @([regex]::Matches((Read-LogSince $since), 'island: surface spans=.* top=(-?\d+) bottom=(-?\d+)') |
            Where-Object { [int]$_.Groups[2].Value - [int]$_.Groups[1].Value -gt 60 * $script:scale }).Count -gt 0
    } | Out-Null
    Start-Sleep -Milliseconds 1000
}
function Open-Island([switch]$Second) {
    $since = Get-LogLength
    $at = Get-IslandPoint -Second:$Second
    Send-Click $at[0] $at[1]
    Wait-Until -TimeoutMs 5000 -What "the Island's panel" -Condition { (Read-LogSince $since) -match 'island: panel opened' } | Out-Null
    Start-Sleep -Milliseconds 1200
}
function Send-Escape { [KaleoCi.LookDesk]::Key(0x1B, $false); [KaleoCi.LookDesk]::Key(0x1B, $true); Start-Sleep -Milliseconds 700 }
function Send-WinD { foreach ($one in @(0x5B, $false), @(0x44, $false), @(0x44, $true), @(0x5B, $true)) { [KaleoCi.LookDesk]::Key($one[0], $one[1]) } }
# The middle of the first button in the dock whose name matches one of
# these, in their order.
function Get-DockPoint([string[]]$Patterns) {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $all = @([Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button))
    foreach ($pattern in $Patterns) {
        foreach ($one in $all) {
            $r = $one.Current.BoundingRectangle
            if ($one.Current.Name -match $pattern -and $r.Width -gt 0) { return @([int]($r.Left + $r.Width / 2), [int]($r.Top + $r.Height / 2)) }
        }
    }
    throw "the dock has no $($Patterns -join ' or ')"
}
function Wait-Open([string]$Title) {
    Wait-Until -TimeoutMs 8000 -What "$Title on screen" -Condition {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
        $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
    } | Out-Null
    Start-Sleep -Milliseconds 1200
}
# What opens from the dock, over the desktop.
function Test-Opened {
    $app = '^Notepad, ', '^File Explorer, ', '^Task Manager, '
    Step 'app-menu' { Show-Dock; $at = Get-DockPoint $app; Send-Click $at[0] $at[1] $true; Wait-Open 'Kaleo Dock menu' }
    Send-Escape
    Step 'app-previews' { Show-Dock; $at = Get-DockPoint $app; Send-PointerTo $at[0] $at[1]; Wait-Open 'Kaleo Dock previews' }
    Send-Escape
    Step 'calendar' { Hide-Dock; Show-Dock; $at = Get-DockPoint '^\d{1,2}:\d{2}'; Send-Click $at[0] $at[1]; Wait-Open 'Kaleo Dock clock' }
    Send-Escape
}
# With -Glass only the first two pictures, with -Short four more after them.
function Test-State([string]$Scene, [string]$Name, [switch]$Short, [switch]$Glass) {
    $script:state = $Name
    $script:step = 0
    Write-Host "::group::$script:state"
    try {
        Start-State $Scene
        Step 'start' {
            $since = Get-LogLength
            $there = Set-IconsOut
            Show-Dock
            if ($there) { Confirm-Icons $since }
        }
        if ($Name -match '-(light|dark)$') { Test-PanelSpaces $script:lastStep }
        if ($Short -or $Glass) {
            Step 'away-and-back' { Hide-Dock; Show-Dock }
            if ($Short) { Test-Opened }
            if ($Short) { Step 'over-a-light-window' { Hide-Dock; Open-Words '#FAFAF8' '#1C1C20' 'Fieldnote in light'; Show-Dock }; Test-RoundInk 'light' }
            if ($Short -and $Scene -eq 'chill') { Close-Words; Test-NameAfterWindow 'auto' }
            return
        }
        foreach ($n in 1..3) { Step "away-and-back-$n" { Hide-Dock; Show-Dock } }
        Step 'over-a-light-window' { Hide-Dock; Open-Words '#FAFAF8' '#1C1C20' 'Fieldnote in light'; Show-Dock }
        Test-PatchColour 'as it came in'
        Test-RoundInk 'light'
        Step 'over-a-dark-window' { Hide-Dock; Open-Words '#18181C' '#ECECF0' 'Fieldnote in dark'; Show-Dock }
        Test-PatchColour 'as it came in'
        Test-RoundInk 'dark'
        Step 'both-closed' { Hide-Dock; Close-Words; Start-Sleep -Seconds 1; Show-Dock }
        Test-SameBar $Name
        Step 'win-d' { Hide-Dock; Send-WinD; Start-Sleep -Seconds 2; Show-Dock }
        Step 'all-minimised' {
            Hide-Dock
            Send-WinD
            Start-Sleep -Seconds 1
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-Sleep -Seconds 1
            Show-Dock
        }
        Test-BareDesk $script:picked "the $Scene wallpaper"
        # The dock stays on screen while its wallpaper changes under it.
        Step 'wallpaper-changed' { [KaleoCi.Walls]::Set($script:own[$Other[$script:paper]], 4); Start-Sleep -Seconds 4 }
        Step 'wallpaper-changed-away-and-back' { Hide-Dock; Show-Dock }
        Test-BareDesk $script:picked "a $($Other[$script:paper]) wallpaper"
        $names = @($Numbers.Keys)
        $next = $names[($names.IndexOf($Scene) + 1) % $names.Count]
        Step "to-$next" { Switch-Scene $next; Show-Dock }
        Step "back-to-$Scene" { Switch-Scene $Scene; Show-Dock }
        Step 'island-hovered' { Hide-Dock; Open-IslandHover }
        Step 'island-open' { Open-Island }
        if ($Scene -in 'desktop', 'focus', 'code', 'create') {
            Send-Escape
            Hide-Dock
            Start-Sleep -Milliseconds 1500
            Step 'island-second-hovered' { Open-IslandHover -Second }
            Step 'island-second-open' { Open-Island -Second }
        }
        Step 'island-closed' {
            [KaleoCi.LookDesk]::Key(0x1B, $false)
            [KaleoCi.LookDesk]::Key(0x1B, $true)
            Hide-Dock
            Start-Sleep -Seconds 1
            Show-Dock
        }
        # Its apps have one that isn't open, a new user's desktop has none here.
        if ($Scene -eq 'chill') { Test-NameAfterWindow $script:picked }
    } catch {
        Write-NotTaken "$script:state after $script:taken pictures in all" "$_"
        Get-Content $script:LogFile -Tail 40 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  log: $_" }
    } finally {
        Close-Words
        Reset-Dock
        Set-Content -Path $SettingsFile -Value $script:start -Encoding utf8NoBOM -NoNewline
        Write-Host '::endgroup::'
    }
}

# KD-514: after one start of 14 the patches behind Start, search and the
# tiles were nearly black on a pink bar, and stayed so until a window had
# come and gone. So the same bar on the same wallpaper has to have the same
# colours: any place more than 1.15 to 1 apart is red. The apps' tiles are
# left out, the one in front is lit. On test Windows 0 to 8 blocks of 8 x 8
# were apart in 15 states and ten starts, 203 in the faulty one.
function Get-AppColumns {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $columns = foreach ($one in [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button)) {
        $at = $one.Current.BoundingRectangle
        if ($at.Width -gt 0 -and $one.Current.Name -match ', (\d+ windows?|not running)\b') { [int]$at.Left; [int]$at.Right }
    }
    return [int[]]@($columns)
}
function Get-Bytes([string]$Name, $Part) {
    $picture = [Drawing.Bitmap]::new((Join-Path $OutDir "$Name.png"))
    try {
        if ($Part.Left -lt 0 -or $Part.Top -lt 0 -or $Part.Width -lt 1 -or $Part.Height -lt 1 -or $Part.Right -gt $picture.Width -or $Part.Bottom -gt $picture.Height) { throw "$Name is $($picture.Width) x $($picture.Height), and the place asked for, $($Part.Left),$($Part.Top) to $($Part.Right),$($Part.Bottom), is not in it" }
        $lock = $picture.LockBits($Part, [Drawing.Imaging.ImageLockMode]::ReadOnly, [Drawing.Imaging.PixelFormat]::Format32bppRgb)
        $bytes = [byte[]]::new($lock.Stride * $Part.Height)
        [Runtime.InteropServices.Marshal]::Copy($lock.Scan0, $bytes, 0, $bytes.Length)
        $picture.UnlockBits($lock)
        return , $bytes
    } finally { $picture.Dispose() }
}
# KD-520: over a window the patches behind the bare signs have the bar's own
# colour: 0 to 3 of 255 off in 48 pictures, 19 and 68 in the faulty ones,
# where the pointer was among the icons on the left.
function Test-PatchColour([string]$Pointer) {
    $name = $script:lastStep
    if (-not $name) { Write-NotJudged "$script:state, the patches' colours, ${Pointer}: their picture was not taken"; return }
    try {
        $glass = Get-DockGlassRect
        # Below the icons, where the bar has only the window behind it.
        $below = [Drawing.Rectangle]::new($glass.Left + 80, $glass.Bottom - [int](13 * $script:scale), $glass.Right - $glass.Left - 160, [int](8 * $script:scale))
        $bar = [KaleoCi.Bars]::Ground((Get-Bytes $name $below))
        $half = [int](12 * $script:scale)
        foreach ($sign in @('search', '^Search$'), @('arrow', '^Show hidden icons$'), @('clock', '^\d{1,2}:\d{2}\b')) {
            # The tile under the pointer is lit, as it should be.
            if ($sign[0] -eq 'clock' -and $Pointer -match 'on the clock') { continue }
            $at = Get-DockPoint $sign[1]
            $patch = [KaleoCi.Bars]::Ground((Get-Bytes $name ([Drawing.Rectangle]::new($at[0] - $half, $at[1] - $half, 2 * $half, 2 * $half))))
            $most = (0..2 | ForEach-Object { [Math]::Abs($patch[$_] - $bar[$_]) } | Measure-Object -Maximum).Maximum
            $light = [KaleoCi.Bars]::Contrast($patch, $bar)
            $line = "$name, ${Pointer}: the patch behind $($sign[0]) is $($patch -join ','), the bar $($bar -join ','): $most of 255 apart (limit 8), $([Math]::Round($light, 2)) to 1 (limit 1.1)"
            if ($most -le 8 -and $light -le 1.1) { Write-Host "  PATCH $line$(if ($most -gt 5) { ' TO LOOK AT: over 5' })" } else { Write-Wrong "PATCH $line (KD-520)" }
        }
    } catch { Write-NotJudged "$name, the patches' colours, ${Pointer}: $_ (KD-520)" }
}
# Over a page without a colour nothing in the dock right of its apps has a
# tint but the song's cover: at most 0.32 percent of the pixels in 57 pictures
# that were right, 4.7 to 9.5 in the nine where a patch was pink, yellow or
# blue over black and white stripes.
function Test-NoTint([string]$Pointer) {
    $name = $script:lastStep
    try {
        if (-not $name) { throw 'the picture was not taken' }
        $glass = Get-DockGlassRect
        $from = [int]((Get-AppColumns | Measure-Object -Maximum).Maximum + 20 * $script:scale)
        $deep = [int](48 * $script:scale)
        $part = [Drawing.Rectangle]::new($from, [int](($glass.Top + $glass.Bottom - $deep) / 2), [int]($glass.Right - 10 * $script:scale) - $from, $deep)
        if ($from -le $glass.Left -or $part.Width -lt 100) { throw "no place right of the apps (x $from)" }
        $tint = [Math]::Round([KaleoCi.Bars]::Tinted((Get-Bytes $name $part), $part.Width), 2)
        $line = "$name, ${Pointer}: $tint percent of the dock right of its apps has a tint over a page of greys (limit 1)"
        if ($tint -le 1) { Write-Host "  TINT $line" } else { Write-Wrong "TINT $line" }
    } catch { Write-NotJudged "$script:state, a tint in the patches, ${Pointer}: $_" }
}
# KD-521: Search stands beside its patch while Start is large under the
# pointer. How it reads there, on the page's words.
function Test-MovedSign([string]$Tone) {
    try {
        $dark = if ($Tone -eq 'auto') { $script:lastStep -match 'dark-page' } else { $Tone -eq 'dark' }
        $at = Get-DockPoint '^Search$'
        $half = [int](15 * $script:scale)
        $is = [KaleoCi.Bars]::Sign((Get-Bytes $script:lastStep ([Drawing.Rectangle]::new($at[0] - $half, $at[1] - $half, 2 * $half, 2 * $half))), 2 * $half, 2 * $half, $dark)
        $line = "${script:lastStep}: search, moved by Start, $([Math]::Round($is[0], 2)) to 1, $([Math]::Round($is[1], 2)) at its worst tenth (a sign, limit 3)"
        if ($is[0] -ge 3) { Write-Host "  MOVED $line" } else { Write-Wrong "MOVED $line (KD-521)" }
    } catch { Write-NotJudged "$script:state, search as Start moves it: $_ (KD-521)" }
}
# And how far beside: over stripes a patch is where none show. At rest both
# its ends are seen and give its width; moved, one end is enough.
# KD-536: over a page of two colours a patch takes one of them; in Light that
# has to be the light one, in Dark the dark one.
function Write-PatchTone([string]$Name, [string]$Tone) {
    try {
        $off = @(foreach ($one in Get-DockLines) {
            $ground = [KaleoCi.Bars]::Ground((Get-Bytes $Name $one.Part))
            $is = [int](($ground[0] + $ground[1] + $ground[2]) / 3)
            if ($(if ($Tone -eq 'light') { $is -lt 120 } else { $is -gt 140 })) { "$($one.Name) $is" }
        })
        if ($off.Count) { Write-Wrong "PATCH TONE ${Name}: in $Tone the ground behind $($off -join ', ') of 255 has the other tone (KD-536)" } else { Write-Host "  PATCH TONE ${Name}: every text's ground is $Tone" }
    } catch { Write-NotJudged "PATCH TONE ${Name}: $_ (KD-536)" }
}
# A window half white, half blue: what lies behind a text is close to what the
# bar shows of one of the two, not a colour that is nowhere.
function Test-PatchHalf([string]$Tone) {
    try {
        Hide-Dock
        Show-Dock
        $clock = Get-DockPoint '^\d{1,2}:\d{2}\b'
        Send-PointerTo $clock[0] $clock[1]
        Start-Sleep -Milliseconds 700
        $glass = Get-DockGlassRect
        $wide = [KaleoCi.Native]::GetSystemMetrics(0)
        $high = [KaleoCi.Native]::GetSystemMetrics(1)
        # The line between the two runs through the network sign.
        $net = Get-DockPoint '^(Ethernet|Wi-Fi|Internet)'
        $middle = $net[0]
        foreach ($half in @('white', '#FAFAF8', 0, $middle), @('blue', '#2F6FDB', $middle, ($wide - $middle))) {
            $title = "Fieldnote, the $($half[0]) half"
            $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $half[1], '-Title', "`"$title`"", '-Box', "$($half[2]),200,$($half[3]),$($high - 202)"
            Wait-Until -TimeoutMs 20000 -What "the window $title" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -ne [IntPtr]::Zero } | Out-Null
            [void][KaleoCi.Native]::ShowWindow([KaleoCi.Native]::FindWindowW([NullString]::Value, $title), 5)
        }
        Step 'half-white-half-blue' { Start-Sleep -Milliseconds 3500 }
        $name = $script:lastStep
        if (-not $name) { throw 'the picture was not taken' }
        if ($Tone -ne 'auto') { Write-PatchTone $name $Tone }
        # What the bar shows of each, in its margin far from the line.
        $strip = { param($From, $To) [KaleoCi.Bars]::Ground((Get-Bytes $name ([Drawing.Rectangle]::new([int]$From, $glass.Top + [int](4 * $script:scale), [int]($To - $From), [int](3 * $script:scale))))) }
        $white = & $strip ($glass.Left + 60) ($middle - 120)
        $blue = & $strip ($middle + 60) ($glass.Right - 40)
        $near = { param($One, $Other) ((0..2 | ForEach-Object { [Math]::Abs($One[$_] - $Other[$_]) }) | Measure-Object -Maximum).Maximum }
        $said = @()
        $worst = 0
        foreach ($one in Get-DockLines) {
            $ground = [KaleoCi.Bars]::Ground((Get-Bytes $name $one.Part))
            $is = [Math]::Min((& $near $ground $white), (& $near $ground $blue))
            $worst = [Math]::Max($worst, $is)
            $said += "$($one.Name) $is"
        }
        $line = "HALF BLUE ${name}: how far each text's ground is from the nearer of the bar's two colours ($($white -join ',') and $($blue -join ',')), of 255: $($said -join ', ')"
        # A picked tone lays its own glass there, so only Auto has a limit.
        if ($Tone -eq 'auto' -and $worst -gt 40) { Write-Wrong "$line (at most 40, KD-536)" } else { Write-Host "  $line" }
    } catch { Write-NotJudged "${script:state}, half white and half blue: $_ (KD-536)" }
    finally { Close-Words; Send-PointerAside }
}
function Test-PatchMiddle([string]$Tone) {
    $wide = 0
    try {
        Hide-Dock
        Show-Dock
        $clock = Get-DockPoint '^\d{1,2}:\d{2}\b'
        Send-PointerTo $clock[0] $clock[1]
        Start-Sleep -Milliseconds 700
        Open-Words '#FAFAF8' '#1C1C20' 'Fieldnote in stripes' @('-Stripes')
        foreach ($on in 'the clock', 'the first icon', 'the first app') {
            $to = Get-DockPoint $(switch ($on) { 'the clock' { '^\d{1,2}:\d{2}\b' } 'the first icon' { '^Start$' } default { ', (\d+ windows?|not running)\b' } })
            Send-PointerTo $to[0] $to[1]
            Step "stripes-$($on -replace ' ', '-')" { Start-Sleep -Milliseconds 2500 }
            $name = $script:lastStep
            if (-not $name) { throw 'the picture was not taken' }
            Test-NoTint "the pointer on $on"
            if ($Tone -ne 'auto') { Write-PatchTone $name $Tone }
            $glass = Get-DockGlassRect
            $below = [Drawing.Rectangle]::new($glass.Left + 80, $glass.Bottom - [int](13 * $script:scale), 400, [int](6 * $script:scale))
            $all = [KaleoCi.Bars]::Stripes((Get-Bytes $name $below), $below.Width, $below.Height) | Sort-Object
            $usual = $all[[int]($all.Count / 2)]
            if ($usual -lt 6) { throw "the stripes hardly show through the bar ($([Math]::Round($usual, 1)) of 255)" }
            $at = Get-DockPoint '^Search$'
            $row = [Drawing.Rectangle]::new($glass.Left, $at[1] - [int](9 * $script:scale), 400, [int](18 * $script:scale))
            $ends = [KaleoCi.Bars]::Patch([KaleoCi.Bars]::Stripes((Get-Bytes $name $row), $row.Width, $row.Height), $usual, $at[0] - $glass.Left, [int](15 * $script:scale))
            $seen = "its patch from $(if ($ends[0] -ge 0) { $ends[0] + $glass.Left } else { '?' }) to $(if ($ends[1] -ge 0) { $ends[1] + $glass.Left } else { '?' })"
            if ($on -eq 'the clock') {
                if ($ends[0] -lt 0 -or $ends[1] -lt 0) { throw "at rest no patch is seen around search (x $($at[0]), $seen)" }
                $wide = $ends[1] - $ends[0]
            }
            $middle = if ($ends[0] -ge 0 -and $ends[1] -ge 0) { ($ends[0] + $ends[1]) / 2 } elseif ($ends[0] -ge 0) { $ends[0] + $wide / 2 } elseif ($ends[1] -ge 0) { $ends[1] - $wide / 2 } else { throw "with the pointer on $on no end of the patch is seen (search at x $($at[0]))" }
            $off = [Math]::Round([Math]::Abs($middle + $glass.Left - $at[0]), 1)
            $line = "$name, the pointer on ${on}: search's middle is at x $($at[0]), $seen, $off px beside it (limit 4)"
            if ($off -le 4) { Write-Host "  MIDDLE $line" } else { Write-Wrong "MIDDLE $line (KD-521)" }
        }
    } catch { Write-NotJudged "${script:state}, search's patch under it: $_ (KD-521)" }
    finally { Close-Words; Send-PointerAside }
}
# KD-520 in every tone, over a light and a dark page, with the pointer on the
# first, a middle and the last icon and then on the clock.
function Test-PatchColours {
    foreach ($tone in 'dark', 'light', 'auto') {
        $script:state = "patch-colours-$tone"
        $script:step = 0
        try {
            Set-StartSettings $tone
            $script:paper = if ($tone -eq 'dark') { 'dark' } else { 'light' }
            Start-State 'chill'
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            foreach ($page in @('light', '#FAFAF8', '#1C1C20'), @('dark', '#18181C', '#ECECF0')) {
                try {
                    Hide-Dock
                    Show-Dock
                    $start = Get-DockPoint '^Start$'
                    Send-PointerTo $start[0] $start[1]
                    Start-Sleep -Milliseconds 700
                    Open-Words $page[1] $page[2] "Fieldnote in $($page[0])"
                    Start-Sleep -Milliseconds 700
                    if (-not (Test-DockAtRest)) { throw 'the dock went away when the window came' }
                    foreach ($on in 'the first icon', 'a middle icon', 'the last icon', 'the clock') {
                        if ($on -ne 'the first icon') {
                            $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
                            $apps = @([Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.Name -match ', (\d+ windows?|not running)\b' -and $_.Current.BoundingRectangle.Width -gt 0 } | Sort-Object { $_.Current.BoundingRectangle.Left })
                            if ($apps.Count -lt 3) { throw "only $($apps.Count) apps in the dock" }
                            $to = if ($on -eq 'the clock') { Get-DockPoint '^\d{1,2}:\d{2}\b' } else {
                                $r = $apps[$(if ($on -eq 'the last icon') { -1 } else { [int][Math]::Floor($apps.Count / 2) })].Current.BoundingRectangle
                                @([int](($r.Left + $r.Right) / 2), [int](($r.Top + $r.Bottom) / 2))
                            }
                            Send-PointerTo $to[0] $to[1]
                        }
                        # Read again within a second or so of the pointer's move.
                        Step "$($page[0])-page-$($on -replace ' ', '-')" { Start-Sleep -Milliseconds 2500 }
                        Test-PatchColour "the pointer on $on"
                        Test-NoTint "the pointer on $on"
                        if ($on -eq 'the first icon') { Test-MovedSign $tone }
                    }
                } catch { Write-NotJudged "${script:state}, over a $($page[0]) page: $_ (KD-520)" }
                finally { Close-Words; Send-PointerAside }
            }
            Test-PatchMiddle $tone
            Test-PatchHalf $tone
        } catch { Write-NotJudged "${script:state}: $_ (KD-520)" }
        finally { Reset-Dock }
    }
}
function Get-BarsApart([string]$One, [string]$Settled, [int]$Until = 0) {
    $glass = Get-DockGlassRect
    if ($Until) { $glass.Right = $Until }
    # The middle of the signs' own height, inside the patches: how far they
    # reach up and down is KD-518 and is printed, not judged.
    $middle = (Get-DockPoint '^Search$')[1]
    $half = [int](13 * $script:scale)
    $part = [Drawing.Rectangle]::new($glass.Left + 8, $middle - $half, $glass.Right - $glass.Left - 16, 2 * $half)
    return [KaleoCi.Bars]::Apart((Get-Bytes $One $part), (Get-Bytes $Settled $part), $part.Width, $part.Height, $part.Left, 1.15, (Get-AppColumns))
}
function Write-Reach([string]$Name, [long]$Since) {
    $said = [regex]::Matches((Read-LogSince $Since), "glass: behind the dock's texts.*?\bup=(\d+) down=(\d+)") | Select-Object -Last 1
    Write-Host "  REACH ${Name}: $(if ($said) { "$($said.Groups[1].Value) patches reach up and $($said.Groups[2].Value) down" } else { 'the log does not say' }) (KD-518, not judged)"
}
# KD-554: a widget's panel has 8 DIP or more right of its texts. The
# panel is found by its rims left and right of a text that stands at its left
# side; the spaces are those of the ink between them, for Windows calls one
# text a text and the next a button, whose box is larger than its words.
function Test-PanelSpaces([string]$Name, $Faces = $null) {
    try {
        $wide = [KaleoCi.Native]::GetSystemMetrics(0)
        $whole = Get-Whole $Name
        $most = [int](344 * $script:scale)
        $panels = @{}
        $all = @(if ($Faces) { $Faces } else { Get-Faces 'Kaleo Dock widgets' })
        foreach ($one in $all | Where-Object Kind -eq 'Text') {
            $skip = [int[]]@($all | Where-Object { $_ -ne $one -and $_.Kind -eq 'Text' -and $_.Top -lt $one.Bottom -and $_.Bottom -gt $one.Top } | ForEach-Object { $_.Left; $_.Right })
            $left = [KaleoCi.Bars]::Rim($whole, $wide, $one.Left, $one.Top, $one.Bottom, -1, [int](15 * $script:scale), $skip)
            if ($left -lt 0) { continue }
            $right = [KaleoCi.Bars]::Rim($whole, $wide, $one.Right - 1, $one.Top, $one.Bottom, 1, $most, $skip)
            if ($right -lt 0) { continue }
            # Rims by whichever of their two pixels: to the nearest 4.
            $key = "$([int](($one.Left - $left) / 4)),$([int](($one.Right + $right) / 4))"
            if (-not $panels[$key]) { $panels[$key] = [pscustomobject]@{ Left = $one.Left - $left; Right = $one.Right - 1 + $right; Top = $one.Top; Bottom = $one.Bottom; Name = $one.Name } }
            $panels[$key].Top = [Math]::Min($panels[$key].Top, $one.Top)
            $panels[$key].Bottom = [Math]::Max($panels[$key].Bottom, $one.Bottom)
        }
        $said = @()
        $tight = @()
        $untold = 0
        foreach ($panel in $panels.Values) {
            # Past a tile with no rim, or over a bright edge of the wallpaper,
            # it can't be told where the panel ends.
            if (-not [KaleoCi.Bars]::OneGround($whole, $wide, $panel.Left + 4, $panel.Right - 4, $panel.Top - 2, $panel.Top + 1)) { $untold++; continue }
            # The ink of the texts and buttons in it, each in its own place.
            $first = $panel.Right
            $last = $panel.Left
            foreach ($one in $all | Where-Object { $_.Top -lt $panel.Bottom -and $_.Bottom -gt $panel.Top -and $_.Right -gt $panel.Left + 4 -and $_.Left -lt $panel.Right - 2 }) {
                $ends = [KaleoCi.Bars]::InkEnds($whole, $wide, [Math]::Max($one.Left, $panel.Left + 4), [Math]::Min($one.Right, $panel.Right - 2), $one.Top, $one.Bottom, $Name -match '-dark-')
                if ($ends[0] -lt 0) { continue }
                $first = [Math]::Min($first, $ends[0])
                $last = [Math]::Max($last, $ends[1])
            }
            if ($last -le $first) { continue }
            $here = $first - $panel.Left
            $there = $panel.Right - $last
            $line = "'$($panel.Name)' $here px left, $there px right"
            $said += $line
            # A sound one has 12 to 14 pixels there at 125%, the narrow ones 3 to 8.
            # A calendar's day has 6 or 7 on both sides.
            if ($there -lt 8 * $script:scale -and $there -lt $here - 3) { $tight += $line }
        }
        if (-not $said.Count) { Write-NotJudged "SPACES ${Name}: no panel was found round a widget's text (KD-554)" }
        elseif ($tight.Count) { Write-Wrong "SPACES ${Name}: a widget's panel is too narrow for its texts: $($tight -join '; ') (at least $([int](8 * $script:scale)) px on the right, KD-554)" }
        else { Write-Host "  SPACES ${Name}: $($said -join '; ')" }
        if ($untold) { Write-Host "    $untold more whose right end can't be told from the picture" }
    } catch { Write-NotJudged "SPACES ${Name}: $_ (KD-554)" }
}
function Test-SameBar([string]$State) {
    try {
        $settled = "$State-07-both-closed"
        foreach ($name in "$State-01-start", "$State-02-away-and-back-1", "$State-04-away-and-back-3") {
            # Do Not Disturb's moon beside the date moves the tiles left of it:
            # another place is no other colour (run 52092900724, Stream).
            $then = @($script:tiles[$name])
            $now = @($script:tiles[$settled])
            $moved = 0..([Math]::Min($then.Count, $now.Count) - 1) | Where-Object { [Math]::Abs($then[$_] - $now[$_]) -gt 1 } | Select-Object -First 1
            $until = if ($null -ne $moved) { [Math]::Min($then[$moved], $now[$moved]) - [int](4 * $script:scale) } else { 0 }
            if ($until) { Write-Host "    ${name}: its tiles stood elsewhere from x $until on, so the bar is held against the later one up to there" }
            $apart = Get-BarsApart $name $settled $until
            $said = "${name}: $($apart[0]) blocks of the bar are off what they are after a window came and went, $([Math]::Round($apart[1], 2)) to 1 at most$(if ($apart[0]) { ", from x $($apart[2]) to $($apart[3])" })"
            if ($apart[0] -le 12) { Write-Host "  BAR $said" }
            else { Write-Wrong "$said (KD-514)" }
        }
    } catch { Write-NotJudged "${State}: whether its bar keeps its colours: $_" }
}
# Five starts with the icons where they were, as a user has them, and five
# with the icons set out while the dock is out. Each against itself after a
# window came and went.
# KD-484: the four a tone picked by hand can make too faint, on the last
# step's picture: the search sign and the arrow (3 to 1), the input
# language's letters, the time and the date (4.5). Whether a name lies behind
# is what Kaleo's own line says: it has a patch there.
function Test-FourSigns([string]$Tone, [string]$Desk) {
    $name = $script:lastStep
    if (-not $name) { Write-NotJudged "$script:state, search, arrow, language and clock ${Desk}: their picture was not taken"; return }
    try {
        $said = [regex]::Matches((Read-LogSince $script:startedAt), "glass: behind the dock's texts strengths=\[([\d, ]*)\](?:.*?\bat=\[([-\d, ]*)\])?") | Select-Object -Last 1
        $strengths = @(if ($said) { $said.Groups[1].Value -split ', *' | Where-Object { $_ } | ForEach-Object { [int]$_ } })
        $places = @(if ($said) { $said.Groups[2].Value -split ', *' | Where-Object { $_ } | ForEach-Object { [int]$_ } })
        $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
        $all = @([Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.BoundingRectangle.Width -gt 0 })
        foreach ($sign in @('search', '^Search$', 3, 0.15, 0.85), @('arrow', '^Show hidden icons$', 3, 0.15, 0.85), @('language', '^Keyboard: ', 4.5, 0.15, 0.85), @('time', '^\d{1,2}:\d{2}\b', 4.5, 0.05, 0.56), @('date', '^\d{1,2}:\d{2}\b', 4.5, 0.64, 0.95)) {
            $one = $all | Where-Object { $_.Current.Name -match $sign[1] } | Select-Object -First 1
            if (-not $one) { Write-NotJudged "$name, $($sign[0]) ${Desk}: it is not in the dock"; continue }
            $at = $one.Current.BoundingRectangle
            $part = [Drawing.Rectangle]::new([int]($at.Left + $sign[3] * $at.Width), [int]($at.Top + 0.15 * $at.Height), [int](($sign[4] - $sign[3]) * $at.Width), [int](0.7 * $at.Height))
            $is = [KaleoCi.Bars]::Sign((Get-Bytes $name $part), $part.Width, $part.Height, $Tone -eq 'dark')
            $behind = 'its log does not say whether a name lies behind'
            for ($i = 0; $i -lt $places.Count -and $i -lt $strengths.Count; $i++) {
                if ($places[$i] -ge $at.Left -and $places[$i] -le $at.Right) { $behind = if ($strengths[$i]) { 'a name behind it' } else { 'nothing behind it' } }
            }
            $line = "$name, picked $Tone, ${Desk}: $($sign[0]) $([Math]::Round($is[0], 2)) to 1, $([Math]::Round($is[1], 2)) at its worst tenth (a $(if ($sign[2] -eq 3) { 'sign, limit 3' } else { 'text, limit 4.5' })), $behind"
            if ($is[0] -ge $sign[2]) { Write-Host "  FOUR $line" } else { Write-Wrong "FOUR $line (KD-484)" }
        }
    } catch { Write-NotJudged "$name, search, arrow, language and clock ${Desk}: $_" }
}
# "Show desktop icons" of the desktop's own menu: its command, sent as the
# menu sends it. The same desk and wallpaper with nothing in front of it.
function Switch-DeskIcons([bool]$Shown) {
    $icons = Get-Icons
    if ([KaleoCi.Native]::IsWindowVisible($icons) -eq $Shown) { return }
    [void][KaleoCi.Native]::SendMessageW([KaleoCi.LookDesk]::GetParent($icons), 0x0111, [IntPtr]0x7402, [IntPtr]::Zero)
    Wait-Until -TimeoutMs 5000 -What "the desktop's icons $(if ($Shown) { 'back' } else { 'away' })" -Condition { [KaleoCi.Native]::IsWindowVisible((Get-Icons)) -eq $Shown } | Out-Null
    Start-Sleep -Seconds 2
}
function Test-BareDesk([string]$Tone, [string]$Wallpaper) {
    Test-FourSigns $Tone "on $Wallpaper"
    try {
        Hide-Dock
        Switch-DeskIcons $false
        Step 'no-icons' { Show-Dock }
        Test-FourSigns $Tone "on $Wallpaper, bare"
    } catch { Write-NotJudged "$script:state, $Wallpaper without icons: $_" }
    finally {
        Hide-Dock
        try { Switch-DeskIcons $true } catch { Write-NotTaken "$script:state, the icons again" "$_" }
        Show-Dock
    }
}
# KD-517: an icon's name shows, a window comes behind the dock, and the
# pointer goes on to an app that has none. Does that one's name come?
function Test-NameAfterWindow([string]$Tone) {
    try {
        Hide-Dock
        Show-Dock
        $to = ', not running\b'
        $name = {
            param($Pattern)
            # Now, not earlier: an icon under the pointer moves its
            # neighbours, and a jump to an old place lands in a gap.
            $point = Get-DockPoint $Pattern
            $since = Get-LogLength
            Send-PointerTo $point[0] $point[1]
            try { Wait-Until -TimeoutMs 4000 -What 'its name' -Condition { (Read-LogSince $since) -match 'tooltip: shown' -and (Test-FlyoutShown) } | Out-Null; $true } catch { $false }
        }
        # The same app over the bare desk: without that, a name that doesn't
        # come later says nothing.
        if (-not (& $name $to)) { throw 'the name of an app without a window did not come over the bare desk either' }
        if (-not (& $name '^Start$')) { throw "Start's name did not come" }
        Step 'name-before-the-window' { Start-Sleep -Milliseconds 400 }
        if ($Tone -eq 'dark') { Open-Words '#FAFAF8' '#1C1C20' 'Fieldnote in light' } else { Open-Words '#18181C' '#ECECF0' 'Fieldnote in dark' }
        Start-Sleep -Milliseconds 700
        if (-not (Test-DockAtRest)) { throw 'the dock went away when the window came' }
        # The colours behind the signs are read again within a second or so.
        Step 'pointer-on-start-over-the-window' { Start-Sleep -Milliseconds 1200 }
        Test-PatchColour 'the pointer on Start'
        $since = Get-LogLength
        $came = & $name $to
        Step "name-after-the-window$(if (-not $came) { '-not-there' })" { Start-Sleep -Milliseconds 1200 }
        Test-PatchColour 'the pointer on an app'
        if ($came) { Write-Host "  NAME ${script:state}: the name of an app without a window comes after a window came behind the dock" }
        else {
            Write-Wrong "${script:state}: no name within 4 s at an app without a window, after a window came behind the dock (KD-517)"
            $search = & $name '^Search$'
            $again = & $name $to
            Write-Host "    then at Search: $(if ($search) { 'its name comes' } else { 'none' }); at the app once more: $(if ($again) { 'its name comes' } else { 'none' })"
            (Read-LogSince $since) -split "`r?`n" | Where-Object { $_ -match 'tooltip|flyout|preview|menu' } | Select-Object -First 30 | ForEach-Object { Write-Host "    $("$_".Trim())" }
        }
        # And does it come right again once the pointer has left the icons?
        # On the clock it stays on the dock.
        $away = Get-DockPoint '^\d{1,2}:\d{2}\b'
        Send-PointerTo $away[0] $away[1]
        Step 'pointer-on-the-clock-over-the-window' { Start-Sleep -Milliseconds 2500 }
        Test-PatchColour 'the pointer on the clock, 2.5 s later'
    } catch { Write-NotJudged "$script:state, a name after a window came: $_ (KD-517)" }
    finally { Close-Words; Send-PointerAside }
}
# KD-507: an icon's name is up, the pointer lies still, and a window of the
# other tone comes behind the dock, as Alt+Tab brings one. Its look was
# picked for what lay there before, so it closes (KD-488). For how long is it
# still there, and if it stays, does it read? The dock never hides here, and
# the window is not in full size, or it would end above the dock.
# KD-566: for how long the dock's texts can't be read when a window of the
# other tone comes behind it. The core chat for the owner, 2026-12-27: "500 ms
# from the moment the window stands still behind the dock until every text
# reads, one change of tone, no flicker back." So a text that reads and then
# doesn't is red too. $From: the film's first line on the screen; $Dark: the
# page is dark, so the letters end up light.
function Write-TurnTime([string]$Name, [object[]]$Shots, [int]$From, [int]$Wide, [int]$High, [bool]$Dark) {
    $signs = @(Get-DockTexts | Where-Object { $_.Name -in 'search', 'song', 'network', 'time' } | ForEach-Object {
            [pscustomobject]@{ Name = $_.Name; Limit = $_.Limit; Box = @{ Left = [int]($_.Part.Left / 2); Right = [int]($_.Part.Right / 2); Top = [int](($_.Part.Top - $From) / 2); Bottom = [int](($_.Part.Bottom - $From) / 2) } }
        })
    $dock = Get-Dock
    [void][KaleoCi.Native]::ShowWindow($dock, 0)
    $film = $null
    try {
        Start-Sleep -Milliseconds 500
        $film = [KaleoCi.Film+Camera]::new(0, $From, 2 * $Wide, 2 * $High, 'none', 'Kaleo Dock')
        Start-Sleep -Milliseconds 300
        $away = @($film.Cut() | Where-Object Pixels)[0].Pixels
    } finally {
        if ($film) { $film.Dispose() }
        [void][KaleoCi.Native]::ShowWindow($dock, 8)
        Start-Sleep -Milliseconds 300
    }
    # Right of the name, over the dock.
    $page = @{ Left = [int]($Wide / 2); Right = $Wide - 20; Top = 0; Bottom = [Math]::Max(6, [int](((Get-DockGlassRect).Top - $From) / 2) - 4) }
    $last = Get-Cut $away $Wide $page
    $empty = Get-Cut $Shots[0].Pixels $Wide $page
    $begins = $null
    $came = $null
    $ready = $null
    $said = @()
    $again = @()
    foreach ($shot in $Shots) {
        $now = Get-Cut $shot.Pixels $Wide $page
        if ($null -eq $begins) {
            if ([KaleoCi.Bars]::Unlike($now, $empty) -lt 8) { continue }
            $begins = [int]$shot.At
        }
        if ($null -eq $came) {
            if ([KaleoCi.Bars]::Unlike($now, $last) -ge 8) { continue }
            $came = [int]$shot.At
        }
        $not = @($signs | Where-Object {
                $is = [KaleoCi.Bars]::Own((Get-Cut $shot.Pixels $Wide $_.Box), (Get-Cut $away $Wide $_.Box), $_.Box.Right - $_.Box.Left, $_.Box.Bottom - $_.Box.Top, $Dark)
                $is[0] -lt 1 -or $is[0] -gt $InkMost -or $is[1] -lt $_.Limit
            } | ForEach-Object Name)
        $ms = [int]$shot.At - $came
        if ($not.Count -and $null -eq $ready) { $said += "${ms}: not $($not -join ', ')" }
        elseif ($not.Count) { $again += "${ms}: not $($not -join ', ')" }
        elseif ($null -eq $ready) { $ready = $ms }
    }
    if ($null -eq $came) { Write-NotJudged "TURNS ${Name}: no picture has the page as it stays (KD-566)"; return }
    $line = "TURNS ${Name}: the dock's texts $(if ($null -eq $ready) { 'never read' } else { "read $ready ms" }) after the window stood still (at most 500), it came $($came - $begins) ms before that$(if ($said.Count) { "; $($said -join '; ')" })$(if ($again.Count) { "; and again $($again -join '; ')" })"
    if ($null -eq $ready -or $ready -gt 500 -or $again.Count) { Write-Wrong "$line (KD-566)" } else { Write-Host "  $line" }
}
# KD-561: a first start whose wallpaper takes long to read, as the very first
# one on a PC did (2.7 s): the dock comes in the look it keeps. One that takes
# longer than Kaleo waits (9 s) still brings a dock, and its texts read before
# and after its look is known. With the test build, whose read can be held up.
function Test-SlowPicture {
    $script:state = 'slow-picture'
    $script:step = 0
    $slow = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $high = 2 * [int](70 * $script:scale)
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $top = [KaleoCi.Native]::GetSystemMetrics(1) - $high
    $ordinary = $script:Dock
    Write-Host "::group::$script:state"
    try {
        Set-StartSettings 'auto'
        Edit-Settings { param($settings) $settings.dock.hide = 'never' }
        $script:Dock = $slow
        foreach ($wall in 'dark', 'light') {
            foreach ($late in 2600, 9000) {
                $name = "slow-picture-$wall-$late"
                $film = $null
                try {
                    [KaleoCi.Walls]::Set($script:own.$wall, 4)
                    (New-Object -ComObject Shell.Application).MinimizeAll()
                    Remove-Item (Join-Path $script:DataDir 'tone.json') -ErrorAction SilentlyContinue
                    Start-Sleep -Seconds 2
                    Send-PointerAside
                    $film = [KaleoCi.Film+Camera]::new(0, $top, $wide, $high, 'no panel here', 'Kaleo Dock', $true)
                    Start-Sleep -Milliseconds 300
                    Start-LookDock "slow-wallpaper=$late"
                    Start-Sleep -Milliseconds ([Math]::Max(5000, $late + 2000))
                    $cuts = @(Get-AppCuts $top)
                    $is = Get-FilmFrames $film 'Dock'
                    Save-Film @($is.Frames | Where-Object New | Select-Object -First 16) $film.Width $film.Height "$name-film"
                    Save-Picture "$name-after"
                    $said = Read-LogSince $script:startedAt
                    $read = [regex]::Match($said, "read ahead of the dock's first look ms=(\d+)")
                    if ($said -notmatch 'the dock starts before the wallpaper was read') { Write-NotJudged "SLOW PICTURE ${name}: no first start, an ink was kept (KD-561)" }
                    elseif (-not $read.Success -or [int]$read.Groups[1].Value -lt $late) { Write-NotJudged "SLOW PICTURE ${name}: the wallpaper was read in $(if ($read.Success) { $read.Groups[1].Value } else { 'no known' }) ms, this build doesn't know the switch (KD-561)" }
                    else { Write-Host "  ${name}: a first start, its wallpaper read after $($read.Groups[1].Value) ms" }
                    $said -split "`r?`n" | Where-Object { $_ -match "glass: the dock's look|before the wallpaper was read|read ahead of the dock|step=`"(drawn_on_screen|taskbar_hidden)" } | Select-Object -First 10 | ForEach-Object { Write-Host "    $("$_".Trim())" }
                    Save-WithoutDock "$name-without"
                    $gone = Write-BothBars $name $is.Frames $is.Before $film.Width $film.Height (Get-DockGlassRect) $top
                    # Later than it waits, its look has to change once.
                    if ($late -lt 5000) { Write-FirstLook $name $is.Frames $film.Width (Get-DockPlaces $top $film.Height $cuts) }
                    Write-StartTexts $name $is.Frames $gone @(Get-DockLines) "$name-without" $wide $top
                    Save-Picture "$name-after-2"
                    Write-StartIsland $name @("$name-after", "$name-after-2")
                } catch { Write-NotJudged "SLOW PICTURE ${name}: $_ (KD-561)" }
                finally { if ($film) { $film.Dispose() }; Reset-Dock }
            }
        }
    } catch { Write-NotJudged "SLOW PICTURE: $_ (KD-561)" }
    finally { $script:Dock = $ordinary; Write-Host '::endgroup::' }
}
# KD-458: a dialog whose owner is hidden has no button on the taskbar, and
# Windows' own Alt+Tab lists it. Kaleo's has to list it too, go back to it by its last use, and let it go when it closes. One
# whose owner is on the screen is reached with that window.
# KD-570: over a desk full of icons the Island is one glass, without a second
# shape in it that cuts the icons off. Judged against the same Island over the
# bare desk, pictures of which are taken before and after, as its bars and its
# time move: pixels on a hard edge of a cover, and how much of its ground is
# covered beyond 8 px from what it draws, where a soft shade is right.
function Get-IslandPlace {
    $said = [regex]::Matches((Read-LogSince $script:startedAt), 'island: surface spans=\[\((-?\d+), (-?\d+)\)\] top=(-?\d+) bottom=(-?\d+)') | Select-Object -Last 1
    if (-not $said) { throw 'the log says no place of one Island' }
    [Drawing.Rectangle]::FromLTRB([int]$said.Groups[1].Value, [int]$said.Groups[3].Value, [int]$said.Groups[2].Value, [int]$said.Groups[4].Value)
}
function Get-IslandSaid { "$([regex]::Matches((Read-LogSince $script:startedAt), 'dark=\w+ guard=\d+ help=\d+ shown=\w+ open=\w+ names=\w+ names_open=\w+') | Select-Object -Last 1)" }
# What Bars.Through says of one glass, by pictures of its place alone. First
# the same over the bare desk twice: what moves in it by itself is no cover.
function Get-Shape($With, $Without, [byte[][]]$Bare, $BareWithout, $Place, [int]$Radius, [byte[]]$Later = $null, [switch]$Beside, [int[]]$Only = $null) {
    $near = [int](2 * $script:scale)
    $reach = [int](8 * $script:scale)
    $still = [KaleoCi.Bars]::Through($Bare[1], $BareWithout, $Bare, $BareWithout, $Place.Width, $Place.Height, $Radius, $near, $reach, $null)
    if ($still[2] -gt 6) { throw "it isn't itself twice over the bare desk: $($still[2]) pixels on an edge" }
    $boxes = [Collections.Generic.List[int[]]]::new()
    $is = [KaleoCi.Bars]::Through($With, $Without, $Bare, $BareWithout, $Place.Width, $Place.Height, $Radius, $near, $reach, $Later, $Only, $boxes)
    if (-not $Beside -and $is[9] -lt 60) { throw "an icon lies behind only $($is[9]) of its pixels" }
    [pscustomobject]@{
        Edge = [int]$is[2]
        At = $(if ($is[2]) { ", from $($Place.Left + $is[3]),$($Place.Top + $is[4]) to $($Place.Left + $is[5]),$($Place.Top + $is[6])" })
        Tall = @([int]($Place.Top + $is[4]), [int]($Place.Top + $is[6]))
        Covered = $(if ($is[7] -ge 60) { [Math]::Round(100 * $is[8] / $is[7], 1) })
        Clearest = [int][Math]::Round(100 * $is[1])
        CoveredPixels = [int]$is[8]
        # Each box or patch seen: where, and how much of an icon is in it.
        Boxes = @($boxes | ForEach-Object { [pscustomobject]@{ Left = $Place.Left + $_[0]; Top = $Place.Top + $_[1]; Right = $Place.Left + $_[2]; Bottom = $Place.Top + $_[3]; Pixels = $_[4]; Icon = $_[5] } })
        Ground = [int]$is[7]
        # For KD-570's version B, the whole glass evenly denser to its rim.
        # Not known where too little of an icon lies beside its texts.
        Even = $(if (-not [double]::IsNaN($is[10])) { [Math]::Round(100 * ($is[11] - $is[10]), 0) -le 10 -and ([double]::IsNaN($is[13]) -or $is[13] - $is[12] -le 8) })
        Says = "beside its texts $(if ([double]::IsNaN($is[10])) { 'too little of an icon' } else { "$([int](100 * $is[10])) to $([int](100 * $is[11])) % of an icon" }) shows through$(if (-not [double]::IsNaN($is[12])) { ", its ground is $([int]$is[12]) to $([int]$is[13]) of 255 off the bare desk's" })"
    }
}
# Which of KD-570's two versions the build has: A, a soft patch per line, or
# B, no patch and the whole glass evenly denser. The core chat picks.
$IslandEven = $false
# One glass with an icon just beside it: the icon's cell reaches under it, its
# picture and its name behind none of its lines. It has to be as over the bare
# desktop, 0 pixels of an edge and nothing covered (KD-570, KD-462).
function Write-Beside([string]$Name, $Is, [string]$Number, [string]$Said = '') {
    $line = "BESIDE ${Name}: an icon beside it, $($Is.Edge) pixels on a hard edge$($Is.At), $($Is.CoveredPixels) of $($Is.Ground) pixels of its ground covered (at most 0 and 12, $Number)$Said"
    if ($Is.Edge -gt 0 -or $Is.CoveredPixels -gt 12) { Write-Wrong $line } else { Write-Host "  $line" }
}
# All of the desktop's icons out of the way, below $Under, and the first ones
# each with its middle at a place given, 30 px (at 125 %) right of its left.
function Set-IconsBeside([int]$Under, $Middles) {
    $icons = Get-Icons
    [void][KaleoCi.LookDesk]::SetOut($icons, $Under, [int](76 * $script:scale), [int](100 * $script:scale), 19)
    $n = 5
    foreach ($at in $Middles) { [KaleoCi.LookDesk]::SetOne($icons, $n++, [int]($at[0] - 24 * $script:scale), [int]$at[1]) }
    Start-Sleep -Seconds 1
    Send-IconsMoved
    Start-Sleep -Seconds 2
}
function Test-IslandBeside([hashtable]$Kinds) {
    $judged = 0
    foreach ($wall in 'dark', 'light') {
        foreach ($kind in 'closed', 'hovered') {
            $script:state = "island-beside-$wall-$kind"
            $name = $script:state
            try {
                Set-StartSettings 'auto'
                [KaleoCi.Walls]::Set($script:own.$wall, 4)
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Switch-DeskIcons $false
                Start-LookDock
                Start-Sleep -Seconds 6
                & $Kinds[$kind]
                Start-Sleep -Milliseconds 800
                $place = Get-IslandPlace
                Send-Escape
                Send-PointerAside
                Start-Sleep -Milliseconds 1200
                $said = @{}
                foreach ($pass in 'bare', 'icons') {
                    if ($pass -eq 'icons') {
                        Switch-DeskIcons $true
                        Set-IconsBeside ([int](290 * $script:scale)) @(@(($place.Left - 26 * $script:scale), (6 * $script:scale)), @(($place.Right + 26 * $script:scale), (6 * $script:scale)))
                    }
                    & $Kinds[$kind]
                    Start-Sleep -Milliseconds 800
                    Save-Picture "$name-$pass"
                    $said[$pass] = Get-IslandSaid
                    Start-Sleep -Milliseconds 1300
                    Save-Picture "$name-$pass-b"
                    Send-Escape
                    Send-PointerAside
                    Start-Sleep -Milliseconds 1200
                    Save-Without "$name-$pass-alone" @('Kaleo Dock Island')
                }
                $cut = { param($One) , (Get-Bytes "$name-$One" $place) }
                $is = Get-Shape (& $cut 'icons') (& $cut 'icons-alone') ([byte[][]]@((& $cut 'bare'), (& $cut 'bare-b'))) (& $cut 'bare-alone') $place ([int][Math]::Min($place.Height / 2, 36 * $script:scale)) (& $cut 'icons-b') -Beside
                Write-Beside $name $is 'KD-570' "; its look $($said.icons), over the bare desk $($said.bare)"
                $judged++
            } catch { Write-NotJudged "${name}: $_ (KD-570)" }
            finally { Reset-Dock }
        }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    Write-Host "ISLAND BESIDE: $judged of 4 cells were judged."
}
# The song's track in the hovered Island: only its own line and the digits have
# help, no cloud above or below it, and its played part is a sign, 3 to 1
# against what is right above and below it (KD-570).
function Get-Track {
    $found = [Windows.Automation.AutomationElement]::FromHandle((Get-Island)).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, 'Position')) |
        Where-Object { $_.Current.BoundingRectangle.Width -gt 60 * $script:scale } | Select-Object -First 1
    if (-not $found) { return $null }
    $r = $found.Current.BoundingRectangle
    $part = 0.0
    $value = $null
    if ($found.TryGetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern, [ref]$value) -and $value.Current.Maximum -gt 0) { $part = $value.Current.Value / $value.Current.Maximum }
    [pscustomobject]@{ Left = [int]$r.Left; Right = [int]$r.Right; Middle = [int]($r.Top + $r.Height / 2); Played = [int]($part * $r.Width) }
}
function Write-Track([string]$Name, $Track, [string]$Picture) {
    try {
        if (-not $Track) { throw 'the hovered Island tells Windows of no track' }
        if ($Track.Played -lt 10) { throw "only $($Track.Played) pixels of it are played" }
        $all = Get-Whole $Picture
        $wide = [KaleoCi.Native]::GetSystemMetrics(0)
        $mean = {
            param([int]$FromX, [int]$ToX, $Rows)
            $sum = 0, 0, 0
            $n = 0
            foreach ($y in $Rows) { for ($x = $FromX; $x -lt $ToX; $x++) { $i = ($y * $wide + $x) * 4; $sum[0] += $all[$i + 2]; $sum[1] += $all[$i + 1]; $sum[2] += $all[$i]; $n++ } }
            , [int[]]@($sum | ForEach-Object { [int]($_ / $n) })
        }
        $half = [int][Math]::Ceiling(2 * $script:scale)
        $low = $null
        # In pieces of 6 pixels: half of it can lie over a document.
        for ($x = $Track.Left + 2; $x + 6 -le $Track.Left + $Track.Played - 2; $x += 6) {
            $ink = & $mean $x ($x + 6) @(($Track.Middle - 1), $Track.Middle)
            foreach ($rows in @(($Track.Middle - $half - 3), ($Track.Middle - $half - 2)), @(($Track.Middle + $half + 2), ($Track.Middle + $half + 3))) {
                $ground = & $mean $x ($x + 6) $rows
                $is = [KaleoCi.Bars]::Contrast($ink, $ground)
                if (-not $low -or $is -lt $low.Is) { $low = [pscustomobject]@{ Is = $is; X = $x; Ink = $ink; Ground = $ground } }
            }
        }
        $line = 'TRACK {0}: its played part, {1} pixels, {2:0.0} to 1 at its faintest, at x {3} (#{4:X2}{5:X2}{6:X2} on #{7:X2}{8:X2}{9:X2}, limit 3, KD-570)' -f $Name, $Track.Played, $low.Is, $low.X, $low.Ink[0], $low.Ink[1], $low.Ink[2], $low.Ground[0], $low.Ground[1], $low.Ground[2]
        if ($low.Is -lt 3) { Write-Wrong $line } else { Write-Host "  $line" }
    } catch { Write-NotJudged "TRACK ${Name}: $_ (KD-570)" }
}
function Restart-Explorer {
    Get-Process explorer -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Seconds 3
    if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
    Wait-Until -TimeoutMs 30000 -What "Explorer's icons" -Condition { (Get-Icons) -ne [IntPtr]::Zero } | Out-Null
    Start-Sleep -Seconds 6
    # This machine's one tray icon of another program, Azure Arc's, doesn't
    # come back by itself; without it the dock has no arrow and no letter.
    # Its program begins anew, as at sign-in.
    $arc = Get-Process AzureArcSysTray -ErrorAction SilentlyContinue | Select-Object -First 1
    $its = if ($arc -and $arc.Path) { $arc.Path } else { Join-Path $env:windir 'System32\AzureArcSysTray.exe' }
    Get-Process AzureArcSysTray -ErrorAction SilentlyContinue | Stop-Process -Force
    if (Test-Path $its) { Start-Process $its; Start-Sleep -Seconds 4 }
    $icons = @(Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue | ForEach-Object { $one = Get-ItemProperty $_.PSPath; "$(Split-Path "$($one.ExecutablePath)" -Leaf)$(if ($one.IsPromoted) { ' (shown)' })" })
    Write-Host "  Explorer began anew; Azure Arc's icon: $(if ($arc) { 'its program ran' } else { 'its program did not run' }), now $(if (Get-Process AzureArcSysTray -ErrorAction SilentlyContinue) { 'runs' } else { "doesn't ($its)" }); Windows' records of tray icons: $($icons -join ', ')"
}
function Write-NameRoom {
    $icons = Get-Icons
    Write-Host "  ICONS' SCALE: $([KaleoCi.LookDesk]::IconsScale($icons))"
    foreach ($name in 'Fieldnote draft 80', 'Reading list 84', 'Invoice 35', 'Release notes 57') { Write-Host "  NAME ROOM '$name': $([KaleoCi.LookDesk]::NameRoom($icons, [uint32](96 * $script:scale), $name))" }
}
# KD-591: do names lie behind Kaleo's words where Windows itself puts the
# icons, on its own grid, medium and large, and do they stand out? The dock on
# Never and on Always hide, the Island closed and hovered, two widgets.
function Test-NameGrid([switch]$UnderDock) {
    $titles = 'Kaleo Dock', 'Kaleo Dock Island', 'Kaleo Dock widgets'
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $bag = 'HKCU:\Software\Microsoft\Windows\Shell\Bags\1\Desktop'
    $judged = 0
    $of = 0
    $met = [ordered]@{ dock = 0; Island = 0; widgets = 0 }
    foreach ($icon in @('M', 48), @('L', 96)) {
        if ($UnderDock -and $icon[0] -eq 'L') { continue }
        if (-not (Test-Path $bag)) { $null = New-Item $bag -Force }
        # Read when Explorer begins; one that is ended, not asked to quit,
        # doesn't write its own over it.
        foreach ($value in @('IconSize', $icon[1]), @('Mode', 1), @('LogicalViewMode', 3)) { Set-ItemProperty $bag $value[0] $value[1] -Type DWord }
        Restart-Explorer
        Write-NameRoom
        foreach ($wall in 'light', 'dark') {
            # On Never the desktop's icons end where the dock begins, by
            # Windows itself: none can lie behind it (run 52167712388). On
            # Always hide their place goes down to the screen's edge, though
            # this screen's last row ends above the dock. 'under-dock' lays a
            # row's names behind its texts there.
            foreach ($hide in $(if ($UnderDock) { 'under-dock' } elseif ($icon[0] -eq 'M') { 'never', 'always', 'under-dock' } else { 'never', 'always' })) {
                $script:state = "name-grid-$($icon[0])-$wall-$hide"
                Write-Host "::group::$script:state"
                $of += 2
                try {
                    [KaleoCi.Walls]::Set($script:own.$wall, 4)
                    foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                    Switch-DeskIcons $true
                    Set-StartSettings 'auto'
                    Set-Widgets @(
                        [pscustomobject]@{ id = 1; kind = 'clock'; size = 'M'; x = 60; y = 150 }
                        [pscustomobject]@{ id = 2; kind = 'memory'; size = 'M'; x = 460; y = 150 }
                    )
                    # After the widgets: Set-Widgets puts the dock on Never, and
                    # so the 'always' of runs 52165754078 to 52169850122 was none.
                    Edit-Settings { param($settings) $settings.dock.hide = $(if ($hide -eq 'never') { 'never' } else { 'always' }) }
                    Start-LookDock
                    if ((Read-Settings).dock.hide -ne $(if ($hide -eq 'never') { 'never' } else { 'always' })) { throw "the dock is on $((Read-Settings).dock.hide)" }
                    Send-PointerAside
                    Start-Sleep -Seconds 6
                    if ($hide -ne 'never') { Show-Dock }
                    Set-Icons
                    if ($hide -eq 'under-dock') {
                        $time = Get-DockTexts | Where-Object Name -eq 'time' | Select-Object -First 1
                        $row = [int]($time.Part.Top + $time.Part.Height / 2 - 62 * $script:scale)
                        [void][KaleoCi.LookDesk]::SetOut((Get-Icons), $row - [int](400 * $script:scale), [int](76 * $script:scale), [int](100 * $script:scale), 19)
                        Start-Sleep -Seconds 1
                        Send-IconsMoved
                        Start-Sleep -Seconds 2
                    }
                    $faces = @{}
                    foreach ($pass in 'names', 'bare') {
                        if ($pass -eq 'bare') { Switch-DeskIcons $false; Start-Sleep -Seconds 3 }
                        foreach ($shot in 'closed', 'hovered') {
                            $name = "$script:state-$shot$(if ($pass -eq 'bare') { '-bare' })"
                            if ($shot -eq 'hovered') { Open-IslandHover } elseif ($hide -ne 'never') { Show-Dock } else { Send-PointerAside; Start-Sleep -Seconds 1 }
                            if ($pass -eq 'names') {
                                $its = @()
                                $place = Get-IslandPlace
                                for ($i = 0; $i -lt 8; $i++) {
                                    $its = @(Get-Faces 'Kaleo Dock Island' | Where-Object { $_.Kind -eq 'Text' -and $_.Left -ge $place.Left -and $_.Right -le $place.Right -and $_.Bottom -le $place.Bottom })
                                    if ($its.Count -ge 2) { break }
                                    Start-Sleep -Milliseconds 500
                                }
                                $faces[$shot] = @{
                                    Island = $its
                                    widgets = @(Get-Faces 'Kaleo Dock widgets' | Where-Object Kind -eq 'Text')
                                    dock = if ($shot -eq 'closed') { @($(try { Get-DockTexts } catch { Write-NotJudged "$name, the dock: $_ (KD-591)" }) | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Kind = 'Text'; Left = $_.Part.Left; Top = $_.Part.Top; Right = $_.Part.Right; Bottom = $_.Part.Bottom } }) } else { @() }
                                }
                            }
                            Save-Picture $name
                            Send-Escape
                            Send-PointerAside
                            Start-Sleep -Milliseconds 1200
                        }
                        Save-Without "$script:state-$pass-alone" $titles
                    }
                    $away = Get-Whole "$script:state-names-alone"
                    $empty = Get-Whole "$script:state-bare-alone"
                    foreach ($shot in 'closed', 'hovered') {
                        $name = "$script:state-$shot"
                        $there = Get-Whole $name
                        $bare = Get-Whole "$name-bare"
                        foreach ($kind in @($met.Keys)) {
                            $its = @($faces[$shot].$kind)
                            if ($kind -eq 'dock' -and $shot -eq 'hovered') { continue }
                            if (-not $its.Count) { Write-NotJudged "NAME GRID $name, the ${kind}: it tells Windows of no text (KD-591)"; continue }
                            $is = @($its | ForEach-Object {
                                    [pscustomobject]@{
                                        Name = $_.Name
                                        Stands = Get-Named $there $away $bare $empty $wide $_
                                        Lies = [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut $away $wide $_), (Get-Cut $empty $wide $_), 20), 1)
                                    }
                                })
                            $met[$kind] += @($is | Where-Object Stands -gt 0).Count
                            $line = "NAME GRID $name, the ${kind}: $(($is | ForEach-Object { "'$($_.Name)' $(if ($_.Stands) { $_.Stands } elseif ($_.Lies -gt 2) { 'a picture' } else { 'nothing there' })" }) -join ', ') (a name behind a text at most 1.3, KD-591)"
                            if (@($is | Where-Object Stands -gt 1.3).Count) { Write-Wrong $line } else { Write-Host "  $line" }
                        }
                        Write-Faces "$name, the Island" $faces[$shot].Island $name "$script:state-names-alone"
                        if ($faces[$shot].dock.Count) { Write-Faces "$name, the dock" $faces[$shot].dock $name "$script:state-names-alone" -EveryOne }
                        $judged++
                    }
                } catch { Write-NotJudged "${script:state}: $_ (KD-591)" }
                finally { Reset-Dock; try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }; Write-Host '::endgroup::' }
            }
        }
    }
    Write-Host "NAME GRID: $judged of $of were judged; texts with a name behind them: the dock $($met.dock), the Island $($met.Island), the widgets $($met.widgets)."
    foreach ($kind in 'dock', 'Island') { if (-not $met[$kind]) { Write-Host "  no icon's name came to lie behind the ${kind}'s texts on Windows' own grid, by these pictures" } }
}
function Test-IslandShape {
    Write-NameRoom
    $kinds = [ordered]@{ closed = { Send-PointerAside }; hovered = { Open-IslandHover }; open = { Open-Island } }
    $judged = 0
    $cells = 0
    $rowAt = 7
    foreach ($wall in 'dark', 'light') {
        # The first row's pictures lie behind the closed Island's lines as
        # Windows sets them out; higher by 37 px (at 125 %) their names do.
        foreach ($what in 'pictures', 'names') {
            $script:state = "island-shape-$wall-$what"
            Write-Host "::group::$script:state"
            try {
                Set-StartSettings 'auto'
                [KaleoCi.Walls]::Set($script:own.$wall, 4)
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Switch-DeskIcons $true
                [void](Set-IconsOut)
                Start-LookDock
                Start-Sleep -Seconds 6
                Send-PointerAside
                $shots = @{}
                $said = @{}
                foreach ($pass in 'bare-1', 'icons', 'bare-2') {
                    Switch-DeskIcons ($pass -eq 'icons')
                    # Shown again, Windows has them on its grid.
                    if ($pass -eq 'icons' -and $what -eq 'names') { Write-Host "  $([KaleoCi.LookDesk]::SetOut((Get-Icons), $rowAt - [int](30 * $script:scale), [int](76 * $script:scale), [int](100 * $script:scale), 19)) icons set out higher" ; Send-IconsMoved }
                    Start-Sleep -Seconds 4
                    foreach ($kind in $kinds.Keys) {
                        $name = "$script:state-$kind$(if ($pass -ne 'icons') { "-$pass" })"
                        try {
                            & $kinds[$kind]
                            Start-Sleep -Milliseconds 800
                            Save-Picture $name
                            $said["$kind $pass"] = "$(Get-IslandSaid)"
                            $place = Get-IslandPlace
                            $shots["$kind $pass"] = @(, (Get-Bytes $name $place))
                            if ($pass -eq 'icons') {
                                $shots["$kind place"] = $place
                                for ($i = 0; $i -lt 8; $i++) {
                                    $shots["$kind faces"] = @(Get-Faces 'Kaleo Dock Island' | Where-Object { $_.Kind -eq 'Text' -and $_.Left -ge $place.Left -and $_.Right -le $place.Right -and $_.Bottom -le $place.Bottom })
                                    if ($shots["$kind faces"].Count -ge 2) { break }
                                    Start-Sleep -Milliseconds 500
                                }
                                if ($kind -eq 'hovered') {
                                    # Told later than drawn, now and then.
                                    $told = [Diagnostics.Stopwatch]::StartNew()
                                    do { $shots.track = Get-Track; Start-Sleep -Milliseconds 300 } while ((-not $shots.track -or $shots.track.Played -lt 1) -and $told.ElapsedMilliseconds -lt 5000)
                                    Write-Track $name $shots.track $name
                                    Save-Close $name $place
                                }
                            }
                            else { Start-Sleep -Milliseconds 230; Save-Picture "$name-b"; $shots["$kind $pass"] += , (Get-Bytes "$name-b" $place) }
                        } catch { Write-Host "  ${name}: $_" }
                        Send-Escape
                        Send-PointerAside
                        Start-Sleep -Milliseconds 1200
                    }
                    if ($pass -ne 'bare-2') { Save-Without "$script:state-$pass-alone" @('Kaleo Dock Island') }
                }
                foreach ($kind in $kinds.Keys) {
                    $cells++
                    $name = "$script:state-$kind"
                    try {
                        foreach ($pass in 'bare-1', 'icons', 'bare-2') { if (-not $shots["$kind $pass"]) { throw "no picture of it $pass" } }
                        $place = $shots["$kind place"]
                        $bare = [byte[][]]@($shots["$kind bare-1"] + $shots["$kind bare-2"])
                        $with = $shots["$kind icons"][0]
                        if (@($bare | Where-Object Length -ne $with.Length).Count) { throw 'it is not as large over the bare desk as over the icons' }
                        $flag = if ($kind -eq 'closed') { 'names' } else { 'names_open' }
                        if ("$($said["$kind bare-1"]) $($said["$kind bare-2"])" -match "\b$flag=true") { throw "it covers icons that aren't there: $($said["$kind bare-1"])" }
                        $radius = [int][Math]::Min($place.Height / 2, 36 * $script:scale)
                        $is = Get-Shape $with (Get-Bytes "$script:state-icons-alone" $place) $bare (Get-Bytes "$script:state-bare-1-alone" $place) $place $radius
                        Write-Host "    ${name}: $($place.Width) x $($place.Height), its look over the icons $($said["$kind icons"]), over the bare desk $($said["$kind bare-1"])"
                        $judged++
                        $line = "ISLAND EDGE ${name}: $($is.Edge) pixels on a hard edge inside it$($is.At) (at most 12, KD-570)"
                        # Two lines with a name. The open Island's tiles stay as
                        # they are (the core chat, 27 December 17:57), and the
                        # soft line under the song's track is its own help: to
                        # be seen on a close-up only (KD Tester, the same day).
                        $its = if ($kind -eq 'open') { "the open Island's own tiles, which stay as they are (decided 27 December)" }
                            elseif ($kind -eq 'hovered' -and $shots.track -and $is.Tall[0] -ge $shots.track.Middle - 10 * $script:scale -and $is.Tall[1] -le $shots.track.Middle + 10 * $script:scale) { "the help of the song's own track, no launch red" }
                        if ($is.Edge -gt 12 -and $its) { Write-Host "  $line; NAMED: $its" } elseif ($is.Edge -gt 12) { Write-Wrong $line } else { Write-Host "  $line" }
                        $bareAlone = Get-Bytes "$script:state-bare-1-alone" $place
                        $whole, $away, $over, $clean = foreach ($one in "$script:state-$kind", "$script:state-icons-alone", "$script:state-$kind-bare-1", "$script:state-bare-1-alone") { , (Get-Whole $one) }
                        $across = [KaleoCi.Native]::GetSystemMetrics(0)
                        $stand = @($shots["$kind faces"] | Where-Object { $_ -and $_.Right - $_.Left -ge 30 * $script:scale } | ForEach-Object {
                                [pscustomobject]@{ Name = $_.Name; Stands = Get-Named $whole $away $over $clean $across $_; Picture = [KaleoCi.Bars]::Solid($away, $clean, $across, [int]$_.Left, [int]$_.Top, [int]$_.Right, [int]$_.Bottom) }
                            })
                        if (-not $stand.Count) { Write-NotJudged "BEHIND ${name}: the Island tells Windows of no text (KD-576)" }
                        else {
                            $line = "BEHIND ${name}: what stands out behind $(($stand | ForEach-Object { "'$($_.Name)' $($_.Stands)$(if ($_.Picture) { ' (a picture)' })" }) -join ', ') to 1 (a name at most 1.3, KD-576)"
                            if (@($stand | Where-Object { -not $_.Picture -and $_.Stands -gt 1.3 }).Count) { Write-Wrong $line } else { Write-Host "  $line" }
                        }
                        $pale = [KaleoCi.Bars]::Cloud($with, (Get-Bytes "$script:state-icons-alone" $place), $bare, $bareAlone, $place.Width, $place.Height)
                        Write-Host "    ISLAND CLOUD ${name}: where no letter and no icon lies its ground is up to $($pale[0]) of 255 from the bare one, round $($place.Left + $pale[1]),$($place.Top + $pale[2]), of $($pale[3]) pixels (a figure and no verdict, KD-586)"
                        # The closed pill has hardly any room beside its lines:
                        # its edge, its guard and the pictures judge it.
                        $guards = @("$($said["$kind icons"])", "$($said["$kind bare-1"])" | ForEach-Object { [regex]::Match($_, 'guard=(\d+)').Groups[1].Value })
                        if ($kind -eq 'closed') {
                            $line = "ISLAND GUARD ${name}: $($guards[0]) over the icons, $($guards[1]) over the bare desk (the same, KD-570)"
                            if ($guards[0] -ne $guards[1]) { Write-Wrong $line } else { Write-Host "  $line" }
                        }
                        if ($kind -eq 'hovered' -and $shots.track) {
                            $track = $shots.track
                            $by = Get-Shape $with (Get-Bytes "$script:state-icons-alone" $place) $bare (Get-Bytes "$script:state-bare-1-alone" $place) $place $radius -Beside -Only @(($track.Left - $place.Left), ($track.Middle - $place.Top - [int](20 * $script:scale)), ($track.Right - $place.Left), $place.Height)
                            if ($by.Ground -lt 60) { Write-Host "    TRACK CLOUD ${name}: only $($by.Ground) pixels of ground beside the track, so the rest of the card judges" }
                            else {
                                $line = "TRACK CLOUD ${name}: $([Math]::Round(100 * $by.CoveredPixels / $by.Ground, 1)) % of the ground above and below the track is covered (at most 5, KD-570)"
                                if ($by.CoveredPixels -gt 0.05 * $by.Ground) { Write-Wrong $line } else { Write-Host "  $line" }
                            }
                        }
                        $line = "ISLAND EVEN ${name}: $($is.Says) (at most 10 points and 8 of 255 apart, KD-570); the glass by the log $(("$($said["$kind icons"])" -split ' ')[1]) here, $(("$($said["$kind bare-1"])" -split ' ')[1]) over the bare desk"
                        # A glass that is solid as a whole has no edge and covers
                        # nothing against itself (run 52129104156): of an icon as
                        # much has to show as the glass over the bare desk lets
                        # through, a fifth of it lost at the least.
                        $lets = 100 - [Math]::Max(20, [int][regex]::Match("$($said["$kind bare-1"])", 'guard=(\d+)').Groups[1].Value)
                        $line += "; at its clearest $($is.Clearest) % of an icon shows, over the bare desk it lets $lets % through"
                        if (-not $IslandEven -and $kind -eq 'hovered' -and $is.Clearest -lt $lets - 5) { Write-Wrong "ISLAND CLEAR ${name}: the whole glass is denser than over the bare desk, $($is.Clearest) % of an icon shows and not $lets (KD-570)" }
                        if (-not $IslandEven) { Write-Host "    $line" }
                        elseif ($null -eq $is.Even) { throw $line }
                        elseif ($is.Even) { Write-Host "  $line"; continue }
                        else { Write-Wrong $line; continue }
                        if ($null -eq $is.Covered) { Write-Host "    ISLAND CLEAR ${name}: hardly any of its ground is further than 8 px from what it draws, so the edge alone judges"; continue }
                        $line = "ISLAND CLEAR ${name}: $($is.Covered) % of its ground beside its texts is covered (at most 5); at its clearest $($is.Clearest) % of an icon shows through (KD-570)"
                        if ($kind -ne 'hovered') { Write-Host "    $line$(if ($kind -eq 'closed') { '; a figure and no verdict in the closed pill' } else { "; NAMED: $its" })" }
                        elseif ($is.Covered -gt 5) { Write-Wrong $line } else { Write-Host "  $line" }
                    } catch { Write-NotJudged "${name}: $_ (KD-570)" }
                }
            } catch { Write-NotJudged "${script:state}: $_ (KD-570)" }
            finally {
                Reset-Dock
                try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
                Write-Host '::endgroup::'
            }
        }
    }
    [void](Set-IconsOut)
    Write-Host "ISLAND SHAPE: $judged of $cells cells were judged."
    Test-IslandBeside $kinds
    [void](Set-IconsOut)
}
# Every text of a surface as Write-Faces reads it, and what lies behind each
# of them: a word there may stand out at most 1.3 to 1. A tile that waits is
# switched off for Windows, but its words are read all the same: 4.5.
function Write-Mended([string]$Name, $Faces, [string]$Number, [switch]$Behind, [switch]$Note) {
    foreach ($one in $Faces) { if ($one.Name -match '^Do not disturb|Waiting for Windows') { $one.Off = $false } }
    Write-Faces "$Name ($Number)" $Faces $Name "$Name-without" -EveryOne
    if (-not $Behind) { return }
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $there = Get-Whole $Name
    $away = Get-Whole "$Name-without"
    $all = @($Faces | Where-Object Kind -eq 'Text' | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Stands = [Math]::Round([KaleoCi.Bars]::Through((Get-Cut $there $wide $_), (Get-Cut $away $wide $_)), 2) } })
    $line = "MENDED ${Name}: what stands out behind $(($all | ForEach-Object { "'$($_.Name)' $($_.Stands)" }) -join ', ') to 1 $(if ($Note) { "(a window's words behind the Island: a note, KD-496)" } else { "(at most 1.3, $Number)" })"
    if (-not $Note -and @($all | Where-Object Stands -gt 1.3).Count) { Write-Wrong $line } else { Write-Host "  $line" }
}
# Five mends that no picture from Windows had shown, each over a light and a
# dark wallpaper on Auto: the Do not disturb tile that waits for Windows in
# the Island (KD-485) and in Control Center (KD-501), the old song's words
# after Next (KD-502), the closed Island over a dialog and a small floating
# window (KD-496), and a widget's texts under the Island (KD-497).
# KD-571: the Island was told its look before its page listened, once in 28
# starts, and stayed in the wrong tone for good. With the test build, whose
# page can be kept from hearing it: first with the fault put back, which has to
# be seen, then without, then ordinary starts. Judged by the pictures alone.
function Test-LateIsland {
    $slow = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $ordinary = $script:Dock
    $counts = @{ red = 0; right = 0; plain = 0 }
    $due = 0
    try {
        foreach ($plan in @{ Wall = 'dark'; Window = 'light'; Colour = '#FAFAF8'; Ink = '#1C1C20' }, @{ Wall = 'light'; Window = 'dark'; Colour = '#18181C'; Ink = '#ECECF0' }) {
            foreach ($start in 'unasked', 'late', 'plain-1', 'plain-2', 'plain-3') {
                $name = "late-island-over-$($plan.Window)-$start"
                $script:state = $name
                Write-Host "::group::$name"
                $due++
                try {
                    Set-StartSettings 'auto'
                    [KaleoCi.Walls]::Set($script:own[$plan.Wall], 4)
                    foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                    Open-Words $plan.Colour $plan.Ink "Fieldnote in $($plan.Window)"
                    $script:Dock = if ($start -match 'plain') { $ordinary } else { $slow }
                    $watch = [Diagnostics.Stopwatch]::StartNew()
                    Start-LookDock $(switch ($start) { 'unasked' { 'island-deaf=1500,island-unasked' } 'late' { 'island-deaf=1500' } default { '' } })
                    $shots = @()
                    # The tone it stays in is judged, the first ones are to look at.
                    foreach ($at in 0, 1500, 3000, 5000, 10000) {
                        while ($watch.ElapsedMilliseconds - $started -lt $at -and $shots.Count) { Start-Sleep -Milliseconds 50 }
                        if (-not $shots.Count) { $started = $watch.ElapsedMilliseconds }
                        $shot = "$name-$at"
                        Save-Picture $shot
                        $shots += $shot
                    }
                    $said = Read-LogSince $script:startedAt
                    $deaf = $said -match "island: bench, the page isn't listening yet"
                    $said -split "`r?`n" | Where-Object { $_ -match "island: (look|bench|the page|surface)|drawn_on_screen" } | Select-Object -First 10 | ForEach-Object { Write-Host "    $("$_".Trim())" }
                    if ($start -notmatch 'plain' -and -not $deaf) { throw "its page was not kept from hearing its look: this build doesn't know the switch, or none was told that early" }
                    $faces = @(Get-Faces 'Kaleo Dock Island' | Where-Object Kind -eq 'Text')
                    if ($faces.Count -lt 2) { throw "the Island tells Windows of $($faces.Count) texts" }
                    Save-Without "$name-without" @('Kaleo Dock Island')
                    foreach ($shot in $shots[0..2]) { Write-Faces "$shot (KD-571)" $faces $shot "$name-without" -NoVerdict }
                    $reads = foreach ($shot in $shots[3..4]) {
                        $wide = [KaleoCi.Native]::GetSystemMetrics(0)
                        $there = Get-Whole $shot
                        $away = Get-Whole "$name-without"
                        foreach ($one in $faces) {
                            # As Write-Faces has it. In an array: piped, one
                            # line comes apart into its figures.
                            $lines = [KaleoCi.Bars]::Lines((Get-Cut $there $wide $one), (Get-Cut $away $wide $one), $one.Right - $one.Left, $one.Bottom - $one.Top)
                            $letters = @($lines | Where-Object { $_[2] -le 50 })
                            if ($letters.Count) { $lines = $letters }
                            $line = $lines | Sort-Object { $_[9] } | Select-Object -First 1
                            if ($line) { [Math]::Round($line[9], 1) } else { 1 }
                        }
                    }
                    $low = ($reads | Measure-Object -Minimum).Minimum
                    $most = ($reads | Measure-Object -Maximum).Maximum
                    if ($start -eq 'unasked') {
                        # Every one of them, in both pictures: it stays wrong.
                        if ($most -ge 4.5) { throw "the fault was put back and its texts read, $low to $most to 1: this start shows nothing" }
                        $counts.red++
                        Write-Host "  LATE ISLAND ${name}: red as it has to be with the fault put back, its texts $low to $most to 1 at 5 and at 10 s"
                    } else {
                        $line = "LATE ISLAND ${name}: its texts $low to $most to 1 at 5 and at 10 s (limit 4.5, KD-571)"
                        if ($low -lt 4.5) { Write-Wrong $line } else { Write-Host "  $line"; $counts[$(if ($start -eq 'late') { 'right' } else { 'plain' })]++ }
                    }
                } catch { Write-NotJudged "${name}: $_ (KD-571)" }
                finally { Close-Words; Reset-Dock; Write-Host '::endgroup::' }
            }
        }
    } finally { $script:Dock = $ordinary }
    Write-Host "LATE ISLAND: of $due starts, red with the fault put back $($counts.red) of 2, right with a late page $($counts.right) of 2, right as installed $($counts.plain) of 6."
}
# KD-579: the Island stands with its song before the desktop's icons are there,
# as at sign-in. Then they come, white documents behind the song's title and
# names behind the artist (Windows' small icons, in its own places: what is put
# elsewhere goes back with the icons), and nothing else is touched: 1, 3 and 10 s later
# its texts read (4.5) and no name stands out behind one (1.3; a picture may,
# where the text reads). Then hovered once. And the same after Explorer was
# restarted under it.
function Test-LateIcons {
    $title = 'Kaleo Dock Island'
    $judged = 0
    $of = 32
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $view = 'HKCU:\Software\Microsoft\Windows\Shell\Bags\1\Desktop'
    $winlogon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
    $size = (Get-ItemProperty $view -ErrorAction SilentlyContinue).IconSize
    $restart = {
        Get-Process explorer | Stop-Process -Force
        Start-Sleep -Seconds 3
        if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
    }
    # The first icon's place on the desk: whether it is drawn yet.
    $corner = {
        $map = [Drawing.Bitmap]::new(40, 40)
        $draw = [Drawing.Graphics]::FromImage($map)
        try { $draw.CopyFromScreen(24, 4, 0, 0, $map.Size) } finally { $draw.Dispose() }
        $all = 0
        for ($x = 0; $x -lt 40; $x += 4) { for ($y = 0; $y -lt 40; $y += 4) { $c = $map.GetPixel($x, $y); $all = ($all * 31 + $c.ToArgb()) % 1000003 } }
        $map.Dispose()
        $all
    }
    try {
        if (-not (Test-Path $view)) { New-Item $view -Force | Out-Null }
        Set-ItemProperty $view -Name IconSize -Value 32 -Type DWord
        & $restart
        Wait-Until -TimeoutMs 30000 -What "the desktop's small icons" -Condition { $icons = Get-Icons; $icons -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($icons) } | Out-Null
        Start-Sleep -Seconds 5
        foreach ($wall in 'light', 'dark') {
            [KaleoCi.Walls]::Set($script:own.$wall, 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Write-Host "::group::late-icons-$wall"
            try {
                Set-StartSettings 'auto'
                Edit-Settings { param($settings) $settings.dock.island = 'always' }
                Switch-DeskIcons $false
                Start-LookDock
                Start-Sleep -Seconds 6
                Send-PointerAside
                Save-Picture "late-icons-$wall-before"
                Save-Without "late-icons-$wall-before-alone" @($title)
                foreach ($what in 'shown', 'explorer', 'not-drawn', 'sign-in') {
                    $name = "late-icons-$wall-$what"
                    $script:state = $name
                    try {
                        $since = Get-LogLength
                        $empty = & $corner
                        if ($what -eq 'shown') {
                            [void][KaleoCi.LookDesk]::PostMessageW([KaleoCi.LookDesk]::GetParent((Get-Icons)), 0x0111, [IntPtr]0x7402, [IntPtr]::Zero)
                        } elseif ($what -eq 'explorer') { & $restart } elseif ($what -eq 'not-drawn') {
                            # KD-579 itself: Windows says where the icons are,
                            # the wallpaper is there, and none is drawn yet
                            # as the Island looks before it shows.
                            Reset-Dock
                            $full = & $corner
                            if (-not [KaleoCi.LookDesk]::Draws((Get-Icons), $false)) { throw 'the icons can''t be kept from being drawn here' }
                            Wait-Until -TimeoutMs 5000 -What 'a desk without its icons' -Condition { (& $corner) -ne $full } | Out-Null
                            Send-PointerAside
                            $script:startedAt = $since = Get-LogLength
                            $script:run = [pscustomobject]@{ Process = Start-Process -FilePath $script:Dock -PassThru }
                            Wait-Until -TimeoutMs 30000 -What 'the Island, before the icons' -Condition { (Read-LogSince $since) -match 'island: look .*shown=true' } | Out-Null
                            Start-Sleep -Seconds 2
                            Save-Picture "$name-early"
                            $asked = [regex]::Matches((Read-LogSince $since), 'desktop icons: (asked where they are|where they were) count=(\S+)')
                            if (-not $asked.Count -or $asked[-1].Groups[2].Value -in 'None', 'Some(0)') { throw "Kaleo did not know where the icons are by then: $(if ($asked.Count) { $asked[-1].Value } else { 'it did not ask' })" }
                            [void][KaleoCi.LookDesk]::Draws((Get-Icons), $true)
                        } else {
                            # As at a sign-in, held still: the Island shows
                            # while no icon is drawn and Windows can't say
                            # where they are, and then Explorer draws them.
                            Reset-Dock
                            Set-ItemProperty $winlogon -Name AutoRestartShell -Value 0 -Type DWord
                            Get-Process explorer -ErrorAction SilentlyContinue | Stop-Process -Force
                            Start-Sleep -Seconds 3
                            if (Get-Process explorer -ErrorAction SilentlyContinue) { throw 'Explorer came back by itself' }
                            Send-PointerAside
                            $script:startedAt = $since = Get-LogLength
                            $script:run = [pscustomobject]@{ Process = Start-Process -FilePath $script:Dock -PassThru }
                            Wait-Until -TimeoutMs 30000 -What 'the Island, without Explorer' -Condition { $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title); $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd) } | Out-Null
                            Start-Sleep -Seconds 2
                            Save-Picture "$name-early"
                            Start-Process explorer.exe
                        }
                        Wait-Until -TimeoutMs 30000 -What "the desktop's icons" -Condition { $icons = Get-Icons; $icons -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($icons) } | Out-Null
                        # Drawn, not only there: with Explorer started anew
                        # they were gone with the old one.
                        if ($what -eq 'shown') { Wait-Until -TimeoutMs 15000 -What 'the first icon drawn' -Condition { (& $corner) -ne $empty } | Out-Null }
                        $watch = [Diagnostics.Stopwatch]::StartNew()
                        $shots = @()
                        foreach ($then in 1, 3, 10) {
                            while ($watch.Elapsed.TotalSeconds -lt $then) { Start-Sleep -Milliseconds 30 }
                            Save-Picture "$name-$then"
                            $shots += @{ Name = "$name-$then"; Faces = $null }
                        }
                        for ($i = 0; $i -lt 10; $i++) {
                            $closed = @(Get-Faces $title | Where-Object Kind -eq 'Text')
                            if ($closed.Count -ge 2) { break }
                            Start-Sleep -Milliseconds 700
                        }
                        foreach ($shot in $shots) { $shot.Faces = $closed }
                        Open-IslandHover
                        for ($i = 0; $i -lt 8; $i++) {
                            $hovered = @(Get-Faces $title | Where-Object Kind -eq 'Text')
                            if ($hovered.Count -ge 3) { break }
                            Start-Sleep -Milliseconds 700
                        }
                        Save-Picture "$name-hovered"
                        $shots += @{ Name = "$name-hovered"; Faces = $hovered }
                        Send-Escape
                        Send-PointerAside
                        Start-Sleep -Milliseconds 1200
                        Save-Without "$name-alone" @($title)
                        (Read-LogSince $since) -split "`r?`n" | Where-Object { $_ -match 'island: look|desktop icons: |Explorer restarted' } | Select-Object -First 14 | ForEach-Object { Write-Host "    $("$_".Trim())" }
                        $alone = Get-Whole "$name-alone"
                        $bare = Get-Whole "late-icons-$wall-before-alone"
                        foreach ($shot in $shots) {
                            try {
                                if ($shot.Faces.Count -lt 2) { throw "the Island tells Windows of $($shot.Faces.Count) texts" }
                                $there = Get-Whole $shot.Name
                                $all = @($shot.Faces | ForEach-Object {
                                    [pscustomobject]@{
                                        Name = $_.Name
                                        Stands = [Math]::Round([KaleoCi.Bars]::Through((Get-Cut $there $wide $_), (Get-Cut $alone $wide $_)), 2)
                                        Behind = [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut $alone $wide $_), (Get-Cut $bare $wide $_), 20), 1)
                                        Picture = [KaleoCi.Bars]::Solid($alone, $bare, $wide, [int]$_.Left, [int]$_.Top, [int]$_.Right, [int]$_.Bottom)
                                    }
                                })
                                if (-not @($all | Where-Object Behind -gt 2).Count) { throw 'no icon lies behind any of its texts' }
                                if ($shot.Name -notmatch 'hovered' -and -not @($all | Where-Object { $_.Behind -gt 2 -and -not $_.Picture }).Count) { throw 'no name alone lies behind one of its texts' }
                                $loud = @($all | Where-Object { -not $_.Picture -and $_.Stands -gt 1.3 })
                                $line = "LATE ICONS $($shot.Name): what stands out behind $(($all | ForEach-Object { "'$($_.Name)' $($_.Stands)$(if ($_.Picture) { ' (a picture)' } elseif ($_.Behind -le 2) { ' (nothing there)' })" }) -join ', ') to 1 (a name at most 1.3, KD-579)"
                                if ($loud.Count) { Write-Wrong $line } else { Write-Host "  $line" }
                                Write-Faces "$($shot.Name) (KD-579)" $shot.Faces $shot.Name "$name-alone" -EveryOne
                                $judged++
                            } catch { Write-NotJudged "$($shot.Name): $_ (KD-579)" }
                        }
                    } catch { Write-NotJudged "${name}: $_ (KD-579)" }
                    finally {
                        if ($what -eq 'not-drawn') { [void][KaleoCi.LookDesk]::Draws((Get-Icons), $true) }
                        if ($what -eq 'sign-in') {
                            Set-ItemProperty $winlogon -Name AutoRestartShell -Value 1 -Type DWord
                            if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe; Start-Sleep -Seconds 5 }
                        }
                    }
                }
            } catch { Write-NotJudged "late-icons-${wall}: $_ (KD-579)" }
            finally { Reset-Dock; Write-Host '::endgroup::' }
        }
    } finally {
        if ($null -eq $size) { Remove-ItemProperty $view -Name IconSize -ErrorAction SilentlyContinue } else { Set-ItemProperty $view -Name IconSize -Value $size -Type DWord }
        try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    }
    Write-Host "LATE ICONS: $judged of $of cells were judged (KD-579)."
}
function Test-Mended {
    $island = 'Kaleo Dock Island'
    $judged = [Collections.Generic.List[string]]::new()
    $due = 0
    $stall = Join-Path $env:TEMP 'kaleo-quiet-stall.txt'
    foreach ($wall in 'light', 'dark') {
        $script:state = "mended-$wall"
        Write-Host "::group::$script:state"
        [KaleoCi.Walls]::Set($script:own.$wall, 4)
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Switch-DeskIcons $false
        # Windows' Do not disturb doesn't answer from the start on, as
        # quiet.ps1 has it: both tiles wait.
        $due += 2
        try {
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            Set-Content -Path $stall -Value ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() + 100000) -NoNewline
            $env:KALEO_CI_QUIET_STALL = $stall
            Start-LookDock
            Start-Sleep -Seconds 6
            foreach ($one in @('KD-485', 'island', $island, { Open-Island }), @('KD-501', 'control', 'Kaleo Dock Control Center', { $at = Get-DockPoint '^(Ethernet|Wi-Fi|Internet)'; Send-Click $at[0] $at[1]; Send-PointerAside; Start-Sleep -Milliseconds 1500 })) {
                $number, $kind, $title, $open = $one
                $name = "$script:state-waiting-$kind"
                try {
                    & $open
                    # Windows is told of a page's texts once it has asked.
                    $watch = [Diagnostics.Stopwatch]::StartNew()
                    do { $faces = @(Get-Faces $title); Start-Sleep -Milliseconds 400 } while (-not @($faces | Where-Object Name -match 'Waiting for Windows').Count -and $watch.Elapsed.TotalSeconds -lt 8)
                    $tile = $faces | Where-Object Name -match 'Waiting for Windows' | Select-Object -First 1
                    if (-not $tile) { throw "nothing in it waits for Windows: $(($faces | ForEach-Object Name) -join ' | ')" }
                    # Control Center tells of the tile as one button, 160 by
                    # 52: its sign, its name and the line under it.
                    if ($kind -eq 'control') {
                        $left = ($tile.Left + $tile.Right) / 2 - 80 * $script:scale
                        $top = ($tile.Top + $tile.Bottom) / 2 - 26 * $script:scale
                        $faces = foreach ($part in @('its sign', 'Button', 10, 14, 38, 38), @('Do not disturb', 'Text', 40, 7, 150, 26), @('Waiting for Windows', 'Text', 40, 27, 150, 45)) {
                            [pscustomobject]@{ Name = $part[0]; Kind = $part[1]; Off = $false; Left = [int]($left + $part[2] * $script:scale); Top = [int]($top + $part[3] * $script:scale); Right = [int]($left + $part[4] * $script:scale); Bottom = [int]($top + $part[5] * $script:scale) }
                        }
                    }
                    Save-Picture $name
                    # The sign breathes, 1.6 s each way: the words may not.
                    Start-Sleep -Milliseconds 900
                    Save-Picture "$name-later"
                    Save-Without "$name-without" @($title)
                    Write-Mended $name $faces $number
                    Copy-Item (Join-Path $OutDir "$name-without.png") (Join-Path $OutDir "$name-later-without.png") -Force
                    Write-Mended "$name-later" @($faces | Where-Object Name -match 'its sign|Do not disturb|Waiting for Windows') $number
                    $judged.Add("$number $wall")
                } catch { Write-NotJudged "${name}: $_ ($number)" }
                Send-Escape
                Send-PointerAside
                Start-Sleep -Milliseconds 1200
            }
        } catch { Write-NotJudged "$script:state, the waiting tile: $_ (KD-485, KD-501)" }
        finally { Remove-Item Env:KALEO_CI_QUIET_STALL -ErrorAction SilentlyContinue; Reset-Dock; Remove-Item $stall -ErrorAction SilentlyContinue }
        # Next is taken by the player and nothing changes: the old song stands
        # there on its way out for four seconds.
        $due += 2
        try {
            Set-StartSettings 'auto'
            $dip = $WidgetDips['M']
            Edit-Settings {
                param($settings)
                $settings.dock.hide = 'never'
                $settings.widgets.items = @(
                    [pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'M'; x = 120; y = 440 }
                    [pscustomobject]@{ id = 2; kind = 'nowPlaying'; size = 'S'; x = 120 + $dip[0] + 16; y = 440 }
                )
                $settings.widgets.dock = @(1)
            }
            Start-LookDock
            Start-Sleep -Seconds 6
            $script:player.StandardInput.WriteLine('next never')
            $script:player.StandardInput.Flush()
            foreach ($kind in 'closed', 'hovered') {
                $name = "$script:state-next-$kind"
                try {
                    if ($kind -eq 'hovered') { Open-IslandHover } else { Send-PointerAside; Start-Sleep -Seconds 1 }
                    Save-Picture "$name-before"
                    $faces = @(Get-Faces $island) + @(Get-Faces 'Kaleo Dock widgets') | Where-Object Name -match '^Kaleo (song|artist) \d+$'
                    $dock = @(Get-DockLines | Where-Object Name -in 'song', 'artist')
                    if (@($faces).Count -lt 6 -or $dock.Count -ne 2) { throw "only $(@($faces).Count) of 6 texts of the song in the Island and the widgets, and $($dock.Count) of 2 in the dock" }
                    $button = [Windows.Automation.AutomationElement]::FromHandle([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')).FindFirst([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.AndCondition]::new(
                            [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, 'Next'),
                            [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
                    if (-not $button) { throw 'the widget has no Next button' }
                    $watch = [Diagnostics.Stopwatch]::StartNew()
                    $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
                    Start-Sleep -Milliseconds 700
                    Save-Picture $name
                    $took = $watch.ElapsedMilliseconds
                    Write-Host "  ${name}: its picture was done $took ms after Next, the player says: $((Read-FileFrom (Join-Path $desk 'player.txt') 0) -split "`n" | Where-Object { $_ -match 'pressed' } | Select-Object -Last 1)"
                    if ($took -gt 3600) { throw "its picture was done only $took ms after Next" }
                    Save-Without "$name-without" @($island, 'Kaleo Dock widgets', 'Kaleo Dock')
                    # On its way out the title is quieter than before: a
                    # picture that shows no difference has not caught it.
                    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
                    $before = Get-Whole "$name-before"
                    $now = Get-Whole $name
                    # By 12 of 255: the quieter ink is only a little off.
                    $other = @($faces | Where-Object Name -match 'song' | ForEach-Object { [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut $now $wide $_), (Get-Cut $before $wide $_), 12), 1) })
                    Write-Host "    of the titles' pixels unlike before Next: $($other -join ', ') % (the Island, then the widgets)"
                    # A widget over a bright spot has both its lines in the
                    # full ink all along; its cover tells it there.
                    if (-not $other.Count -or $other[0] -lt 3) { throw "the Island's title looks no other than before Next: $($other -join ', ') % of the titles' pixels" }
                    Write-Mended $name $faces 'KD-502'
                    Write-Reads "$name, the dock's tile" $dock $name "$name-without" 'KD-502' -Twice
                    $judged.Add("KD-502 $wall $kind")
                } catch { Write-NotJudged "${name}: $_ (KD-502)" }
                Send-PointerAside
                Start-Sleep -Seconds 5
            }
        } catch { Write-NotJudged "$script:state, after Next: $_ (KD-502)" }
        finally { $script:player.StandardInput.WriteLine('next 0'); $script:player.StandardInput.Flush(); Reset-Dock }
        # A dialog and a small window without a frame, full of words, in the
        # wallpaper's other tone, under the closed Island.
        $due += 2
        try {
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            Start-LookDock
            Start-Sleep -Seconds 6
            $colour, $ink = if ($wall -eq 'light') { '#1E1E1E', '#F0F0F0' } else { '#F6F6F6', '#1A1A1A' }
            foreach ($kind in 'dialog', 'floating') {
                $name = "$script:state-over-$kind"
                $wording = "Fieldnote, a $kind"
                $box = if ($kind -eq 'dialog') { '700,0,520,230' } else { '790,8,340,200' }
                try {
                    $before = Get-IslandSaid
                    Open-Words $colour $ink $wording @('-Kind', $kind, '-Box', $box)
                    [void][KaleoCi.Native]::ShowWindow([KaleoCi.Native]::FindWindowW([NullString]::Value, $wording), 5)
                    Send-PointerAside
                    Start-Sleep -Seconds 2
                    Save-Picture $name
                    Save-Without "$name-without" @($island)
                    Write-Host "    the Island's look before it: $before; over it: $(Get-IslandSaid)"
                    Write-Mended $name @(Get-Faces $island) 'KD-496' -Behind -Note
                    $judged.Add("KD-496 $wall $kind")
                } catch { Write-NotJudged "${name}: $_ (KD-496)" }
                Close-Words
                Start-Sleep -Seconds 2
                Save-Picture "$name-gone"
            }
        } catch { Write-NotJudged "$script:state, over a small window: $_ (KD-496)" }
        finally { Close-Words; Reset-Dock }
        # A widget whose name runs under the Island's lines.
        $due += 2
        foreach ($kind in 'stopwatch', 'focus') {
            $name = "$script:state-under-$kind"
            try {
                Set-StartSettings 'auto'
                Set-Widgets @([pscustomobject]@{ id = 1; kind = $kind; size = 'M'; x = 690; y = 24 })
                Start-LookDock
                Start-Sleep -Seconds 6
                Send-PointerAside
                Save-Picture $name
                Save-Without "$name-without" @($island)
                $faces = @(Get-Faces $island)
                $under = @(Get-Faces 'Kaleo Dock widgets' | Where-Object { $text = $_; @($faces | Where-Object { $_.Kind -eq 'Text' -and $_.Left -lt $text.Right -and $_.Right -gt $text.Left -and $_.Top -lt $text.Bottom -and $_.Bottom -gt $text.Top }).Count })
                if (-not $under.Count) { throw "none of the widget's texts lies behind the Island's: the widget is at $((Read-Settings).widgets.items | ConvertTo-Json -Compress)" }
                Write-Host "    behind its texts: $(($under | ForEach-Object Name) -join ', '); its look $(Get-IslandSaid)"
                Write-Mended $name $faces 'KD-497' -Behind
                $judged.Add("KD-497 $wall $kind")
            } catch { Write-NotJudged "${name}: $_ (KD-497)" }
            finally { Reset-Dock }
        }
        Write-Host '::endgroup::'
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    Write-Host "MENDED: $($judged.Count) of $due cases were judged: $($judged -join ', ')."
}
# KD-462: every widget in S, M and L over a desk full of icons, on Auto. Its
# texts read, a name behind one stands out at most 1.3 to 1, and what covers
# the icons lies at the texts alone, without a hard edge (as KD-570).
function Test-WidgetIcons([string]$Walls = 'light,dark', [string]$Sizes = 'three,S,M,L', [string]$Named = 'widget-icons') {
    $title = 'Kaleo Dock widgets'
    $judged = 0
    $of = 0
    $bad = [ordered]@{ edge = 0; covered = 0; behind = 0 }
    foreach ($wall in $Walls -split ',') {
        $script:state = "$Named-$wall"
        Write-Host "::group::$script:state"
        foreach ($page in @('three', 0, 3), @('S', 0, 32), @('M', 0, 16), @('M', 16, 16), @('L', 0, 8), @('L', 8, 8)) {
            $size, $from, $many = $page
            if ($size -notin ($Sizes -split ',')) { continue }
            $name = "$script:state-$size$(if ($size -in 'M', 'L') { "-$($from / $many + 1)" })"
            try {
                [KaleoCi.Walls]::Set($script:own.$wall, 4)
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Switch-DeskIcons $true
                Set-StartSettings 'auto'
                if ($size -eq 'three') {
                    # As the owner may have them: three, in the full desk.
                    $dip = $WidgetDips['M']
                    Set-Widgets @(
                        [pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'M'; x = 480; y = 180 }
                        [pscustomobject]@{ id = 2; kind = 'clock'; size = 'M'; x = 480; y = 180 + $dip[1] + 16 }
                        [pscustomobject]@{ id = 3; kind = 'memory'; size = 'M'; x = 480 + $dip[0] + 16; y = 180 }
                    )
                } else {
                    $dip = $WidgetDips[$size]
                    $across = if ($size -eq 'S') { 8 } else { 4 }
                    $kinds = $WidgetKinds[$from..($from + $many - 1)]
                    Set-Widgets (0..($kinds.Count - 1) | ForEach-Object {
                            [pscustomobject]@{ id = $_ + 1; kind = $kinds[$_]; size = $size; x = 24 + ($dip[0] + 16) * ($_ % $across); y = [int](24 + ($dip[1] + 16) * [Math]::Floor($_ / $across)) }
                        })
                }
                Start-LookDock
                try { Wait-Until -TimeoutMs 30000 -What "the widgets' window" -Condition { $its = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title); $its -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($its) } | Out-Null }
                catch {
                    # Twice in Dark S (runs 52159251606 and 52164669979): what
                    # Kaleo itself says of it.
                    Write-Host "  the widgets' window: $(if ([KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -eq [IntPtr]::Zero) { 'none' } else { 'there and hidden' }); Kaleo's log since this start:"
                    (Read-LogSince $script:startedAt) -split "`r?`n" | Where-Object { $_ -match 'widgets|surfaces: |glass|ERROR|WARN|stall|patch' } | Select-Object -First 90 | ForEach-Object { Write-Host "    $("$_".Trim())" }
                    throw
                }
                Start-Sleep -Seconds 6
                Send-PointerAside
                if ($size -eq 'three') { Start-Sleep -Seconds 2; Save-Picture $name; continue }
                $of += $kinds.Count
                # The Island lies over the widgets in the top row.
                [void][KaleoCi.Native]::ShowWindow((Get-Island), 0)
                $watch = [Diagnostics.Stopwatch]::StartNew()
                do { $faces = @(Get-Faces $title); $count = $faces.Count; Start-Sleep -Milliseconds 700 } while ($watch.Elapsed.TotalSeconds -lt 12 -or @(Get-Faces $title).Count -ne $count -and $watch.Elapsed.TotalSeconds -lt 25)
                # A chart, a clock or the song's place moves on: twice over the
                # icons, three times over the bare desk.
                Save-Picture $name
                Save-Without "$name-alone" @($title)
                Start-Sleep -Seconds 3
                Save-Picture "$name-b"
                Switch-DeskIcons $false
                Start-Sleep -Seconds 4
                Save-Picture "$name-bare"
                Start-Sleep -Milliseconds 1100
                Save-Picture "$name-bare-b"
                Start-Sleep -Seconds 3
                Save-Picture "$name-bare-c"
                Save-Without "$name-bare-alone" @($title)
                $wide = [KaleoCi.Native]::GetSystemMetrics(0)
                $there, $away, $later, $bare, $again, $last, $empty = foreach ($one in $name, "$name-alone", "$name-b", "$name-bare", "$name-bare-b", "$name-bare-c", "$name-bare-alone") { , (Get-Whole $one) }
                foreach ($item in (Read-Settings).widgets.items) {
                    $place = [Drawing.Rectangle]::new([int]($item.x * $script:scale), [int]($item.y * $script:scale), [int]($dip[0] * $script:scale), [int]($dip[1] * $script:scale))
                    $its = @($faces | Where-Object { $_.Left -ge $place.Left - 2 -and $_.Top -ge $place.Top - 2 -and $_.Right -le $place.Right + 2 -and $_.Bottom -le $place.Bottom + 2 })
                    try {
                        $is = Get-Shape (Get-Cut $there $wide $place) (Get-Cut $away $wide $place) ([byte[][]]@((Get-Cut $bare $wide $place), (Get-Cut $again $wide $place), (Get-Cut $last $wide $place))) (Get-Cut $empty $wide $place) $place ([int](28 * $script:scale)) (Get-Cut $later $wide $place)
                        $judged++
                        # A single figure or 'PM' fills its box, and leaves no
                        # ground in it to tell a name by.
                        $loud = @($its | Where-Object { $_.Kind -eq 'Text' -and $_.Right - $_.Left -ge 30 * $script:scale } | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Stands = Get-Named $there $away $bare $empty $wide $_ } } | Sort-Object Stands -Descending | Select-Object -First 1)
                        $faults = @()
                        if ($is.Edge -gt 12) { $faults += 'edge' }
                        if ($is.Covered -gt 5) { $faults += 'covered' }
                        if ($loud.Count -and $loud[0].Stands -gt 1.3) { $faults += 'behind' }
                        foreach ($one in $faults) { $bad[$one]++ }
                        $line = "WIDGET ICONS $name, $($item.kind): $($is.Edge) pixels on a hard edge$($is.At) (at most 12), $(if ($null -eq $is.Covered) { 'no ground' } else { "$($is.Covered) % of its ground" }) beside its texts covered (at most 5)$(if ($loud.Count) { ", what stands out most behind a text $($loud[0].Stands), at '$($loud[0].Name)' (at most 1.3)" }); at its clearest $($is.Clearest) % of an icon shows through (KD-462)"
                        if ($faults.Count) { Write-Wrong $line } else { Write-Host "  $line" }
                    } catch { Write-NotJudged "$name, $($item.kind): $_ (KD-462)" }
                    if ($its.Count) { Write-Faces "$name, $($item.kind)" $its $name "$name-alone" }
                    elseif ($item.kind -ne 'analogClock') { Write-NotJudged "$name, $($item.kind): it tells Windows of no text" }
                }
            } catch { Write-NotJudged "${name}: $_ (KD-462)" }
            finally { Reset-Dock }
        }
        Write-Host '::endgroup::'
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    Write-Host "WIDGET ICONS: $judged of $of widgets were judged; with a hard edge $($bad.edge), covered beside their texts $($bad.covered), an icon's name standing out behind a text $($bad.behind)."
}
# KD-599: 'Temp' in the converter in M over a document, Dark: 4.0 twice. The
# word at four places a quarter of a pixel apart, each over the same part of a
# document; the middle of the four counts, as for KD-582's words.
function Test-TempPlaces {
    $title = 'Kaleo Dock widgets'
    $name = 'widget-icons-temp'
    Write-Host "::group::$name"
    try {
        Set-StartSettings 'auto'
        [KaleoCi.Walls]::Set($script:own.dark, 4)
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Switch-DeskIcons $true
        Set-Widgets (0..3 | ForEach-Object { [pscustomobject]@{ id = $_ + 1; kind = 'unitConverter'; size = 'M'; x = 24 + 361 * $_; y = 300 } })
        Start-LookDock
        Send-PointerAside
        Start-Sleep -Seconds 8
        $words = @(Get-Faces $title | Where-Object Name -eq 'Temp' | Sort-Object Left)
        if ($words.Count -ne 4) { throw "Windows is told of $($words.Count) of the 4 words" }
        $icons = Get-Icons
        $count = [KaleoCi.LookDesk]::SetOut($icons, 0, 0, 0, 19)
        for ($n = 0; $n -lt $count; $n++) { [KaleoCi.LookDesk]::SetOne($icons, $n, [int](1445 * $script:scale), [int](600 * $script:scale)) }
        # The list's later ones are documents, not folders.
        foreach ($k in 0..3) { [KaleoCi.LookDesk]::SetOne($icons, 60 + $k, [int]($words[$k].Left - 4 * $script:scale), [int]($words[$k].Top - 11 * $script:scale)) }
        Start-Sleep -Seconds 1
        Send-IconsMoved
        Start-Sleep -Seconds 2
        Save-Picture $name
        Save-Without "$name-alone" @($title)
        $script:collect = [Collections.Generic.List[object]]::new()
        Write-Faces $name $words $name "$name-alone" -NoVerdict -EveryOne
        $its = @($script:collect | ForEach-Object { $_.Read.Contrast } | Sort-Object)
        if ($its.Count -ne 4) { throw "$($its.Count) of the 4 words were found in the picture" }
        $middle = [Math]::Round(($its[1] + $its[2]) / 2, 2)
        $line = "TEMP: $($its -join ', ') to 1 over a document at four places, the middle $middle (limit 4.5; 4.3 and 4.4 a named one, KD-599)"
        if ($middle -lt 4.3) { Write-Wrong $line } else { Write-Host "  $line" }
    } catch { Write-NotJudged "TEMP: $_ (KD-599)" }
    finally { $script:collect = $null; Reset-Dock; [void](Set-IconsOut); Write-Host '::endgroup::' }
}
# Whether Kaleo still runs, said before the round asks it to quit.
function Write-StillRuns {
    if (-not $script:run) { Write-Host '    kaleo-dock.exe: not started'; return }
    $its = $script:run.Process
    Write-Host "    kaleo-dock.exe $($its.Id): $(if ($its.HasExited) { "ENDED by itself at $($its.ExitTime.ToString('HH:mm:ss')), code $($its.ExitCode)" } else { 'still runs' })"
}
# What Kaleo's log says of a page or a process that went.
function Write-Ends([string]$Log) {
    $its = @($Log -split "`r?`n" | Where-Object { $_ -match "keeps ending|browser process ended|helper process ended|page process ended|not answering|widgets: (window made|shown)" })
    Write-Host "    of pages and processes: $(if ($its.Count) { "$($its.Count) lines" } else { 'nothing' })"
    foreach ($one in $its) { Write-Host "      $("$one".Trim())" }
}
# KD-608: in Dark the widgets' page stopped drawing after the words were typed
# (runs 52160330986 and 52166707448): what was typed next never came, and no
# patch. The same steps with the round's own hiding of the window and without,
# with icons and without; what the field holds, and whether the page comes back.
function Test-PageDraws {
    $title = 'Kaleo Dock widgets'
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $edit = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Edit)
    $field = {
        param([string]$Named)
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
        foreach ($one in [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $edit)) {
            if ($one.Current.Name -ne $Named) { continue }
            $r = $one.Current.BoundingRectangle
            $holds = try { $one.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value } catch { "not told: $_" }
            return [pscustomobject]@{ Name = $Named; Holds = $holds; Left = [int]$r.Left; Top = [int]$r.Top; Right = [int]$r.Right; Bottom = [int]$r.Bottom }
        }
        throw "Windows is told of no field '$Named'"
    }
    $type = {
        param([string]$Words)
        foreach ($ch in $Words.ToUpperInvariant().ToCharArray()) { [KaleoCi.LookDesk]::Key([byte][char]$ch, $false); [KaleoCi.LookDesk]::Key([byte][char]$ch, $true); Start-Sleep -Milliseconds 40 }
    }
    $press = { param($Face) Send-Click ([int](($Face.Left + $Face.Right) / 2)) ([int](($Face.Top + $Face.Bottom) / 2)); Start-Sleep -Milliseconds 900 }
    # How much of a field differs between two pictures.
    $moved = { param($Face, [string]$One, [string]$Other) [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut (Get-Whole $One) $wide $Face), (Get-Cut (Get-Whole $Other) $wide $Face), 25), 2) }
    $stopped = 0
    $of = 0
    # Wall, whether the round hides the window, whether icons come.
    foreach ($case in @('dark', $true, $true), @('dark', $false, $true), @('dark', $true, $false), @('dark', $false, $false), @('light', $true, $true), @('dark', $true, $true)) {
        $wall, $hides, $icons = $case
        $of++
        $name = "page-draws-$of-$wall-$(if ($hides) { 'hidden-once' } else { 'never-hidden' })-$(if ($icons) { 'icons' } else { 'no-icons' })"
        $script:state = $name
        Write-Host "::group::$name"
        try {
            [KaleoCi.Walls]::Set($script:own.$wall, 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $false
            Set-StartSettings 'auto'
            Set-Widgets @(
                [pscustomobject]@{ id = 1; kind = 'quickNote'; size = 'M'; x = 150; y = 200 }
                [pscustomobject]@{ id = 2; kind = 'todos'; size = 'M'; x = 590; y = 200 }
            )
            Start-LookDock
            Start-Sleep -Seconds 6
            & $press (& $field 'Write a note')
            [KaleoCi.LookDesk]::Key(0x11, $false); [KaleoCi.LookDesk]::Key(0x41, $false); [KaleoCi.LookDesk]::Key(0x41, $true); [KaleoCi.LookDesk]::Key(0x11, $true)
            Start-Sleep -Milliseconds 200
            & $type 'call the printer'
            $add = Get-Faces $title | Where-Object { $_.Name -match 'Add a to-do|Add to-do|New to-do' } | Select-Object -First 1
            if (-not $add) { throw 'the to-dos have no button to add one' }
            & $press $add
            & $press (& $field 'To do')
            & $type 'buy a new lamp'
            Send-PointerAside
            Start-Sleep -Seconds 1
            $note = & $field 'Write a note'; $todo = & $field 'To do'
            Save-Picture "$name-first"
            if ($hides) { Save-Without "$name-alone" @($title) }
            if ($icons) {
                Switch-DeskIcons $true
                $list = Get-Icons
                $count = [KaleoCi.LookDesk]::SetOut($list, [int](60 * $script:scale), 0, 0, 19)
                for ($n = 0; $n -lt $count; $n++) { [KaleoCi.LookDesk]::SetOne($list, $n, [int](1445 * $script:scale), [int](600 * $script:scale)) }
                [KaleoCi.LookDesk]::SetOne($list, 6, [int]($todo.Left + 14 * $script:scale), [int](($todo.Top + $todo.Bottom) / 2 - 61 * $script:scale))
                Start-Sleep -Seconds 1
                Send-IconsMoved
                Start-Sleep -Seconds 2
            }
            foreach ($one in 'Write a note', 'To do') {
                & $press (& $field $one)
                [KaleoCi.LookDesk]::Key(0x23, $false); [KaleoCi.LookDesk]::Key(0x23, $true)
                & $type ' today'
            }
            Send-PointerAside
            Start-Sleep -Milliseconds 1500
            $holds = @((& $field 'Write a note').Holds, (& $field 'To do').Holds)
            Save-Picture "$name-more"
            # Only what is right of the first words: no icon lies there.
            $right = @($note, $todo | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Left = [int]($_.Left + $(if ($_.Name -eq 'To do') { 112 } else { 150 }) * $script:scale); Top = $_.Top; Right = [int]($_.Left + 230 * $script:scale); Bottom = [int][Math]::Min($_.Bottom, $_.Top + 40 * $script:scale) } })
            $drawn = @($right | ForEach-Object { & $moved $_ "$name-first" "$name-more" })
            $heard = @($holds | Where-Object { $_ -match 'today' }).Count
            $line = "PAGE DRAWS ${name}: the fields hold '$($holds -join "' and '")'; the new word changed $($drawn -join ' and ') % of its place (KD-608)"
            # Letters that reach neither the field nor the picture are the standstill too.
            if ($heard -lt 2 -and -not @($drawn | Where-Object { $_ -lt 1 }).Count) { Write-NotJudged "$line, the letters did not come" }
            elseif (@($drawn | Where-Object { $_ -lt 1 }).Count) {
                $stopped++
                Write-Wrong $line
                $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
                Write-Host "    its window $hwnd, visible $([KaleoCi.Native]::IsWindowVisible($hwnd)); web view processes $(@(Get-Process msedgewebview2 -ErrorAction SilentlyContinue | ForEach-Object Id) -join ' ')"
                Start-Sleep -Seconds 30
                Save-Picture "$name-after-30-s"
                Send-PointerTo ([int](($note.Left + $note.Right) / 2)) ([int]($note.Bottom - 6))
                Start-Sleep -Seconds 2
                Save-Picture "$name-after-a-hover"
                foreach ($then in 'after-30-s', 'after-a-hover') { Write-Host "    ${then}: the new word changed $(@($right | ForEach-Object { & $moved $_ "$name-first" "$name-$then" }) -join ' and ') % of its place" }
            } else { Write-Host "  $line" }
        } catch { Write-NotJudged "PAGE DRAWS ${name}: $_ (KD-608)" }
        finally {
            Write-StillRuns
            $log = [string](Read-LogSince $script:startedAt)
            Write-Ends $log
            Write-Host "  Kaleo's whole log of this start:"
            $log -split "`r?`n" | Where-Object { $_ } | ForEach-Object { Write-Host "    $_" }
            Reset-Dock; [void](Set-IconsOut); Write-Host '::endgroup::'
        }
    }
    Write-Host "PAGE DRAWS: stopped in $stopped of $of."
}
# KD-608 as a person meets it: a window at full size over the widgets for five
# seconds and away again, then typed on; the fields of small widgets over
# icons; and the date field's own calendar in Dark (KD-609). The round hides
# Kaleo's window only for that last one's sign.
function Test-PageFields([string[]]$Cases = @('window-dark', 'window-light', 'small-dark', 'small-light', 'calendar-dark')) {
    $title = 'Kaleo Dock widgets'
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $edit = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Edit)
    $fields = {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
        foreach ($one in [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $edit)) {
            $r = $one.Current.BoundingRectangle
            if ($r.Width -lt 4 -or $r.Height -lt 4) { continue }
            $holds = try { $one.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value } catch { 'not told' }
            [pscustomobject]@{ Name = $one.Current.Name; Holds = $holds; Left = [int]$r.Left; Top = [int]$r.Top; Right = [int]$r.Right; Bottom = [int]$r.Bottom }
        }
    }
    $type = {
        param([string]$Words)
        foreach ($ch in $Words.ToUpperInvariant().ToCharArray()) { [KaleoCi.LookDesk]::Key([byte][char]$ch, $false); [KaleoCi.LookDesk]::Key([byte][char]$ch, $true); Start-Sleep -Milliseconds 40 }
    }
    $all = { [KaleoCi.LookDesk]::Key(0x11, $false); [KaleoCi.LookDesk]::Key(0x41, $false); [KaleoCi.LookDesk]::Key(0x41, $true); [KaleoCi.LookDesk]::Key(0x11, $true); Start-Sleep -Milliseconds 200 }
    $press = { param($Face) Send-Click ([int](($Face.Left + $Face.Right) / 2)) ([int](($Face.Top + $Face.Bottom) / 2)); Start-Sleep -Milliseconds 900 }
    $moved = { param($Face, [string]$One, [string]$Other) [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut (Get-Whole $One) $wide $Face), (Get-Cut (Get-Whole $Other) $wide $Face), 25), 2) }
    # Every icon in rows from the top, so that a name or a picture lies behind each widget.
    $lay = {
        Switch-DeskIcons $true
        [void][KaleoCi.LookDesk]::SetOut((Get-Icons), [int](20 * $script:scale), [int](76 * $script:scale), [int](100 * $script:scale), 19)
        Start-Sleep -Seconds 1
    }
    foreach ($case in $Cases) {
        $what, $wall = $case -split '-'
        $name = "page-fields-$case"
        $script:state = $name
        $page = $null
        Write-Host "::group::$name"
        try {
            # The sign was black where Windows is dark too, and right on a dark
            # wallpaper with Windows in light (KD-609).
            if ($what -eq 'calendar') { Set-Mode 'dark' }
            [KaleoCi.Walls]::Set($script:own.$wall, 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            & $lay
            Set-StartSettings 'auto'
            if ($what -eq 'small') {
                # The calculator has keys and no field.
                $kinds = 'unitConverter', 'calculator', 'quickNote', 'todos', 'unitConverter', 'calculator', 'quickNote', 'unitConverter'
                Set-Widgets (0..7 | ForEach-Object { [pscustomobject]@{ id = $_ + 1; kind = $kinds[$_]; size = 'S'; x = 24 + 180 * $_; y = 180 } })
            } else {
                Set-Widgets @(
                    [pscustomobject]@{ id = 1; kind = 'quickNote'; size = 'M'; x = 150; y = 200 }
                    [pscustomobject]@{ id = 2; kind = 'todos'; size = 'M'; x = 590; y = 200 }
                )
            }
            Start-LookDock
            Start-Sleep -Seconds 6
            Send-IconsMoved
            Start-Sleep -Seconds 2
            $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
            if ($hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)) { Write-Wrong "PAGE FIELDS ${name}: 8 s after the start the widgets are not there (KD-600)"; continue }
            if ($what -eq 'window') {
                $note = & $fields | Where-Object Name -eq 'Write a note' | Select-Object -First 1
                & $press $note
                & $all
                & $type 'call the printer'
                Save-Picture "$name-first"
                Open-Plain $(if ($wall -eq 'dark') { '#1E1E1E' } else { '#F3F3F3' })
                $page = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Fieldnote, a plain page')
                [void][KaleoCi.Native]::ShowWindow($page, 3)
                Start-Sleep -Seconds 5
                Save-Picture "$name-under-a-window"
                [void][KaleoCi.Native]::ShowWindow($page, 6)
                Start-Sleep -Seconds 1
                Save-Picture "$name-back"
                & $press $note
                [KaleoCi.LookDesk]::Key(0x23, $false); [KaleoCi.LookDesk]::Key(0x23, $true)
                & $type ' today'
                Send-PointerAside
                Start-Sleep -Milliseconds 1500
                Save-Picture "$name-more"
                $holds = (& $fields | Where-Object Name -eq 'Write a note' | Select-Object -First 1).Holds
                $right = [pscustomobject]@{ Name = 'note'; Left = [int]($note.Left + 150 * $script:scale); Top = $note.Top; Right = [int]($note.Left + 230 * $script:scale); Bottom = [int]($note.Top + 40 * $script:scale) }
                $new = & $moved $right "$name-back" "$name-more"
                $line = "PAGE FIELDS ${name}: after a full window for five seconds the note holds '$holds', the new word changed $new % of its place (KD-608)"
                if ($holds -notmatch 'today' -or $new -lt 1) { Write-Wrong $line } else { Write-Host "  $line" }
            } elseif ($what -eq 'small') {
                Save-Picture "$name-first"
                # Right after another case's page Windows can be slow to tell of the new one's.
                $told = [Diagnostics.Stopwatch]::StartNew()
                $its = @(& $fields)
                while (-not $its.Count -and $told.Elapsed.TotalSeconds -lt 15) { Start-Sleep -Seconds 1; $its = @(& $fields) }
                Write-Host "  its fields: $(($its | ForEach-Object { "'$($_.Name)' holds '$($_.Holds)'" }) -join ', ')"
                if (-not $its.Count) { throw 'Windows is told of no field' }
                # Another number in each tone: Kaleo keeps what the case before typed.
                $number = if ($wall -eq 'dark') { '42' } else { '57' }
                foreach ($one in $its) { & $press $one; & $all; & $type $number }
                Send-PointerAside
                Start-Sleep -Milliseconds 1500
                Save-Picture "$name-more"
                $now = @(& $fields)
                foreach ($n in 0..($its.Count - 1)) {
                    $holds = if ($n -lt $now.Count) { $now[$n].Holds } else { 'gone' }
                    $new = & $moved $its[$n] "$name-first" "$name-more"
                    $line = "PAGE FIELDS ${name}: '$($its[$n].Name)' holds '$holds' after $number was typed, $new % of its place changed (KD-608)"
                    if ($holds -match $number -and $new -ge 1) { Write-Host "  $line" } else { Write-Wrong $line }
                }
            } else {
                $add = Get-Faces $title | Where-Object { $_.Name -match 'Add a to-do|Add to-do|New to-do' } | Select-Object -First 1
                if (-not $add) { throw 'the to-dos have no button to add one' }
                & $press $add
                $sign = Get-AllFaces $title | Where-Object Name -match 'date picker' | Select-Object -First 1
                if (-not $sign) { throw 'Windows is told of no sign for the calendar' }
                Save-Picture "$name-closed"
                Save-Without "$name-closed-alone" @($title)
                Write-Faces "$name, the sign" @($sign) "$name-closed" "$name-closed-alone" -EveryOne
                # The sign itself, at the right end of what Windows is told.
                Send-Click ([int]($sign.Right - 12 * $script:scale)) ([int](($sign.Top + $sign.Bottom) / 2))
                Start-Sleep -Seconds 2
                Save-Picture "$name-open"
                Send-Escape
                Write-Host "  PAGE FIELDS ${name}: the calendar is to be looked at in the picture (KD-609)"
            }
        } catch { Write-NotJudged "PAGE FIELDS ${name}: $_ (KD-608)" }
        finally {
            Write-StillRuns
            Write-Ends ([string](Read-LogSince $script:startedAt))
            if ($page) { Close-Words }
            if ($what -eq 'calendar') { Set-Mode 'light' }
            Reset-Dock; [void](Set-IconsOut); Write-Host '::endgroup::'
        }
    }
}
# KD-600: all 32 small widgets over the dark wallpaper, and twice their window
# was not there (runs 52159251606 and 52164669979). Three starts in a row, each
# watched for 40 s; where one is red, half of the widgets, until the one is
# left that does it.
function Test-DarkSmall {
    $title = 'Kaleo Dock widgets'
    $dip = $WidgetDips['S']
    $watch = {
        param([string]$Name, $Kinds, [int]$Seconds)
        $script:state = $Name
        Write-Host "::group::$Name"
        try {
            $begun = Get-Date
            [KaleoCi.Walls]::Set($script:own.dark, 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $true
            Set-StartSettings 'auto'
            Set-Widgets (0..($Kinds.Count - 1) | ForEach-Object { [pscustomobject]@{ id = $_ + 1; kind = $Kinds[$_]; size = 'S'; x = 24 + ($dip[0] + 16) * ($_ % 8); y = [int](24 + ($dip[1] + 16) * [Math]::Floor($_ / 8)) } })
            Start-LookDock
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $was = ''; $first = -1; $gone = 0; $handles = @{}
            for ($at = 0; $at -lt $Seconds; $at++) {
                while ($clock.Elapsed.TotalSeconds -lt $at) { Start-Sleep -Milliseconds 50 }
                $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
                $shown = $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
                if ($hwnd -ne [IntPtr]::Zero) { $handles["$hwnd"] = $true }
                if ($shown -and $first -lt 0) { $first = $at }
                if (-not $shown -and $first -ge 0) { $gone++ }
                $views = @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Sort-Object Id | ForEach-Object Id) -join ' '
                $says = "$(if ($hwnd -eq [IntPtr]::Zero) { 'no window' } elseif ($shown) { "shown, $hwnd" } else { "there and hidden, $hwnd" }); web view processes $views"
                if ($says -ne $was) { Write-Host "    second ${at}: $says"; $was = $says }
            }
            Save-Picture $Name
            # KD-538: whether Windows' label of Start goes with a hand's next move.
            $glass = Get-DockGlassRect
            $label = { @([KaleoCi.LookDesk]::Labels($glass.Left, $glass.Top, $glass.Right, $glass.Bottom)) -join '; ' }
            if ($glass -and ($is = & $label)) {
                $x = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 2); $y = [int]([KaleoCi.Native]::GetSystemMetrics(1) * 0.75)
                foreach ($n in 0..20) { Send-PointerTo ($x + 10 * $n) $y; Start-Sleep -Milliseconds 15 }
                Start-Sleep -Seconds 1
                $then = & $label
                Send-Click $x $y
                Start-Sleep -Seconds 1
                Write-Host "  START LABEL ${Name}: $is after $Seconds s without a move; after 200 pixels in the middle of the desk: $(if ($then) { 'still there' } else { 'gone' }); after a click there: $(if (& $label) { 'still there' } else { 'gone' }) (KD-538)"
                Send-PointerAside
            }
            $log = [string](Read-LogSince $script:startedAt)
            $right = $first -ge 0 -and $first -le 10 -and -not $gone -and $handles.Count -eq 1
            $said = "DARK SMALL ${Name}: $($Kinds.Count) small widgets, their window first shown at second $first, gone again for $gone s, $($handles.Count) handle(s) (KD-600)"
            if ($right) { Write-Host "  $said" } else { Write-Wrong $said }
            foreach ($one in Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Level = 1, 2, 3; StartTime = $begun } -ErrorAction SilentlyContinue) { Write-Host "    Windows, $($one.TimeCreated.ToString('HH:mm:ss')) $($one.ProviderName) $($one.Id): $(("$($one.Message)" -replace '\s+', ' ').Substring(0, [Math]::Min(300, ("$($one.Message)" -replace '\s+', ' ').Length)))" }
            Write-Host "  Kaleo's whole log of this start:"
            $log -split "`r?`n" | Where-Object { $_ } | ForEach-Object { Write-Host "    $_" }
            return $right
        } catch {
            Write-NotJudged "DARK SMALL ${Name}: $_ (KD-600)"
            (Read-LogSince $script:startedAt) -split "`r?`n" | Where-Object { $_ } | ForEach-Object { Write-Host "    $_" }
            return $false
        } finally {
            Write-StillRuns
            Write-Ends ([string](Read-LogSince $script:startedAt))
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
    $all = @($WidgetKinds)
    $red = 0
    foreach ($n in 1..3) { if (-not @(& $watch "dark-small-$n" $all 40)[-1]) { $red++ } }
    Write-Host "DARK SMALL: $red of 3 starts with all $($all.Count) red."
    if (-not $red) { return }
    # Red now and then: a half counts as clean after as many starts as it took.
    $tries = if ($red -eq 3) { 1 } else { 3 }
    while ($all.Count -gt 1) {
        $half = [int][Math]::Ceiling($all.Count / 2)
        $found = $null
        foreach ($part in @(, $all[0..($half - 1)]) + @(, $all[$half..($all.Count - 1)])) {
            foreach ($n in 1..$tries) { if (-not @(& $watch "dark-small-of-$($part.Count)-$($part[0])-$n" $part 20)[-1]) { $found = $part; break } }
            if ($found) { break }
        }
        if (-not $found) { Write-Host "DARK SMALL: $($all.Count) together are red, neither half alone: $($all -join ', ')"; return }
        $all = @($found)
    }
    Write-Host "DARK SMALL: the one that does it: $($all[0])"
}
# KD-462, #548: what the round over icons leaves out. The words typed into a
# note and a to-do over an icon's name have to read (the core chat,
# 2026-12-27); a song that plays over documents for ten seconds; a widget
# dropped on icons, by picture (KD-583); and a tone picked by hand.
function Test-WidgetCases([switch]$WordsOnly) {
    $title = 'Kaleo Dock widgets'
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $judged = 0
    $of = 0
    $field = {
        param([string]$Named)
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
        $edit = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Edit)
        foreach ($one in [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $edit)) {
            if ($one.Current.Name -ne $Named) { continue }
            $r = $one.Current.BoundingRectangle
            return [pscustomobject]@{ Name = "typed in '$Named'"; Kind = 'Text'; Left = [int]$r.Left; Top = [int]$r.Top; Right = [int]$r.Right; Bottom = [int]$r.Bottom }
        }
        throw "Windows is told of no field '$Named'"
    }
    $type = {
        param([string]$Words)
        foreach ($ch in $Words.ToUpperInvariant().ToCharArray()) { [KaleoCi.LookDesk]::Key([byte][char]$ch, $false); [KaleoCi.LookDesk]::Key([byte][char]$ch, $true); Start-Sleep -Milliseconds 40 }
    }
    # What an earlier start left in the note goes with the first letter.
    $clear = { [KaleoCi.LookDesk]::Key(0x11, $false); [KaleoCi.LookDesk]::Key(0x41, $false); [KaleoCi.LookDesk]::Key(0x41, $true); [KaleoCi.LookDesk]::Key(0x11, $true); Start-Sleep -Milliseconds 200 }
    # Only the line typed into: the field is wider and higher than its words.
    $typed = {
        param($Field, [bool]$First)
        $mid = if ($First) { $Field.Top + 13 * $script:scale } else { ($Field.Top + $Field.Bottom) / 2 }
        [pscustomobject]@{ Name = $Field.Name; Kind = 'Text'; Left = $Field.Left; Top = [int]($mid - 12 * $script:scale); Right = [int]($Field.Left + 110 * $script:scale); Bottom = [int]($mid + 12 * $script:scale) }
    }
    $press = { param($Face) Send-Click ([int](($Face.Left + $Face.Right) / 2)) ([int](($Face.Top + $Face.Bottom) / 2)); Start-Sleep -Milliseconds 900 }
    $behind = { param($Face, [string]$With, [string]$Bare) Get-Named (Get-Whole $With) (Get-Whole "$With-alone") (Get-Whole $Bare) (Get-Whole "$Bare-alone") $wide $Face }
    # Alone, Dark comes first: red there in runs 52160330986 and 52166707448,
    # after Light, so it is the tone or the turn.
    foreach ($wall in $(if ($WordsOnly) { 'dark', 'light' } else { 'light', 'dark' })) {
        $name = "widget-cases-$wall-typed"
        Write-Host "::group::$name"
        $of += 4
        try {
            [KaleoCi.Walls]::Set($script:own.$wall, 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $false
            Set-StartSettings 'auto'
            Set-Widgets @(
                [pscustomobject]@{ id = 1; kind = 'quickNote'; size = 'M'; x = 150; y = 200 }
                [pscustomobject]@{ id = 2; kind = 'todos'; size = 'M'; x = 590; y = 200 }
            )
            Start-LookDock
            Start-Sleep -Seconds 6
            & $press (& $field 'Write a note')
            & $clear
            & $type 'call the printer'
            $add = Get-Faces $title | Where-Object { $_.Name -match 'Add a to-do|Add to-do|New to-do' } | Select-Object -First 1
            if (-not $add) { throw 'the to-dos have no button to add one' }
            & $press $add
            & $press (& $field 'To do')
            & $type 'buy a new lamp'
            Send-PointerAside
            Start-Sleep -Seconds 1
            $fields = @((& $typed (& $field 'Write a note') $true), (& $typed (& $field 'To do') $false))
            Save-Picture "$name-bare"
            Save-Without "$name-bare-alone" @($title)
            Switch-DeskIcons $true
            $icons = Get-Icons
            $count = [KaleoCi.LookDesk]::SetOut($icons, [int](60 * $script:scale), 0, 0, 19)
            for ($n = 0; $n -lt $count; $n++) { [KaleoCi.LookDesk]::SetOne($icons, $n, [int](1445 * $script:scale), [int](600 * $script:scale)) }
            $line = @($fields | ForEach-Object { [int](($_.Top + $_.Bottom) / 2 - 9 * $script:scale) })
            foreach ($k in 0, 1) { [KaleoCi.LookDesk]::SetOne($icons, 5 + $k, [int]($fields[$k].Left + 14 * $script:scale), [int]($line[$k] - 52 * $script:scale)) }
            Start-Sleep -Seconds 1
            Send-IconsMoved
            Start-Sleep -Seconds 2
            Confirm-Icons $script:startedAt
            if ($WordsOnly) {
                Write-Host "  Kaleo's log since this start:"
                (Read-LogSince $script:startedAt) -split "`r?`n" | Where-Object { $_ -match 'desktop icons|widgets: |glass: ' } | Select-Object -Last 45 | ForEach-Object { Write-Host "    $("$_".Trim())" }
            }
            foreach ($step in 'there', 'typed-on') {
                if ($step -eq 'typed-on') {
                    # More words, while the name lies there.
                    & $press (& $field 'Write a note')
                    [KaleoCi.LookDesk]::Key(0x23, $false); [KaleoCi.LookDesk]::Key(0x23, $true)
                    & $type ' today'
                    & $press (& $field 'To do')
                    [KaleoCi.LookDesk]::Key(0x23, $false); [KaleoCi.LookDesk]::Key(0x23, $true)
                    & $type ' today'
                    Send-PointerAside
                    Start-Sleep -Milliseconds 1500
                }
                Save-Picture "$name-$step"
                Save-Without "$name-$step-alone" @($title)
                foreach ($one in $fields) {
                    $lies = [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut (Get-Whole "$name-$step-alone") $wide $one), (Get-Cut (Get-Whole "$name-bare-alone") $wide $one), 20), 1)
                    if ($lies -lt 2) { Write-NotJudged "$name-$step, $($one.Name): no icon's name lies behind it ($lies % of its place)"; continue }
                    $stands = & $behind $one "$name-$step" "$name-bare"
                    $said = "TYPED $name-$step, $($one.Name): what lies behind stands out by $stands (at most 1.3, KD-462), it fills $lies % of the line's place"
                    if ($stands -gt 1.3) { Write-Wrong $said } else { Write-Host "  $said" }
                    $judged++
                }
                Write-Faces "$name-$step, its fields" $fields "$name-$step" "$name-$step-alone" -EveryOne
                Write-Faces "$name-$step, all" @(Get-Faces $title) "$name-$step" "$name-$step-alone"
            }
        } catch { Write-NotJudged "${name}: $_ (KD-462)" }
        finally { Reset-Dock; [void](Set-IconsOut); Write-Host '::endgroup::' }
        if ($WordsOnly) { continue }

        # Right click, Sort by, Name, as a person does it, with the Island and
        # two widgets over icons: 3 s later both have to be as a fresh start
        # draws them over the same desk.
        $name = "widget-cases-$wall-sorted"
        Write-Host "::group::$name"
        $of++
        try {
            Switch-DeskIcons $true
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.island = 'always' }
            Set-Widgets @([pscustomobject]@{ id = 1; kind = 'date'; size = 'M'; x = 480; y = 180 }, [pscustomobject]@{ id = 2; kind = 'todos'; size = 'M'; x = 480; y = 360 })
            $icons = Get-Icons
            # Row by row, and Windows sorts them column by column.
            Write-Host "  $([KaleoCi.LookDesk]::SetOut($icons, 0, [int](76 * $script:scale), [int](100 * $script:scale), 19)) icons in rows"
            Start-LookDock
            Start-Sleep -Seconds 7
            Send-PointerAside
            Save-Picture "$name-before"
            Save-Without "$name-before-alone" @($title, 'Kaleo Dock Island')
            $since = Get-LogLength
            Send-Click ([KaleoCi.Native]::GetSystemMetrics(0) - 6) ([int](560 * $script:scale)) $true
            foreach ($row in 'Sort by', 'Name') {
                $found = $null
                $watch = [Diagnostics.Stopwatch]::StartNew()
                while (-not $found -and $watch.Elapsed.TotalSeconds -lt 10) {
                    Start-Sleep -Milliseconds 500
                    $is = [Windows.Automation.AndCondition]::new(
                        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::MenuItem),
                        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $row))
                    foreach ($top in [Windows.Automation.AutomationElement]::RootElement.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition)) {
                        if ($top.Current.ClassName -notmatch 'Popup|#32768|Xaml|Progman|WorkerW') { continue }
                        $found = $top.FindFirst([Windows.Automation.TreeScope]::Descendants, $is)
                        if ($found) { break }
                    }
                }
                if (-not $found) { Save-Picture "$name-menu"; Send-Escape; Send-Escape; throw "the desktop's menu has no '$row'" }
                $box = $found.Current.BoundingRectangle
                Send-Click ([int]($box.Left + $box.Width / 2)) ([int]($box.Top + $box.Height / 2))
            }
            Send-PointerAside
            Start-Sleep -Seconds 3
            $faces = @(Get-Faces $title) + @(Get-Faces 'Kaleo Dock Island' | Where-Object Kind -eq 'Text')
            if ($faces.Count -lt 4) { throw "Windows is told of only $($faces.Count) texts" }
            Save-Picture "$name-after"
            Save-Without "$name-after-alone" @($title, 'Kaleo Dock Island')
            $asks = @([regex]::Matches((Read-LogSince $since), 'desktop icons: (asked where they are|where they were)')).Count
            Reset-Dock
            Start-LookDock
            Start-Sleep -Seconds 7
            Send-PointerAside
            Save-Picture "$name-fresh"
            Save-Without "$name-fresh-alone" @($title, 'Kaleo Dock Island')
            $here = @{ Left = 0; Right = $wide; Top = 0; Bottom = [int](520 * $script:scale) }
            $moved = [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut (Get-Whole "$name-before-alone") $wide $here), (Get-Cut (Get-Whole "$name-after-alone") $wide $here), 20), 1)
            if ($moved -lt 2) { throw "sorting them moved nothing, $moved % of the desk changed" }
            $still = [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut (Get-Whole "$name-fresh-alone") $wide $here), (Get-Cut (Get-Whole "$name-after-alone") $wide $here), 20), 1)
            if ($still -gt 0.5) { throw "the icons are elsewhere after the start, $still % of the desk" }
            $other = @($faces | ForEach-Object {
                    $box = @{ Left = [int]$_.Left - 6; Right = [int]$_.Right + 6; Top = [int]$_.Top - 6; Bottom = [int]$_.Bottom + 6 }
                    [pscustomobject]@{ Name = $_.Name; Off = [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut (Get-Whole "$name-after") $wide $box), (Get-Cut (Get-Whole "$name-fresh") $wide $box), 20), 1) }
                } | Sort-Object Off -Descending)
            $line = "SORTED ${name}: $moved % of the desk changed, Kaleo asked $asks times; 3 s later against a fresh start $(($other | Select-Object -First 4 | ForEach-Object { "'$($_.Name)' $($_.Off) %" }) -join ', ') of the place round it is different (at most 3, KD-576)"
            if ($other[0].Off -gt 3) { Write-Wrong $line } else { Write-Host "  $line" }
            $judged++
        } catch { Write-NotJudged "${name}: $_ (KD-576)" }
        finally { Reset-Dock; [void](Set-IconsOut); Write-Host '::endgroup::' }

        # One icon with its name behind a widget's first line, taken away with
        # the mouse and put back, as a person does it: the patch goes with it.
        $name = "widget-cases-$wall-by-hand"
        Write-Host "::group::$name"
        $of += 3
        try {
            Switch-DeskIcons $false
            Set-StartSettings 'auto'
            Set-Widgets @([pscustomobject]@{ id = 1; kind = 'memory'; size = 'M'; x = 480; y = 200 })
            Start-LookDock
            Start-Sleep -Seconds 7
            Send-PointerAside
            $first = Get-Faces $title | Where-Object Kind -eq 'Text' | Sort-Object Top, Left | Select-Object -First 1
            if (-not $first) { throw 'the widget tells Windows of no text' }
            Save-Picture "$name-bare"
            Save-Without "$name-bare-alone" @($title)
            Switch-DeskIcons $true
            $icons = Get-Icons
            $count = [KaleoCi.LookDesk]::SetOut($icons, [int](60 * $script:scale), 0, 0, 19)
            for ($n = 0; $n -lt $count; $n++) { [KaleoCi.LookDesk]::SetOne($icons, $n, [int](1445 * $script:scale), [int](600 * $script:scale)) }
            [KaleoCi.LookDesk]::SetOne($icons, 5, [int]($first.Left + 4 * $script:scale), [int]($first.Top - 52 * $script:scale))
            Start-Sleep -Seconds 1
            Send-IconsMoved
            Start-Sleep -Seconds 2
            $here = @([int]($first.Left + 28 * $script:scale), [int]($first.Top - 34 * $script:scale))
            $there = @([int](1100 * $script:scale), [int](480 * $script:scale))
            $drag = {
                param($From, $To)
                Send-PointerTo $From[0] $From[1]
                Start-Sleep -Milliseconds 400
                [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
                try {
                    Start-Sleep -Milliseconds 200
                    foreach ($n in 1..30) { Send-PointerTo ([int]($From[0] + ($To[0] - $From[0]) * $n / 30)) ([int]($From[1] + ($To[1] - $From[1]) * $n / 30)); Start-Sleep -Milliseconds 25 }
                    Start-Sleep -Milliseconds 300
                } finally { [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero) }
            }
            foreach ($step in 'there', 'taken', 'back') {
                $since = Get-LogLength
                if ($step -eq 'taken') { & $drag $here $there } elseif ($step -eq 'back') { & $drag $there $here }
                $watch = [Diagnostics.Stopwatch]::StartNew()
                Start-Sleep -Milliseconds 1000
                $soon = $watch.ElapsedMilliseconds
                Save-Picture "$name-$step-1-s"
                Send-PointerAside
                while ($watch.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 50 }
                Save-Picture "$name-$step"
                Save-Without "$name-$step-alone" @($title)
                $asks = @([regex]::Matches((Read-LogSince $since), 'desktop icons: (asked where they are|where they were)')).Count
                $desk = Get-Whole "$name-$step-alone"
                $empty = Get-Whole "$name-bare-alone"
                $lies = [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut $desk $wide $first), (Get-Cut $empty $wide $first), 20), 1)
                if (($step -eq 'taken') -ne ($lies -lt 2)) { Write-NotJudged "$name-${step}: the icon isn't where it should be, it fills $lies % of the line's place (KD-462)"; continue }
                $figures = foreach ($at in "$name-$step-1-s", "$name-$step") {
                    $whole = Get-Whole $at
                    [pscustomobject]@{
                        Ground = [KaleoCi.Bars]::Round($whole, $desk, (Get-Whole "$name-bare"), $empty, $wide, [int]($whole.Length / 4 / $wide), [int]$first.Left, [int]$first.Top, [int]$first.Right, [int]$first.Bottom)
                        Stands = Get-Named $whole $desk (Get-Whole "$name-bare") $empty $wide $first
                    }
                }
                $line = "BY HAND $name-${step}: behind '$($first.Name)' $($figures[0].Stands) stands out after $soon ms and $($figures[1].Stands) after 3 s (at most 1.3), round it $($figures[0].Ground) and $($figures[1].Ground) of 255 from the bare glass$(if ($step -eq 'taken') { ' (at most 3 once the icon is gone)' }); Kaleo asked $asks times (KD-462)"
                if ($figures[1].Stands -gt 1.3 -or ($step -eq 'taken' -and $figures[1].Ground -gt 3)) { Write-Wrong $line } else { Write-Host "  $line" }
                $judged++
            }
        } catch { Write-NotJudged "${name}: $_ (KD-462)" }
        finally { Reset-Dock; [void](Set-IconsOut); Write-Host '::endgroup::' }

        $name = "widget-cases-$wall-song"
        Write-Host "::group::$name"
        $of += 6
        try {
            Switch-DeskIcons $true
            [void](Set-IconsOut)
            Set-StartSettings 'auto'
            Set-Widgets @([pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'M'; x = 480; y = 180 })
            Start-LookDock
            Send-PointerAside
            Start-Sleep -Seconds 8
            $dip = $WidgetDips['M']
            $place = [Drawing.Rectangle]::new([int](480 * $script:scale), [int](180 * $script:scale), [int]($dip[0] * $script:scale), [int]($dip[1] * $script:scale))
            $faces = @(Get-Faces $title)
            $since = [Diagnostics.Stopwatch]::StartNew()
            foreach ($n in 0..5) {
                while ($since.ElapsedMilliseconds -lt 2000 * $n) { Start-Sleep -Milliseconds 50 }
                Save-Picture "$name-$($n * 2)-s"
            }
            Save-Without "$name-alone" @($title)
            Switch-DeskIcons $false
            Start-Sleep -Seconds 3
            foreach ($n in 0..2) { Save-Picture "$name-bare-$n"; Start-Sleep -Milliseconds 1100 }
            Save-Without "$name-bare-alone" @($title)
            $bare = [byte[][]]@(foreach ($n in 0..2) { , (Get-Bytes "$name-bare-$n" $place) })
            foreach ($n in 0..5) {
                $its = "$name-$($n * 2)-s"
                try {
                    $later = "$name-$($(if ($n -lt 5) { $n + 1 } else { 4 }) * 2)-s"
                    $is = Get-Shape (Get-Bytes $its $place) (Get-Bytes "$name-alone" $place) $bare (Get-Bytes "$name-bare-alone" $place) $place ([int](28 * $script:scale)) (Get-Bytes $later $place)
                    $said = "SONG ${its}: $($is.Edge) pixels on a hard edge$($is.At) (at most 12, KD-462), $($is.Covered) % beside its texts covered, $($is.Says)"
                    if ($is.Edge -gt 12) { Write-Wrong $said } else { Write-Host "  $said" }
                    $judged++
                } catch { Write-NotJudged "${its}: $_ (KD-462)" }
                Write-Faces $its $faces $its "$name-alone"
            }
        } catch { Write-NotJudged "${name}: $_ (KD-462)" }
        finally { Reset-Dock; Write-Host '::endgroup::' }

        $name = "widget-cases-$wall-drop"
        Write-Host "::group::$name"
        try {
            Switch-DeskIcons $true
            [void](Set-IconsOut)
            Set-StartSettings 'auto'
            # Right of the last icons, dropped among them.
            Set-Widgets @([pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'M'; x = 1150; y = 480 })
            Start-LookDock
            Send-PointerAside
            Start-Sleep -Seconds 6
            $from = @([int](1159 * $script:scale), [int](489 * $script:scale))
            Send-PointerTo $from[0] $from[1]
            Start-Sleep -Milliseconds 500
            [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
            foreach ($n in 1..24) {
                Send-PointerTo ([int]($from[0] - 640 * $script:scale * $n / 24)) ([int]($from[1] - 280 * $script:scale * $n / 24))
                Start-Sleep -Milliseconds 40
                if ($n -eq 16) { Save-Picture "$name-on-its-way" }
            }
            Start-Sleep -Milliseconds 200
            [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
            $since = [Diagnostics.Stopwatch]::StartNew()
            $shots = @()
            foreach ($n in 0..9) {
                $at = $since.ElapsedMilliseconds
                Save-Picture "$name-$n"
                $shots += [pscustomobject]@{ Name = "$name-$n"; Ms = $at }
                if ($n -ge 6) { Start-Sleep -Milliseconds 400 }
            }
            Send-PointerAside
            Start-Sleep -Seconds 1
            $faces = @(Get-Faces $title)
            Save-Picture "$name-still"
            Save-Without "$name-alone" @($title)
            $away = Get-Whole "$name-alone"
            $texts = @($faces | Where-Object Kind -eq 'Text')
            $lows = foreach ($shot in $shots) {
                $there = Get-Whole $shot.Name
                $low = $null
                foreach ($one in $texts) {
                    $lines = @([KaleoCi.Bars]::Lines((Get-Cut $there $wide $one), (Get-Cut $away $wide $one), $one.Right - $one.Left, $one.Bottom - $one.Top))
                    $is = if ($lines.Count) { ($lines | ForEach-Object { $_[9] } | Measure-Object -Minimum).Minimum } else { 0 }
                    if ($null -eq $low -or $is -lt $low) { $low = $is }
                }
                "$($shot.Ms) ms: $([Math]::Round($low, 1))"
            }
            Write-Host "  DROPPED ${name}: the lowest text at its new place, by time since it was let go (a picture and no verdict, KD-583): $($lows -join ', ')"
            Write-Faces "$name-still" $faces "$name-still" "$name-alone"
        } catch { [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); Write-NotJudged "${name}: $_ (KD-462)" }
        finally { Reset-Dock; Write-Host '::endgroup::' }

        # Light picked over the dark wallpaper and Dark over the light one: its
        # crisp panels (KD-484) over icons.
        $tone = if ($wall -eq 'light') { 'dark' } else { 'light' }
        $name = "widget-cases-$wall-picked-$tone"
        Write-Host "::group::$name"
        $of += 8
        try {
            Set-StartSettings $tone
            $kinds = 'clock', 'nowPlaying', 'memory', 'focus', 'timer', 'todos', 'month', 'date'
            Set-Widgets (0..7 | ForEach-Object { [pscustomobject]@{ id = $_ + 1; kind = $kinds[$_]; size = 'M'; x = 24 + 360 * ($_ % 4); y = 90 + 190 * [int][Math]::Floor($_ / 4) } })
            Start-LookDock
            Send-PointerAside
            Start-Sleep -Seconds 8
            $faces = @(Get-Faces $title)
            Save-Picture $name
            Save-Without "$name-alone" @($title)
            Switch-DeskIcons $false
            Start-Sleep -Seconds 4
            Save-Picture "$name-bare"
            Save-Without "$name-bare-alone" @($title)
            Switch-DeskIcons $true
            foreach ($item in (Read-Settings).widgets.items) {
                $its = @($faces | Where-Object { $_.Left -ge $item.x * $script:scale - 2 -and $_.Top -ge $item.y * $script:scale - 2 -and $_.Right -le ($item.x + $WidgetDips['M'][0]) * $script:scale + 2 -and $_.Bottom -le ($item.y + $WidgetDips['M'][1]) * $script:scale + 2 })
                if (-not $its.Count) { Write-NotJudged "$name, $($item.kind): it tells Windows of no text"; continue }
                $loud = @($its | Where-Object { $_.Kind -eq 'Text' -and $_.Right - $_.Left -ge 30 * $script:scale } | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Stands = & $behind $_ $name "$name-bare" } } | Sort-Object Stands -Descending)
                $said = "PICKED $name, $($item.kind): behind its texts at most $(if ($loud.Count) { "$($loud[0].Stands) at '$($loud[0].Name)'" } else { 'nothing' }) stands out (1.3, KD-462)"
                if ($loud.Count -and $loud[0].Stands -gt 1.3) { Write-Wrong $said } else { Write-Host "  $said" }
                Write-Faces "$name, $($item.kind)" $its $name "$name-alone"
                $judged++
            }
        } catch { Write-NotJudged "${name}: $_ (KD-462)" }
        finally { Reset-Dock; Write-Host '::endgroup::' }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    Write-Host "WIDGET CASES: $judged of $of were judged: typed words, a song for ten seconds and eight widgets in a picked tone, over icons on both wallpapers."
}
# What a playing song and a running timer cost over icons and beside none: all
# of Kaleo's processes with the web view's, five minutes each, in turns on one
# machine. As Task Manager counts it, a share of all cores; the budget is 1 %.
# This machine has no graphics card, so its web view draws on the processor.
function Test-WidgetCpu([int]$Seconds = 300) {
    . "$PSScriptRoot\Memory.ps1"
    $title = 'Kaleo Dock widgets'
    # Windows' processor time counts whole clock ticks: work of a millisecond
    # once a second is seldom hit, or counted as 16. The processor's own cycles
    # are exact, turned into ms by a loop that keeps one core busy.
    if (-not ('KaleoCi.Cycles' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
public static class Cycles {
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, int id);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool QueryProcessCycleTime(IntPtr process, out ulong cycles);
    [DllImport("kernel32.dll")] static extern bool QueryThreadCycleTime(IntPtr thread, out ulong cycles);
    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentThread();
    // PROCESS_QUERY_LIMITED_INFORMATION. -1 where it can't be asked.
    public static double Of(int id) {
        IntPtr process = OpenProcess(0x1000, false, id);
        if (process == IntPtr.Zero) return -1;
        try { ulong cycles; return QueryProcessCycleTime(process, out cycles) ? cycles : -1; }
        finally { CloseHandle(process); }
    }
    // The most of five loops of 200 ms: another program can only take away.
    public static double PerMs() {
        double most = 0;
        for (int n = 0; n < 5; n++) {
            ulong from, to;
            QueryThreadCycleTime(GetCurrentThread(), out from);
            var watch = System.Diagnostics.Stopwatch.StartNew();
            while (watch.ElapsedMilliseconds < 200) { }
            double ms = watch.Elapsed.TotalMilliseconds;
            QueryThreadCycleTime(GetCurrentThread(), out to);
            most = Math.Max(most, (to - from) / ms);
        }
        return most;
    }
}
}
'@
    }
    $perMs = [KaleoCi.Cycles]::PerMs()
    Write-Host "  this machine's processor: $([int]$perMs) cycles a millisecond"
    $cores = [Environment]::ProcessorCount
    $rows = @()
    $script:state = 'widget-cpu'
    Write-Host '::group::widget-cpu'
    try {
        [KaleoCi.Walls]::Set($script:own.light, 4)
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Switch-DeskIcons $true
        Set-StartSettings 'auto'
        Set-Widgets @(
            [pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'M'; x = 480; y = 180 }
            [pscustomobject]@{ id = 2; kind = 'timer'; size = 'L'; x = 840; y = 180 }
        )
        Start-LookDock
        Send-PointerAside
        Start-Sleep -Seconds 20
        $press = {
            param([string]$Named)
            $one = Get-Faces $title | Where-Object Name -eq $Named | Sort-Object Left | Select-Object -Last 1
            if (-not $one) { throw "the timer has no button '$Named'" }
            Send-Click ([int](($one.Left + $one.Right) / 2)) ([int](($one.Top + $one.Bottom) / 2))
            Start-Sleep -Milliseconds 700
        }
        foreach ($turn in 1, 2) {
            foreach ($icons in $true, $false) {
                $said = "$(if ($icons) { 'over icons' } else { 'no icons' }), $turn"
                try {
                    Switch-DeskIcons $icons
                    # Five minutes and four more: it does not ring in between.
                    if (Get-Faces $title | Where-Object Name -eq 'Pause' | Where-Object Left -ge (840 * $script:scale)) { & $press 'Reset' }
                    if (-not (Get-Faces $title | Where-Object Name -eq 'Pause' | Where-Object Left -ge (840 * $script:scale))) { & $press 'Start' }
                    foreach ($n in 1..4) { & $press '+1 min' }
                    Send-PointerAside
                    Start-Sleep -Seconds 15
                    $slug = $said -replace '[ ,]+', '-'
                    Save-Picture "widget-cpu-$slug"
                    $tree = @(Get-DockProcessTree $script:run.Process.Id)
                    $spent = { $all = @{}; foreach ($p in $tree) { $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue; if ($proc) { $all[[int]$p.ProcessId] = @($proc.TotalProcessorTime.TotalMilliseconds, [KaleoCi.Cycles]::Of([int]$p.ProcessId)) } }; $all }
                    $before = & $spent
                    $watch = [Diagnostics.Stopwatch]::StartNew()
                    Start-Sleep -Seconds $Seconds
                    $after = & $spent
                    $ms = $watch.Elapsed.TotalMilliseconds
                    Save-Picture "widget-cpu-$slug-end"
                    $used = 0.0
                    $ticks = 0.0
                    $by = @{}
                    foreach ($p in $tree) {
                        $id = [int]$p.ProcessId
                        if (-not $after.ContainsKey($id)) { throw "a process of Kaleo's, $($p.Name), ended in between" }
                        if ($after[$id][1] -lt 0 -or $before[$id][1] -lt 0) { throw "Windows does not tell the cycles of $($p.Name)" }
                        $of = ($after[$id][1] - $before[$id][1]) / $perMs
                        $used += $of
                        $ticks += $after[$id][0] - $before[$id][0]
                        $kind = if ("$($p.CommandLine)" -match '--type=([\w-]+)') { $Matches[1] } else { $p.Name -replace '\.exe$' }
                        $by[$kind] = [double]$by[$kind] + $of
                    }
                    $row = [pscustomobject]@{ Said = $said; Icons = $icons; Share = 100 * $used / $ms / $cores; Minute = $used / ($ms / 60000) }
                    $rows += $row
                    $line = "CPU ${said}: $([Math]::Round($row.Share, 2)) % of all $cores cores (budget 1), $([int]$row.Minute) ms of processor time a minute by its cycles ($([Math]::Round(100 * $ticks / $ms / $cores, 2)) % and $([int]($ticks / ($ms / 60000))) ms by Windows' clock ticks), over $([int]($ms / 1000)) s: $(($by.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Key) $([int]($_.Value / ($ms / 60000)))" }) -join ', ')"
                    if ($row.Share -ge 1) { Write-Wrong $line } else { Write-Host "  $line" }
                } catch { Write-NotJudged "CPU ${said}: $_" }
            }
        }
        $mean = { param($With) $its = @($rows | Where-Object Icons -eq $With); if ($its.Count) { ($its | Measure-Object Minute -Average).Average } else { [double]::NaN } }
        Write-Host "WIDGET CPU: $($rows.Count) of 4 were measured; over icons $([Math]::Round((& $mean $true), 0)) ms a minute, without icons $([Math]::Round((& $mean $false), 0))."
    } catch { Write-NotJudged "WIDGET CPU: $_" }
    finally {
        Reset-Dock
        try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
        Write-Host '::endgroup::'
    }
}
function Test-LoneDialog {
    $script:state = 'lone-dialog'
    $script:step = 0
    $title = 'Kaleo Dock switcher'
    $key = { param($Key, $Up) [KaleoCi.LookDesk]::Key($Key, $Up) }
    $find = { param($Name) [KaleoCi.Native]::FindWindowW([NullString]::Value, $Name) }
    $cards = { @(Get-Faces $title | ForEach-Object { "$($_.Name)" }) }
    $own = 'Fieldnote, its owner is hidden'
    $with = "Fieldnote, an app's own dialog"
    $app = 'Fieldnote, an app with a dialog'
    $forms = Join-Path $env:TEMP 'kaleo-dialogs.ps1'
    $code = "Add-Type -AssemblyName System.Windows.Forms`n" +
    "`$hidden = [Windows.Forms.Form]@{ Text = 'Fieldnote, never shown'; ShowInTaskbar = `$false }`n[void]`$hidden.Handle`n" +
    "`$one = [Windows.Forms.Form]@{ Text = '$own'; Width = 520; Height = 300; StartPosition = 'Manual'; Left = 200; Top = 200; ShowInTaskbar = `$false; Owner = `$hidden }`n" +
    "`$app = [Windows.Forms.Form]@{ Text = '$app'; Width = 700; Height = 420; StartPosition = 'Manual'; Left = 800; Top = 200 }`n" +
    "`$two = [Windows.Forms.Form]@{ Text = `"$with`"; Width = 420; Height = 240; StartPosition = 'Manual'; Left = 940; Top = 300; ShowInTaskbar = `$false; Owner = `$app }`n" +
    "`$app.Show(); `$two.Show(); `$one.Show()`n[Windows.Forms.Application]::Run(`$app)`n"
    Set-Content -Path $forms -Value $code -Encoding utf8BOM
    $programs = @()
    Write-Host "::group::$script:state"
    try {
        $programs += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-STA', '-File', "`"$forms`""
        $programs += Start-Process (Join-Path $env:SystemRoot 'System32\SystemPropertiesComputerName.exe') -PassThru
        $listed = @($own)
        try { Wait-Until -TimeoutMs 20000 -What 'System Properties' -Condition { (& $find 'System Properties') -ne [IntPtr]::Zero } | Out-Null; $listed += 'System Properties' } catch { Write-NotJudged "LONE DIALOG: System Properties did not open here: $_ (KD-458)" }
        Wait-Until -TimeoutMs 20000 -What 'the dialogs' -Condition { (& $find $own) -ne [IntPtr]::Zero -and (& $find $with) -ne [IntPtr]::Zero } | Out-Null
        foreach ($name in $own, $with, $app) { [void][KaleoCi.Native]::ShowWindow((& $find $name), 5) }
        Set-StartSettings 'light'
        Edit-Settings { param($settings) $settings.dock.hide = 'never' }
        [KaleoCi.Walls]::Set($script:own.light, 4)
        Start-LookDock
        Start-Sleep -Seconds 4
        # Windows' own first, to be seen beside it.
        try { Step-AltTab 'alt-tab-windows' } catch { Write-Host "  Windows' own Alt+Tab: $_" }
        Reset-Dock
        Edit-Settings { param($settings) $settings | Add-Member -NotePropertyName shortcuts -NotePropertyValue ([pscustomobject]@{ altTab = $true }) -Force }
        Start-LookDock
        Start-Sleep -Seconds 6
        foreach ($round in 1, 2) {
            & $key 0x12 $false; & $key 0x09 $false; & $key 0x09 $true
            try {
                Wait-Until -TimeoutMs 5000 -What "Kaleo's Alt+Tab" -Condition { $h = & $find $title; $h -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($h) } | Out-Null
                Start-Sleep -Milliseconds 900
                $names = @(& $cards)
                Save-Picture "lone-dialog-cards-$round"
                Write-Host "  its cards: $($names -join ' | ')"
                foreach ($name in $listed) {
                    if ($names -match "^$([regex]::Escape($name))(,|$)") { Write-Host "  LONE DIALOG ${round}: '$name' is listed" } else { Write-Wrong "LONE DIALOG ${round}: '$name' is not among the cards, its owner is hidden (KD-458)" }
                }
                if ($names -match "^$([regex]::Escape($with))") { Write-Wrong "LONE DIALOG ${round}: '$with' has a card of its own (KD-458)" }
                if ($round -eq 2) {
                    [void][KaleoCi.LookDesk]::PostMessageW((& $find $own), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
                    Start-Sleep -Milliseconds 1000
                    $names = @(& $cards)
                    Save-Picture 'lone-dialog-closed'
                    if ($names -match "^$([regex]::Escape($own))") { Write-Wrong "LONE DIALOG: '$own' closed a second ago and has its card still (KD-458)" } else { Write-Host "  LONE DIALOG: '$own' closed, and its card went" }
                }
            } finally { & $key 0x1B $false; & $key 0x1B $true; & $key 0x12 $true; Start-Sleep -Milliseconds 700 }
            if ($round -eq 1) {
                foreach ($name in $listed) {
                    # From the dialog to an app, and back with a quick Alt+Tab.
                    # By a click on its title bar: Windows gives the front to
                    # a script that didn't have the last input only now and then.
                    foreach ($to in $name, $app) {
                        [void][KaleoCi.LookDesk]::SetForegroundWindow((& $find $to))
                        Start-Sleep -Milliseconds 400
                        if ([KaleoCi.Native]::GetForegroundWindow() -ne (& $find $to)) { [void][KaleoCi.LookDesk]::SetWindowPos((& $find $to), [IntPtr]::Zero, 0, 0, 0, 0, 0x0043); $box = Get-WindowRect (& $find $to); Send-Click ([int](($box.Left + $box.Right) / 2)) ($box.Top + 14) }
                        Start-Sleep -Milliseconds 700
                    }
                    $from = [KaleoCi.Native]::GetForegroundWindow() -eq (& $find $app)
                    & $key 0x12 $false; & $key 0x09 $false; & $key 0x09 $true; Start-Sleep -Milliseconds 40; & $key 0x12 $true
                    Start-Sleep -Milliseconds 1500
                    $line = "LONE DIALOG: a quick Alt+Tab from the app goes back to '$name', in front before it"
                    if (-not $from) { Write-NotJudged "${line}: the app did not take the front (KD-458)" }
                    elseif ([KaleoCi.Native]::GetForegroundWindow() -eq (& $find $name)) { Write-Host "  $line" } else { Write-Wrong "${line}: it did not (KD-458)" }
                }
            }
        }
        (Read-LogSince $script:startedAt) -split "`r?`n" | Where-Object { $_ -match 'Alt\+Tab|not in front after the ask|did not bring' } | Select-Object -Last 16 | ForEach-Object { Write-Host "    $("$_".Trim())" }
    } catch { Write-NotJudged "LONE DIALOG: $_ (KD-458)" }
    finally {
        & $key 0x12 $true
        foreach ($one in $programs) { if (-not $one.HasExited) { try { $one.Kill() } catch { Write-Host "  $_" } } }
        Reset-Dock
        Write-Host '::endgroup::'
    }
}
function Test-NameCloses {
    $title = 'Kaleo Dock tooltip'
    $shown = { $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title); $h -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($h) }
    foreach ($plan in @{ Page = $Pages[1]; Paper = 'light' }, @{ Page = $Pages[0]; Paper = 'dark' }) {
        $script:state = "name-closes-$($plan.Page.Name)-window"
        $script:step = 0
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            $script:paper = $plan.Paper
            [KaleoCi.Walls]::Set($script:own[$plan.Paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-LookDock
            Send-PointerAside
            Wait-Until -TimeoutMs 20000 -What 'the dock at rest' -Condition { (Test-DockAtRest) -and (Get-DockGlassRect) } | Out-Null
            Start-Sleep -Seconds 4
            $glass = Get-DockGlassRect
            $wide = [KaleoCi.Native]::GetSystemMetrics(0)
            $high = [KaleoCi.Native]::GetSystemMetrics(1)
            $top = [int](400 * $script:scale)
            foreach ($what in @('start', '^Start$'), @('search', '^Search$')) {
                $name = "$script:state-$($what[0])"
                $film = $null
                try {
                    Send-PointerAside
                    # There before the name is, and hidden: starting it takes
                    # seconds, and the name was gone by then (run 52108787020).
                    $page = "Fieldnote comes, $($plan.Page.Name)"
                    $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $plan.Page.Colour, '-Ink', $plan.Page.Ink, '-Title', "`"$page`"", '-Box', "0,$top,$wide,$($high - $top)"
                    Wait-Until -TimeoutMs 20000 -What "the window $page" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $page) -ne [IntPtr]::Zero } | Out-Null
                    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $page)
                    Start-Sleep -Milliseconds 1500
                    [void][KaleoCi.Native]::ShowWindow($hwnd, 0)
                    Start-Sleep -Seconds 1
                    $point = Get-DockPoint $what[1]
                    Send-PointerTo $point[0] $point[1]
                    Wait-Until -TimeoutMs 4000 -What "the name of $($what[0])" -Condition $shown | Out-Null
                    Start-Sleep -Milliseconds 600
                    if (-not (& $shown)) {
                        # Said, and asked for once more: run 52130324186's first.
                        Write-Host "    to look at: ${name}: the name went by itself within 0.6 s, the pointer still on it"
                        Save-Picture "$name-gone-by-itself"
                        Send-PointerAside
                        Start-Sleep -Milliseconds 800
                        Send-PointerTo $point[0] $point[1]
                        Wait-Until -TimeoutMs 4000 -What "the name of $($what[0]) a second time" -Condition $shown | Out-Null
                        Start-Sleep -Milliseconds 600
                    }
                    $box = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, $title))
                    $from = $box.Top - 8
                    $film = [KaleoCi.Film+Camera]::new(0, $from, $wide, 2 * [int](($high - $from) / 2), $title, 'Kaleo Dock')
                    Start-Sleep -Milliseconds 200
                    if (-not (& $shown)) { throw 'the name had gone before the window came' }
                    [void][KaleoCi.Native]::ShowWindow($hwnd, 5)
                    [void][KaleoCi.LookDesk]::SetForegroundWindow($hwnd)
                    $clock = [Diagnostics.Stopwatch]::StartNew()
                    $closed = -1
                    while ($clock.ElapsedMilliseconds -lt 4000) {
                        if (-not (& $shown)) { $closed = $clock.ElapsedMilliseconds; break }
                        Start-Sleep -Milliseconds 15
                    }
                    Start-Sleep -Seconds 1
                    Save-Picture "$name-after"
                    $front = [KaleoCi.Native]::GetForegroundWindow() -eq $hwnd
                    $shots = @($film.Cut() | Where-Object Pixels)
                    # The last ones: the page comes, the dock turns, the name goes.
                    $its = @($shots | Select-Object -Last 14 | ForEach-Object { [pscustomobject]@{ Ms = [int]$_.At; Pixels = $_.Pixels } })
                    if ($its.Count) { Save-Film $its $film.Width $film.Height "$name-film" }
                    $line = "NAME CLOSES ${name}: $(if ($closed -ge 0) { "gone $closed ms after the window came" } else { 'still there after 4 s' }) (at most 1500, KD-507)$(if (-not $front) { '; the window did not take the front' })"
                    # A fault of it doesn't take the name's word.
                    try { Write-TurnTime $name $shots $from $film.Width $film.Height ($plan.Page.Name -eq 'dark') } catch { Write-NotJudged "TURNS ${name}: $_ (KD-566)" }
                    if ($closed -ge 0 -and $closed -le 1500) { Write-Host "  $line" }
                    else {
                        Write-Wrong $line
                        if (& $shown) {
                            Save-Without "$name-without" @($title)
                            Write-Faces $name @([pscustomobject]@{ Name = 'the name'; Kind = 'Text'; Left = $box.Left; Top = $box.Top; Right = $box.Right; Bottom = $box.Bottom }) "$name-after" "$name-without"
                        }
                    }
                } catch { Write-NotJudged "NAME CLOSES ${name}: $_ (KD-507)" }
                finally {
                    if ($film) { $film.Dispose() }
                    Close-Words
                    Start-Sleep -Seconds 2
                }
            }
        } catch { Write-NotJudged "${script:state}: $_ (KD-507)" }
        finally {
            Send-PointerAside
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
}
# KD-517, whose fault is it: the window that comes, or a jump from Start,
# large under the pointer, to where the app stood before? There may be a gap
# then, and the icon slides under a pointer that lies still.
function Test-NameJumps {
    $app = ', not running\b'
    $script:state = 'name-jumps'
    $script:step = 0
    $place = {
        $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
        $one = [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.Name -match $app } | Select-Object -First 1
        $r = $one.Current.BoundingRectangle
        "$($one.Current.Name.Split(',')[0]) from x $([int]$r.Left) to $([int]$r.Right)"
    }
    # Goes to $X, and says how long until the name is there, 4 s at most.
    $jump = {
        param($What, $X, $Y)
        $before = & $place
        $since = Get-LogLength
        Send-PointerTo $X $Y
        $lies = [Diagnostics.Stopwatch]::StartNew()
        $came = try { Wait-Until -TimeoutMs 4000 -What 'its name' -Condition { (Read-LogSince $since) -match 'tooltip: shown' } | Out-Null; $true } catch { $false }
        $ms = $lies.ElapsedMilliseconds
        $lines = [regex]::Matches((Read-LogSince $since), "the dock's pointer left an app").Count
        Write-Host "  JUMP ${What}: to x $X; the app stood $before, and stands $(& $place) now; 'left an app' $lines times; $(if ($came) { "its name after $ms ms" } else { "no name while the pointer lay still for $ms ms" })"
        (Read-LogSince $since) -split "`r?`n" | Where-Object { $_ -match 'tooltip|flyout|previews' } | Select-Object -First 12 | ForEach-Object { Write-Host "    $("$_".Trim())" }
        Step ($What -replace '[ ,]+', '-') { }
        if ($What -match '\d window') { Test-PatchColour $What }
    }
    $start = {
        Hide-Dock
        Show-Dock
        $script:oldPlace = Get-DockPoint $app
        $at = Get-DockPoint '^Start$'
        $since = Get-LogLength
        Send-PointerTo $at[0] $at[1]
        Wait-Until -TimeoutMs 5000 -What "Start's name" -Condition { (Read-LogSince $since) -match 'tooltip: shown' } | Out-Null
        Start-Sleep -Milliseconds 700
    }
    Set-StartSettings 'dark'
    $script:paper = 'dark'
    try {
        Start-State 'chill'
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        foreach ($round in 1..2) {
            foreach ($window in $false, $true) {
                foreach ($fresh in $false, $true) {
                    $what = "$round $(if ($window) { 'window' } else { 'no window' }), $(if ($fresh) { 'its place now' } else { 'its old place' })"
                    try {
                        & $start
                        $old = $script:oldPlace
                        if ($window) {
                            Open-Words '#FAFAF8' '#1C1C20' 'Fieldnote in light'
                            Start-Sleep -Milliseconds 700
                            if (-not (Test-DockAtRest)) { throw 'the dock went away when the window came' }
                        }
                        $to = if ($fresh) { Get-DockPoint $app } else { $old }
                        & $jump $what $to[0] $to[1]
                        if (-not $fresh) { & $jump "$what, then 1 px on" ($to[0] + 1) $to[1] }
                    } catch { Write-NotJudged "${script:state}, ${what}: $_ (KD-517)" }
                    finally { Close-Words; Send-PointerAside }
                }
            }
        }
    } catch { Write-NotJudged "${script:state}: $_ (KD-517)" }
    finally { Reset-Dock }
}
# The input language stands in the dock only with a second keyboard.
function Set-SecondKeyboard {
    try {
        $two = New-WinUserLanguageList 'en-US'
        $two.Add('de-DE')
        Set-WinUserLanguageList $two -Force -WarningAction SilentlyContinue
    } catch { Write-NotSeen "the input language: Windows takes no second keyboard here ($_)" }
}
function Test-PatchStarts {
    $script:state = 'patch-starts-create-dark'
    $script:step = 0
    $same = [ordered]@{ 'icons-still' = 0; 'icons-set-under-it' = 0 }
    $judged = [ordered]@{ 'icons-still' = 0; 'icons-set-under-it' = 0 }
    Set-StartSettings 'dark'
    # The user's own wallpaper is dark and Create's is light: at a start the
    # one goes and the other comes, as in the run that had the fault.
    $script:paper = 'dark'
    foreach ($n in 1..10) {
        $order = if ($n % 2) { 'icons-still' } else { 'icons-set-under-it' }
        $name = "$script:state-$n-$order"
        Write-Host "::group::$name"
        try {
            if ($n -eq 1) {
                # Its icons are set out once, and then it starts again.
                Start-State 'create'
                [void](Set-IconsOut)
                Stop-LookDock
            } elseif ($script:run) { Stop-LookDock }
            Start-LookDock
            Show-Dock
            if ($order -eq 'icons-set-under-it') { Set-Icons } else { Confirm-Icons $script:startedAt }
            Start-Sleep -Seconds 4
            Save-Picture $name
            Write-Patches $script:startedAt
            Write-Reach $name $script:startedAt
            $at = Get-LogLength
            Hide-Dock
            Open-Words '#FAFAF8' '#1C1C20' 'Fieldnote in light'
            Show-Dock
            Hide-Dock
            Close-Words
            Start-Sleep -Seconds 1
            Show-Dock
            Start-Sleep -Seconds 4
            Save-Picture "$name-settled"
            Write-Host '    after a window came and went:'
            Write-Patches $at
            Write-Reach "$name-settled" $at
            $apart = Get-BarsApart $name "$name-settled"
            $judged[$order]++
            $said = "${name}: $($apart[0]) blocks of the bar are off what they are after a window came and went, $([Math]::Round($apart[1], 2)) to 1 at most$(if ($apart[0]) { ", from x $($apart[2]) to $($apart[3])" })"
            # A bar that is wrong both times is the same as well: the texts.
            $reads = Test-DockInk "$name-settled" 'dark' 'the bare desk'
            if ($apart[0] -gt 12) { Write-Wrong "$said (KD-514)" } else { Write-Host "  BAR $said, and its texts $(if ($reads) { 'read' } else { 'do not all read, as said above' })"; $same[$order]++ }
        } catch { Write-NotJudged "${name}: $_" }
        finally { Close-Words }
        Write-Host '::endgroup::'
    }
    Reset-Dock
    foreach ($order in $same.Keys) { Write-Host "PATCH STARTS, ${order}: after $($same[$order]) of 5 starts the bar has the colours it keeps, $($judged[$order]) were judged." }
    # The second machine of the two has the ten starts alone.
    if ($env:ONLY -ne 'patch-starts-2') { Test-FirstPatches }
}
# A patch is drawn only while the page is in its tone. So right after a start
# and right after a Scene change a name could show through a text for a
# moment. The bar is filmed, every 50 ms: until when is it off its lasting
# colours, all of it but the apps' tiles, and at the search sign alone?
function Test-FirstPatches {
    $settled = 0
    $judged = 0
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $high = 2 * [int](70 * $script:scale)
    $top = [KaleoCi.Native]::GetSystemMetrics(1) - $high
    foreach ($tone in 'light', 'dark', 'auto') {
        $script:state = "first-patches-$tone"
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings $tone
            $script:paper = if ($tone -eq 'dark') { 'dark' } else { 'light' }
            Start-State 'desktop'
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            [void](Set-IconsOut)
            Stop-LookDock
            foreach ($act in 'start-1', 'start-2', 'to-create', 'to-night', 'to-desktop') {
                $name = "$script:state-$act"
                $film = $null
                try {
                    Send-PointerBelowTray
                    $film = if ($act -like 'start-*') {
                        if ($script:run) { Stop-LookDock }
                        Reset-Looks
                        $script:startedAt = Get-LogLength
                        [KaleoCi.Film+Camera]::new(0, $top, $width, $high, 'no panel here', 'Kaleo Dock')
                    } else {
                        Wait-Until -TimeoutMs 10000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
                        Start-Sleep -Milliseconds 700
                        [KaleoCi.Film+Camera]::new(0, $top, $width, $high, 'no panel here', 'Kaleo Dock')
                    }
                    $at = Get-LogLength
                    $began = [Diagnostics.Stopwatch]::StartNew()
                    Start-Sleep -Milliseconds 100
                    $act0 = $began.Elapsed.TotalMilliseconds
                    if ($act -like 'start-*') { $script:run = Start-Dock $script:Dock } else { Send-SceneKey ($act -replace '^to-') }
                    Start-Sleep -Milliseconds 5000
                    if (-not (Test-DockAtRest)) { throw 'the dock was not at rest 5 s later' }
                    Write-BarSettles $name $film $top $act0 ($act -like 'start-*')
                    Save-Picture "$name-after"
                    Write-Patches $at
                    # The film holds each frame against the last: that one has to read.
                    $reads = Test-DockInk $name $(if ($tone -ne 'auto') { $tone } elseif ($act -match 'create|night') { @{ 'to-create' = 'light'; 'to-night' = 'dark' }[$act] } else { $script:paper }) 'the bare desk'
                    $judged++
                    if ($script:barOff -le 2500) { if ($reads) { $settled++ } }
                    # Leaving Night, "do not disturb" ends seconds later: its moon
                    # goes and the signs beside it move. No patch (KD-531).
                    elseif ($act -eq 'to-desktop' -and $script:signOff -le 2500) { Write-Host "  ${name}: something in the bar still changes $($script:barOff) ms after the key, search is right after $($script:signOff) ms: the moon by the date (KD-531, after launch), unless the film shows a patch"; if ($reads) { $settled++ } }
                    else { Write-Wrong "${name}: the bar is still off its lasting colours $($script:barOff) ms after $(if ($act -like 'start-*') { "the dock's first frame" } else { 'the key' }) (KD-514)" }
                } catch { Write-NotJudged "${name}: $_" }
                finally { if ($film) { $film.Dispose() } }
            }
        } catch { Write-NotJudged "${script:state}: $_" }
        finally {
            Send-PointerAside
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
    Write-Host "FIRST PATCHES: $settled of 15 starts and Scene changes have the bar's lasting colours within 2.5 s, $judged were judged."
}
function Write-BarSettles([string]$Name, $Film, [int]$Top, [double]$Begun, [bool]$Start) {
    $all = @($Film.Cut())
    $shots = @($all | Where-Object { $_.Pixels })
    $wide = $Film.Width
    # Of a start: from the dock's first frame. Of a change: from the key.
    $zero = if ($Start) { @($all | Where-Object { $_.Dock.Seen })[0].At } else { $all[0].At + $Begun }
    $glass = Get-DockGlassRect
    $from = [int](($glass.Top + 4 - $Top) / 2)
    $rows = [int](($glass.Bottom - $glass.Top - 8) / 2)
    $cut = {
        param($Pixels)
        $bytes = [byte[]]::new($wide * 4 * $rows)
        [Array]::Copy($Pixels, $from * $wide * 4, $bytes, 0, $bytes.Length)
        , $bytes
    }
    $out = @(0, [int]($glass.Left / 2 + 4), [int]($glass.Right / 2 - 4), $wide)
    $apps = @($out + @(Get-AppColumns | ForEach-Object { [int]($_ / 2) }))
    $sign = Get-DockPoint '^Search$'
    $search = @(0, [int](($sign[0] - 20 * $script:scale) / 2), [int](($sign[0] + 20 * $script:scale) / 2), $wide)
    $last = & $cut $shots[$shots.Count - 1].Pixels
    $script:barOff = 0
    $script:signOff = 0
    $lines = @()
    $keep = @()
    for ($n = 0; $n -lt $shots.Count; $n++) {
        $until = if ($n + 1 -lt $shots.Count) { [int]($shots[$n + 1].At - $zero) } else { 0 }
        $ms = [int]($shots[$n].At - $zero)
        if ($until -lt 0) { continue }
        $now = & $cut $shots[$n].Pixels
        $bar = [KaleoCi.Bars]::Apart($now, $last, $wide, $rows, 0, 1.15, [int[]]$apps)
        $one = [KaleoCi.Bars]::Apart($now, $last, $wide, $rows, 0, 1.15, [int[]]$search)
        if ($bar[0] -gt 3) { $script:barOff = $until }
        if ($one[0] -gt 1) { $script:signOff = $until }
        $lines += "${ms}:$($bar[0])/$($one[0])"
        $keep += [pscustomobject]@{ Ms = $ms; Pixels = $shots[$n].Pixels }
    }
    # The latest are the ones that count.
    Save-Film @($keep | Select-Object -Last 14) $wide $Film.Height "$Name-film"
    Write-Host "  ${Name}: the bar has its lasting colours $($script:barOff) ms after $(if ($Start) { "the dock's first frame" } else { 'the key' }), the search sign $($script:signOff) ms. By ms, the blocks more than 1.15 to 1 off, of the bar and of the sign:"
    Write-Host "    $($lines -join ' ')"
}
function Write-Patches([long]$Since) {
    (Read-LogSince $Since) -split "`r?`n" | Where-Object { $_ -match "glass: (behind the dock's texts|the patches' colours|the dock's look)|patches: |dock: read |tone: |desktop icons: |wallpaper|startup dock_visible|step=`"drawn_on_screen" } | Select-Object -First 60 | ForEach-Object { Write-Host "    $("$_".Trim())" }
}

# A Scene with all of Kaleo on the desktop's icons and names.
function Test-OverIcons([string]$Scene, [string]$Tone) {
    $script:state = "over-icons-$Scene-$Tone"
    $script:step = 0
    Write-Host "::group::$script:state"
    try {
        Start-State $Scene
        Step 'dock-and-widgets' {
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Show-Dock
            Set-Icons
        }
        Step 'island-closed' { Hide-Dock; Start-Sleep -Seconds 1 }
        Step 'island-hovered' { Open-IslandHover }
        Step 'island-open' { Open-Island }
        Send-Escape
    } catch {
        Write-NotTaken "$script:state after $script:taken pictures in all" "$_"
        Get-Content $script:LogFile -Tail 40 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  log: $_" }
    } finally {
        Reset-Dock
        Set-Content -Path $SettingsFile -Value $script:start -Encoding utf8NoBOM -NoNewline
        Write-Host '::endgroup::'
    }
}
# Alt+Tab held, one step on, and let go again without switching.
function Step-AltTab([string]$Name) {
    Step $Name {
        [KaleoCi.LookDesk]::Key(0x12, $false)
        [KaleoCi.LookDesk]::Key(0x09, $false)
        [KaleoCi.LookDesk]::Key(0x09, $true)
        Start-Sleep -Milliseconds 2000
    }
    foreach ($key in 0x1B, 0x12) { [KaleoCi.LookDesk]::Key($key, $false); [KaleoCi.LookDesk]::Key($key, $true) }
    Start-Sleep -Seconds 1
}
# A dock on the left, right or on top, over the icons themselves: pictures
# of files and folders lie behind its signs there, and names behind its
# texts (KD-479). S and L once each, on the left. Where each sign is comes
# with it, for measuring; a machine without a sound device has no sound sign.
function Write-SignPlaces {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    foreach ($one in [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button)) {
        $at = $one.Current.BoundingRectangle
        if ($at.Width -gt 0) { Write-Host "  SIGN '$($one.Current.Name)' $([int]$at.Left),$([int]$at.Top),$([int]$at.Right),$([int]$at.Bottom)" }
    }
}
function Test-Sides([string]$Tone, [string]$Style = 'clear') {
    $script:state = "side-dock-$(if ($Style -ne 'clear') { "$Style-" })$Tone"
    $script:step = 0
    Write-Host "::group::$script:state"
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $middle = [int]([KaleoCi.Native]::GetSystemMetrics(1) / 2)
    foreach ($one in @('left', 'm'), @('right', 'm'), @('top', 'm'), @('left', 's'), @('left', 'l')) {
        Step "$($one[0])-$($one[1])" {
            try {
                Edit-Settings { param($settings) $settings.dock.edge = $one[0]; $settings.dock.size = $one[1] }
                Start-State 'desktop'
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Set-Icons
                # The usual place aside is on a dock at the right edge.
                if ($one[0] -eq 'right') { Send-PointerTo ([int]($wide / 2)) $middle }
                Wait-Until -TimeoutMs 15000 -What 'the dock away by itself' -Condition { Test-DockAway } | Out-Null
                Start-Sleep -Milliseconds 500
                # On top the Island is in the middle.
                switch ($one[0]) {
                    'left' { Send-PointerTo 0 $middle }
                    'right' { Send-PointerTo ($wide - 1) $middle }
                    'top' { Send-PointerTo ([int]($wide / 4)) 0 }
                }
                Wait-Until -TimeoutMs 10000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
                Start-Sleep -Milliseconds 1500
                Write-SignPlaces
                $script:signsHere = @(Get-SideTexts)
            } catch { Reset-Dock; throw }
        }
        if ($script:lastStep) { Write-StepReads $script:signsHere }
        Reset-Dock
        Set-Content -Path $SettingsFile -Value $script:start -Encoding utf8NoBOM -NoNewline
    }
    # A dock that is always there takes its room, and the widgets give way:
    # here nothing of them may lie under it.
    foreach ($edge in 'right', 'top') {
        Step "$edge-always-there" {
            try {
                Edit-Settings { param($settings) $settings.dock.edge = $edge; $settings.dock.hide = 'never' }
                Start-State 'desktop'
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Set-Icons
                Send-PointerTo ([int]($wide / 2)) $middle
                Wait-Until -TimeoutMs 10000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
                Start-Sleep -Seconds 4
                $script:signsHere = @(Get-SideTexts)
            } catch { Reset-Dock; throw }
        }
        if ($script:lastStep) { Write-StepReads $script:signsHere }
        Reset-Dock
        Set-Content -Path $SettingsFile -Value $script:start -Encoding utf8NoBOM -NoNewline
    }
    Write-Host '::endgroup::'
}
# On Auto, a wallpaper that is light on one side of an edge and dark on the
# other, with icons all over it: at the edge the dock's one tone reads on one
# side only (KD-506). The edge goes through the middle of the clock, then of
# the language's letter or, where there is none, of the arrow.
function Test-Edges {
    $script:state = 'half-and-half-auto'
    $script:step = 0
    Write-Host "::group::$script:state"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    try {
        Start-State 'desktop'
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Set-Icons
        foreach ($place in @('clock', '^\d{1,2}:\d{2}\b'), @('letter', '^(Keyboard|Input|Language)\b', '^Show hidden icons$')) {
            foreach ($way in @('light-then-dark', '#F2F0EA', '#18181C'), @('dark-then-light', '#18181C', '#F2F0EA')) {
                Step "$($place[0])-$($way[0])" {
                    Show-Dock
                    $x = (Get-DockPoint $place[1..($place.Count - 1)])[0]
                    Hide-Dock
                    $paper = Join-Path $desk "half-$($place[0])-$($way[0]).png"
                    $bitmap = New-Object Drawing.Bitmap $width, $height
                    $g = [Drawing.Graphics]::FromImage($bitmap)
                    $brush = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml($way[2]))
                    try {
                        $g.Clear([Drawing.ColorTranslator]::FromHtml($way[1]))
                        $g.FillRectangle($brush, $x, 0, $width - $x, $height)
                        $bitmap.Save($paper, [Drawing.Imaging.ImageFormat]::Png)
                    } finally { $brush.Dispose(); $g.Dispose(); $bitmap.Dispose() }
                    [KaleoCi.Walls]::Set($paper, 4)
                    Start-Sleep -Seconds 3
                    Show-Dock
                    Write-Host "  the edge is at $x"
                    Write-SignPlaces
                    $script:signsHere = @(Get-DockLines)
                }
                if ($script:lastStep) { Write-StepReads $script:signsHere }
            }
        }
    } catch {
        Write-NotTaken $script:state "$_"
    } finally {
        Reset-Dock
        Set-Content -Path $SettingsFile -Value $script:start -Encoding utf8NoBOM -NoNewline
        Write-Host '::endgroup::'
    }
}
function Test-Beside([string]$Tone) {
    $script:state = "beside-$Tone"
    $script:step = 0
    Write-Host "::group::$script:state"
    try {
        [KaleoCi.Walls]::Set($script:own[$Tone], 4)
        Reset-Looks
        # No taskbar, no icons, no window, for this one picture.
        $bare = @([KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value), (Get-Icons))
        try {
            Step 'wallpaper-alone' {
                (New-Object -ComObject Shell.Application).MinimizeAll()
                Start-Sleep -Seconds 2
                # Last: Windows brings its taskbar back as the windows go.
                $bare | ForEach-Object { [void][KaleoCi.Native]::ShowWindow($_, 0) }
                Start-Sleep -Milliseconds 400
            }
        } finally { $bare | ForEach-Object { [void][KaleoCi.Native]::ShowWindow($_, 8) } }
        Set-Windows
        Step 'desk-windows' { Start-Sleep -Seconds 2 }
        Step-AltTab 'alt-tab-windows'
        Set-Windows
        Edit-Settings { param($s) $s | Add-Member -NotePropertyName shortcuts -NotePropertyValue ([pscustomobject]@{ altTab = $true }) -Force }
        Start-LookDock
        Step 'desk-kaleo' { Show-Dock; Set-Icons }
        Step 'desk-kaleo-dock-away' { Hide-Dock }
        $since = Get-LogLength
        Step-AltTab 'alt-tab-kaleo'
        if (-not ((Read-LogSince $since) -match 'shortcuts: Alt\+Tab shown')) { Write-NotTaken "$script:state alt-tab-kaleo" "the picture has Windows' own Alt+Tab: the dock logged none of its own" }
        Stop-LookDock
        Edit-Settings { param($s) $s.widgets.items | ForEach-Object { $_.x = 24 + 180 * (($_.id - 1) % 2) } }
        Start-LookDock
        Step 'widgets-over-icons' { Show-Dock }
        Stop-LookDock
    } catch { Write-NotTaken "$script:state" "$_" } finally {
        Reset-Dock
        Set-Content -Path $SettingsFile -Value $script:start -Encoding utf8NoBOM -NoNewline
        Write-Host '::endgroup::'
    }
}
# The wallpaper changed in the ways a user or another program has, each with
# the dock on screen: did Kaleo read it again, and after how long (KD-460)?
# Judged by the dock's own log, never by the picture.
function Test-Ways {
    $script:state = 'wallpaper-ways'
    $script:step = 0
    Write-Host "::group::$script:state"
    $read = 'tone: (a new wallpaper|picked|unchanged)'
    $slides = Join-Path $desk 'slides'
    New-Item -ItemType Directory -Force -Path $slides | Out-Null
    foreach ($one in 'light', 'dark') { Copy-Item $script:own[$one] $slides -Force }
    $ways = [ordered]@{
        'nothing changed' = { }
        'a program (IDesktopWallpaper)' = { [KaleoCi.Walls]::Set($script:own.dark, 4) }
        "Explorer's Set as desktop background" = {
            $shell = New-Object -ComObject Shell.Application
            $shell.Namespace((Split-Path $script:own.light)).ParseName((Split-Path $script:own.light -Leaf)).InvokeVerb('setdesktopwallpaper')
        }
        'SystemParametersInfo, told to every window' = { if (-not [KaleoCi.LookDesk]::Wallpaper($script:own.dark)) { throw 'Windows did not take it' } }
        # Windows refuses it for a moment after the slideshow began.
        "a slideshow's next picture" = {
            foreach ($try in 1..20) {
                try { [KaleoCi.Walls]::NextSlide(); return } catch { if ($try -eq 20) { throw }; Start-Sleep -Milliseconds 250 }
            }
        }
    }
    try {
        [KaleoCi.Walls]::Set($script:own.light, 4)
        Start-LookDock
        Show-Dock
        Start-Sleep -Seconds 5
        foreach ($way in $ways.Keys) {
            $script:said = "$way : not tried to its end"
            try {
                if ($way -match 'slideshow') { [KaleoCi.Walls]::SetSlides($slides); Start-Sleep -Seconds 8 }
                $before = [KaleoCi.Walls]::File()
                $since = Get-LogLength
                $watch = [Diagnostics.Stopwatch]::StartNew()
                & $ways[$way]
                $after = $null
                while ($watch.ElapsedMilliseconds -lt 15000) {
                    if ((Read-LogSince $since) -match $read) { $after = $watch.ElapsedMilliseconds; break }
                    Start-Sleep -Milliseconds 50
                }
                $new = [KaleoCi.Walls]::File() -ne $before
                $script:said = "$way : Windows has another picture: $new. Kaleo read it again: $(if ($null -ne $after) { "yes, after $after ms" } else { 'NO, not within 15 s' })"
            } catch { $script:said = "$way : $_" }
            Write-Host "WAY $script:said"
            Add-Content -Path $sheet -Value "WAY $script:said" -Encoding utf8NoBOM
            if ($way -ne 'nothing changed') { Step ($way -replace '[^A-Za-z]+', '-').Trim('-').ToLowerInvariant() { Start-Sleep -Milliseconds 500 } }
            Start-Sleep -Seconds 2
        }
    } catch { Write-NotTaken $script:state "$_" } finally {
        Reset-Dock
        Write-Host '::endgroup::'
    }
}
# --- the start check

$StartSeconds = 60
# Silent for this many asks in a row: it hangs, and the rest of the start
# would show nothing more.
$HangsAfter = 8
function Test-Hangs { @($script:askers | Where-Object { $_.InRow -ge $HangsAfter }).Count -gt 0 }
function Assert-Alive {
    if ($script:run.Process.HasExited) { throw "ENDED: the dock's process ended by itself" }
    if (Test-Hangs) { throw 'HANGS: Kaleo no longer answers' }
}
# One thing done in a start. If it fails while Kaleo still answers, $Else says
# what that means, and the start goes on.
function Invoke-Act([scriptblock]$Do, [scriptblock]$Else) {
    Assert-Alive
    try { & $Do } catch {
        $why = "$_"
        # Long enough for a hang that began during the act to be known as one.
        for ($i = 0; $i -lt 20 -and @($script:askers | Where-Object { $_.InRow -gt 0 }).Count; $i++) { Assert-Alive; Start-Sleep -Milliseconds 500 }
        Assert-Alive
        & $Else $why
    }
}
function Wait-Second([int]$Second) {
    while ($script:since.Elapsed.TotalSeconds -lt $Second) { Assert-Alive; Start-Sleep -Milliseconds 250 }
}
# Every fourth pixel of the dock's place, and the log line that says where
# the Island's surface is.
function Get-Sight {
    $place = Get-DockGlassRect
    if (-not $place) { throw 'the dock has no place on screen' }
    $bitmap = Get-ScreenBitmap $place.Left $place.Top ($place.Right - $place.Left) ($place.Bottom - $place.Top)
    try {
        $seen = [Collections.Generic.List[int]]::new()
        for ($y = 0; $y -lt $bitmap.Height; $y += 4) { for ($x = 0; $x -lt $bitmap.Width; $x += 4) { $seen.Add($bitmap.GetPixel($x, $y).ToArgb()) } }
    } finally { $bitmap.Dispose() }
    return [pscustomobject]@{ Place = "$($place.Left),$($place.Top),$($place.Right),$($place.Bottom)"; Pixels = $seen }
}
function Get-Changed($Before, $After) {
    if ($Before.Place -ne $After.Place) { return 100 }
    $other = 0
    for ($i = 0; $i -lt $Before.Pixels.Count; $i++) { if ($Before.Pixels[$i] -ne $After.Pixels[$i]) { $other++ } }
    return [int](100 * $other / [Math]::Max(1, $Before.Pixels.Count))
}
# The Island opens under a resting hand, is photographed, and closes again
# once the hand is gone.
function Test-Hover([string]$Name) {
    Invoke-Act {
        Hide-Dock
        Open-IslandHover
        Save-Picture "$script:state-$Name"
        $since = Get-LogLength
        Send-PointerAside
        Wait-Until -TimeoutMs 8000 -What 'the Island to close again' -Condition {
            $last = [regex]::Matches((Read-LogSince $since), 'island: surface spans=.* top=(-?\d+) bottom=(-?\d+)') | Select-Object -Last 1
            $last -and [int]$last.Groups[2].Value - [int]$last.Groups[1].Value -le 60 * $script:scale
        } | Out-Null
        Write-Host "  $Name : the Island opened and closed again, $([int]$script:since.Elapsed.TotalSeconds) s after the start"
    } { param($why) Write-NotJudged "$script:state, ${Name}: $why" }
}
# What Windows wrote down of Kaleo, or of its pages, crashing or hanging.
function Get-Crashes([datetime]$Since) {
    @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; StartTime = $Since } -ErrorAction SilentlyContinue |
        Where-Object { $_.ProviderName -in 'Application Error', 'Application Hang', 'Windows Error Reporting', '.NET Runtime' -and $_.Message -match 'kaleo|msedgewebview2' } |
        ForEach-Object { "$($_.ProviderName) $($_.Id): $(("$($_.Message)" -split "`r?`n" | Select-Object -First 2) -join ' ')" })
}
function Stop-ByForce {
    $script:run = $null
    # Its watchdog may start it again, so until none is left.
    foreach ($try in 1..6) {
        $left = @(Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue)
        if (-not $left.Count) { return }
        $left | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 4
    }
    Write-Host '  a dock is still running'
}
function Test-Start($Plan) {
    $script:state = "start-$($Plan.Name)"
    $script:step = 0
    $script:askers = @()
    $script:since = $null
    $faults = $wrong.Count + $unjudged.Count
    $began = Get-Date
    $hung = $false
    Write-Host "::group::$script:state"
    try {
        if ($Plan.LateMusic -and $script:player -and -not $script:player.HasExited) { $script:player.Kill(); $script:player = $null }
        if ($Plan.Bare) { foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) } } else { Set-Windows }
        if ($Plan.Full) { Open-Words '#FAFAF8' '#1C1C20' 'Fieldnote in full size' }
        Send-PointerAside
        Reset-Looks
        $script:startedAt = $at = Get-LogLength
        $script:run = Start-Dock $script:Dock
        $script:since = [Diagnostics.Stopwatch]::StartNew()
        $script:askers = @('Kaleo Dock', 'Kaleo Dock Island', 'Kaleo Dock widgets' | ForEach-Object { [KaleoCi.Asker]::new($_, [uint32]$script:run.Process.Id) })
        Write-Host "  the dock is on screen after $($script:run.AppMs) ms by its own clock, $($script:run.WallMs) ms by this script's"
        if ($script:run.WallMs -gt 20000) { Write-Wrong "$script:state, the dock came only after $($script:run.WallMs) ms" }
        if ($Plan.LateMusic) { Wait-Second 5; Start-Music }
        Invoke-Act {
            Wait-Until -TimeoutMs 20000 -What 'the line "panels ready"' -Condition { Assert-Alive; (Read-LogSince $at) -match 'panels ready' } | Out-Null
        } { param($why) Write-Wrong "$script:state, no panels: $why" }
        $script:before = $null
        Invoke-Act { Show-Dock; Set-Icons; $script:before = Get-Sight; Save-Picture "$script:state-dock"; Write-Looks "$script:state-dock" } { param($why) Write-Wrong "$script:state, the dock at the edge: $why" }
        Invoke-Act {
            $switch = Get-LogLength
            Switch-Scene $Plan.To
            $said = Read-LogSince $switch
            if ($said -notmatch 'scenes: switched to=') { throw 'the log has no "scenes: switched to"' }
            # Over a window in full size the right look stays the same in every
            # Scene (KD-478), so the log owes no line: the picture judges.
            if ($said -notmatch "island: (surface on its way|look )|glass: the dock's look") { Write-Host '  the log has no new look for the dock or the Island, so the picture alone judges' }
            if (-not $script:before) { throw 'the dock was not seen before it' }
            Show-Dock
            $changed = Get-Changed $script:before (Get-Sight)
            Save-Picture "$script:state-to-$($Plan.To)"
            Write-Looks "$script:state-to-$($Plan.To)"
            if ($changed -lt 2) { throw "the dock looks as before ($changed % of it changed)" }
            Write-Host "  to $($Plan.To): $changed % of the dock's place changed, $([int]$script:since.Elapsed.TotalSeconds) s after the start"
        } { param($why) Write-NotJudged "$script:state, the Scene change to $($Plan.To): $why" }
        Test-Hover 'hover'
        # The second one last: a log that stopped before the end has no line of it.
        Wait-Second ($StartSeconds - 12)
        $last = Get-LogLength
        Test-Hover 'last-hover'
        if ("$(Read-LogSince $last)".Trim().Length -eq 0) { Write-Wrong "$script:state, the log stopped: not one line in the last seconds" }
        Wait-Second $StartSeconds
    } catch {
        $hung = "$_" -match '^(HANGS|ENDED)'
        if ($script:run -or $hung) { Write-Wrong "$script:state $(if ($script:since) { "after $([int]$script:since.Elapsed.TotalSeconds) s" }), $_" } else { Write-Wrong "$script:state, it did not start: $_"; $hung = $true }
        Get-Content $script:LogFile -Tail 25 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  log: $("$_".Substring(0, [Math]::Min(260, "$_".Length)))" }
        try { Save-Picture "$script:state-stopped" } catch { Write-Host "  no picture of it: $_" }
    }
    try {
        foreach ($asker in $script:askers) {
            $asker.Stop()
            $silent = $asker.Silent
            Write-Host "  $($asker.Title): asked $($asker.Asked) times, the longest answer $($asker.Longest) ms, silent $($silent.Count) times, not there $($asker.Absent) times"
            if ($silent.Count) { Write-Wrong "$script:state, $($asker.Title) did not answer within a second $($silent.Count) times: $(($silent | Select-Object -First 6) -join ', ')" }
            if (-not $hung -and $asker.Asked -lt $StartSeconds - 15) { Write-NotJudged "$script:state, $($asker.Title): asked only $($asker.Asked) times, its window was not there $($asker.Absent) times" }
        }
        # Before the dock's first show it is start time (ui-stalls.ps1): said,
        # not judged.
        $stalls = @([regex]::Matches((Read-LogSince $script:startedAt), 'ui stall: [^\r\n]+') | ForEach-Object Value)
        $early = @($stalls | Where-Object { $_ -match "before the dock's first show" })
        $early | ForEach-Object { Write-Host "  start time, not judged: $_" }
        $stalls = @($stalls | Where-Object { $_ -notin $early })
        if ($stalls.Count) { Write-Wrong "$script:state, $($stalls.Count) stall(s) in the log: $($stalls[0])" }
        if (-not $hung) {
            try { Stop-LookDock } catch { Write-Wrong "$script:state, Quit: $_"; $hung = $true }
        }
        if ($hung) { Stop-ByForce }
        try { Wait-Until -TimeoutMs 10000 -What "Windows' taskbar" -Condition { Test-TaskbarVisible } | Out-Null }
        catch { Write-Wrong "$script:state, the taskbar did not come back: $_" }
        Start-Sleep -Seconds 1
        foreach ($crash in (Get-Crashes $began)) { Write-Wrong "$script:state, $crash" }
    } finally {
        Close-Words
        # A start that stays in its Scene hands it to the next one.
        if (-not $Plan.Stay -or $hung) { Set-Content -Path $SettingsFile -Value $script:start -Encoding utf8NoBOM -NoNewline }
        Write-Host '::endgroup::'
    }
    if ($hung) { $script:hangs++ }
    $sound = $wrong.Count + $unjudged.Count -eq $faults
    if ($sound) { $script:sound++ }
    Write-Host "START $($Plan.Name): $(if ($sound) { "answered for $StartSeconds s, with a Scene change and two hovers" } elseif ($hung) { 'RED, it hangs, ended or did not quit' } else { 'RED' })"
}
# Each panel once, on a dock that has just started and hides itself: on
# screen within $PanelMs of the press, by the dock's own log. One that waits
# for its page's word until the clock runs out comes a second late, and every
# start above is sound all the same (KD-480).
$PanelMs = 200
# Edit dock over 200 is told, and holds the launch only over 250 (KD-565, the
# core chat for the owner, 2026-12-27).
$EditMs = 250
function Test-Panels {
    $panels = @(
        @{ Kind = 'Control'; Title = 'Kaleo Dock Control Center'; Tile = '^(Ethernet|Wi-Fi|Internet)' }
        @{ Kind = 'Clock'; Title = 'Kaleo Dock clock'; Tile = '^\d{1,2}:\d{2}\b' }
        @{ Kind = 'Search'; Title = 'Kaleo Dock search'; Tile = '^Search$' }
        @{ Kind = 'Notifications'; Title = 'Kaleo Dock notifications'; Tile = '^Notifications(,|$)' }
        @{ Kind = 'Language'; Title = 'Kaleo Dock keyboard'; Tile = '^Keyboard: ' }
        @{ Kind = 'Hidden'; Title = 'Kaleo Dock hidden icons'; Tile = '^Show hidden icons$' }
        @{ Kind = 'Edit'; Title = 'Kaleo Dock Edit dock'; Tile = '' }
    )
    $quick = 0
    $script:panelsCame = @()
    $script:late = 0
    $script:state = 'panels'
    $script:step = 0
    $languages = $null
    Write-Host '::group::panels'
    try {
        if ($script:hangs) { throw 'a start hung, so no panel was opened' }
        Set-StartSettings 'light'
        [KaleoCi.Walls]::Set($script:own.light, 4)
        Set-Windows
        # The language tile is there with two keyboard layouts or more.
        try {
            $languages = Get-WinUserLanguageList
            $two = New-WinUserLanguageList 'en-US'
            $two.Add('de-DE')
            Set-WinUserLanguageList $two -Force -WarningAction SilentlyContinue
        } catch { Write-Host "  no second keyboard layout: $_" }
        Start-LookDock
        # The popups' page loads and the start's own work ends.
        Start-Sleep -Seconds 8
        foreach ($panel in $panels) {
            $name = "panel $($panel.Kind)"
            try {
                Show-Dock
                $at = Get-LogLength
                if ($panel.Tile) {
                    $point = Get-DockPoint $panel.Tile
                    Send-Click $point[0] $point[1]
                } else {
                    $point = Get-DockEmptyPoint
                    [void](Open-ContextMenu $point.X $point.Y)
                    # Not Invoke-MenuItem: it waits for the menu's window to
                    # go, and that same window becomes the panel's.
                    $row = Wait-MenuRow 'Edit dock'
                    $at = Get-LogLength
                    Send-Click ([int]($row.X + $row.Width / 2)) ([int]($row.Y + $row.Height / 2))
                }
            } catch { Write-NotJudged "${name}: it could not be pressed: $_"; Send-Escape; continue }
            try {
                Wait-Until -TimeoutMs 6000 -What "the line that $($panel.Kind) is shown" -Condition { (Read-LogSince $at) -match "panels: shown.* kind=$($panel.Kind)\b" } | Out-Null
                $said = Read-LogSince $at
                $took = [regex]::Match($said, "panels: shown.* kind=$($panel.Kind)\b.*? ms=(\d+)[^\r\n]*")
                if (-not $took.Success) { Write-NotJudged "${name}: its line has no time" }
                else {
                    $ms = [int]$took.Groups[1].Value
                    $script:panelsCame += "$($panel.Kind) $ms"
                    Write-Host "    $($took.Value)"
                    # Without its page's word it stands at a guessed size.
                    $late = if ($said -match 'the UI did not draw the panel in time' -or $said -match "panels: shown.* kind=$($panel.Kind)\b.* page=-1\b") { ', and its page never said that it was drawn, nor how big it is' }
                    $most = if ($panel.Kind -eq 'Edit') { $EditMs } else { $PanelMs }
                    if ($ms -gt $most -or $late) { $script:late++; Write-Wrong "${name}: on screen $ms ms after the press, at most $most$late" }
                    elseif ($ms -gt $PanelMs) { Write-Host "  PANEL $($panel.Kind): on screen $ms ms after the press, over $PanelMs, under $most (KD-565)" }
                    else { Write-Host "  PANEL $($panel.Kind): on screen $ms ms after the press"; $quick++ }
                }
                Wait-Open $panel.Title
                $box = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, $panel.Title))
                Write-Host "  its window is $($box.Right - $box.Left) x $($box.Bottom - $box.Top)"
                Save-Picture "panel-$($panel.Kind.ToLowerInvariant())"
            } catch {
                $script:late++
                Write-Wrong "${name}: it did not come: $_"
                Save-Picture "panel-$($panel.Kind.ToLowerInvariant())-did-not-come"
                (Read-LogSince $at) -split "`n" | Select-Object -Last 40 | ForEach-Object { Write-Host "    $($_.Trim())" }
            }
            Send-Escape
        }
    } catch { Write-NotJudged "the panels: $_" }
    finally {
        Reset-Dock
        if ($languages) { try { Set-WinUserLanguageList $languages -Force -WarningAction SilentlyContinue } catch { Write-Host "  the languages stay as they are: $_" } }
        Write-Host '::endgroup::'
    }
    Write-Host "PANELS: $quick of $($panels.Count) are on screen within $PanelMs ms: $($script:panelsCame -join ', ')."
}
# KD-478: on Auto the dock takes the tone of the window behind it, and keeps
# it. It once came out right and turned to the wallpaper's tone 1.3 s later,
# both ways round. The starts above can't show that: their tone is picked by
# hand. So a dark window full of words on the light wallpaper and a light one
# on the dark, each on a dock that starts under the pointer and on one that
# comes back to it. Judged on the screen from 0.3 s after it is out until
# 4 s: a clear bar is at most $ToneOff from the window's brightness all the
# while (right: 7, turned: 163). A dock that turns and turns back is wrong.
$ToneOff = 60
$InkLeast = 2
$InkMost = 40
function Get-Middle([int]$Left, [int]$Top, [int]$Width, [int]$Height, [int]$Down = 1) {
    $bitmap = Get-ScreenBitmap $Left $Top $Width $Height
    try {
        $all = for ($y = 0; $y -lt $Height; $y += $Down) { for ($x = 0; $x -lt $Width; $x += 4) { $c = $bitmap.GetPixel($x, $y); [int](($c.R + $c.G + $c.B) / 3) } }
    } finally { $bitmap.Dispose() }
    $sorted = @($all | Sort-Object)
    return $sorted[[int]($sorted.Count / 2)]
}
# The bar where it draws nothing: its top margin, between its round ends.
function Get-Margin {
    $glass = Get-DockGlassRect
    if (-not $glass) { throw 'the dock has no place on screen' }
    $inset = [int](24 * $script:scale)
    $width = $glass.Right - $glass.Left - 2 * $inset
    if ($width -lt 100) { throw "the dock is only $($glass.Right - $glass.Left) px wide" }
    return [pscustomobject]@{ Left = $glass.Left + $inset; Top = $glass.Top; Width = $width }
}
function Get-Bar($Margin) { Get-Middle $Margin.Left ($Margin.Top + 3) $Margin.Width 5 }
# At the edge below the tray, where no app's preview opens over the dock.
function Send-PointerBelowTray {
    Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) * 0.77)) ([KaleoCi.Native]::GetSystemMetrics(1) - 1)
}
function Write-DockLines([long]$Since) {
    (Read-LogSince $Since) -split "`r?`n" | Where-Object { $_ -match "tone: |glass: the dock's look|dock: read |another window is behind|startup dock_visible_ms|step=`"(drawn_on_screen|taskbar_hidden)|dock pointer" } | ForEach-Object { Write-Host "    $("$_".Trim())" }
}
# The dock's texts in its own ink over the window: a bar in the window's
# colour says nothing of them. The page's words are light on dark as well, so
# only ink counts that isn't there once the dock is away. Then how it reads.
function Get-DockTexts {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    # Windows is told of the buttons a while after they are drawn.
    for ($i = 0; $i -lt 10; $i++) {
        if ($i) { Start-Sleep -Milliseconds 500 }
        $all = @([Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.BoundingRectangle.Width -gt 0 })
        if ($all | Where-Object { $_.Current.Name -match '^\d{1,2}:\d{2}\b' }) { if ($all | Where-Object { $_.Current.Name -match '^Search$' }) { break } }
    }
    # The song stands left of its Pause, 19 to 91 DIP from its middle.
    foreach ($sign in @('search', '^Search$', 3, 0.15, 0.85), @('song', '^(Pause|Play)$', 4.5), @('arrow', '^Show hidden icons$', 3, 0.15, 0.85), @('tray letter', 'mirror', 4.5, 0.25, 0.75), @('language', '^Keyboard: ', 4.5, 0.1, 0.9), @('network', '^(Ethernet|Wi-Fi|Internet)', 4.5, 0.1, 0.9), @('time', '^\d{1,2}:\d{2}\b', 4.5, 0.05, 0.56), @('date', '^\d{1,2}:\d{2}\b', 4.5, 0.64, 0.95)) {
        # The runner's one icon of another app has no picture, so its letter
        # stands there; it is found by its class, its name is the app's.
        $one = $all | Where-Object { $(if ($sign[0] -eq 'tray letter') { $_.Current.ClassName } else { $_.Current.Name }) -match $sign[1] } | Select-Object -First 1
        # Night's own dock has no song. A machine that took no second
        # keyboard has no language tile: the list of signs shows it.
        if (-not $one -and $sign[0] -in 'song', 'tray letter', 'language') { continue }
        if (-not $one) { throw "$($sign[0]) is not in the dock" }
        $at = $one.Current.BoundingRectangle
        # With an input language beside it a narrow dock leaves the date out.
        if ($sign[0] -eq 'date' -and $at.Width -lt 120 * $script:scale) { continue }
        $part = if ($sign[0] -eq 'song') { [Drawing.Rectangle]::new([int]($at.Left + $at.Width / 2 - 91 * $script:scale), [int]($at.Top + $at.Height / 2 - 14 * $script:scale), [int](72 * $script:scale), [int](28 * $script:scale)) }
        else { [Drawing.Rectangle]::new([int]($at.Left + $sign[3] * $at.Width), [int]($at.Top + 0.15 * $at.Height), [int](($sign[4] - $sign[3]) * $at.Width), [int](0.7 * $at.Height)) }
        [pscustomobject]@{ Name = $sign[0]; Limit = $sign[2]; Part = $part }
    }
}
# $With and $Without: the pictures with the dock and without it. True when
# every sign and text is right.
function Test-Ink([string]$Name, $Texts, [string]$With, [string]$Without, [string]$Tone, [string]$Over) {
    $light = $Tone -eq 'dark'
    $right = $true
    foreach ($one in $Texts) {
        $pictures = @((Get-Bytes $With $one.Part), (Get-Bytes $Without $one.Part))
        $is = [KaleoCi.Bars]::Own($pictures[0], $pictures[1], $one.Part.Width, $one.Part.Height, $light)
        $line = "${Name}: $($one.Name) has $([Math]::Round($is[0], 1)) % of its place in $(if ($light) { 'light' } else { 'dark' }) ink of its own"
        # Letters fill a fifth of it at most; more is a tile of that tone.
        if ($is[0] -lt $InkLeast -or $is[0] -gt $InkMost) {
            $other = [KaleoCi.Bars]::Own($pictures[0], $pictures[1], $one.Part.Width, $one.Part.Height, -not $light)
            $reads = $other[0] -ge $InkLeast -and $other[0] -le $InkMost -and $other[1] -ge $one.Limit
            Write-Wrong "INK $line ($InkLeast to $InkMost), over ${Over}: $(if ($reads) { "it is in the other tone's, and reads at $([Math]::Round($other[1], 1)) to 1" } else { 'it does not read' }) (KD-478)"
            $right = $false
            continue
        }
        $line = "$line, $([Math]::Round($is[1], 1)) to 1, $([Math]::Round($is[2], 1)) at its worst tenth, over $Over (limit $($one.Limit))"
        if ($is[1] -ge $one.Limit) { Write-Host "  INK $line" } else { Write-Wrong "INK $line (KD-478)"; $right = $false }
    }
    return $right
}
# Leaves the dock away.
# Whether Start stands on a square of its own (KD-530): the bar's colour just
# inside its place against the bar's right of the search sign, at most 1.3 to
# 1. Only over the wallpaper: over a window the bar isn't one colour.
function Test-StartSquare([string]$Name, [string]$Picture) {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $all = @([Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button))
    $start = $all | Where-Object { $_.Current.Name -eq 'Start' } | Select-Object -First 1
    $search = $all | Where-Object { $_.Current.Name -eq 'Search' } | Select-Object -First 1
    if (-not $start -or -not $search) { Write-NotJudged "START ${Name}: the dock has no Start or no Search (KD-530)"; return $false }
    $s = $start.Current.BoundingRectangle
    $n = $search.Current.BoundingRectangle
    $row = [int]($s.Top + $s.Height / 2 - 6 * $script:scale)
    $six = [int](5 * $script:scale)
    $inside = [KaleoCi.Bars]::Ground((Get-Bytes $Picture ([Drawing.Rectangle]::new([int]($s.Left + 0.06 * $s.Width), $row, $six, [int](12 * $script:scale)))))
    $beside = [KaleoCi.Bars]::Ground((Get-Bytes $Picture ([Drawing.Rectangle]::new([int]($n.Right + 2 * $script:scale), $row, $six, [int](12 * $script:scale)))))
    $is = [Math]::Round([KaleoCi.Bars]::Contrast($inside, $beside), 2)
    $line = "START ${Name}: the bar is $is to 1 between Start's own place and beside it (at most 1.3)"
    if ($is -le 1.3) { Write-Host "  $line"; return $true }
    Write-Wrong "$line (KD-530)"
    return $false
}
# KD-563, decided for the owner on 27 December: a sign has a patch only where
# something lies right behind that sign, also while a window lies under
# another part of the dock. By the app's own line, as a patch in the bar's
# colour can't be seen on a plain wallpaper: which signs have one, and which
# of them stand away from every window. Only for a dock that never hides, on
# Auto: no desktop icon lies behind it then, and a tone picked by hand has a
# pill of its own there (KD-484).
function Write-LonePatches([string]$Name, [object[]]$Windows) {
    $said = [regex]::Matches((Read-LogSince $script:startedAt), "glass: behind the dock's texts strengths=\[([\d, ]*)\](?:.*?\bat=\[([-\d, ]*)\])?") | Select-Object -Last 1
    $strengths = @(if ($said) { $said.Groups[1].Value -split ', *' | Where-Object { $_ } | ForEach-Object { [int]$_ } })
    $places = @(if ($said) { $said.Groups[2].Value -split ', *' | Where-Object { $_ } | ForEach-Object { [int]$_ } })
    # The app writes the line when it changes: none yet, none has one.
    if (-not $said -and -not $Windows.Count) { Write-Host "  LONE PATCH ${Name}: no sign has a patch, nor had one since the start"; return }
    if (-not $strengths.Count -or $strengths.Count -ne $places.Count) { Write-NotJudged "LONE PATCH ${Name}: the log doesn't tell which signs have a patch (KD-563)"; return }
    # The widest, the time, reaches about 45 DIP to either side.
    $near = 60 * $script:scale
    $lone = @()
    $over = @()
    for ($i = 0; $i -lt $places.Count; $i++) {
        $x = $places[$i]
        $by = @($Windows | Where-Object { $x -gt $_.Left - $near -and $x -lt $_.Right + $near })
        if ($by.Count) { if ($x -ge $by[0].Left -and $x -le $by[0].Right) { $over += "${x}: $($strengths[$i])" } } elseif ($strengths[$i]) { $lone += "${x}: $($strengths[$i])" }
    }
    $line = "LONE PATCH ${Name}: $($lone.Count) signs have a patch with only the wallpaper behind them$(if ($lone.Count) { " (at x and percent: $($lone -join ', '))" }); over the window: $(if ($over.Count) { $over -join ', ' } else { 'none' })"
    if ($lone.Count) { Write-Wrong "$line (KD-563)" } else { Write-Host "  $line" }
}
# Where each sign's patch can be measured, while the dock is there.
function Get-PatchPlaces {
    $glass = Get-DockGlassRect
    $start = Get-DockPoint '^Start$'
    $at = @([pscustomobject]@{ Name = 'Start'; X = [int]$start[0]; Y = [int]$start[1]; Half = [int](13 * $script:scale) })
    foreach ($one in Get-DockTexts) {
        $half = switch ($one.Name) { 'search' { 11 * $script:scale } 'arrow' { 11 * $script:scale } 'tray letter' { 8 * $script:scale } 'time' { $one.Part.Width / 2 + 2 * $script:scale } default { 0 } }
        # The others have a tile of their own.
        if ($half) { $at += [pscustomobject]@{ Name = $one.Name; X = [int]($one.Part.Left + $one.Part.Width / 2); Y = [int]($one.Part.Top + $one.Part.Height / 2); Half = [int]$half } }
    }
    [pscustomobject]@{ Top = $glass.Top; Bottom = $glass.Bottom; Signs = $at }
}
# A patch has the bar's own colour at its place and isn't to be seen: beside
# the sign the bar has to be as it is right under its upper rim or right over
# its lower one, at most 1.3 to 1. Two sound rounds gave 1.10 at most, white
# blotches at a window's other end 1.9 and grey ones over Settings 1.5 (run
# 52104804308). On Auto alone: a tone picked by hand has tiles there.
function Write-Smudges([string]$Name, $Places, [string]$Picture) {
    $said = @()
    $most = 0.0
    foreach ($one in $Places.Signs) {
        $four = [int](4 * $script:scale)
        $ten = [int](10 * $script:scale)
        # Wider than the sign: a window's words may run through a row.
        $wide = [int](40 * $script:scale)
        $from = [Math]::Max([int](50 * $script:scale), $one.X - $one.Half - $wide)
        $sides = foreach ($x in ($one.X - $one.Half - $four), ($one.X + $one.Half)) { , [KaleoCi.Bars]::Ground((Get-Bytes $Picture ([Drawing.Rectangle]::new($x, $one.Y - $ten, $four, 2 * $ten)))) }
        $rows = foreach ($y in ($Places.Top + 3), ($Places.Bottom - 3 - $four)) { , [KaleoCi.Bars]::Ground((Get-Bytes $Picture ([Drawing.Rectangle]::new($from, $y, $one.X + $one.Half + $wide - $from, $four)))) }
        # One side can lie at a tile or an edge: the nearer row of either.
        $is = ($sides | ForEach-Object { $side = $_; ($rows | ForEach-Object { [KaleoCi.Bars]::Contrast($side, $_) } | Measure-Object -Minimum).Minimum } | Measure-Object -Minimum).Minimum
        $most = [Math]::Max($most, $is)
        $said += "$($one.Name) $([Math]::Round($is, 2))"
    }
    $line = "PATCH ${Name}: beside each sign against the bar above and below it: $($said -join ', ') to 1 (at most 1.3)"
    # Kaleo's own Settings under the left end: known, and no mend a day before
    # the build to sell (KD Tester, 2026-12-27).
    $is = if ($Name -match 'settings-under-left-') { "KD-563's rest, after launch" } else { 'KD-563' }
    if ($most -gt 1.3) { Write-Wrong "$line ($is)" } else { Write-Host "  $line" }
}
# KD-571: the Island after a start, its song and artist in each picture given.
# One start of 28 left them pale on a light page for good, and the artist
# couldn't be found at all, which is as red as one that is faint.
function Write-StartIsland([string]$Name, [string[]]$Pictures) {
    try {
        $faces = @(Get-Faces 'Kaleo Dock Island' | Where-Object Kind -eq 'Text')
        Save-Without "$Name-no-island" @('Kaleo Dock Island')
        foreach ($picture in $Pictures) { Write-Faces "$picture, the Island (KD-571)" $faces $picture "$Name-no-island" -EveryOne }
    } catch { Write-NotJudged "the Island after ${Name}: $_ (KD-571)" }
}
function Test-DockInk([string]$Name, [string]$Tone, [string]$Over = "the $Tone window") {
    $texts = @(Get-DockTexts)
    Save-Picture "$Name-ink"
    # While the dock is there: away, its Start is past the screen's edge.
    if ($Over -eq 'the bare desk') { [void](Test-StartSquare $Name "$Name-ink") }
    Hide-Dock
    Save-Picture "$Name-without"
    return Test-Ink $Name $texts "$Name-ink" "$Name-without" $Tone $Over
}
# In the round: the window's own tone on Auto, else the picked one.
function Test-RoundInk([string]$Window) {
    $name = $script:lastStep
    if (-not $name) { Write-NotJudged "$script:state, the dock's texts over a $Window window: their picture was not taken"; return }
    try { [void](Test-DockInk $name $(if ($script:picked -eq 'auto') { $Window } else { $script:picked }) "a $Window window, on $script:picked") }
    catch { Write-NotJudged "$name, the dock's texts over a $Window window: $_" }
}
# How the texts read in whichever ink they have, one line each: a dock may
# keep its tone over another window as long as its letters read. $Cut gives
# the pixels of a place, with the dock ($true) and without it ($false).
function Get-Reads($Texts, [scriptblock]$Cut) {
    foreach ($one in $Texts) {
        $pictures = @((& $Cut $true $one.Part), (& $Cut $false $one.Part))
        $best = $null
        foreach ($tone in 'dark', 'light') {
            $is = [KaleoCi.Bars]::Own($pictures[0], $pictures[1], $one.Part.Width, $one.Part.Height, $tone -eq 'dark')
            if ($is[0] -lt $InkLeast -or $is[0] -gt $InkMost) { continue }
            if (-not $best -or $is[1] -gt $best.Contrast) { $best = [pscustomobject]@{ Name = $one.Name; Limit = $one.Limit; Tone = $tone; Contrast = [Math]::Round($is[1], 1) } }
        }
        if ($best) { $best } else { [pscustomobject]@{ Name = $one.Name; Limit = $one.Limit; Tone = 'none'; Contrast = 1.0 } }
    }
}
# The song and the date have two lines, and a window can end between them.
function Get-DockLines {
    foreach ($one in Get-DockTexts) {
        if ($one.Name -notin 'song', 'date', 'language') { $one; continue }
        $half = [int]($one.Part.Height / 2)
        $names = switch ($one.Name) { 'song' { 'song', 'artist' } 'date' { 'day', 'date' } 'language' { 'language', 'keyboard' } }
        [pscustomobject]@{ Name = $names[0]; Limit = $one.Limit; Part = [Drawing.Rectangle]::new($one.Part.Left, $one.Part.Top, $one.Part.Width, $half) }
        [pscustomobject]@{ Name = $names[1]; Limit = $one.Limit; Part = [Drawing.Rectangle]::new($one.Part.Left, $one.Part.Top + $half, $one.Part.Width, $one.Part.Height - $half) }
    }
}
# The desk without the dock's window, whatever its settings say: Windows
# hides it for the picture and shows it again, and the app isn't asked.
function Save-WithoutDock([string]$Name) {
    $dock = Get-Dock
    [void][KaleoCi.Native]::ShowWindow($dock, 0)
    try { Start-Sleep -Milliseconds 500; Save-Picture $Name } finally { [void][KaleoCi.Native]::ShowWindow($dock, 8); Start-Sleep -Milliseconds 300 }
}
# One line of numbers for the lines of the dock in two pictures. Red where
# one of them does not read, in whichever ink.
function Write-Reads([string]$Name, $Texts, [string]$With, [string]$Without, [string]$Number, [scriptblock]$Note = { '' }, [switch]$Twice, [switch]$OverWords) {
    $reads = @(Get-Reads $Texts { param($there, $part) , (Get-Bytes $(if ($there) { $With } else { $Without }) $part) })
    # Get-Reads judges, the letters as they are drawn with their soft edges
    # (KD Tester, 2026-12-27). The lines' own colour stands beside it as a
    # help. Where the first says about 1 for a sign that the second can see, it
    # found no ink, and the sign is NOT JUDGED with both: the picture decides.
    $apart = @()
    if ($Twice) {
        $second = @{}
        foreach ($one in $reads) {
            $part = ($Texts | Where-Object Name -eq $one.Name | Select-Object -First 1).Part
            $by = @([KaleoCi.Bars]::Lines((Get-Bytes $With $part), (Get-Bytes $Without $part), $part.Width, $part.Height) | ForEach-Object { $_[3] } | Sort-Object -Descending:($one.Limit -eq 3))
            $second[$one.Name] = if ($by.Count) { [Math]::Round($by[0], 1) } else { 1.0 }
        }
        $apart = @($reads | Where-Object { $_.Contrast -le 1.3 -and $second[$_.Name] -ge $_.Limit })
        Write-Host "    by the letters' own colour: $(($reads | ForEach-Object { "$($_.Name) $($second[$_.Name])" }) -join ', ')"
    }
    $said = @($reads | ForEach-Object { $one = $_; "$($one.Name) $($one.Contrast)$(& $Note ($Texts | Where-Object Name -eq $one.Name).Part)" }) -join ', '
    $faint = @($reads | Where-Object { $_.Contrast -lt $_.Limit -and $_ -notin $apart } | ForEach-Object Name)
    if ($apart.Count) { Write-NotJudged "READS ${Name}: no ink found in a sign that is there: $(($apart | ForEach-Object { "$($_.Name) $($_.Contrast) and $($second[$_.Name])" }) -join ', ') to 1 (limit 4.5, signs 3, $Number)" }
    if ($faint.Count) { Write-Wrong "READS ${Name}: $($faint -join ', ') $(if ($faint.Count -eq 1) { 'does' } else { 'do' }) not read; $said to 1 (limit 4.5, signs 3, $Number)" }
    elseif (-not $apart.Count) { Write-Host "  READS ${Name}: $said to 1 (limit 4.5, signs 3)" }
    # Letters that read by their contrast are still lost among the words of
    # the window behind: those may stand out at most 1.3 to 1 there. Over a
    # window's words 1.29 was the most with the patches, 1.54 the least
    # without them (run 52077271063).
    if (-not $OverWords) { return }
    $words = @($Texts | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Stands = [Math]::Round([KaleoCi.Bars]::Through((Get-Bytes $With $_.Part), (Get-Bytes $Without $_.Part)), 2) } } | Where-Object Stands -gt 0)
    if (-not $words.Count) { return }
    # Where a window ends within a sign's place the bar shows that edge, soft
    # or not: that is no word (run 52094258497). Such a place has another
    # ground along one of its four sides than in all.
    $edges = @($Texts | Where-Object {
            $p = $_.Part
            $w = [int][Math]::Max(2, $p.Width / 8)
            $h = [int][Math]::Max(2, $p.Height / 8)
            $of = @(@(
                    $p
                    [Drawing.Rectangle]::new($p.Left, $p.Top, $p.Width, $h)
                    [Drawing.Rectangle]::new($p.Left, $p.Bottom - $h, $p.Width, $h)
                    [Drawing.Rectangle]::new($p.Left, $p.Top, $w, $p.Height)
                    [Drawing.Rectangle]::new($p.Right - $w, $p.Top, $w, $p.Height)
                ) | ForEach-Object { [KaleoCi.Bars]::Ground((Get-Bytes $Without $_))[1] })
            @($of | Where-Object { [Math]::Abs($_ - $of[0]) -gt 60 }).Count -gt 0
        } | ForEach-Object Name)
    if ($edges.Count) { Write-Host "    a window's edge runs through the place of $($edges -join ', '): what stands out there is no word" }
    $loud = @($words | Where-Object { $_.Stands -gt 1.3 -and $_.Name -notin $edges })
    $all = ($words | ForEach-Object { "$($_.Name) $($_.Stands)" }) -join ', '
    if ($loud.Count) { Write-Wrong "BEHIND ${Name}: the window's words stand out around $(($loud | ForEach-Object Name) -join ', '); $all to 1 (at most 1.3, $Number)" } else { Write-Host "  BEHIND ${Name}: $all to 1 (at most 1.3)" }
}
# A whole picture's pixels, to cut many places out of.
function Get-Whole([string]$Name) { , (Get-Bytes $Name ([Drawing.Rectangle]::new(0, 0, [KaleoCi.Native]::GetSystemMetrics(0), [KaleoCi.Native]::GetSystemMetrics(1)))) }
# The desk without some of Kaleo's windows: Windows hides them for the
# picture and shows them again, and the app isn't asked.
function Save-Without([string]$Name, [string[]]$Titles) {
    $hidden = @($Titles | ForEach-Object { [KaleoCi.Native]::FindWindowW([NullString]::Value, $_) } | Where-Object { $_ -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($_) })
    foreach ($one in $hidden) { [void][KaleoCi.Native]::ShowWindow($one, 0) }
    try { Start-Sleep -Milliseconds 500; Save-Picture $Name } finally {
        foreach ($one in $hidden) { [void][KaleoCi.Native]::ShowWindow($one, 8) }
        Start-Sleep -Milliseconds 300
    }
}
# Every text that a window of Kaleo's tells Windows about, and where it is:
# plain texts, and the buttons with a name, whose words are in the button.
function Get-Faces([string]$Title) {
    $all = @(Get-AllFaces $Title)
    # A text whose place holds two others is a name for the whole of them,
    # said to a screen reader and not drawn (the Island's pill).
    foreach ($one in $all) {
        $holds = @($all | Where-Object { $_ -ne $one -and $_.Left -ge $one.Left -and $_.Right -le $one.Right -and $_.Top -ge $one.Top -and $_.Bottom -le $one.Bottom }).Count
        if ($one.Kind -eq 'Text' -and $holds -ge 2) { continue }
        # The Island's song is a button too: that name is said, and what it
        # shows has texts of its own.
        if ($one.Name -match '^Music, ') { continue }
        $one
    }
}
function Get-AllFaces([string]$Title) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
    if ($hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)) { throw "$Title is not on screen" }
    $kinds = [Windows.Automation.OrCondition]::new(@([Windows.Automation.ControlType]::Text, [Windows.Automation.ControlType]::Button, [Windows.Automation.ControlType]::MenuItem, [Windows.Automation.ControlType]::RadioButton, [Windows.Automation.ControlType]::Edit, [Windows.Automation.ControlType]::ListItem, [Windows.Automation.ControlType]::CheckBox, [Windows.Automation.ControlType]::TabItem | ForEach-Object { [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, $_) }))
    $words = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Text)
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $high = [KaleoCi.Native]::GetSystemMetrics(1)
    $low = (Get-WindowRect $hwnd).Bottom - 2
    foreach ($one in [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $kinds)) {
        $its = $one.Current
        $r = $its.BoundingRectangle
        if ($r.IsEmpty -or $its.IsOffscreen -or -not "$($its.Name)".Trim() -or $r.Height -lt 9 -or $r.Width -lt 5) { continue }
        if ($r.Left -lt 0 -or $r.Top -lt 0 -or $r.Right -gt $wide -or $r.Bottom -gt $high) { continue }
        $kind = $its.ControlType.ProgrammaticName -replace 'ControlType\.'
        # A row with texts of its own is told by those.
        if ($kind -eq 'ListItem' -and $one.FindFirst([Windows.Automation.TreeScope]::Descendants, $words)) { continue }
        # A field shows its hint, a text like another.
        if ($kind -in 'Edit', 'ListItem', 'TabItem') { $kind = 'Text' }
        # A preview and an app's tile in search are named by a line of words
        # above or below a picture: that line is the text.
        if ($kind -eq 'Button' -and $Title -eq 'Kaleo Dock previews' -and $its.Name -match '^Show ') {
            [pscustomobject]@{ Name = $its.Name; Kind = 'Text'; Left = [int]($r.Left + 32 * $script:scale); Top = [int]($r.Top + 8 * $script:scale); Right = [int]($r.Right - 8 * $script:scale); Bottom = [int]($r.Top + 28 * $script:scale) }
            continue
        }
        # So is a window's card in Alt+Tab: its picture shows the window's own
        # words, which are not Kaleo's.
        if ($Title -eq 'Kaleo Dock switcher' -and $r.Height -gt 60 * $script:scale) {
            [pscustomobject]@{ Name = $its.Name; Kind = 'Text'; Left = [int]($r.Left + 36 * $script:scale); Top = [int]($r.Top + 8 * $script:scale); Right = [int]($r.Right - 8 * $script:scale); Bottom = [int]($r.Top + 28 * $script:scale) }
            continue
        }
        # A row that the window's lower end cuts is read once it is scrolled up.
        if ($Title -eq 'Kaleo Dock settings' -and $r.Bottom -ge $low) { continue }
        if ($Title -eq 'Kaleo Dock search' -and $its.Name -match ', App' -and [Math]::Abs($r.Height - 80 * $script:scale) -le 3) {
            [pscustomobject]@{ Name = $its.Name; Kind = 'Text'; Left = [int]$r.Left + 4; Top = [int]($r.Top + 50 * $script:scale); Right = [int]$r.Right - 4; Bottom = [int]($r.Bottom - 6 * $script:scale) }
            continue
        }
        # An empty sticky note is a field or a button as large as the note,
        # its hint one line a little below the middle.
        if ($its.Name -eq 'Write a note' -and $r.Height -gt 60 * $script:scale) {
            [pscustomobject]@{ Name = $its.Name; Kind = 'Text'; Left = [int]($r.Left + 0.2 * $r.Width); Top = [int]($r.Top + 0.51 * $r.Height); Right = [int]($r.Right - 0.2 * $r.Width); Bottom = [int]($r.Top + 0.68 * $r.Height) }
            continue
        }
        # A button's round corners are not its words.
        $in = if ($kind -eq 'Text') { 0 } else { [int](0.15 * [Math]::Min($r.Width, $r.Height)) }
        [pscustomobject]@{ Name = $its.Name; Kind = $kind; Left = [int][Math]::Floor($r.Left) + $in; Top = [int][Math]::Floor($r.Top) + $in; Right = [int][Math]::Ceiling($r.Right) - $in; Bottom = [int][Math]::Ceiling($r.Bottom) - $in; Off = $kind -ne 'Text' -and -not $its.IsEnabled }
    }
}
# How every text of a surface reads in a picture, each line of it by its own
# ink, whatever its colour, against what is right beside its strokes. 4.5 to
# 1, 3 for letters from 24 DIP on and for a button (its sign counts too, so
# between 3 and 4.5 it is said and not judged). $NoVerdict: the surface has a
# blur on a real card and none here.
# The texts of the step just taken, against the same place without the dock.
function Write-StepReads($Texts) {
    $name = $script:lastStep
    try {
        if (-not $name) { throw 'its picture was not taken' }
        # Windows is told of them later than they are drawn, twice in 42 cells
        # not at once (run 52130346364).
        $told = [Diagnostics.Stopwatch]::StartNew()
        while (-not @($Texts).Count -and $told.ElapsedMilliseconds -lt 6000) { Start-Sleep -Milliseconds 300; $Texts = @(Get-DockLines) }
        if (-not @($Texts).Count) { throw 'the dock tells Windows of no text' }
        Save-WithoutDock "$name-without"
        Write-Reads $name $Texts $name "$name-without" 'the launch table' -Twice
    } catch { Write-NotJudged "$script:state, the texts: $_" }
}
function Write-Faces([string]$Name, $Faces, [string]$With, [string]$Without, [switch]$NoVerdict, [switch]$EveryOne) {
    if (-not @($Faces).Count) { Write-NotJudged "FACES ${Name}: it tells Windows of no text"; return }
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $there = Get-Whole $With
    $away = Get-Whole $Without
    $reads = [Collections.Generic.List[object]]::new()
    $unseen = @()
    # KD-564: the worst 8 pixels along each text, beside its figure as a line.
    $seams = @()
    foreach ($one in $Faces) {
        $lines = [KaleoCi.Bars]::Lines((Get-Cut $there $wide $one), (Get-Cut $away $wide $one), $one.Right - $one.Left, $one.Bottom - $one.Top)
        # Letters never cover half of their line: that is a panel's edge or
        # what lies beside it, where the text's box is taller than its panel
        # (the analog clock's 9:41 in run 52089326997).
        $letters = @($lines | Where-Object { $_[2] -le 50 })
        if ($letters.Count) { $lines = $letters }
        # A big number fills its box: its ink is taken for the ground, and a
        # bright spot above it for a line of its own ('0', '20' and '50' at
        # 1.1 to 1.3 in run 52183716269, plain and dark in the pictures; lane
        # 4's mend). A number is one line, the tallest.
        if ($one.Kind -eq 'Text' -and $one.Name -match '^\d{1,3}$' -and $lines.Count -gt 1) {
            $tall = $lines | Sort-Object { $_[1] } -Descending | Select-Object -First 1
            if ($tall[1] -ge 18 * $script:scale) { $lines = @(, $tall) }
        }
        if (-not $lines.Count) { $unseen += $one.Name; continue }
        # A text's worst line; a button's words or sign are what stands out
        # most in it, not a rim. The letters as they are drawn judge, soft
        # edges and all, as in the dock; their own colour is a help beside it.
        $worst = $lines | Sort-Object { $_[9] } -Descending:($one.Kind -ne 'Text') | Select-Object -First 1
        # Words on a button are a text as any other: 3 is for one that is a
        # sign, no wider than high.
        $sign = $one.Kind -ne 'Text' -and $one.Right - $one.Left -lt 1.6 * ($one.Bottom - $one.Top)
        # Switched off: 3 too, decided for the owner on 27 December (KD-546). A
        # text in such a button is told on its own as well.
        $off = $one.Off -or @($Faces | Where-Object { $_.Off -and $_.Left -le $one.Left + 2 -and $_.Right -ge $one.Right - 2 -and $_.Top -le $one.Top + 2 -and $_.Bottom -ge $one.Bottom - 2 }).Count -gt 0
        $limit = if ($sign -or $off -or $worst[1] -ge 22 * $script:scale) { 3 } else { 4.5 }
        # Its letters may lie on something of their own colour that a box
        # hides, a white i on a white document: then they count as that. Where
        # what lies behind is known not to show, all that stands out is its own.
        if ($worst[9] -lt $limit) {
            $shows = [KaleoCi.Bars]::Through((Get-Cut $there $wide $one), (Get-Cut $away $wide $one))
            if ($shows -gt 0 -and $shows -le 1.3) {
                $again = [KaleoCi.Bars]::Lines((Get-Cut $there $wide $one), [byte[]]::new(4 * ($one.Right - $one.Left) * ($one.Bottom - $one.Top)), $one.Right - $one.Left, $one.Bottom - $one.Top)
                $letters = @($again | Where-Object { $_[2] -le 50 })
                if ($letters.Count) { $again = $letters }
                if ($again.Count) { $worst = $again | Sort-Object { $_[9] } -Descending:($one.Kind -ne 'Text') | Select-Object -First 1 }
            }
        }
        # A button's or a row's box has its sign and more in it.
        if ($one.Kind -eq 'Text') {
            $low = $null
            foreach ($line in $lines) {
                $piece = [KaleoCi.Bars]::Pieces((Get-Cut $there $wide $one), (Get-Cut $away $wide $one), $one.Right - $one.Left, $one.Bottom - $one.Top, [int]$line[0], [int]$line[1], [double[]]($line[6], $line[7], $line[8]), 8)
                if ($piece -and (-not $low -or $piece[0] -lt $low[0])) { $low = $piece }
            }
            # Not where what lies behind isn't known, and not a tenth or so.
            if ($low -and $low[2] -le 3 -and $low[0] -lt $limit -and $worst[9] - $low[0] -ge 0.2 -and $worst[9] -ge $limit) { $seams += [pscustomobject]@{ Name = $one.Name; Contrast = $low[0]; Line = $worst[9]; X = $one.Left + $low[1]; Miss = $low[2] } }
        }
        $reads.Add([pscustomobject]@{ Name = $one.Name; Kind = $one.Kind; Top = $one.Top; Left = $one.Left; Limit = $limit; Contrast = [Math]::Round($worst[9], 1); Own = [Math]::Round($worst[3], 1); Ink = ('#{0:X2}{1:X2}{2:X2}' -f [int]$worst[6], [int]$worst[7], [int]$worst[8]) })
    }
    if ($null -ne $script:collect) { foreach ($one in $reads) { $script:collect.Add([pscustomobject]@{ Of = $Name; Read = $one }) } }
    # A calendar's days: a single thin 1 has too few pixels to tell by, so a
    # row of them is read as one, by its middle day. One whose own colour is
    # too near its ground stays on its own.
    $days = @($reads | Where-Object { $_.Name -match '^\d{1,2}$' -and $_.Own -ge $_.Limit })
    foreach ($row in $days | Group-Object Top | Where-Object Count -ge 5) {
        $its = @($row.Group | Sort-Object Contrast)
        foreach ($day in $its) { [void]$reads.Remove($day) }
        $middle = $its[[int][Math]::Floor($its.Count / 2)]
        $middle.Name = "the days $(($row.Group | ForEach-Object { $_.Name }) -join ' ')"
        $reads.Add($middle)
    }
    $say = { param($Of) @($Of | Sort-Object Contrast | ForEach-Object { "'$($_.Name.Substring(0, [Math]::Min(28, $_.Name.Length)))' $($_.Contrast) ($($_.Own) by its own colour, $($_.Ink))" }) -join ', ' }
    $faint = @($reads | Where-Object { $_.Contrast -lt $_.Limit })
    $between = @($reads | Where-Object { $_.Limit -eq 3 -and $_.Contrast -ge 3 -and $_.Contrast -lt 4.5 })
    $texts = @($reads | Where-Object Kind -eq 'Text')
    $said = "${Name}: $($reads.Count) texts, the lowest $(& $say @($reads | Sort-Object Contrast | Select-Object -First 3))"
    if (-not $reads.Count) { Write-NotJudged "FACES ${Name}: none of its $(@($Faces).Count) texts stands out from what is behind it" }
    elseif ($EveryOne -and $unseen.Count) { Write-Wrong "FACES ${Name}: $($unseen -join ', ') can't be told from what is behind it; the others: $(& $say $reads) to 1" }
    elseif ($NoVerdict) { Write-Host "  FACES $said (no blur here, a number and no verdict)" }
    elseif ($faint.Count) { Write-Wrong "FACES ${Name}: $($faint.Count) of $($reads.Count) texts don't read: $(& $say $faint) to 1 (limit 4.5, 3 for large ones, signs and buttons switched off)$(if (-not @($faint | Where-Object { $_.Limit -ne 4.5 -or $_.Contrast -lt 4.3 }).Count) { ' (KD-582, named exception: 4.3 and 4.4)' })" }
    else { Write-Host "  FACES $said to 1 (limit 4.5, 3 for large ones, signs and buttons switched off)" }
    if ($between.Count) { Write-Host "    to look at, signs and large ones between 3 and 4.5: $(& $say $between)" }
    if ($seams.Count) { Write-Host "    PIECES ${Name}: $($seams.Count) read as a line and not in their worst 8 pixels: $(($seams | Sort-Object Contrast | ForEach-Object { "'$($_.Name.Substring(0, [Math]::Min(28, $_.Name.Length)))' $([Math]::Round($_.Contrast, 1)) at x $($_.X) ($([Math]::Round($_.Line, 1)) as a line, what is behind known to $([Math]::Round($_.Miss, 1)))" }) -join ', ') (no verdict, KD-564)" }
    if ($unseen.Count) { Write-Host "    not found in the picture, $($unseen.Count): $(($unseen | Select-Object -First 12) -join ', ')" }
}
# A page of words in full size that is on its way: nothing waits for it.
function Start-Words($Page) {
    $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $Page.Colour, '-Ink', $Page.Ink, '-Title', "`"Fieldnote in $($Page.Name)`""
}
$Pages = @(
    @{ Name = 'light'; Colour = '#FAFAF8'; Ink = '#1C1C20'; Has = 249 }
    @{ Name = 'dark'; Colour = '#18181C'; Ink = '#ECECF0'; Has = 25 }
)
# KD-520: the hand goes to and fro over the icons without a stop while a
# light and then a dark window opens behind the dock, and then it stops.
# A frame every 100 ms or so. Per window: how long after it came the ink and
# the patches were wrong, the hand still moving; the worst any of the six
# read meanwhile. Red over 1.5 s, and 1.5 s after the hand has stopped.
# Start and the search sign grow under the hand, so search is looked at only
# while the hand is well to the right of it.
function Test-MovingHand {
    foreach ($tone in 'auto', 'dark', 'light') {
        $script:state = "moving-hand-$tone"
        $script:step = 0
        Write-Host "::group::$script:state"
        $eye = $null
        try {
            Set-StartSettings $tone
            $script:paper = if ($tone -eq 'dark') { 'dark' } else { 'light' }
            Start-State 'desktop'
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Show-Dock
            $texts = @(Get-DockTexts)
            $glass = Get-DockGlassRect
            $first = Get-DockPoint '^Start$'
            $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
            $apps = @([Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.Name -match ', (\d+ windows?|not running)\b' -and $_.Current.BoundingRectangle.Width -gt 0 } | Sort-Object { $_.Current.BoundingRectangle.Left })
            if ($apps.Count -lt 3) { throw "only $($apps.Count) apps in the dock" }
            $end = [int]($apps[-1].Current.BoundingRectangle.Left + $apps[-1].Current.BoundingRectangle.Width / 2)
            $wide = [KaleoCi.Native]::GetSystemMetrics(0)
            $top = $glass.Top - [int](60 * $script:scale)
            $eye = [KaleoCi.Frames+Grabber]::new(0, $top, $wide, $glass.Bottom - $top)
            $slice = {
                param($Strip, $Part)
                $bytes = [byte[]]::new($Part.Width * $Part.Height * 4)
                for ($y = 0; $y -lt $Part.Height; $y++) { [Array]::Copy($Strip, (($Part.Top - $top + $y) * $wide + $Part.Left) * 4, $bytes, $y * $Part.Width * 4, $Part.Width * 4) }
                , $bytes
            }
            # Each page without the dock, to know the dock's letters by.
            Hide-Dock
            $bare = @{}
            foreach ($page in $Pages) {
                Open-Words $page.Colour $page.Ink "Fieldnote in $($page.Name)"
                $bare[$page.Name] = $eye.Grab()
                Close-Words
                Start-Sleep -Milliseconds 700
            }
            Show-Dock
            Start-Sleep -Seconds 1
            # Above the dock, right of the icons, where no app's name shows.
            $over = [Drawing.Rectangle]::new([int](0.55 * $wide), $top, [int](0.4 * $wide), [int](30 * $script:scale))
            $below = [Drawing.Rectangle]::new($glass.Left + 80, $glass.Bottom - [int](13 * $script:scale), $glass.Right - $glass.Left - 160, [int](8 * $script:scale))
            $frames = [Collections.Generic.List[object]]::new()
            $began = @{}
            $at = Get-LogLength
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $next = 1000
            $opened = 0
            $stop = 0
            $last = -1000
            # 700 px a second, to and fro.
            $way = 2 * ($end - $first[0])
            while ($true) {
                $ms = $clock.ElapsedMilliseconds
                if ($opened -lt 2 -and $ms -ge $next) { $began[$Pages[$opened].Name] = $ms; Start-Words $Pages[$opened]; $opened++; $next = $ms + 8000 }
                if (-not $stop -and $opened -eq 2 -and $ms -ge $next) { $stop = $ms }
                if ($stop -and $ms -gt $stop + 3000) { break }
                if (-not $stop) {
                    $far = [int](0.7 * $ms) % $way
                    $x = $first[0] + $(if ($far -le $way / 2) { $far } else { $way - $far })
                    Send-PointerTo $x $first[1]
                }
                if ($ms - $last -ge 90) { $frames.Add([pscustomobject]@{ Ms = $ms; X = $x; Pixels = $eye.Grab() }); $last = $ms }
                Start-Sleep -Milliseconds 8
            }
            Step 'as-it-stopped' { }
            # Which page each frame has, by what lies above the dock.
            foreach ($page in $Pages) {
                $name = "$script:state-over-a-$($page.Name)-window"
                # Night's wallpaper is as dark as the dark page: only from when
                # the page was asked for (run 52094278560).
                $came = @($frames | Where-Object { $_.Ms -ge $began[$page.Name] -and [Math]::Abs([KaleoCi.Bars]::Ground((& $slice $_.Pixels $over))[1] - $page.Has) -le 6 })
                if ($came.Count -lt 10) { Write-NotJudged "${name}: the window was in only $($came.Count) of $($frames.Count) frames"; continue }
                $since = $came[0].Ms
                $wants = if ($tone -eq 'auto') { $page.Name } else { $tone }
                $worst = @{}
                $line = @()
                $wrongInk = 0
                $wrongNames = ''
                $wrongPatch = 0
                $afterInk = 0
                $afterPatch = 0
                $film = [Collections.Generic.List[object]]::new()
                foreach ($frame in $came) {
                    $see = @($texts | Where-Object { $_.Name -ne 'search' -or $frame.X -gt $_.Part.Right + 130 * $script:scale })
                    $reads = @(Get-Reads $see { param($with, $part) if ($with) { , (& $slice $frame.Pixels $part) } else { , (& $slice $bare[$page.Name] $part) } })
                    foreach ($one in $reads) { if (-not $worst.ContainsKey($one.Name) -or $one.Contrast -lt $worst[$one.Name].Contrast) { $worst[$one.Name] = [pscustomobject]@{ Contrast = $one.Contrast; Ms = $frame.Ms - $since } } }
                    $ink = @($reads | Where-Object { $_.Tone -ne $wants -or $_.Contrast -lt $_.Limit })
                    $bar = [KaleoCi.Bars]::Ground((& $slice $frame.Pixels $below))
                    $off = 0
                    foreach ($one in $see | Where-Object Name -in 'search', 'arrow', 'time') {
                        $has = [KaleoCi.Bars]::Ground((& $slice $frame.Pixels $one.Part))
                        $off = [Math]::Max($off, (0..2 | ForEach-Object { [Math]::Abs($has[$_] - $bar[$_]) } | Measure-Object -Maximum).Maximum)
                    }
                    $ms = $frame.Ms - $since
                    if ($ink.Count) { $wrongInk = $ms; $wrongNames = @($ink | ForEach-Object { "$($_.Name) $([Math]::Round($_.Contrast, 1))" }) -join ', ' }
                    if ($off -gt 8) { $wrongPatch = $ms }
                    if ($stop -and $frame.Ms -gt $stop) { if ($ink.Count) { $afterInk = $frame.Ms - $stop }; if ($off -gt 8) { $afterPatch = $frame.Ms - $stop } }
                    $line += "${ms}:$($ink.Count)/$off"
                    if ($film.Count -lt 12 -and ($ink.Count -or $off -gt 8 -or $film.Count -eq 0)) { $film.Add([pscustomobject]@{ Ms = $ms; Pixels = $frame.Pixels }) }
                }
                Save-Film $film $wide $eye.Height "$name-film"
                Write-Host "  By ms after the window came, the signs that don't read in the $wants tone, and how far the patches are off the bar (of 255):"
                Write-Host "    $($line -join ' ')"
                $lows = @($texts | Where-Object { $worst.ContainsKey($_.Name) } | ForEach-Object { "$($_.Name) $($worst[$_.Name].Contrast) at $($worst[$_.Name].Ms) ms" }) -join ', '
                $said = "${name}, the hand never still: the ink was wrong until $wrongInk ms after it came$(if ($wrongNames) { " (last: $wrongNames)" }), the patches until $wrongPatch ms; the worst of each: $lows"
                $red = $wrongInk -gt 1500 -or $wrongPatch -gt 1500
                if ($page.Name -eq 'dark') {
                    $said += "; after the hand had stopped the ink $afterInk ms and the patches $afterPatch ms"
                    if ($afterInk -gt 1500 -or $afterPatch -gt 1500) { $red = $true }
                }
                if ($red) { Write-Wrong "$said (at most 1500, KD-520)" } else { Write-Host "  HAND $said" }
            }
            (Read-LogSince $at) -split "`r?`n" | Where-Object { $_ -match "glass: (behind the dock's texts|the patches' colours|the dock's look)|dock: read |another window is behind" } | Select-Object -First 60 | ForEach-Object { Write-Host "    $("$_".Trim())" }
        } catch { Write-NotJudged "${script:state}: $_ (KD-520)" }
        finally {
            if ($eye) { $eye.Dispose() }
            Send-PointerAside
            Close-Words
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
}
# KD-524: a dock that never hides, as a new user has it, and a window that is
# not in full size, its lower part dragged under the bar: 40 and 120 px into
# it, under its left half, its right half and all of it. How do the texts
# read, at once and 5 s later? Then the same windows with Windows' own bar.
# With 'always' the same for a dock that hides and comes over them.
function Test-NeverHides([string]$Hide = 'never') {
    foreach ($plan in @{ Page = $Pages[1]; Paper = 'light' }, @{ Page = $Pages[0]; Paper = 'dark' }) {
        $page = $plan.Page
        $script:state = "$(if ($Hide -eq 'never') { 'never-hides' } else { 'always-hides' })-$($page.Name)-window"
        $script:step = 0
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.hide = $Hide }
            $script:paper = $plan.Paper
            [KaleoCi.Walls]::Set($script:own[$plan.Paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-LookDock
            if ($Hide -eq 'never') { Send-PointerAside } else { Show-Dock }
            Wait-Until -TimeoutMs 20000 -What 'the dock at rest' -Condition { (Test-DockAtRest) -and (Get-DockGlassRect) } | Out-Null
            Start-Sleep -Seconds 4
            $glass = Get-DockGlassRect
            $texts = @(Get-DockLines)
            $wide = [KaleoCi.Native]::GetSystemMetrics(0)
            $half = [int](($glass.Left + $glass.Right) / 2)
            $top = [int](400 * $script:scale)
            $cases = @(foreach ($deep in 40, 120) { foreach ($part in @('left', 0, $half), @('right', $half, ($wide - $half)), @('all', 0, $wide)) { [pscustomobject]@{ Name = "$deep-px-under-$($part[0])"; Box = "$($part[1]),$top,$($part[2]),$($glass.Top + $deep - $top)"; Left = $part[1]; Right = $part[1] + $part[2]; Over = '' } } })
            # Two windows over each other: one all along the dock and, over
            # it, one of the other kind that ends in the dock's middle.
            $other = @($Pages | Where-Object { $_.Name -ne $page.Name })[0]
            $deep = $glass.Bottom + 60 - $top
            $cases += foreach ($part in @('left', 0, $half), @('right', $half, ($wide - $half))) { [pscustomobject]@{ Name = "a-$($other.Name)-one-over-it-$($part[0])"; Box = "0,$top,$wide,$deep"; Left = 0; Right = $wide; Over = "$($part[1]),$($top + 80),$($part[2]),$($deep - 80)" } }
            # KD-563: a line of large words, as Settings' own list has them,
            # where Start and search stand.
            $cases += [pscustomobject]@{ Name = 'large-words-under-left'; Box = "0,$top,$half,$($glass.Top + 120 - $top)"; Left = 0; Right = $half; Over = ''; Size = 15 }
            $open = {
                param($Case)
                $title = "Fieldnote dragged, $($page.Name)"
                $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $page.Colour, '-Ink', $page.Ink, '-Title', "`"$title`"", '-Box', $Case.Box, '-Size', $(if ($Case.Size) { $Case.Size } else { 10 })
                Wait-Until -TimeoutMs 20000 -What "the window $title" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -ne [IntPtr]::Zero } | Out-Null
                [void][KaleoCi.Native]::ShowWindow([KaleoCi.Native]::FindWindowW([NullString]::Value, $title), 5)
                if (-not $Case.Over) { return }
                Open-Words $other.Colour $other.Ink "Fieldnote on top, $($other.Name)" @('-Box', $Case.Over)
                $above = [KaleoCi.Native]::FindWindowW([NullString]::Value, "Fieldnote on top, $($other.Name)")
                [void][KaleoCi.Native]::ShowWindow($above, 5)
                [void][KaleoCi.LookDesk]::SetForegroundWindow($above)
            }
            if ($Hide -eq 'never') { Write-LonePatches "$script:state-no-window" @() }
            $at = Get-LogLength
            foreach ($case in $cases) {
                if ($Hide -ne 'never') { Hide-Dock }
                & $open $case
                if ($Hide -ne 'never') { Show-Dock } else { Start-Sleep -Milliseconds 700 }
                Save-Picture "$script:state-$($case.Name)-now"
                Start-Sleep -Seconds 5
                Save-Picture "$script:state-$($case.Name)-after-5-s"
                try { Write-Smudges "$script:state-$($case.Name)-after-5-s" (Get-PatchPlaces) "$script:state-$($case.Name)-after-5-s" } catch { Write-NotJudged "PATCH $script:state-$($case.Name): $_" }
                if ($Hide -eq 'never') { Write-LonePatches "$script:state-$($case.Name)" @($case) }
                Close-Words
                Start-Sleep -Seconds 2
            }
            Write-DockLines $at
            Stop-LookDock
            # Without the dock, then with Windows' own bar for the eye. The
            # desk behind the texts, so Windows' bar is out of the way once.
            $bar = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
            foreach ($case in $cases) {
                & $open $case
                Start-Sleep -Seconds 1
                Save-Picture "$script:state-$($case.Name)-windows-own"
                [void][KaleoCi.Native]::ShowWindow($bar, 0)
                try { Start-Sleep -Milliseconds 700; Save-Picture "$script:state-$($case.Name)-without" } finally { [void][KaleoCi.Native]::ShowWindow($bar, 8) }
                Close-Words
                Start-Sleep -Seconds 1
                foreach ($when in 'now', 'after-5-s') {
                    $name = "$script:state-$($case.Name)"
                    Write-Reads "$name-$when" $texts "$name-$when" "$name-without" 'KD-524' -OverWords { param($Lies) if ($Lies.Left -ge $case.Left -and $Lies.Right -le $case.Right) { '' } else { ' (no window there)' } }
                }
            }
        } catch { Write-NotJudged "${script:state}: $_ (KD-524)" }
        finally {
            Send-PointerAside
            Close-Words
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
}
# The first moments of a dock that never hides over an app in full size, of
# the other tone than the wallpaper: for how long do its icons and texts
# stand over that window, before Windows has moved it off the dock's band?
# A number, no verdict. Twice with this installer's dock, and once with the
# measurement build, which starts as slowly as a first start does and so
# shows the card "Starting Kaleo Dock." first.
function Test-NeverStarts {
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $high = 2 * [int](70 * $script:scale)
    $top = [KaleoCi.Native]::GetSystemMetrics(1) - $high
    $its = $script:Dock
    $slow = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    foreach ($plan in @{ Page = $Pages[1]; Paper = 'light' }, @{ Page = $Pages[0]; Paper = 'dark' }) {
        $page = $plan.Page
        $script:state = "never-starts-over-a-$($page.Name)-window"
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            [KaleoCi.Walls]::Set($script:own[$plan.Paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Open-Words $page.Colour $page.Ink "Fieldnote in $($page.Name)"
            $page1 = [KaleoCi.Native]::FindWindowW([NullString]::Value, "Fieldnote in $($page.Name)")
            $ends = { "$((Get-WindowRect $page1).Bottom) with its frame, Windows' room for windows $((Get-WorkArea).Bottom)" }
            foreach ($start in '1', '2', 'slow') {
                $name = "$script:state-$start"
                $film = $null
                try {
                    if ($start -eq 'slow') {
                        if (-not (Test-Path $slow)) { throw 'the measurement build is not there' }
                        $script:Dock = $slow
                    }
                    Send-PointerBelowTray
                    Reset-Looks
                    $script:startedAt = Get-LogLength
                    $endsBefore = & $ends
                    $film = [KaleoCi.Film+Camera]::new(0, $top, $width, $high, 'no panel here', 'Kaleo Dock')
                    $script:run = Start-Dock $script:Dock $(if ($start -eq 'slow') { 'start-slow=4000' } else { '' })
                    Start-Sleep -Milliseconds 5000
                    $shots = @($film.Cut())
                    $wide = $film.Width
                    $deep = $film.Height
                    $glass = Get-DockGlassRect
                    if (-not $glass) { throw 'the dock has no place on screen 5 s after its start' }
                    $cuts = @(Get-AppCuts $top)
                    if (-not $cuts.Count) { throw 'the dock has no apps' }
                    $time = (Get-DockTexts | Where-Object Name -eq 'time').Part
                    $clock = @{ Left = [int]($time.Left / 2); Right = [int]($time.Right / 2); Top = [int](($time.Top - $top) / 2); Bottom = [int](($time.Bottom - $top) / 2) }
                    $first = -1
                    $pixels = $null
                    $before = $null
                    $frames = [Collections.Generic.List[object]]::new()
                    foreach ($shot in $shots) {
                        if ($first -lt 0 -and $shot.Dock.Seen) { $first = $shot.At; $before = $pixels }
                        if ($shot.Pixels) { $pixels = $shot.Pixels }
                        if ($first -ge 0) { $frames.Add([pscustomobject]@{ Ms = [int]($shot.At - $first); Pixels = $pixels; New = [bool]$shot.Pixels; Icons = 0; Edge = 0; Reads = 0.0 }) }
                    }
                    if (-not $before) { throw 'no frame from before the dock' }
                    [void](Write-BothBars $name $frames $before $wide $deep $glass $top)
                    Write-BarGaps $name $before @($shots | Where-Object { $_.Pixels -and $_.At -lt $first }) $first $frames $wide $deep $glass $top
                    Write-StartTimes $name $script:startedAt
                    Write-Host "    WHERE THE WINDOW ENDS ${name}: $endsBefore before the start, $(& $ends) after it"
                    $last = $frames[$frames.Count - 1].Pixels
                    # The dock's ink as it stays.
                    $light = [KaleoCi.Bars]::Ground((Get-Cut $last $wide $clock))[1] -lt 128
                    $ink = if ($light) { 236, 236, 240 } else { 28, 28, 32 }
                    $has = @($cuts | ForEach-Object { [KaleoCi.Bars]::Colourful((Get-Cut $last $wide $_)) })
                    foreach ($frame in $frames) {
                        if ($frame.New -or $frame -eq $frames[0]) {
                            $icons = 0
                            for ($n = 0; $n -lt $cuts.Count; $n++) { if ($has[$n] -ge 8 -and [KaleoCi.Bars]::Colourful((Get-Cut $frame.Pixels $wide $cuts[$n])) -ge $has[$n] / 2) { $icons++ } }
                            # Left of the dock, down to where the window still is.
                            $edge = 0
                            for ($y = 0; $y -lt $deep; $y++) { if ([Math]::Abs([KaleoCi.Bars]::Ground((Get-Cut $frame.Pixels $wide @{ Left = 1; Right = [int]($glass.Left / 2) - 4; Top = $y; Bottom = $y + 1 }))[1] - $page.Has) -le 8) { $edge = $y + 1 } }
                            $reads = [Math]::Round([KaleoCi.Bars]::Contrast([int[]]$ink, [KaleoCi.Bars]::Ground((Get-Cut $frame.Pixels $wide $clock))), 1)
                        }
                        $frame.Icons = $icons
                        $frame.Edge = $top + 2 * $edge
                        $frame.Reads = $reads
                    }
                    $new = @($frames | Where-Object New | Select-Object -First 14)
                    if (-not $new.Count) { $new = @($frames[0]) }
                    Save-Film $new $wide $deep "$name-film"
                    Save-Picture "$name-after"
                    $coloured = @($has | Where-Object { $_ -ge 8 }).Count
                    Write-Host "  ${name}: the glass is $($glass.Top) to $($glass.Bottom), the time $($time.Top) to $($time.Bottom). By ms from the dock's first frame: how many of $coloured icons are there / where the window ends / what the dock's ink has at the clock's place, to 1:"
                    Write-Host "    $(($frames | Where-Object { $_.Ms -le 3000 } | ForEach-Object { "$($_.Ms):$($_.Icons)/$($_.Edge)/$($_.Reads)" }) -join ' ')"
                    # No word on letters for icons here: Windows' own bar lies
                    # behind them in the first frames.
                    $there = @($frames | Where-Object { $_.Icons -ge $coloured / 2 })
                    if (-not $there.Count) { throw 'its icons were never seen' }
                    $over = @($there | Where-Object { $_.Edge -gt $time.Top })
                    $lost = @($there | Where-Object { $_.Reads -lt 4.5 })
                    Write-Host "  NEVER STARTS ${name}: its icons are there from $($there[0].Ms) ms; $(if ($over.Count) { "the window lies behind the time until $($over[$over.Count - 1].Ms) ms, $($over[$over.Count - 1].Ms - $there[0].Ms + 50) ms in all" } else { 'the window never lies behind the time then' }); $(if ($lost.Count) { "the time has less than 4.5 to 1 until $($lost[$lost.Count - 1].Ms) ms, $([Math]::Round(($lost | Measure-Object Reads -Minimum).Minimum, 1)) at its worst" } else { 'the time reads from then on' })"
                    if ($start -eq 'slow') { Write-Host "    the card of a slow start: $(if ((Read-LogSince $script:startedAt) -match '(?m)^.*(starting|card).*$') { $Matches[0].Trim() } else { 'no line in the log, see the film' })" }
                    Write-DockLines $script:startedAt
                    if ($edge -and $top + 2 * $edge -gt $glass.Top + 4) { Write-Host "    the window still ends at $($top + 2 * $edge), below the dock's upper edge, 5 s after the start" }
                } catch { Write-NotJudged "${name}: $_ (KD-524)" }
                finally {
                    if ($film) { $film.Dispose() }
                    Send-PointerAside
                    Reset-Dock
                    $script:Dock = $its
                }
            }
        } catch { Write-NotJudged "${script:state}: $_ (KD-524)" }
        finally {
            Close-Words
            Write-Host '::endgroup::'
        }
    }
}
# Kaleo's own Settings, against the wallpaper, pulled by its title until the
# dock lies over its lower half, at the right end and at the left end of the
# dock, and away again. Do the texts read over it and after it (KD-524)?
function Test-NeverSettings {
    $title = 'Kaleo Dock settings'
    foreach ($plan in @{ Name = 'dark'; Paper = 'light' }, @{ Name = 'light'; Paper = 'dark' }) {
        $script:state = "never-hides-$($plan.Name)-settings"
        $script:step = 0
        Write-Host "::group::$script:state"
        $down = $false
        try {
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            Set-Mode $plan.Name
            [KaleoCi.Walls]::Set($script:own[$plan.Paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-LookDock
            Wait-Until -TimeoutMs 20000 -What 'the dock at rest' -Condition { (Test-DockAtRest) -and (Get-DockGlassRect) } | Out-Null
            Start-Sleep -Seconds 3
            $glass = Get-DockGlassRect
            $texts = @(Get-DockLines)
            $wide = [KaleoCi.Native]::GetSystemMetrics(0)
            # On Auto it takes its tone from what lies behind it as it opens.
            if ($plan.Name -eq 'dark') { Open-Words '#18181C' '#ECECF0' 'Fieldnote in dark' } else { Open-Words '#FAFAF8' '#1C1C20' 'Fieldnote in light' }
            $at = Get-DockEmptyPoint
            [void](Open-ContextMenu $at.X $at.Y)
            Invoke-MenuItem 'Settings'
            Wait-Until -TimeoutMs 10000 -What 'Settings' -Condition { $w = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title); $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w) } | Out-Null
            Start-Sleep -Seconds 2
            Close-Words
            Start-Sleep -Seconds 1
            $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
            $rests = Get-WindowRect $hwnd
            $begun = Get-LogLength
            $pull = {
                param([int]$Left, [int]$Top)
                $now = Get-WindowRect $hwnd
                $x = [int](($now.Left + $now.Right) / 2)
                $y = $now.Top + [int](18 * $script:scale)
                Send-PointerTo $x $y
                Start-Sleep -Milliseconds 300
                [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
                try {
                    Start-Sleep -Milliseconds 100
                    foreach ($n in 1..40) {
                        Send-PointerTo ([int]($x + ($Left - $now.Left) * $n / 40)) ([int]($y + ($Top - $now.Top) * $n / 40))
                        Start-Sleep -Milliseconds 20
                    }
                    Start-Sleep -Milliseconds 100
                } finally { [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero) }
                Start-Sleep -Milliseconds 200
                Send-PointerAside
                $is = Get-WindowRect $hwnd
                Write-Host "    Settings pulled from $($now.Left),$($now.Top) to $($is.Left),$($is.Top), $($is.Right - $is.Left) x $($is.Bottom - $is.Top)"
                if ([Math]::Abs($is.Left - $Left) -gt 30 -or [Math]::Abs($is.Top - $Top) -gt 30) { throw "Settings did not come along to $Left,$Top" }
            }
            $high = $rests.Bottom - $rests.Top
            $low = [int](($glass.Top + $glass.Bottom) / 2 - $high / 2)
            foreach ($place in @('right', ($wide - ($rests.Right - $rests.Left))), @('left', 0)) {
                $name = "$script:state-under-$($place[0])"
                & $pull $place[1] $low
                $case = @{ Left = $place[1]; Right = $place[1] + $rests.Right - $rests.Left }
                Start-Sleep -Milliseconds 800
                Save-Picture "$name-now"
                Start-Sleep -Seconds 5
                Save-Picture "$name-after-5-s"
                try { Write-Smudges "$name-after-5-s" (Get-PatchPlaces) "$name-after-5-s" } catch { Write-NotJudged "PATCH ${name}: $_" }
                Write-LonePatches $name @([pscustomobject]$case)
                Save-WithoutDock "$name-without"
                $page = [KaleoCi.Bars]::Ground((Get-Bytes "$name-without" ([Drawing.Rectangle]::new($case.Left + 60, $glass.Top - 100, $case.Right - $case.Left - 120, 60))))[1]
                # On Auto Settings goes by the wallpaper, not by Windows' mode.
                Write-Host "    Settings is $(if ($page -lt 110) { 'dark' } else { 'light' }) there, $page of 255"
                if ($page -ge 110 -and $page -le 150) { Write-NotJudged "${name}: Settings has $page of 255 there, neither light nor dark (KD-524)" }
                else { foreach ($when in 'now', 'after-5-s') { Write-Reads "$name-$when" $texts "$name-$when" "$name-without" 'KD-524' -OverWords { param($Lies) if ($Lies.Left -ge $case.Left -and $Lies.Right -le $case.Right) { '' } else { ' (no window there)' } } } }
                & $pull $rests.Left ([Math]::Min($rests.Top, $glass.Top - $high - 20))
                Start-Sleep -Milliseconds 800
                Save-Picture "$name-away-again-now"
                Start-Sleep -Seconds 3
                Save-Picture "$name-away-again-after-3-s"
                Save-WithoutDock "$name-away-again-without"
                foreach ($when in 'now', 'after-3-s') { Write-Reads "$name-away-again-$when" $texts "$name-away-again-$when" "$name-away-again-without" 'KD-524' }
            }
            (Read-LogSince $begun) -split "`r?`n" | Where-Object { $_ -match "glass: |dock: read |(?<!popup )tone: |another window is behind" } | Select-Object -First 40 | ForEach-Object { Write-Host "    $("$_".Trim())" }
        } catch { Write-NotJudged "${script:state}: $_ (KD-524)" }
        finally {
            Close-Words
            Send-PointerAside
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
}
# The frames a film has from the first in which the dock (or the panel) is
# there, by ms, and the last picture from before.
function Get-FilmFrames($Film, [string]$Of) {
    $before = $null
    $pixels = $null
    $whole = $null
    $first = -1
    $early = [Collections.Generic.List[object]]::new()
    $frames = [Collections.Generic.List[object]]::new()
    foreach ($shot in $Film.Cut()) {
        if ($first -lt 0 -and $shot.$Of.Seen) { $first = $shot.At; $before = $pixels }
        if ($shot.Pixels) { $pixels = $shot.Pixels; $whole = $shot.Whole }
        if ($first -ge 0) { $frames.Add([pscustomobject]@{ Ms = [int]($shot.At - $first); Pixels = $pixels; Whole = $whole; New = [bool]$shot.Pixels }) }
        elseif ($shot.Pixels) { $early.Add([pscustomobject]@{ At = $shot.At; Pixels = $pixels }) }
    }
    if (-not $before) { throw "no picture from before the $($Of.ToLowerInvariant())" }
    if ($frames.Count -lt 15) { throw "only $($frames.Count) frames have the $($Of.ToLowerInvariant())" }
    @{ Before = $before; Frames = $frames; At = $first; Early = $early }
}
# Which icons are a letter in one picture: a place that has colours in the
# last one and none here, with a stroke or two in it.
function Get-LetterCuts($Pixels, [int]$Wide, $Before, $Last, $Cuts) {
    foreach ($cut in $Cuts) {
        # By its middle: a grey icon has a colour only round it, the glass's
        # (Terminal over a blue wallpaper, run 52089373392).
        $w = [int](($cut.Right - $cut.Left) / 3)
        $h = [int](($cut.Bottom - $cut.Top) / 3)
        $middle = @{ Left = $cut.Left + $w; Right = $cut.Right - $w; Top = $cut.Top + $h; Bottom = $cut.Bottom - $h }
        if ([KaleoCi.Bars]::Colourful((Get-Cut $Last $Wide $middle)) -lt 20) { continue }
        $has = [KaleoCi.Bars]::Colourful((Get-Cut $Last $Wide $cut))
        if ($has -lt 8) { continue }
        $part = Get-Cut $Pixels $Wide $cut
        if ([KaleoCi.Bars]::Colourful($part) -ge $has / 5) { continue }
        $away = Get-Cut $Before $Wide $cut
        $ink = [Math]::Max([KaleoCi.Bars]::Strokes($part, $away, $true), [KaleoCi.Bars]::Strokes($part, $away, $false))
        if ($ink -ge 2 -and $ink -le 40) { $cut }
    }
}
# KD-515 and KD-527: the very first start after an install and the very first
# Edit dock, on a machine that never ran Kaleo, both filmed, and each once
# more. A buyer sees these two before anything else.
# A light window's page is nearly as light as Windows' own light bar: they
# are told apart by the middle colour, 5 of 255.
# Windows' bar as it was, or on its way out: a colour between its own and what
# lies there once it has gone. A few shades off its own is no window behind
# the dock (238 to 231 in run 52111352457, with the bar in the picture).
function Test-BarGround($One, $Bar, $After) {
    $is = [KaleoCi.Bars]::Ground($One)
    $was = [KaleoCi.Bars]::Ground($Bar)
    $ends = [KaleoCi.Bars]::Ground($After)
    $along = 0.0
    $all = 0.0
    foreach ($n in 0..2) { $along += ($is[$n] - $ends[$n]) * ($was[$n] - $ends[$n]); $all += ($was[$n] - $ends[$n]) * ($was[$n] - $ends[$n]) }
    if ($all -lt 1) { return $true }
    $part = $along / $all
    if ($part -lt 0.1 -or $part -gt 1.1) { return $false }
    ((0..2 | ForEach-Object { [Math]::Abs($ends[$_] + $part * ($was[$_] - $ends[$_]) - $is[$_]) }) | Measure-Object -Maximum).Maximum -le 5
}
function Test-SameGround($One, $Other) {
    $a = [KaleoCi.Bars]::Ground($One)
    $b = [KaleoCi.Bars]::Ground($Other)
    ((0..2 | ForEach-Object { [Math]::Abs($a[$_] - $b[$_]) }) | Measure-Object -Maximum).Maximum -le 5
}
# From when to when Windows' bar and the dock are both drawn at a start: the
# first by the corner left of the dock, the second by Start's own place.
# Gives the ms of the first frame without Windows' bar.
function Write-BothBars([string]$Name, $Frames, $Before, [int]$Wide, [int]$Deep, $Glass, [int]$Top) {
    $corner = @{ Left = 2; Right = [int]($Glass.Left / 2) - 3; Top = $Deep - 16; Bottom = $Deep - 4 }
    $start = Get-DockPoint '^Start$'
    $x = [int]($start[0] / 2)
    $y = [int](($start[1] - $Top) / 2)
    $half = [int](8 * $script:scale)
    $its = @{ Left = $x - $half; Right = $x + $half; Top = $y - $half; Bottom = $y + $half }
    $last = $Frames[$Frames.Count - 1].Pixels
    if ([KaleoCi.Bars]::Unlike((Get-Cut $Before $Wide $corner), (Get-Cut $last $Wide $corner)) -lt 50) {
        Write-NotJudged "BOTH BARS ${Name}: Windows' bar can't be told from what lies behind it here (KD-532)"
        return 0
    }
    # As it was before the dock, and not as it ends up: a window that grows down
    # behind the dock for a moment is neither (run 52088720938).
    $bar = @($Frames | Where-Object { [KaleoCi.Bars]::Unlike((Get-Cut $_.Pixels $Wide $corner), (Get-Cut $last $Wide $corner)) -ge 50 -and (Test-BarGround (Get-Cut $_.Pixels $Wide $corner) (Get-Cut $Before $Wide $corner) (Get-Cut $last $Wide $corner)) })
    $both = @($bar | Where-Object { [KaleoCi.Bars]::Unlike((Get-Cut $_.Pixels $Wide $its), (Get-Cut $Before $Wide $its)) -ge 8 })
    $gone = if ($bar.Count) { ($Frames | Where-Object { $_.Ms -gt $bar[$bar.Count - 1].Ms } | Select-Object -First 1).Ms } else { 0 }
    if (-not $both.Count) { Write-Host "  BOTH BARS ${Name}: never at once" }
    else {
        $long = $gone - $both[0].Ms
        $line = "BOTH BARS ${Name}: both drawn from $($both[0].Ms) to $gone ms after the dock's first frame, $long ms"
        if ($long -gt 105) { Write-Wrong "$line (at most 105, KD-532)" } else { Write-Host "  $line" }
    }
    $gone
}
# A moment with no bar at all, and Windows' bar back after it had gone: both
# from every picture of the film, also those before the dock (KD-532).
function Write-BarGaps([string]$Name, $Before, $Early, [double]$First, $Frames, [int]$Wide, [int]$Deep, $Glass, [int]$Top) {
    $corner = @{ Left = 2; Right = [int]($Glass.Left / 2) - 3; Top = $Deep - 16; Bottom = $Deep - 4 }
    $start = Get-DockPoint '^Start$'
    $x = [int]($start[0] / 2)
    $y = [int](($start[1] - $Top) / 2)
    $half = [int](8 * $script:scale)
    $its = @{ Left = $x - $half; Right = $x + $half; Top = $y - $half; Bottom = $y + $half }
    $last = $Frames[$Frames.Count - 1].Pixels
    $has = [KaleoCi.Bars]::Colourful((Get-Cut $last $Wide $its))
    if ($has -lt 8) { Write-NotJudged "BAR GAPS ${Name}: Start's sign can't be told in the dock (KD-532)"; return }
    $all = @($Early | ForEach-Object { [pscustomobject]@{ Ms = [int]($_.At - $First); Pixels = $_.Pixels } }) + @($Frames | Where-Object New)
    $looks = @(foreach ($one in $all) {
        $foot = Get-Cut $one.Pixels $Wide $corner
        $other = [KaleoCi.Bars]::Unlike($foot, (Get-Cut $last $Wide $corner)) -ge 50
        $windows = $other -and (Test-BarGround $foot (Get-Cut $Before $Wide $corner) (Get-Cut $last $Wide $corner))
        $ours = $one.Ms -ge 0 -and [KaleoCi.Bars]::Colourful((Get-Cut $one.Pixels $Wide $its)) -ge $has / 2
        [pscustomobject]@{ Ms = $one.Ms; Windows = $windows; Ours = $ours; Page = $other -and -not $windows }
    })
    $bare = 0
    $back = 0
    $under = 0
    $went = $false
    for ($n = 0; $n -lt $looks.Count; $n++) {
        $until = if ($n + 1 -lt $looks.Count) { $looks[$n + 1].Ms } else { $Frames[$Frames.Count - 1].Ms }
        if (-not $looks[$n].Windows -and -not $looks[$n].Ours) { $bare += $until - $looks[$n].Ms }
        if ($looks[$n].Page) { $under += $until - $looks[$n].Ms }
        if (-not $looks[$n].Windows) { $went = $true } elseif ($went) { $back += $until - $looks[$n].Ms }
    }
    $line = "BAR GAPS ${Name}: no bar at all for $bare ms, Windows' bar back for $back ms after it had gone, a window down to the screen's end behind the dock for $under ms"
    if ($back -or $under) { Write-Wrong "$line (KD-532)" } else { Write-Host "  $line" }
    Write-Host "    by ms, W Windows' bar, K the dock, P a window's page at the foot: $(($looks | Where-Object { $_.Ms -ge -1500 -and $_.Ms -le 3000 } | ForEach-Object { "$($_.Ms):$(if ($_.Windows) { 'W' })$(if ($_.Ours) { 'K' })$(if ($_.Page) { 'P' })$(if (-not $_.Windows -and -not $_.Ours) { '-' })" }) -join ' ')"
}
# From the app's own log: when the dock was visible and when the Island's
# window was made, both by ms from the process's start. It is made some 40 to
# 240 ms before in every start, so this is a figure and no verdict.
function Write-StartTimes([string]$Name, [long]$Since) {
    $log = Read-LogSince $Since
    $mark = [regex]::Match($log, '(?m)^\s*(\S+Z)\s.*startup mark step="drawn_on_screen" at_ms=(\d+)')
    $made = [regex]::Match($log, '(?m)^\s*(\S+Z)\s.*island: window made')
    $seen = [regex]::Match($log, 'dock_visible_ms=(\d+)')
    $when = 'no line in the log'
    if ($mark.Success -and $made.Success) {
        $zero = ([datetimeoffset]$mark.Groups[1].Value).AddMilliseconds(-[int]$mark.Groups[2].Value)
        $when = "$([int](([datetimeoffset]$made.Groups[1].Value) - $zero).TotalMilliseconds) ms"
    }
    $line = "START TIMES ${Name}: dock visible $(if ($seen.Success) { "$($seen.Groups[1].Value) ms" } else { 'no line in the log' }), Island made $when"
    Write-Host "  $line"
}
# KD-525: ordinary starts on Never with a tone picked against the wallpaper,
# and two with one that fits. How long the bar is thicker than it ends up, and
# whether its texts read in every picture.
function Test-PickedStarts {
    $paper = @{ night = $script:own.dark; create = Copy-Wallpaper 'create' 'own-create' }
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $high = 2 * [int](70 * $script:scale)
    $top = [KaleoCi.Native]::GetSystemMetrics(1) - $high
    foreach ($plan in @('light', 'night', 3), @('dark', 'create', 3), @('light', 'create', 2)) {
        foreach ($start in 1..$plan[2]) {
            $name = "picked-starts-$($plan[0])-over-$($plan[1])-$start"
            $script:state = $name
            Write-Host "::group::$name"
            $film = $null
            try {
                Set-StartSettings $plan[0]
                Edit-Settings { param($settings) $settings.dock.hide = 'never' }
                [KaleoCi.Walls]::Set($paper[$plan[1]], 4)
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Send-PointerAside
                Start-Sleep -Seconds 2
                $script:startedAt = Get-LogLength
                $film = [KaleoCi.Film+Camera]::new(0, $top, $width, $high, 'no panel here', 'Kaleo Dock', $true)
                Start-Sleep -Milliseconds 300
                $script:run = Start-Dock $script:Dock
                Start-Sleep -Seconds 6
                $is = Get-FilmFrames $film 'Dock'
                $glass = Get-DockGlassRect
                Save-Film @($is.Frames | Where-Object New | Select-Object -First 16) $film.Width $film.Height "$name-film"
                Save-Picture "$name-after"
                Save-WithoutDock "$name-without"
                $gone = Write-BothBars $name $is.Frames $is.Before $film.Width $film.Height $glass $top
                Write-StartTexts $name $is.Frames $gone @(Get-DockLines) "$name-without" $width $top
                # The bar between its rim and what stands in it.
                $row = [int](($glass.Top + 5 - $top) / 2)
                $bar = {
                    param($Pixels)
                    $margin = @(for ($x = [int](($glass.Left + 24 * $script:scale) / 2); $x -lt ($glass.Right - 24 * $script:scale) / 2; $x += 3) { $Pixels[4 * ($row * $film.Width + $x) + 1] }) | Sort-Object
                    [int]$margin[[int]($margin.Count / 2)]
                }
                $ends = & $bar $is.Frames[$is.Frames.Count - 1].Pixels
                $looks = @($is.Frames | Where-Object { $_.Ms -ge $gone -and ($_.New -or $_.Ms -eq $gone) } | ForEach-Object { [pscustomobject]@{ Ms = $_.Ms; Bar = & $bar $_.Pixels } })
                $off = @($looks | Where-Object { [Math]::Abs($_.Bar - $ends) -gt 6 })
                $until = if ($off.Count) { ($looks | Where-Object { $_.Ms -gt $off[$off.Count - 1].Ms } | Select-Object -First 1).Ms } else { $gone }
                Write-Host "    the bar by ms: $(($looks | Where-Object { $_.Ms -le $gone + 3000 } | ForEach-Object { "$($_.Ms):$($_.Bar)" }) -join ' '), at the end $ends"
                (Read-LogSince $script:startedAt) -split "`r?`n" | Where-Object { $_ -match 'starts before the wallpaper was read' } | ForEach-Object { Write-Host "    $("$_".Trim())" }
                Write-DockLines $script:startedAt
                $line = "PICKED START ${name}: $(if ($off.Count) { "the bar isn't as it ends up from $($off[0].Ms) to $until ms, $($until - $off[0].Ms) ms" } else { 'the bar is at once as it ends up' })"
                if ($off.Count -and $until - $off[0].Ms -gt 150) { Write-Wrong "$line (at most 150, KD-525)" } else { Write-Host "  $line" }
            } catch { Write-NotJudged "${name}: $_ (KD-525)" }
            finally {
                if ($film) { $film.Dispose() }
                Reset-Dock
                Write-Host '::endgroup::'
            }
        }
    }
}
# KD-538: Windows' own label of its Start button stays on the dock when Kaleo
# starts while the pointer rests on Start, as at a buyer's first start.
# For KD-538's mend: which windows of Windows' own stand over its bar, the
# label and the flyouts a person can have open as Kaleo starts, so that only
# the label is put away. Without Kaleo.
function Write-ShellPopups {
    $script:state = 'shell-popups'
    Write-Host "::group::$script:state"
    try {
        [KaleoCi.Walls]::Set($script:own.light, 4)
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Send-PointerAside
        Start-Sleep -Seconds 2
        $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
        $all = @([Windows.Automation.AutomationElement]::FromHandle([KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)).FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.BoundingRectangle.Width -gt 0 })
        $calm = @([KaleoCi.LookDesk]::Popups())
        Write-Host "  POPUPS nothing open: $(if ($calm.Count) { $calm -join ' | ' } else { 'none' })"
        $plans = @(
            @{ Name = 'the label of Start'; At = '^Start$'; Do = 'rest' }
            @{ Name = 'the label of the hidden icons'; At = 'Hidden Icons'; Do = 'rest' }
            @{ Name = "an app's previews"; At = 'File Explorer'; Do = 'rest' }
            @{ Name = 'hidden icons'; At = 'Hidden Icons'; Do = 'click' }
            @{ Name = "an app's jump list"; At = 'File Explorer'; Do = 'right' }
            @{ Name = "Start's own menu"; At = '^Start$'; Do = 'right' }
            @{ Name = 'clock and calendar'; At = '^Clock|^\d{1,2}:\d{2}'; Do = 'click' }
            @{ Name = 'Quick Settings'; At = '^Network|Volume|Ethernet'; Do = 'click' }
        )
        foreach ($plan in $plans) {
            try {
                $its = $all | Where-Object { $_.Current.Name -match $plan.At -or ($plan.At -eq '^Start$' -and $_.Current.AutomationId -eq 'StartButton') } | Select-Object -First 1
                if (-not $its) { throw "Windows' bar has no such button" }
                $r = $its.Current.BoundingRectangle
                $x = [int]($r.Left + $r.Width / 2)
                $y = [int]($r.Top + $r.Height / 2)
                foreach ($step in 60, 30, 10, 0) { Send-PointerTo $x ($y - $step); Start-Sleep -Milliseconds 60 }
                if ($plan.Do -eq 'click') { Send-Click $x $y } elseif ($plan.Do -eq 'right') { Send-Click $x $y $true }
                Start-Sleep -Milliseconds 1800
                $now = @([KaleoCi.LookDesk]::Popups() | Where-Object { $_ -notin $calm })
                Write-Host "  POPUPS $($plan.Name): $(if ($now.Count) { $now -join ' | ' } else { 'none' })"
                Save-Picture "$script:state-$($plan.Name -replace "[^a-zA-Z]+", '-')"
            } catch { Write-NotJudged "$script:state, $($plan.Name): $_ (KD-538)" }
            finally { Send-Escape; Send-PointerAside; Start-Sleep -Milliseconds 1200 }
        }
    } catch { Write-NotJudged "${script:state}: $_ (KD-538)" }
    finally { Write-Host '::endgroup::' }
}
function Test-StartLabel {
    $bar = { [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value) }
    $say = {
        param($Box)
        $found = @([KaleoCi.LookDesk]::Labels($Box.Left, $Box.Top, $Box.Right, $Box.Bottom))
        if ($found.Count) { $found -join '; ' } else { 'none' }
    }
    $stays = 0
    $judged = 0
    foreach ($plan in @('never', '1', 'rests'), @('never', '2', 'rests'), @('never', '3', 'rests'), @('always', '1', 'rests'), @('never', '1', 'menu')) {
        $script:state = "start-label-$($plan[0])-$($plan[1])-$($plan[2])"
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.hide = $plan[0] }
            [KaleoCi.Walls]::Set($script:own.light, 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-Sleep -Seconds 2
            $named = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
            $its = [Windows.Automation.AutomationElement]::FromHandle((& $bar)).FindAll([Windows.Automation.TreeScope]::Descendants, $named) | Where-Object { $_.Current.AutomationId -eq 'StartButton' -or $_.Current.Name -eq 'Start' } | Select-Object -First 1
            if (-not $its) { throw "Windows' bar tells of no Start button" }
            $r = $its.Current.BoundingRectangle
            $x = [int]($r.Left + $r.Width / 2)
            $y = [int]($r.Top + $r.Height / 2)
            # A label comes over a rest, after a move onto the button.
            Send-PointerTo $x ($y - 300)
            Start-Sleep -Milliseconds 300
            foreach ($step in 60, 30, 10, 0) { Send-PointerTo $x ($y - $step); Start-Sleep -Milliseconds 60 }
            Start-Sleep -Milliseconds 1500
            $near = [pscustomobject]@{ Left = $x - 200; Right = $x + 200; Top = $y - 200; Bottom = $y + 60 }
            $before = & $say $near
            if ($plan[2] -eq 'menu') { Send-Click $x $y; Start-Sleep -Seconds 2 }
            Write-Host "    the pointer rests on Start at $x,$y; Windows' label: $before"
            Save-Picture "$script:state-before"
            $script:run = Start-Dock $script:Dock
            $since = [Diagnostics.Stopwatch]::StartNew()
            $told = @()
            $left = $false
            foreach ($at in 500, 2000, 5000, 30000) {
                $rest = $at - $since.ElapsedMilliseconds
                if ($rest -gt 0) { Start-Sleep -Milliseconds $rest }
                $has = & $say $near
                $told += "$($at / 1000) s: $has"
                if ($has -ne 'none' -and $at -ge 2000) { $left = $true }
                Save-Picture "$script:state-after-$($at / 1000)-s"
            }
            Send-PointerAside
            Start-Sleep -Seconds 2
            $has = & $say $near
            $told += "2 s after the pointer went away: $has"
            Save-Picture "$script:state-pointer-away"
            $line = "START LABEL ${script:state}: before the start $before; $($told -join '; ')"
            if ($left -or $has -ne 'none') { $judged++; $stays++; Write-Wrong "$line (KD-538)" }
            elseif ($before -eq 'none' -and $plan[2] -eq 'rests') { Write-NotJudged "$line, so there was nothing to stay (KD-538)" }
            else { $judged++; Write-Host "  $line" }
        } catch { Write-NotJudged "${script:state}: $_ (KD-538)" }
        finally {
            Send-PointerAside
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
    Write-Host "START LABEL: it stays in $stays of $judged judged starts, 5 were made."
}
# The dock's texts in every frame from the one without Windows' bar on, at full
# size: under the limit is red, not there at all after 300 ms too.
function Write-StartTexts([string]$Name, $Frames, [int]$Gone, $Texts, [string]$Without, [int]$Wide, [int]$Top) {
    $bare = Get-Whole $Without
    $slice = {
        param($Pixels, $Part, [int]$Off)
        $bytes = [byte[]]::new($Part.Width * $Part.Height * 4)
        for ($y = 0; $y -lt $Part.Height; $y++) { [Array]::Copy($Pixels, (($Part.Top - $Off + $y) * $Wide + $Part.Left) * 4, $bytes, $y * $Part.Width * 4, $Part.Width * 4) }
        , $bytes
    }
    $faint = @{}
    $away = @{}
    $seen = 0
    $line = @()
    $from = @($Frames | Where-Object { $_.Ms -ge $Gone -and $_.Ms -le $Gone + 3000 })
    foreach ($frame in $from) {
        if (-not $frame.New -and $frame -ne $from[0]) { continue }
        $seen++
        $until = ($from | Where-Object { $_.New -and $_.Ms -gt $frame.Ms } | Select-Object -First 1).Ms
        if (-not $until) { $until = $from[$from.Count - 1].Ms }
        $lows = @()
        foreach ($one in Get-Reads $Texts { param($there, $part) if ($there) { , (& $slice $frame.Whole $part $Top) } else { , (& $slice $bare $part 0) } }) {
            if ($one.Contrast -ge $one.Limit) { continue }
            $part = ($Texts | Where-Object Name -eq $one.Name | Select-Object -First 1).Part
            $drawn = [KaleoCi.Bars]::Unlike((& $slice $frame.Whole $part $Top), (& $slice $bare $part 0)) -ge 2
            $kept = if ($drawn) { $faint } else { $away }
            if (-not $kept.ContainsKey($one.Name)) { $kept[$one.Name] = [pscustomobject]@{ From = $frame.Ms; To = 0; Low = 99.0 } }
            $kept[$one.Name].To = $until
            $kept[$one.Name].Low = [Math]::Min($kept[$one.Name].Low, $one.Contrast)
            $lows += "$($one.Name) $(if ($drawn) { $one.Contrast } else { 'not there' })"
        }
        $line += "$($frame.Ms): $(if ($lows.Count) { $lows -join ', ' } else { 'all read' })"
    }
    if (-not $seen) { Write-NotJudged "START TEXTS ${Name}: no picture after Windows' bar had gone (KD-525)"; return }
    Write-Host "    texts by ms: $($line -join '; ')"
    $long = @($away.Keys | Where-Object { $away[$_].To - $Gone -gt 300 })
    $red = @($faint.Keys | Sort-Object | ForEach-Object { "$_ $($faint[$_].Low) from $($faint[$_].From) to $($faint[$_].To) ms" }) + @($long | Sort-Object | ForEach-Object { "$_ not there until $($away[$_].To) ms" })
    if ($red.Count) { Write-Wrong "START TEXTS ${Name}, Windows' bar gone at $Gone ms: $($red -join ', ') (limit 4.5, signs 3, KD-525)" }
    else { Write-Host "  START TEXTS ${Name}: all $($Texts.Count) read in all $seen pictures from Windows' bar gone at $Gone ms on" }
}
# In the film's own pixels: the search sign, and the bar between the last app
# and the tray, where nothing stands.
function Get-DockPlaces([int]$Top, [int]$Deep, $Cuts) {
    $texts = @(Get-DockTexts)
    $search = ($texts | Where-Object Name -eq 'search').Part
    $arrow = ($texts | Where-Object Name -eq 'arrow').Part
    $y = [int](($arrow.Top + $arrow.Height / 2 - $Top) / 2)
    @{
        Search = @{ Left = [int]($search.Left / 2); Right = [int]($search.Right / 2); Top = [int](($search.Top - $Top) / 2); Bottom = [int](($search.Bottom - $Top) / 2) }
        # Beside the dock: Windows' bar, on its way out too, or the desk.
        Corner = @{ Left = 2; Right = [int]((Get-DockGlassRect).Left / 2) - 3; Top = $Deep - 16; Bottom = $Deep - 4 }
        Bar = @{ Left = [int]($Cuts | Measure-Object { $_.Right } -Maximum).Maximum + 12; Right = [int]($arrow.Left / 2) - 16; Top = $y - 8; Bottom = $y + 8 }
    }
}
# KD-561: the dock came light and milky over a dark wallpaper and turned dark
# 0.9 s later. From the first picture without Windows' bar on it has to have
# the ink it stays with, by the search sign, and be as it settles within
# 150 ms. Before that it still stands lower, over that bar's upper edge.
function Write-FirstLook([string]$Name, $Frames, [int]$Wide, $Places) {
    $ink = {
        param($Pixels)
        $cut = Get-Cut $Pixels $Wide $Places.Search
        $ground = [KaleoCi.Bars]::Ground($cut)[1]
        $up = 0
        $down = 0
        for ($i = 1; $i -lt $cut.Length; $i += 4) { if ($cut[$i] - $ground -gt 25) { $up++ } elseif ($ground - $cut[$i] -gt 25) { $down++ } }
        if ($up + $down -lt 12) { '-' } elseif ($up -gt $down) { 'light' } else { 'dark' }
    }
    $last = $Frames[$Frames.Count - 1].Pixels
    $stays = & $ink $last
    if ($stays -eq '-' -or $Places.Bar.Right - $Places.Bar.Left -lt 40) { Write-NotJudged "FIRST LOOK ${Name}: $(if ($stays -eq '-') { 'no ink found in the search sign' } else { 'no empty place in the bar' }) (KD-561)"; return }
    $settled = Get-Cut $last $Wide $Places.Bar
    $had = @()
    $said = @()
    $other = 0
    $most = 0.0
    $new = @($Frames | Where-Object New)
    $corner = Get-Cut $last $Wide $Places.Corner
    for ($n = 0; $n -lt $new.Count; $n++) {
        $alone = [KaleoCi.Bars]::Unlike((Get-Cut $new[$n].Pixels $Wide $Places.Corner), $corner) -lt 50
        $tone = & $ink $new[$n].Pixels
        $cut = Get-Cut $new[$n].Pixels $Wide $Places.Bar
        $sum = 0
        for ($i = 0; $i -lt $cut.Length; $i++) { if ($i % 4 -ne 3) { $sum += [Math]::Abs([int]$cut[$i] - [int]$settled[$i]) } }
        $off = $sum / ($cut.Length * 0.75)
        if ($alone -and $tone -ne '-' -and $tone -ne $stays) { $had += "$($new[$n].Ms) ms" }
        if ($alone -and $off -gt 12) { $other += $(if ($n + 1 -lt $new.Count) { $new[$n + 1].Ms } else { $new[$n].Ms }) - $new[$n].Ms; $most = [Math]::Max($most, $off) }
        $said += "$($new[$n].Ms):$(if ($alone) { '' } else { 'W/' })$tone/$([int]$off)"
    }
    Write-Host "    by ms, the search sign's ink and how far the bar is from how it settles (of 255), W with Windows' bar: $($said -join ' ')"
    if ($had.Count) { Write-Wrong "FIRST LOOK ${Name}: the dock changes its tone once Windows' bar has gone: not $stays ink at $($had -join ', ') (KD-561)" } else { Write-Host "  FIRST LOOK ${Name}: $stays ink from the first picture without Windows' bar on" }
    if ($other -gt 150) { Write-Wrong "FIRST GLASS ${Name}: another glass than it settles with for $other ms after Windows' bar has gone, up to $([int]$most) of 255 off (at most 150 ms, KD-561)" } else { Write-Host "  FIRST GLASS ${Name}: as it settles within $other ms" }
}
function Test-FirstStart {
    $script:state = 'first-start'
    $script:step = 0
    Write-Host "::group::$script:state"
    $screen = @([KaleoCi.Native]::GetSystemMetrics(0), [KaleoCi.Native]::GetSystemMetrics(1))
    $process = $null
    try {
        foreach ($start in 1, 2) {
            $high = 2 * [int](70 * $script:scale)
            $top = $screen[1] - $high
            $film = $null
            try {
                Send-PointerAside
                $film = [KaleoCi.Film+Camera]::new(0, $top, $screen[0], $high, 'no panel here', 'Kaleo Dock', $true)
                Start-Sleep -Milliseconds 300
                $clicked = [Diagnostics.Stopwatch]::StartNew()
                $process = Start-Dock $script:Dock
                Wait-Until -TimeoutMs 20000 -What 'the dock on screen' -Condition { $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock'); $h -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($h) } | Out-Null
                Write-Host "  start ${start}: the dock's window is there about $($clicked.ElapsedMilliseconds) ms after the start"
                Start-Sleep -Seconds 8
                $cuts = @(Get-AppCuts $top)
                $is = Get-FilmFrames $film 'Dock'
                $new = @($is.Frames | Where-Object New | Select-Object -First 16)
                Save-Film $new $film.Width $film.Height "first-start-$start-film"
                Save-Picture "first-start-$start-after"
                $last = $is.Frames[$is.Frames.Count - 1].Pixels
                $counts = foreach ($frame in $is.Frames | Where-Object { $_.New -and $_.Ms -le 4000 }) { [pscustomobject]@{ Ms = $frame.Ms; Letters = @(Get-LetterCuts $frame.Pixels $film.Width $is.Before $last $cuts).Count } }
                $with = @($counts | Where-Object Letters)
                Write-Host "    letters by ms: $(($counts | ForEach-Object { "$($_.Ms):$($_.Letters)" }) -join ' ')"
                Save-WithoutDock "first-start-$start-without"
                $gone = Write-BothBars "first-start-$start" $is.Frames $is.Before $film.Width $film.Height (Get-DockGlassRect) $top
                Write-BarGaps "first-start-$start" $is.Before $is.Early $is.At $is.Frames $film.Width $film.Height (Get-DockGlassRect) $top
                Write-FirstLook "first-start-$start" $is.Frames $film.Width (Get-DockPlaces $top $film.Height $cuts)
                Write-StartTexts "first-start-$start" $is.Frames $gone @(Get-DockLines) "first-start-$start-without" $screen[0] $top
                $line = "FIRST START ${start}: $($cuts.Count) apps in the dock, $(if ($with.Count) { "letters in place of icons in $($with.Count) pictures, from $($with[0].Ms) to $($with[$with.Count - 1].Ms) ms after the dock's first frame, up to $(($with | Measure-Object Letters -Maximum).Maximum) at once" } else { 'no letter in place of an icon' })"
                if ($with.Count -and $with[$with.Count - 1].Ms -gt 300) { Write-Wrong "$line (KD-527)" } else { Write-Host "  $line" }
            } catch { Write-NotJudged "first start ${start}: $_ (KD-527)" }
            finally { if ($film) { $film.Dispose() } }
            # KD-515: when the app had the first icons, and what it cost.
            $said = @(((Read-FileFrom $script:LogFile 0) -split "`n") -match 'Windows has the first icons ready')
            Write-Host "    first icons ready: $(if ($said.Count) { "$($said[-1])".Trim() } else { 'no such line in the log of this build' })"
            if ($start -eq 1) {
                foreach ($n in 1, 2) { Test-FirstEdit $n $screen }
                Stop-Dock $script:Dock $process.Process
                $process = $null
                Start-Sleep -Seconds 2
            }
        }
        # A hand that opens Edit dock at once: the icons asked for ahead are
        # not all there yet.
        Stop-Dock $script:Dock $process.Process
        $process = $null
        Start-Sleep -Seconds 2
        $clicked = [Diagnostics.Stopwatch]::StartNew()
        $process = Start-Dock $script:Dock
        Wait-Until -TimeoutMs 20000 -What 'an empty place in the dock' -Condition { try { [bool](Get-DockEmptyPoint) } catch { $false } } | Out-Null
        Write-Host "  Edit dock is asked for $($clicked.ElapsedMilliseconds) ms after the start"
        Test-FirstEdit 3 $screen
        $said = @(((Read-FileFrom $script:LogFile 0) -split "`n") -match 'Windows has the first icons ready')
        Write-Host "    first icons ready: $(if ($said.Count) { "$($said[-1])".Trim() } else { 'no such line in the log of this build' })"
    } catch { Write-NotJudged "the first start: $_ (KD-515)" }
    finally {
        if ($process) { Stop-Dock $script:Dock $process.Process }
        Write-Host '::endgroup::'
    }
}
function Test-FirstEdit([int]$Nth, $Screen) {
    $title = 'Kaleo Dock Edit dock'
    $film = $null
    try {
        $point = Get-DockEmptyPoint
        [void](Open-ContextMenu $point.X $point.Y)
        $row = Wait-MenuRow 'Edit dock'
        $film = [KaleoCi.Film+Camera]::new(0, 0, $Screen[0], $Screen[1], $title, 'Kaleo Dock')
        Start-Sleep -Milliseconds 300
        Send-Click ([int]($row.X + $row.Width / 2)) ([int]($row.Y + $row.Height / 2))
        Wait-Until -TimeoutMs 8000 -What 'Edit dock on screen' -Condition { $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title); $h -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($h) } | Out-Null
        Send-PointerAside
        Start-Sleep -Seconds 10
        # A tile is 80 DIP tall, its icon 32 in the 44 at its top.
        $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
        $cuts = @(foreach ($one in [Windows.Automation.AutomationElement]::FromHandle([KaleoCi.Native]::FindWindowW([NullString]::Value, $title)).FindAll([Windows.Automation.TreeScope]::Descendants, $button)) {
            $r = $one.Current.BoundingRectangle
            if ($one.Current.Name -notmatch ', (not )?in the dock$' -or $one.Current.IsOffscreen -or $r.Width -le 0 -or $r.Height -lt 70 * $script:scale) { continue }
            $x = $r.Left + $r.Width / 2
            $y = $r.Top + 26 * $script:scale
            $half = 12 * $script:scale
            @{ Name = $one.Current.Name; Row = [int]$r.Top; Left = [int](($x - $half) / 2); Right = [int](($x + $half) / 2); Top = [int](($y - $half) / 2); Bottom = [int](($y + $half) / 2) }
        })
        Save-Picture "first-edit-$Nth-settled"
        $is = Get-FilmFrames $film 'Panel'
        if (-not $cuts.Count) { throw 'the panel tells Windows of no tile' }
        $rows = @($cuts | ForEach-Object { $_.Row } | Sort-Object -Unique).Count
        $last = $is.Frames[$is.Frames.Count - 1].Pixels
        $said = foreach ($when in 300, 1000, 2000) {
            $frame = $is.Frames | Where-Object { $_.Ms -le $when } | Select-Object -Last 1
            # Whether a tile shows its icon yet, not whether it shows a letter:
            # over a black window a dark letter isn't darker than what was there.
            $letters = @($cuts | Where-Object { [KaleoCi.Bars]::Unlike((Get-Cut $frame.Pixels $film.Width $_), (Get-Cut $last $film.Width $_)) -ge 8 })
            Save-Film @($frame) $film.Width $film.Height "first-edit-$Nth-after-$when-ms"
            [pscustomobject]@{ When = $when; Tiles = $letters.Count; Rows = @($letters | ForEach-Object { $_.Row } | Sort-Object -Unique).Count }
        }
        $line = "FIRST EDIT DOCK, opening ${Nth}: $($cuts.Count) tiles in $rows rows; without their icon after $(($said | ForEach-Object { "$($_.When) ms: $($_.Tiles) in $($_.Rows) rows" }) -join ', ')"
        if ($said | Where-Object { $_.When -ge 1000 -and $_.Tiles }) { Write-Wrong "$line (KD-515)" } else { Write-Host "  $line" }
    } catch { Write-NotJudged "Edit dock, opening ${Nth}: $_ (KD-515)" }
    finally {
        if ($film) { $film.Dispose() }
        Send-Escape
        Start-Sleep -Seconds 1
        Send-Escape
        Start-Sleep -Seconds 1
    }
}
# The launch table's rows for what opens: every panel, an app's menu, its
# previews and the Island hovered and open, on Auto and in both picked tones,
# over a light and a dark wallpaper and a light and a dark window. Those four
# are plain, without a word or an icon, so that the blur a real PC has behind
# a panel changes nothing and the numbers hold there too. Over the busy
# wallpaper it does: a number and no verdict.
function Open-Plain([string]$Colour) {
    $title = 'Fieldnote, a plain page'
    $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $Colour, '-Title', "`"$title`""
    Wait-Until -TimeoutMs 20000 -What "the window $title" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -ne [IntPtr]::Zero } | Out-Null
    [void][KaleoCi.LookDesk]::SetForegroundWindow([KaleoCi.Native]::FindWindowW([NullString]::Value, $title))
    Start-Sleep -Seconds 1
}
# Whether the letters in one place of a picture are light or dark.
function Get-InkOf($Whole, [int]$Wide, $Box) {
    $side = [KaleoCi.Bars]::InkSide((Get-Cut $Whole $Wide $Box))
    if ($side -gt 0) { 'light' } elseif ($side -lt 0) { 'dark' } else { 'no' }
}
# KD-568: on Auto, over the bare desktop, what opens has the desktop's tone.
# Alt+Tab's card was light over a dark wallpaper, with all else on it dark.
function Write-DeskTone([string]$Name, $Faces, [string]$Paper) {
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $whole = Get-Whole $Name
    $inks = @($Faces | Where-Object Kind -eq 'Text')
    if (-not $inks.Count) { $inks = @($Faces) }
    $inks = @($inks | ForEach-Object { Get-InkOf $whole $wide $_ } | Group-Object | Sort-Object Count -Descending)
    if (-not $inks.Count) { Write-NotJudged "DESK TONE ${Name}: it has no text (KD-568)"; return }
    $due = if ($Paper -eq 'dark') { 'light' } else { 'dark' }
    $line = "DESK TONE ${Name}: $(($inks | ForEach-Object { "$($_.Count) of its texts in $($_.Name) ink" }) -join ', ') over a $Paper wallpaper, $due is due"
    if ($inks[0].Name -eq $due) { Write-Host "  $line" } else { Write-Wrong "$line (KD-568)" }
}
# KD-448: on Auto a panel out of the dock has the dock's tone. By the ink: as
# light as most of the panel's texts are, so has the dock's clock to be.
function Write-SameTone([string]$Name, $Faces) {
    try {
        $wide = [KaleoCi.Native]::GetSystemMetrics(0)
        $whole = Get-Whole $Name
        $clock = (Get-DockTexts | Where-Object Name -eq 'time').Part
        $dock = Get-InkOf $whole $wide $clock
        # Control Center tells of buttons only.
        $of = @($Faces | Where-Object Kind -eq 'Text')
        if (-not $of.Count) { $of = @($Faces) }
        $texts = @($of | ForEach-Object { Get-InkOf $whole $wide $_ } | Group-Object | Sort-Object Count -Descending)
        if (-not $texts.Count) { throw 'it has no text' }
        $line = "SAME TONE ${Name}: $($texts[0].Name) ink in the panel, $dock ink in the dock"
        if ($texts[0].Name -eq $dock) { Write-Host "  $line" } else { Write-Wrong "$line (KD-448)" }
    } catch { Write-NotJudged "SAME TONE ${Name}: $_ (KD-448)" }
}
# Where a menu just reads on the glass's own fill, with nothing helping it: plain
# greys worked out by the app's own reckoning (popup_look_drawn). A shade less
# and it has its protective fill instead.
$MildGreys = @{
    'frost-light' = @{ Menus = 125, 104; Panels = , 154; Islands = , 192 }
    'frost-dark' = @{ Menus = 137, 117; Panels = , 80; Islands = , 22 }
    'clear-light' = @{ Menus = 164, 150; Panels = , 184; Islands = , 210 }
    'clear-dark' = @{ Menus = 106, 91; Panels = , 64; Islands = , 21 }
    'prism-light' = @{ Menus = 146, 128; Panels = , 170; Islands = , 202 }
    'prism-dark' = @{ Menus = 111, 95; Panels = , 67; Islands = , 21 }
}
function Get-MildGrounds([string]$Style, [string]$Tone) {
    $kinds = @{
        Menus = 'app-menu', 'dock-menu', 'previews', 'tooltip', 'alt-tab'
        Panels = 'control', 'clock', 'search', 'notifications', 'language', 'hidden-icons', 'edit-dock'
        Islands = 'island-hovered', 'island-open', 'toast'
    }
    $of = $MildGreys["$Style-$Tone"]
    foreach ($group in 'Menus', 'Panels', 'Islands') {
        foreach ($grey in $of[$group]) {
            $colour = '#{0:X2}{0:X2}{0:X2}' -f $grey
            Set-FlatPaper "grey-$grey" $colour $colour 1
            $script:own["grey-$grey"] = Join-Path $desk "grey-$grey.png"
            @{ Name = "grey-$grey"; Paper = "grey-$grey"; Kinds = $kinds[$group] }
        }
    }
    # Prism's glow is in the Scene's colour, and behind light letters it costs
    # them some: 5.1 came to 4.6 in the Desktop Scene. Here the brightest ones.
    if ($Style -eq 'prism' -and $Tone -eq 'dark') {
        foreach ($scene in 'stream', 'night') {
            @{ Name = "$scene-light-wallpaper"; Paper = 'light'; Scene = $scene; Kinds = 'island-hovered', 'tooltip', 'search', 'language', 'hidden-icons', 'dock-menu', 'app-menu' }
        }
    }
}
# `$Style`: another glass than Clear, on the grounds where it is hardest: a picked
# tone over its opposite, Auto over both windows. Solid lets nothing through,
# so one ground each.
function Get-GlassGrounds([string]$Style, [string]$Tone) {
    $over = switch ($Tone) { 'light' { 'dark-window', 'dark-wallpaper' } 'dark' { 'light-window', 'light-wallpaper' } default { 'light-window', 'dark-window' } }
    if ($Style -eq 'solid') { @($over)[0] } else { $over }
}
# `$Kinds`: only these of them.
function Test-PanelTexts([string]$Tones = 'auto,dark,light', [string]$Style = 'clear', [string]$Kinds = '', [switch]$Mild) {
    $app = '^Notepad, ', '^File Explorer, ', '^Task Manager, '
    $press = { param($Tile, $Right) $at = Get-DockPoint $Tile; Send-Click $at[0] $at[1] $Right }
    $opens = @(
        @{ Kind = 'control'; Title = 'Kaleo Dock Control Center'; Open = { & $press '^(Ethernet|Wi-Fi|Internet)' $false } }
        @{ Kind = 'clock'; Title = 'Kaleo Dock clock'; Open = { & $press '^\d{1,2}:\d{2}\b' $false } }
        @{ Kind = 'search'; Title = 'Kaleo Dock search'; Open = { & $press '^Search$' $false } }
        @{ Kind = 'notifications'; Title = 'Kaleo Dock notifications'; Open = { & $press '^Notifications(,|$)' $false } }
        @{ Kind = 'language'; Title = 'Kaleo Dock keyboard'; Open = { & $press '^Keyboard: ' $false } }
        @{ Kind = 'hidden-icons'; Title = 'Kaleo Dock hidden icons'; Open = { & $press '^Show hidden icons$' $false } }
        @{ Kind = 'app-menu'; Title = 'Kaleo Dock menu'; Open = { & $press $app $true } }
        @{ Kind = 'dock-menu'; Title = 'Kaleo Dock menu'; Open = { $point = Get-DockEmptyPoint; [void](Open-ContextMenu $point.X $point.Y) } }
        @{ Kind = 'previews'; Title = 'Kaleo Dock previews'; Open = { $at = Get-DockPoint $app; Send-PointerTo $at[0] $at[1] } }
        @{ Kind = 'edit-dock'; Title = 'Kaleo Dock Edit dock'; Open = {
                $point = Get-DockEmptyPoint
                [void](Open-ContextMenu $point.X $point.Y)
                $row = Wait-MenuRow 'Edit dock'
                Send-Click ([int]($row.X + $row.Width / 2)) ([int]($row.Y + $row.Height / 2))
            } }
        @{ Kind = 'island-hovered'; Title = 'Kaleo Dock Island'; Open = { Open-IslandHover } }
        @{ Kind = 'island-open'; Title = 'Kaleo Dock Island'; Open = { Open-Island } }
    )
    $grounds = @(
        @{ Name = 'light-wallpaper'; Paper = 'light' }
        @{ Name = 'dark-wallpaper'; Paper = 'dark' }
        @{ Name = 'busy-wallpaper'; Paper = 'busy' }
        @{ Name = 'light-window'; Paper = 'dark'; Page = $Pages[0].Colour }
        @{ Name = 'dark-window'; Paper = 'light'; Page = $Pages[1].Colour }
    )
    if ($Kinds) { $opens = @($opens | Where-Object Kind -in ($Kinds -split ',')) }
    $script:own.busy = Copy-Wallpaper 'chill' 'own-busy'
    $cells = 0
    $of = 0
    foreach ($tone in $Tones -split ',') {
        $script:state = "panel-texts-$(if ($Style -ne 'clear') { "$Style-" })$tone"
        $these = if ($Mild) { @(Get-MildGrounds $Style $tone) } else { @($grounds | Where-Object { $Style -eq 'clear' -or $_.Name -in (Get-GlassGrounds $Style $tone) }) }
        foreach ($ground in $these) { $of += @($opens | Where-Object { -not $ground.Kinds -or $_.Kind -in $ground.Kinds }).Count }
        $script:step = 0
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings $tone $Style
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            $script:paper = if ($tone -eq 'dark') { 'dark' } else { 'light' }
            [KaleoCi.Walls]::Set($script:own[$script:paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $false
            Start-LookDock
            Start-Sleep -Seconds 8
            Wait-Until -TimeoutMs 30000 -What 'the network sign' -Condition { try { [bool](Get-DockPoint '^(Ethernet|Wi-Fi|Internet)') } catch { $false } } | Out-Null
            foreach ($ground in $these) {
                try {
                    if ($ground.Scene) { Switch-Scene $ground.Scene }
                    [KaleoCi.Walls]::Set($script:own[$ground.Paper], 4)
                    if ($ground.Page) { Open-Plain $ground.Page }
                    Send-PointerAside
                    Start-Sleep -Seconds 4
                } catch { Write-NotJudged "$script:state over the $($ground.Name): $_"; continue }
                foreach ($one in $opens) {
                    if ($ground.Kinds -and $one.Kind -notin $ground.Kinds) { continue }
                    $name = "$script:state-$($ground.Name)-$($one.Kind)"
                    try {
                        # Nothing but the ground behind it: a window may have
                        # come up as the last one closed (stays-minimised).
                        foreach ($hwnd in $script:windows) { if (-not [KaleoCi.Native]::IsIconic($hwnd)) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) } }
                        & $one.Open
                        Wait-Open $one.Title
                        $faces = @(Get-Faces $one.Title)
                        # The hovered Island has no title: that is the open
                        # one's, still told from the last time.
                        if ($one.Kind -eq 'island-hovered' -and $faces.Name -contains 'Live now') {
                            Start-Sleep -Seconds 1
                            $faces = @(Get-Faces $one.Title)
                            if ($faces.Name -contains 'Live now') {
                                Write-Host "    ${name}: Windows is told of the open Island's texts too; left out by name"
                                $faces = @($faces | Where-Object Name -ne 'Live now')
                            }
                        }
                        Save-Picture $name
                        Send-Escape
                        Send-PointerAside
                        if ($one.Title -eq 'Kaleo Dock Island') { Save-Without "$name-without" @($one.Title) }
                        else {
                            Wait-Until -TimeoutMs 5000 -What "$($one.Title) gone" -Condition {
                                $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $one.Title)
                                $hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)
                            } | Out-Null
                            Start-Sleep -Milliseconds 500
                            Save-Picture "$name-without"
                        }
                        Write-Faces $name $faces $name "$name-without" -NoVerdict:($ground.Name -eq 'busy-wallpaper')
                        if ($tone -eq 'auto' -and $one.Title -ne 'Kaleo Dock Island') { Write-SameTone $name $faces }
                        $cells++
                    } catch { Write-NotJudged "${name}: $_"; Send-Escape; Send-PointerAside }
                }
                Close-Words
            }
        } catch { Write-NotJudged "${script:state}: $_" }
        finally {
            Close-Words
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
    if ($Style -ne 'clear' -or $Kinds -or $Mild) {
        try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
        Write-Host "PANEL TEXTS in ${Style}: $cells of $of cells were looked at."
        return
    }
    # The bell's list full, and 'Notification settings' under it (KD-539,
    # #550), by the measuring build's made-up notifications.
    $dock = $script:Dock
    $slow = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $lists = 0
    $listsOf = 0
    foreach ($tone in 'light', 'dark', 'auto') {
        $script:state = "panel-texts-list-$tone"
        Write-Host "::group::$script:state"
        $over = @($grounds | Where-Object { $_.Name -in $(switch ($tone) { 'light' { 'dark-wallpaper', 'dark-window' } 'dark' { 'light-wallpaper', 'light-window' } default { 'dark-window' } }) })
        $listsOf += $over.Count
        try {
            if (-not (Test-Path $slow)) { throw 'the measuring build is not here' }
            Set-StartSettings $tone
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            [KaleoCi.Walls]::Set($script:own[$over[0].Paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $false
            $script:Dock = $slow
            Start-LookDock 'slow-notes=1'
            Start-Sleep -Seconds 8
            foreach ($ground in $over) {
                $name = "$script:state-$($ground.Name)"
                try {
                    [KaleoCi.Walls]::Set($script:own[$ground.Paper], 4)
                    if ($ground.Page) { Open-Plain $ground.Page }
                    Send-PointerAside
                    Start-Sleep -Seconds 4
                    & $press '^Notifications(,|$)' $false
                    Wait-Open 'Kaleo Dock notifications'
                    $watch = [Diagnostics.Stopwatch]::StartNew()
                    do { Start-Sleep -Milliseconds 500; $faces = @(Get-Faces 'Kaleo Dock notifications') } while (-not @($faces | Where-Object Name -eq 'Notification settings').Count -and $watch.Elapsed.TotalSeconds -lt 8)
                    Save-Picture $name
                    Send-Escape
                    Send-PointerAside
                    Start-Sleep -Milliseconds 1500
                    Save-Picture "$name-without"
                    if (-not @($faces | Where-Object Name -eq 'Notification settings').Count) { throw "it has no 'Notification settings': $(($faces | Select-Object -Last 4 | ForEach-Object Name) -join ' | ')" }
                    # What has scrolled out of the panel is told too.
                    $row = $faces | Where-Object Name -eq 'Notification settings' | Select-Object -First 1
                    # A message's row goes down to its card's lower rim, which
                    # is no letter of it.
                    foreach ($one in $faces) { if ($one.Name -match '^Message \d') { $one.Bottom = [int]($one.Bottom - 14 * $script:scale) } }
                    Write-Faces $name @($faces | Where-Object { $_.Bottom -le $row.Top - 4 -and $_.Top -ge 0 -or $_.Name -eq 'Notification settings' }) $name "$name-without"
                    $lists++
                } catch { Write-NotJudged "${name}: $_ (KD-539)"; Send-Escape; Send-PointerAside }
                Close-Words
            }
        } catch { Write-NotJudged "${script:state}: $_ (KD-539)" }
        finally { Close-Words; Reset-Dock; $script:Dock = $dock; Write-Host '::endgroup::' }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    Write-Host "THE BELL'S LIST: $lists of $listsOf cells were judged (KD-539)."
    Write-Host "PANEL TEXTS: $cells of $of cells were looked at."
}
# Kaleo's settings with these widgets on the desktop, and nothing in the dock.
# KD-576: every widget in S, M and L with an icon just left of it, whose cell
# reaches under it and whose picture and name lie behind none of its lines: it
# is as over the bare desktop, no box and no patch.
function Test-WidgetBeside {
    $title = 'Kaleo Dock widgets'
    $judged = 0
    $of = 0
    $wrongAt = $wrong.Count
    foreach ($wall in 'light', 'dark') {
        [KaleoCi.Walls]::Set($script:own.$wall, 4)
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        # Its page's first widget, how many, how many in a row.
        foreach ($page in @('S', 0, 20, 5), @('S', 20, 12, 5), @('M', 0, 12, 3), @('M', 12, 12, 3), @('M', 24, 8, 3), @('L', 0, 6, 3), @('L', 6, 6, 3), @('L', 12, 4, 3)) {
            $size, $from, $many, $across = $page
            $script:state = "widget-beside-$wall-$size-$($from + 1)"
            $name = $script:state
            Write-Host "::group::$name"
            $of += $many
            try {
                Switch-DeskIcons $false
                Set-StartSettings 'auto'
                $dip = $WidgetDips[$size]
                $kinds = $WidgetKinds[$from..($from + $many - 1)]
                Set-Widgets (0..($many - 1) | ForEach-Object {
                        [pscustomobject]@{ id = $_ + 1; kind = $kinds[$_]; size = $size; x = 88 + ($dip[0] + 96) * ($_ % $across); y = [int](24 + ($dip[1] + 16) * [Math]::Floor($_ / $across)) }
                    })
                Start-LookDock
                Start-Sleep -Seconds 8
                [void][KaleoCi.Native]::ShowWindow((Get-Island), 0)
                Send-PointerAside
                $items = @((Read-Settings).widgets.items)
                foreach ($pass in 'bare', 'icons') {
                    if ($pass -eq 'icons') {
                        Switch-DeskIcons $true
                        $icons = Get-Icons
                        # All of them on one spot where no widget is, then one
                        # beside each widget, its middle 26 DIP left of it.
                        $count = [KaleoCi.LookDesk]::SetOut($icons, [int](60 * $script:scale), 0, 0, 19)
                        for ($n = 0; $n -lt $count; $n++) { [KaleoCi.LookDesk]::SetOne($icons, $n, [int](1440 * $script:scale), [int](600 * $script:scale)) }
                        $n = 5
                        foreach ($item in $items) { [KaleoCi.LookDesk]::SetOne($icons, $n++, [int](($item.x - 50) * $script:scale), [int](($item.y + 40) * $script:scale)) }
                        Start-Sleep -Seconds 1
                        Send-IconsMoved
                        Start-Sleep -Seconds 2
                    }
                    Save-Picture "$name-$pass"
                    Start-Sleep -Milliseconds 2300
                    Save-Picture "$name-$pass-b"
                    Save-Without "$name-$pass-alone" @($title)
                }
                $wide = [KaleoCi.Native]::GetSystemMetrics(0)
                $shots = @{}
                foreach ($one in 'bare', 'bare-b', 'bare-alone', 'icons', 'icons-b', 'icons-alone') { $shots[$one] = Get-Whole "$name-$one" }
                foreach ($item in $items) {
                    $place = [Drawing.Rectangle]::new([int]($item.x * $script:scale), [int]($item.y * $script:scale), [int]($dip[0] * $script:scale), [int]($dip[1] * $script:scale))
                    $cut = { param($One) , (Get-Cut $shots[$One] $wide $place) }
                    try {
                        Write-Beside "$name, $($item.kind)" (Get-Shape (& $cut 'icons') (& $cut 'icons-alone') ([byte[][]]@((& $cut 'bare'), (& $cut 'bare-b'))) (& $cut 'bare-alone') $place ([int](28 * $script:scale)) (& $cut 'icons-b') -Beside) 'KD-576'
                        $judged++
                    } catch { Write-NotJudged "$name, $($item.kind): $_ (KD-576)" }
                }
            } catch { Write-NotJudged "${name}: $_ (KD-576)" }
            finally { Reset-Dock; Write-Host '::endgroup::' }
        }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    [void](Set-IconsOut)
    Write-Host "WIDGET BESIDE: $judged of $of widgets were judged, $($wrong.Count - $wrongAt) of them have a box or a patch for an icon beside them (KD-576)."
}
# KD-576, a name that does lie behind: only the block over it has a box, the
# others stand on the clear glass and read there. And an icon beside a widget
# that gets a long name and its short one back: the box comes and goes.
function Test-WidgetNames {
    Write-NameRoom
    $title = 'Kaleo Dock widgets'
    $judged = 0
    $of = 0
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    foreach ($wall in 'light', 'dark') {
        [KaleoCi.Walls]::Set($script:own.$wall, 4)
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        $script:state = "widget-names-$wall"
        $name = $script:state
        Write-Host "::group::$name"
        $of += 7
        try {
            Switch-DeskIcons $false
            Set-StartSettings 'auto'
            $dip = $WidgetDips['M']
            $kinds = 'clock', 'nowPlaying', 'memory', 'focus', 'timer', 'todos'
            Set-Widgets (0..5 | ForEach-Object { [pscustomobject]@{ id = $_ + 1; kind = $kinds[$_]; size = 'M'; x = 150 + 440 * ($_ % 3); y = 200 + 260 * [int][Math]::Floor($_ / 3) } })
            Start-LookDock
            Start-Sleep -Seconds 8
            Send-PointerAside
            $items = @((Read-Settings).widgets.items)
            $watch = [Diagnostics.Stopwatch]::StartNew()
            do { $faces = @(Get-Faces $title); $count = $faces.Count; Start-Sleep -Milliseconds 700 } while (@(Get-Faces $title).Count -ne $count -and $watch.Elapsed.TotalSeconds -lt 15)
            $of_it = { param($Item) @($faces | Where-Object { $_.Left -ge $Item.x * $script:scale - 2 -and $_.Top -ge $Item.y * $script:scale - 2 -and $_.Right -le ($Item.x + $dip[0]) * $script:scale + 2 -and $_.Bottom -le ($Item.y + $dip[1]) * $script:scale + 2 }) }
            $take = {
                param([string]$Pass)
                Save-Picture "$name-$Pass"
                Start-Sleep -Milliseconds 2300
                Save-Picture "$name-$Pass-b"
                Save-Without "$name-$Pass-alone" @($title)
            }
            & $take 'bare'
            Switch-DeskIcons $true
            $icons = Get-Icons
            $pile = {
                $count = [KaleoCi.LookDesk]::SetOut($icons, [int](60 * $script:scale), 0, 0, 19)
                for ($n = 0; $n -lt $count; $n++) { [KaleoCi.LookDesk]::SetOne($icons, $n, [int](1445 * $script:scale), [int](600 * $script:scale)) }
            }
            & $pile
            # Its name behind the widget's first line, its picture above it.
            $n = 5
            foreach ($item in $items) {
                $first = & $of_it $item | Where-Object Kind -eq 'Text' | Sort-Object Top, Left | Select-Object -First 1
                if (-not $first) { throw "$($item.kind) tells Windows of no text" }
                [KaleoCi.LookDesk]::SetOne($icons, $n++, [int]($first.Left + 4 * $script:scale), [int]($first.Top - 52 * $script:scale))
            }
            Start-Sleep -Seconds 1
            Send-IconsMoved
            Start-Sleep -Seconds 2
            & $take 'behind'
            $judge = {
                param($Item, [string]$Pass)
                $place = [Drawing.Rectangle]::new([int]($Item.x * $script:scale), [int]($Item.y * $script:scale), [int]($dip[0] * $script:scale), [int]($dip[1] * $script:scale))
                $cut = { param($One) , (Get-Bytes "$name-$One" $place) }
                Get-Shape (& $cut $Pass) (& $cut "$Pass-alone") ([byte[][]]@((& $cut 'bare'), (& $cut 'bare-b'))) (& $cut 'bare-alone') $place ([int](28 * $script:scale)) (& $cut "$Pass-b") -Beside
            }
            $there = Get-Whole "$name-behind"
            $away = Get-Whole "$name-behind-alone"
            $bare = Get-Whole "$name-bare"
            $gone = Get-Whole "$name-bare-alone"
            # What stands in the blocks no name reaches. Two boxes a hair apart
            # may count as one, so these are asked for one by one as well.
            $apart = @{ memory = '^(In use|Cached|Free)'; focus = '^(Round|Not started|Start|Skip)'; timer = '^(Not started|Start|Reset|\+1)'; todos = '^Add a' }
            foreach ($item in $items) {
                $its = & $of_it $item
                try {
                    $is = & $judge $item 'behind'
                    $free = @($is.Boxes | Where-Object Icon -lt 6)
                    $loud = @($its | Where-Object { $_.Kind -eq 'Text' -and $_.Right - $_.Left -ge 30 * $script:scale } | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Stands = Get-Named $there $away $bare $gone $wide $_ } } | Sort-Object Stands -Descending | Select-Object -First 1)
                    $say = { param($These) if (@($These).Count) { ': ' + (@($These | ForEach-Object { "$($_.Left),$($_.Top) to $($_.Right),$($_.Bottom)" }) -join '; ') } }
                    $alone = @()
                    if ($apart[$item.kind]) {
                        $alone = @($its | Where-Object Name -match $apart[$item.kind] | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Ground = [KaleoCi.Bars]::Round($there, $away, $bare, $gone, $wide, [int]($there.Length / 4 / $wide), [int]$_.Left, [int]$_.Top, [int]$_.Right, [int]$_.Bottom) } })
                        if (-not $alone.Count) { throw 'Windows was not told of what stands in its other blocks' }
                    }
                    $help = @($alone | Where-Object Ground -gt 3)
                    $line = "NAMES BEHIND $name, $($item.kind): $($is.Boxes.Count) boxes, $($free.Count) of them with nothing behind$(& $say $free) (at most 0); of the $($alone.Count) texts and buttons no name reaches $($help.Count) stand on one$(if ($help.Count) { ': ' + (($help | ForEach-Object { "'$($_.Name)' $($_.Ground)" }) -join ', ') }) (at most 0); what stands out most behind a text $($loud[0].Stands), at '$($loud[0].Name)' (at most 1.3, KD-576)"
                    if ($free.Count -or $help.Count -or $loud[0].Stands -gt 1.3) { Write-Wrong $line } else { Write-Host "  $line" }
                    $judged++
                } catch { Write-NotJudged "$name, $($item.kind): $_ (KD-576)" }
                Write-Faces "$name, $($item.kind), a name behind one block" $its "$name-behind" "$name-behind-alone"
            }
            # One icon alone, left of the clock, whose cell alone reaches it: a
            # file made here, and the newest icon is the list's last.
            $folder = [Environment]::GetFolderPath('Desktop')
            $now = 'K.txt'
            Set-Content -Path (Join-Path $folder $now) -Value 'A file for the look round.'
            try {
                Start-Sleep -Seconds 3
                & $pile
                $count = [KaleoCi.LookDesk]::SetOut($icons, [int](600 * $script:scale), 0, 0, 19)
                & $pile
                $item = $items[0]
                $first = & $of_it $item | Where-Object Kind -eq 'Text' | Sort-Object Top, Left | Select-Object -First 1
                $at = @([int](($item.x - 41) * $script:scale), [int]($first.Top - 52 * $script:scale))
                [KaleoCi.LookDesk]::SetOne($icons, $count - 1, $at[0], $at[1])
                Start-Sleep -Seconds 1
                Send-IconsMoved
                Start-Sleep -Seconds 2
                $label = @{ Left = [Math]::Max(0, $at[0] - [int](16 * $script:scale)); Right = $at[0] + [int](64 * $script:scale); Top = $first.Top - [int](4 * $script:scale); Bottom = $first.Top + [int](20 * $script:scale) }
                $seen = @()
                foreach ($step in @('short', 'K.txt'), @('long', 'Quarterlybudgetsandplans.txt'), @('short-again', 'K.txt')) {
                    $since = Get-LogLength
                    if ($step[1] -ne $now) { Rename-Item (Join-Path $folder $now) $step[1]; $now = $step[1]; Start-Sleep -Seconds 4 }
                    (Read-LogSince $since) -split "`r?`n" | Where-Object { $_ -match 'desktop icons: |widgets: ' } | Select-Object -Last 4 | ForEach-Object { Write-Host "    $($step[0]): $("$_".Trim())" }
                    & $take $step[0]
                    # Round the day's line alone: the minutes beside it have
                    # gone on since the bare picture.
                    $itsPicture = Get-Whole "$name-$($step[0])"
                    $itsDesk = Get-Whole "$name-$($step[0])-alone"
                    $seen += [pscustomobject]@{
                        Step = $step[0]
                        Ground = [KaleoCi.Bars]::Round($itsPicture, $itsDesk, $bare, $gone, $wide, [int]($itsPicture.Length / 4 / $wide), [int]$first.Left, [int]$first.Top, [int]$first.Right, [int]$first.Bottom)
                        Behind = Get-Named $itsPicture $itsDesk $bare $gone $wide $first
                    }
                }
                $other = { param($One, $Two) [Math]::Round([KaleoCi.Bars]::Unlike((Get-Cut (Get-Whole "$name-$One-alone") $wide $label), (Get-Cut (Get-Whole "$name-$Two-alone") $wide $label), 20), 1) }
                $turned = & $other 'short' 'long'
                $back = & $other 'short' 'short-again'
                if ($turned -lt 3 -or $back -gt 1) { throw "the icon left of the clock is not the one renamed, or it moved: its name's place $turned % unlike with the long one, $back % with the short one again" }
                $line = "RENAMED ${name}: $(($seen | ForEach-Object { "$($_.Step) $($_.Ground) round the first line, $($_.Behind) behind it" }) -join '; ') (of 255 from the bare glass at most 3 with the short name, a box or a patch with the long one, whose letters stand out at most 1.3; KD-576)"
                if ($seen[0].Ground -gt 3 -or $seen[1].Behind -gt 1.3 -or $seen[2].Ground -gt 3) { Write-Wrong $line } else { Write-Host "  $line" }
                $judged++
            } finally { Remove-Item (Join-Path $folder 'K.txt'), (Join-Path $folder 'Quarterlybudgetsandplans.txt') -ErrorAction SilentlyContinue }
        } catch { Write-NotJudged "${name}: $_ (KD-576)" }
        finally { Reset-Dock; Write-Host '::endgroup::' }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    [void](Set-IconsOut)
    Write-Host "WIDGET NAMES: $judged of $of cells were judged (KD-576)."
}
function Set-Widgets($Items) {
    Edit-Settings {
        param($settings)
        $settings.dock.hide = 'never'
        $settings | Add-Member -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{ items = @($Items); dock = @() }) -Force
    }
}
$WidgetKinds = 'clock', 'date', 'month', 'nowPlaying', 'focus', 'memory', 'cpu', 'timer', 'stopwatch', 'worldClock', 'calculator', 'unitConverter', 'todos', 'notifications', 'diskSpace', 'networkSpeed', 'alarm', 'timeUntil', 'timeZones', 'quickNote', 'water', 'breakReminder', 'uptime', 'weekNumber', 'analogClock', 'keepAwake', 'recycleBin', 'nextEvent', 'quoteOfTheDay', 'volume', 'stickyNote', 'sun'
$WidgetDips = @{ S = @(164, 164); M = @(344, 164); L = @(344, 344) }
# Every text of 32 kinds in S and M and of 16 in L, by its letters as they are
# on the screen: Dark over the light wallpaper, Light over the dark one, and
# Auto over the light one beside them. None of them asks a service.
function Test-WidgetSizes([string]$Tones = 'dark,light,auto', [string]$Style = 'clear', [string]$Paper = '', [string]$OnlySizes = 'S,M,L') {
    $title = 'Kaleo Dock widgets'
    $judged = 0
    $of = 0
    foreach ($tone in $Tones -split ',') {
        $script:state = if ($Paper) { "widget-sizes-$Style-$tone-on-$($Paper.TrimStart('#'))" } else { "widget-sizes-$tone" }
        Write-Host "::group::$script:state"
        if ($Paper) { Set-FlatPaper $script:state $Paper $Paper 1 } else { [KaleoCi.Walls]::Set($script:own[$(if ($tone -eq 'light') { 'dark' } else { 'light' })], 4) }
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Switch-DeskIcons $false
        foreach ($page in @('S', 0, 32), @('M', 0, 16), @('M', 16, 16), @('L', 0, 8), @('L', 8, 8)) {
            $size, $from, $many = $page
            if ($size -notin ($OnlySizes -split ',')) { continue }
            $name = "$script:state-$size$(if ($page[0] -ne 'S') { "-$($from / $many + 1)" })$(if ($null -ne $script:collect) { "-at-$script:shift" })"
            $dip = $WidgetDips[$size]
            $across = if ($size -eq 'S') { 8 } else { 4 }
            $kinds = $WidgetKinds[$from..($from + $many - 1)]
            $of += $kinds.Count
            try {
                Set-StartSettings $tone $Style
                Set-Widgets (0..($kinds.Count - 1) | ForEach-Object {
                        [pscustomobject]@{ id = $_ + 1; kind = $kinds[$_]; size = $size; x = 24 + $script:shift + ($dip[0] + 16) * ($_ % $across); y = [int](24 + ($dip[1] + 16) * [Math]::Floor($_ / $across)) }
                    })
                Start-LookDock
                Start-Sleep -Seconds 6
                # The Island lies over the widgets in the top row.
                $island = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
                [void][KaleoCi.Native]::ShowWindow($island, 0)
                Start-Sleep -Seconds 1
                # Windows is told of a page's texts only once it has asked, and
                # with many widgets it takes a while: until each has said one.
                $of_it = {
                    param($item)
                    $left = $item.x * $script:scale
                    $top = $item.y * $script:scale
                    $faces | Where-Object { $_.Left -ge $left - 2 -and $_.Top -ge $top - 2 -and $_.Right -le $left + $dip[0] * $script:scale + 2 -and $_.Bottom -le $top + $dip[1] * $script:scale + 2 }
                }
                $watch = [Diagnostics.Stopwatch]::StartNew()
                do {
                    $faces = @(Get-Faces $title)
                    $silent = @((Read-Settings).widgets.items | Where-Object { ($_.kind -ne 'analogClock' -or $size -ne 'S') -and -not @(& $of_it $_).Count })
                    if ($silent.Count) { Start-Sleep -Milliseconds 700 }
                } while ($silent.Count -and $watch.Elapsed.TotalSeconds -lt 20)
                Write-Host "  ${name}: $($faces.Count) texts and buttons after $([int]$watch.Elapsed.TotalMilliseconds) ms, $($silent.Count) widgets without one"
                Save-Picture $name
                Save-Without "$name-without" @($title)
                # On Auto nothing goes against the wallpaper: no panels there.
                if ($tone -ne 'auto' -and $null -eq $script:collect) { Test-PanelSpaces $name $faces }
                # Where Kaleo has them: one that had no room lies elsewhere.
                foreach ($item in (Read-Settings).widgets.items) {
                    $its = @(& $of_it $item)
                    if (-not $its.Count -and $item.kind -eq 'analogClock' -and $size -eq 'S') { $judged++; Write-Host "  $name, analogClock: a dial, it has no text"; continue }
                    if (-not $its.Count) { Write-NotJudged "$name, $($item.kind): it tells Windows of no text"; continue }
                    Write-Faces "$name, $($item.kind)" $its $name "$name-without" -NoVerdict:($null -ne $script:collect)
                    $judged++
                }
            } catch { Write-NotJudged "${name}: $_" }
            finally { Reset-Dock }
        }
        Write-Host '::endgroup::'
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    Write-Host "WIDGET SIZES: $judged of $of widgets were looked at."
}
# A widget in a tone against the wallpaper as its song changes to a long name
# and back, as it is dragged, and as it is made large and small: no frame that
# is neither the old picture nor the new one, and nothing of the old one left.
function Test-WidgetFilms([string]$Tones = 'dark,light') {
    $title = 'Kaleo Dock widgets'
    $size = $WidgetDips.M
    $x = 420
    $y = 200
    foreach ($tone in $Tones -split ',') {
        $script:state = "widget-films-$tone"
        Write-Host "::group::$script:state"
        $film = $null
        try {
            [KaleoCi.Walls]::Set($script:own[$(if ($tone -eq 'light') { 'dark' } else { 'light' })], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $false
            Set-StartSettings $tone
            Set-Widgets @([pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'M'; x = $x; y = $y })
            Start-LookDock
            Start-Sleep -Seconds 5
            if (-not (Test-Path (Join-Path $BenchDir 'song-player.exe'))) { throw 'the player that changes its song is not there' }
            # At full size, 24 DIP more on each side than it has.
            $box = { param($Left, $Top, $Dip) [Drawing.Rectangle]::new([int](($Left - 24) * $script:scale), [int][Math]::Max(0, ($Top - 24) * $script:scale), [int](($Dip[0] + 48) * $script:scale), [int](($Dip[1] + 48) * $script:scale)) }
            $its = & $box $x $y $size
            foreach ($song in 1234567890, 7) {
                $name = "$script:state-song-$(if ($song -eq 7) { 'short' } else { 'long' })"
                try {
                    $film = [KaleoCi.Film+Camera]::new($its.X, $its.Y, $its.Width, $its.Height, 'no panel here', 'Kaleo Dock')
                    Start-Sleep -Milliseconds 700
                    $script:player.StandardInput.WriteLine("song $song")
                    $script:player.StandardInput.Flush()
                    Start-Sleep -Milliseconds 3500
                    Write-Film $film $name
                } catch { Write-NotJudged "${name}: $_ (KD-484)" }
                finally { if ($film) { $film.Dispose(); $film = $null } }
            }
            # Dragged by its corner, where no button is.
            $script:hold = @([int](($x + 9) * $script:scale), [int](($y + 9) * $script:scale))
            $name = "$script:state-drag"
            $to = @(($x + 320), ($y + 170))
            $wide = [KaleoCi.Native]::GetSystemMetrics(0)
            $film = [KaleoCi.Film+Camera]::new(0, 0, $wide, [int](720 * $script:scale), 'no panel here', 'Kaleo Dock')
            Send-PointerTo $script:hold[0] $script:hold[1]
            Start-Sleep -Milliseconds 500
            [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
            foreach ($n in 1..24) {
                Send-PointerTo ([int]($script:hold[0] + 320 * $script:scale * $n / 24)) ([int]($script:hold[1] + 170 * $script:scale * $n / 24))
                Start-Sleep -Milliseconds 40
            }
            Start-Sleep -Milliseconds 200
            [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
            Send-PointerAside
            Start-Sleep -Seconds 2
            $frames = @(Get-FilmShots $film)
            $new = @($frames | Where-Object New)
            Save-Film @($new | Select-Object -First 16) $film.Width $film.Height "$name-film"
            $film.Dispose()
            $film = $null
            Write-Host "  ${name}: $($new.Count) pictures in the film; what it looks like on its way is judged by eye"
            Write-Left $name $title @($to[0], $to[1], $size)
            foreach ($next in @('Large', $WidgetDips.L), @('Small', $WidgetDips.S)) {
                $name = "$script:state-$($next[0].ToLowerInvariant())"
                try {
                    # Its place is Kaleo's: the grid may have moved it.
                    $at = (Read-Settings).widgets.items[0]
                    [void](Open-ContextMenu ([int](($at.x + 9) * $script:scale)) ([int](($at.y + 9) * $script:scale)))
                    $row = Wait-MenuRow $next[0]
                    $its = & $box $at.x $at.y $WidgetDips.L
                    $film = [KaleoCi.Film+Camera]::new($its.X, $its.Y, $its.Width, $its.Height, 'no panel here', 'Kaleo Dock')
                    Start-Sleep -Milliseconds 300
                    Send-Click ([int]($row.X + $row.Width / 2)) ([int]($row.Y + $row.Height / 2))
                    Send-PointerAside
                    Start-Sleep -Milliseconds 3500
                    $frames = @(Get-FilmShots $film)
                    Save-Film @($frames | Where-Object New | Select-Object -First 16) $film.Width $film.Height "$name-film"
                    $at = (Read-Settings).widgets.items[0]
                    if ($at.size -ne $next[0].Substring(0, 1)) { throw "it is $($at.size) and not $($next[0])" }
                    $came = @($script:windows | Where-Object { -not [KaleoCi.Native]::IsIconic($_) }).Count
                    if ($came) {
                        Write-Wrong "STAYS MINIMISED ${name}: $came minimised windows came up as the size was picked (KD-542)"
                        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                    } else { Write-Host "  STAYS MINIMISED ${name}: right, all $($script:windows.Count) windows are minimised after the size was picked" }
                    Write-Left $name $title @($at.x, $at.y, $next[1])
                } catch { Write-NotJudged "${name}: $_ (KD-484)"; Send-Escape; Send-PointerAside }
                finally { if ($film) { $film.Dispose(); $film = $null } }
            }
        } catch { Write-NotJudged "${script:state}: $_ (KD-484)" }
        finally {
            if ($film) { $film.Dispose() }
            Send-PointerAside
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
}
# A film's frames, each with the picture that was on the screen in it.
function Get-FilmShots($Film) {
    $pixels = $null
    foreach ($shot in $Film.Cut()) {
        if ($shot.Pixels) { $pixels = $shot.Pixels }
        if ($pixels) { [pscustomobject]@{ Ms = [int]$shot.At; Pixels = $pixels; New = [bool]$shot.Pixels } }
    }
}
# One change in a place that stays: its first and its last picture, and how
# much of each between is neither.
function Write-Film($Film, [string]$Name) {
    $frames = @(Get-FilmShots $Film)
    $new = @($frames | Where-Object New)
    if ($new.Count -lt 2) { throw 'nothing changed in the film' }
    $first = $new[0].Pixels
    $last = $new[$new.Count - 1].Pixels
    $off = @($new | ForEach-Object { [pscustomobject]@{ Ms = $_.Ms; Off = [Math]::Round([KaleoCi.Bars]::Strays($_.Pixels, $first, $last, $Film.Width, $Film.Height, 6, 14), 1) } })
    $most = ($off | Measure-Object Off -Maximum).Maximum
    Save-Film @($new | Select-Object -First 16) $Film.Width $Film.Height "$Name-film"
    $line = "FLASH ${Name}: at most $most % of the widget is neither as before nor as after; by ms: $(($off | Select-Object -First 30 | ForEach-Object { "$($_.Ms):$($_.Off)" }) -join ' ')"
    if ($most -gt 2) { Write-Wrong "$line (at most 2, KD-484)" } else { Write-Host "  $line" }
}
# Nothing of a widget is left outside the place it has now: there the desktop
# is as it is without the widgets.
function Write-Left([string]$Name, [string]$Title, $Now) {
    # A menu that closes leaves a minimised window alone.
    $came = @($script:windows | Where-Object { -not [KaleoCi.Native]::IsIconic($_) })
    if ($came.Count) {
        Write-Wrong "STAYS MINIMISED ${Name}: $($came.Count) minimised windows came up again"
        foreach ($hwnd in $came) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Start-Sleep -Seconds 1
    }
    Save-Picture "$Name-after"
    Save-Without "$Name-without" @($Title)
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $with = Get-Whole "$Name-after"
    $away = Get-Whole "$Name-without"
    # Its shadow reaches a little way out of it.
    $edge = 40 * $script:scale
    $its = @{ Left = [int]($Now[0] * $script:scale - $edge); Top = [int]($Now[1] * $script:scale - $edge); Right = [int](($Now[0] + $Now[2][0]) * $script:scale + $edge); Bottom = [int](($Now[1] + $Now[2][1]) * $script:scale + $edge) }
    $foot = [int](700 * $script:scale)
    # Below the closed Island, above the dock.
    $head = [int](70 * $script:scale)
    $parts = @{ left = @{ Left = 0; Top = $head; Right = $its.Left; Bottom = $foot }; right = @{ Left = $its.Right; Top = $head; Right = $wide; Bottom = $foot }; above = @{ Left = $its.Left; Top = $head; Right = $its.Right; Bottom = $its.Top }; below = @{ Left = $its.Left; Top = $its.Bottom; Right = $its.Right; Bottom = $foot } }
    $said = @()
    $worst = 0
    foreach ($side in $parts.Keys) {
        $part = $parts[$side]
        if ($part.Right - $part.Left -lt 8 -or $part.Bottom - $part.Top -lt 8) { continue }
        $a = Get-Cut $with $wide $part
        $b = Get-Cut $away $wide $part
        $is = [Math]::Round([KaleoCi.Bars]::Strays($a, $b, $b, $part.Right - $part.Left, $part.Bottom - $part.Top, 6, 5) * ($part.Right - $part.Left) * ($part.Bottom - $part.Top) / 100 / ($script:scale * $script:scale))
        $worst = [Math]::Max($worst, $is)
        $said += "$side $is"
    }
    $line = "LEFT BEHIND ${Name}: square DIP that aren't as without the widget, outside its place: $($said -join ', ')"
    if ($worst -gt 200) { Write-Wrong "$line (at most 200, KD-484)" } else { Write-Host "  $line" }
}
# A window the user minimised stays so when a panel, a menu or the open Island
# closes, by Esc, by a second press and by a press beside it. It was the last
# one with the keyboard, and all others are minimised too: a look at the clock
# brought it up again.
# KD-542: a size picked in a widget's menu while a person writes in a window.
# The next letter has to land there.
function Test-LetterLands {
    $script:state = 'letter-lands'
    try {
        # A plain window for writing: the new Notepad tells of no page.
        $title = 'Fieldnote to write in'
        $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', '#FAFAF8', '-Title', "`"$title`"", '-Box', '1150,120,700,600', '-Write'
        Wait-Until -TimeoutMs 20000 -What "the window $title" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -ne [IntPtr]::Zero } | Out-Null
        $note = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
        # Its process was started hidden, and so is its first window.
        [void][KaleoCi.Native]::ShowWindow($note, 5)
        $count = {
            $is = [KaleoCi.LookDesk]::Letters($note)
            if ($is -lt 0) { throw 'the window for writing has no field that tells its letters' }
            $is
        }
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Set-StartSettings 'auto'
        Set-Widgets @([pscustomobject]@{ id = 1; kind = 'clock'; size = 'S'; x = 200; y = 200 })
        Start-LookDock
        Start-Sleep -Seconds 5
        foreach ($next in 'Medium', 'Large', 'Small') {
            $name = "letter-lands-$($next.ToLowerInvariant())"
            try {
                # Where it really is, in the middle of its field.
                $r = Get-WindowRect $note
                $x = [int](($r.Left + $r.Right) / 2)
                $y = [int](($r.Top + $r.Bottom) / 2)
                Send-Click $x $y
                $front = [Diagnostics.Stopwatch]::StartNew()
                while ([KaleoCi.Native]::GetForegroundWindow() -ne $note -and $front.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 100 }
                if ([KaleoCi.Native]::GetForegroundWindow() -ne $note) {
                    Save-Picture "$name-not-in-front"
                    throw "the window for writing did not come to the front: it is at $($r.Left),$($r.Top)-$($r.Right),$($r.Bottom), seen: $([KaleoCi.Native]::IsWindowVisible($note)), away: $([KaleoCi.Native]::IsIconic($note)); at $x,$y lies '$([KaleoCi.LookDesk]::TitleOf((Get-WindowAtPoint $x $y)))', in front is '$([KaleoCi.LookDesk]::TitleOf([KaleoCi.Native]::GetForegroundWindow()))'"
                }
                $was = & $count
                $at = (Read-Settings).widgets.items[0]
                [void](Open-ContextMenu ([int](($at.x + 9) * $script:scale)) ([int](($at.y + 9) * $script:scale)))
                $row = Wait-MenuRow $next
                Send-Click ([int]($row.X + $row.Width / 2)) ([int]($row.Y + $row.Height / 2))
                Start-Sleep -Milliseconds 1500
                [KaleoCi.LookDesk]::Key(0x4B, $false)
                [KaleoCi.LookDesk]::Key(0x4B, $true)
                Start-Sleep -Milliseconds 700
                $more = (& $count) - $was
                Save-Picture $name
                if ((Read-Settings).widgets.items[0].size -ne $next.Substring(0, 1)) { throw "the widget did not become $next" }
                if ($more -eq 1) { Write-Host "  LETTER LANDS ${name}: right, the letter is in the window for writing" }
                else { Write-Wrong "LETTER LANDS ${name}: the letter is not in the window for writing ($more letters more, in front: $([KaleoCi.LookDesk]::TitleOf([KaleoCi.Native]::GetForegroundWindow()))) (KD-542)" }
            } catch { Write-NotJudged "${name}: $_ (KD-542)"; Send-Escape }
        }
    } catch { Write-NotJudged "letter-lands: $_ (KD-542)" }
    finally { Send-PointerAside; Close-Words; Reset-Dock }
}
function Test-StaysMinimised {
    $press = { param($Tile, $Right) $at = Get-DockPoint $Tile; Send-Click $at[0] $at[1] $Right }
    $clock = '^\d{1,2}:\d{2}\b'
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $beside = { Send-Click ([int]($wide * 0.3)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) * 0.4)) }
    $ways = @(
        @{ Name = 'clock-esc'; Title = 'Kaleo Dock clock'; Open = { & $press $clock $false }; Shut = { Send-Escape } }
        @{ Name = 'clock-second-press'; Title = 'Kaleo Dock clock'; Open = { & $press $clock $false }; Shut = { & $press $clock $false } }
        @{ Name = 'clock-press-beside'; Title = 'Kaleo Dock clock'; Open = { & $press $clock $false }; Shut = $beside }
        @{ Name = 'control-esc'; Title = 'Kaleo Dock Control Center'; Open = { & $press '^(Ethernet|Wi-Fi|Internet)' $false }; Shut = { Send-Escape } }
        @{ Name = 'search-esc'; Title = 'Kaleo Dock search'; Open = { & $press '^Search$' $false }; Shut = { Send-Escape } }
        @{ Name = 'app-menu-esc'; Title = 'Kaleo Dock menu'; Open = { & $press @('^File Explorer, ') $true }; Shut = { Send-Escape } }
        @{ Name = 'island-esc'; Title = 'Kaleo Dock Island'; Open = { Open-Island }; Shut = { Send-Escape } }
    )
    Set-StartSettings 'auto'
    Edit-Settings { param($settings) $settings.dock.hide = 'never' }
    [KaleoCi.Walls]::Set($script:own.light, 4)
    $script:state = 'stays-minimised'
    $judged = 0
    $up = @()
    # As the panels' round did it where it came up: every window is put away,
    # one after the other, and then Kaleo starts. What Windows calls the
    # window in front may still be the last of them.
    $such = 0
    foreach ($n in 1..6) {
        if ($such -ge 2) { break }
        $name = "stays-minimised-start-$n"
        try {
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 9) }
            $last = $script:windows[$script:windows.Count - 1]
            Start-Sleep -Seconds 1
            # A press on its title brings it to the front, as a hand does.
            [void][KaleoCi.LookDesk]::MoveWindow($last, 300, 160, 900, 500, $true)
            [void][KaleoCi.LookDesk]::SetForegroundWindow($last)
            Send-Click 700 172
            Start-Sleep -Milliseconds 700
            if ([KaleoCi.Native]::GetForegroundWindow() -ne $last) { Write-Host "  ${name}: the last window did not come to the front" }
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            $front = [KaleoCi.Native]::GetForegroundWindow()
            $case = $front -in $script:windows
            Write-Host "  ${name}: as Kaleo starts the window in front is $(if ($front -eq [IntPtr]::Zero) { 'none' } elseif ($front -in $script:windows) { "one of the desk's, minimised $([KaleoCi.Native]::IsIconic($front))" } else { 'another' })"
            Start-LookDock
            Wait-Until -TimeoutMs 30000 -What 'the network sign' -Condition { try { [bool](Get-DockPoint '^(Ethernet|Wi-Fi|Internet)') } catch { $false } } | Out-Null
            Start-Sleep -Seconds 3
            $at = Get-LogLength
            & $ways[3].Open
            Wait-Open $ways[3].Title
            if (@($script:windows | Where-Object { -not [KaleoCi.Native]::IsIconic($_) }).Count) { throw 'a window came up before the panel closed' }
            Send-Escape
            Send-PointerAside
            Start-Sleep -Seconds 2
            Save-Picture "$name-closed"
            $came = @($script:windows | Where-Object { -not [KaleoCi.Native]::IsIconic($_) }).Count
            if ($case) { $such++ }
            $said = ((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'keyboard' } | Select-Object -Last 2 | ForEach-Object { $_.Trim() -replace '^\S+\s+' }) -join ' / '
            if ($came) { $up += "start-$n"; Write-Wrong "STAYS MINIMISED ${name}: $came minimised windows came up again as Control Center closed ($said)" } else { Write-Host "  STAYS MINIMISED ${name}: right ($said)" }
        } catch { Write-NotJudged "${name}: $_"; Send-Escape; Send-PointerAside }
        finally { Reset-Dock }
    }
    if (-not $such) { Write-NotJudged 'stays-minimised: in none of the starts was a minimised window still the one in front' }
    try {
        Start-LookDock
        Start-Sleep -Seconds 4
        $note = $script:windows[$script:windows.Count - 1]
        foreach ($way in $ways) {
            $name = "stays-minimised-$($way.Name)"
            try {
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Start-Sleep -Milliseconds 800
                [void][KaleoCi.Native]::ShowWindow($note, 9)
                Start-Sleep -Milliseconds 300
                [void][KaleoCi.LookDesk]::SetForegroundWindow($note)
                # In front, and the dock has heard of it.
                Wait-Until -TimeoutMs 4000 -What 'the window in front' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq $note } | Out-Null
                Start-Sleep -Milliseconds 700
                [void][KaleoCi.Native]::ShowWindow($note, 6)
                Start-Sleep -Seconds 1
                if (@($script:windows | Where-Object { -not [KaleoCi.Native]::IsIconic($_) }).Count) { throw 'a window is not minimised before the panel opens' }
                $at = Get-LogLength
                & $way.Open
                Wait-Open $way.Title
                Save-Picture "$name-open"
                if (@($script:windows | Where-Object { -not [KaleoCi.Native]::IsIconic($_) }).Count) { throw 'a window came up as the panel opened' }
                & $way.Shut
                Send-PointerAside
                Start-Sleep -Seconds 2
                Save-Picture "$name-closed"
                $came = @($script:windows | Where-Object { -not [KaleoCi.Native]::IsIconic($_) }).Count
                $judged++
                $said = ((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'keyboard' } | Select-Object -Last 2 | ForEach-Object { $_.Trim() -replace '^\S+\s+' }) -join ' / '
                if ($came) { $up += $way.Name; Write-Wrong "STAYS MINIMISED ${name}: $came minimised windows came up again as it closed ($said)" } else { Write-Host "  STAYS MINIMISED ${name}: right ($said)" }
            } catch { Write-NotJudged "${name}: $_"; Send-Escape; Send-PointerAside }
        }
    } catch { Write-NotJudged "stays-minimised: $_" }
    finally { Reset-Dock }
    Test-LetterLands
    Write-Host "STAYS MINIMISED: $judged of $($ways.Count) ways to close and $such starts with a minimised window still in front were judged, a window came up after $($up.Count)$(if ($up.Count) { ": $($up -join ', ')" })"
}
# The dock's signs on a side or on top, each as one place: the stacked clock
# there has no half for the date. In $Texts' shape, for Write-Reads.
function Get-SideTexts {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $all = @([Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.BoundingRectangle.Width -gt 0 })
    foreach ($sign in @('search', '^Search$', 3), @('arrow', '^Show hidden icons$', 3), @('language', '^Keyboard: ', 4.5), @('network', '^(Ethernet|Wi-Fi|Internet)', 3), @('clock', '^\d{1,2}:\d{2}\b', 4.5), @('bell', '^Notifications(,|$)', 3)) {
        $one = $all | Where-Object { $_.Current.Name -match $sign[1] } | Select-Object -First 1
        if (-not $one) { Write-Host "    this dock has no $($sign[0])"; continue }
        $at = $one.Current.BoundingRectangle
        [pscustomobject]@{ Name = $sign[0]; Limit = $sign[2]; Part = [Drawing.Rectangle]::new([int]($at.Left + 0.12 * $at.Width), [int]($at.Top + 0.12 * $at.Height), [int](0.76 * $at.Width), [int](0.76 * $at.Height)) }
    }
}
# The dock's texts, the widgets' and the closed Island's as they are now, each
# against the same place without all three.
# The Focus timer's ring in the dock, 22 DIP right of its tile's left end: a
# sign with no words, so it is looked for by its shape (KD-545).
function Write-Ring([string]$Name) {
    try {
        $tile = [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ClassName -match '\bdock-w\b' -and $_.Current.Name -match 'Focus' } | Select-Object -First 1
        # As the app comes, Desktop, Focus and Create have the timer or are
        # given it; the other Scenes' docks have none.
        if (-not $tile -and $Name -match '-(game|stream|chill|night|code)$') { Write-Host "  RING ${Name}: this Scene's dock has no timer"; return }
        if (-not $tile) { throw 'the dock tells of no Focus timer' }
        $r = $tile.Current.BoundingRectangle
        $half = [int](15 * $script:scale)
        $x = [int]($r.Left + 22 * $script:scale)
        $y = [int]($r.Top + $r.Height / 2)
        $is = [KaleoCi.Bars]::Ring((Get-Bytes $Name ([Drawing.Rectangle]::new($x - $half, $y - $half, 2 * $half, 2 * $half))), 2 * $half, 8.75 * $script:scale)
        $line = "RING ${Name}: the timer tile's ring $([Math]::Round($is[0], 1)) to 1 for half of its way round, $([Math]::Round($is[1], 1)) for nine tenths (limit 1.3 for the empty track, 3 for the part that has run; no timer runs here, KD-545)"
        # 1.3 itself passes, as it is said here (KD Tester, 2026-12-27).
        if ([Math]::Round($is[0], 1) -lt 1.3) { Write-Wrong $line } else { Write-Host "  $line" }
    } catch { Write-NotJudged "RING ${Name}: $_ (KD-545)" }
}
# The part that has run: a timer of 25 minutes shows 14 degrees after one.
function Test-RunningRing {
    foreach ($tone in 'dark', 'light') {
        $script:state = "running-ring-$tone"
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings $tone
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            [KaleoCi.Walls]::Set($script:own[$tone], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-LookDock
            Start-Sleep -Seconds 4
            $tile = { [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ClassName -match '\bdock-w\b' -and $_.Current.Name -match '^Focus' } | Select-Object -First 1 }
            $one = & $tile
            if (-not $one) { throw 'the dock tells of no Focus timer' }
            # It runs on from the tone before.
            if ($one.Current.Name -notmatch 'Pause$') {
                $r = $one.Current.BoundingRectangle
                Send-Click ([int]($r.Left + $r.Width / 2)) ([int]($r.Top + $r.Height / 2))
            }
            Send-PointerAside
            Start-Sleep -Seconds 110
            $one = & $tile
            if ($one.Current.Name -notmatch 'Pause$') { throw "the timer does not run: $($one.Current.Name)" }
            $r = $one.Current.BoundingRectangle
            Save-Picture "$script:state-after-110-s"
            $half = [int](15 * $script:scale)
            $x = [int]($r.Left + 22 * $script:scale)
            $y = [int]($r.Top + $r.Height / 2)
            $has = [KaleoCi.Bars]::RingPart((Get-Bytes "$script:state-after-110-s" ([Drawing.Rectangle]::new($x - $half, $y - $half, 2 * $half, 2 * $half))), 2 * $half, 8 * $script:scale, 4, 20)
            $line = "RUN PART ${script:state}: $($one.Current.Name -replace '\. .*'), the part that has run stands $([Math]::Round($has, 1)) to 1 on the tile (limit 3, KD-545)"
            if ($has -lt 3) { Write-Wrong $line } else { Write-Host "  $line" }
        } catch { Write-NotJudged "${script:state}: $_ (KD-545)" }
        finally { Reset-Dock; Write-Host '::endgroup::' }
    }
}
# KD-551: the bell pressed at once after another panel was put away with Esc
# did not open the list once in four start checks. Each pair again and again;
# whatever doesn't come leaves its picture, its log and where the hand was.
# KD-557: the closed Island over a page whose tabs are light and which is dark
# below them, or the other way round, with the edge through the middle of a
# line of its text: the half above and the half below are each judged by the
# letters as they are drawn. A text taken as a whole reads by its better half.
function Write-Halves([string]$Name, $One, $Letters, [int]$At, [string]$With, [string]$Without) {
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $across = $One.Right - $One.Left + 6
    $top = $One.Top + $Letters[0]
    $foot = $top + $Letters[1]
    # Where the edge really is, from the picture without the Island.
    $box = @{ Left = $One.Left - 3; Right = $One.Right + 3; Top = $At - 12; Bottom = $At + 12 }
    $away = Get-Cut (Get-Whole $Without) $wide $box
    $row = { param($y) $n = ($y * $across + 1) * 4; 0.2126 * $away[$n + 2] + 0.7152 * $away[$n + 1] + 0.0722 * $away[$n] }
    $edge = 0
    $jump = 0
    for ($y = 1; $y -lt 24; $y++) {
        $is = [Math]::Abs((& $row $y) - (& $row ($y - 1)))
        if ($is -gt $jump) { $jump = $is; $edge = $box.Top + $y }
    }
    if ($jump -lt 100) { Write-NotJudged "HALVES ${Name}: no edge lies at row $At (KD-557)"; return }
    $halves = if ($edge -le $top + 1) { , @{ Name = 'all of it below the edge'; Top = [Math]::Max($top - 2, $edge + 1); Bottom = $foot + 2 } }
    elseif ($edge -ge $foot - 1) { , @{ Name = 'all of it above the edge'; Top = $top - 2; Bottom = [Math]::Min($foot + 2, $edge - 1) } }
    else { @{ Name = 'above the edge'; Top = $top - 2; Bottom = $edge - 1 }, @{ Name = 'below the edge'; Top = $edge + 1; Bottom = $foot + 2 } }
    $said = @()
    $faint = $false
    foreach ($half in $halves) {
        $part = @{ Left = $One.Left - 3; Right = $One.Right + 3; Top = $half.Top; Bottom = $half.Bottom }
        $deep = $part.Bottom - $part.Top
        if ($deep -lt 6) { Write-NotJudged "HALVES ${Name}: only $deep rows of '$($One.Name)' lie $($half.Name) (KD-557)"; return }
        $lines = @([KaleoCi.Bars]::Lines((Get-Cut (Get-Whole $With) $wide $part), (Get-Cut (Get-Whole $Without) $wide $part), $across, $deep) | Where-Object { $_[2] -le 70 })
        # What stands out by less than Lines sees is not there for an eye.
        $has = if ($lines.Count) { [Math]::Round(($lines | ForEach-Object { $_[9] } | Measure-Object -Maximum).Maximum, 1) } else { 1 }
        $said += "$($half.Name) $has"
        if ($has -lt 4.5) { $faint = $true }
    }
    $line = "HALVES ${Name}, '$($One.Name)': $($said -join ', ') to 1 (limit 4.5, KD-557)"
    if ($faint) { Write-Wrong $line } else { Write-Host "  $line" }
}
# KD-557: a window's edge comes behind the closed Island, and goes again. The
# glass there may grow for it, and has to go back with it: the core chat, 2026-12-27,
# "gone again with it". How much of what lies behind is covered is read off the
# edge itself: how far its two sides are apart in the pill, next to beside it.
function Write-EdgeFilm([string]$Name, $Faces, [int]$At, $Pair) {
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $high = [KaleoCi.Native]::GetSystemMetrics(1)
    $left = [int](($Faces | Measure-Object Left -Minimum).Minimum)
    $right = [int](($Faces | Measure-Object Right -Maximum).Maximum)
    $from = 2 * [int](($left - 130 * $script:scale) / 2)
    $film = $null
    try {
        $title = "Fieldnote, an edge that comes, $($Pair[0])"
        $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $Pair[1], '-Over', "$($Pair[2]),$At", '-Title', "`"$title`"", '-Box', "0,-40,$wide,$($high + 38)"
        Wait-Until -TimeoutMs 20000 -What "the window $title" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -ne [IntPtr]::Zero } | Out-Null
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
        [void][KaleoCi.Native]::ShowWindow($hwnd, 5)
        Start-Sleep -Milliseconds 1500
        [void][KaleoCi.Native]::ShowWindow($hwnd, 0)
        Send-PointerAside
        Start-Sleep -Seconds 4
        $since = Get-LogLength
        $film = [KaleoCi.Film+Camera]::new($from, 0, 2 * [int](($right + 130 * $script:scale - $from) / 2), 2 * [int](40 * $script:scale), 'no panel here', 'Kaleo Dock Island')
        $clock = [Diagnostics.Stopwatch]::StartNew()
        Start-Sleep -Milliseconds 500
        $comes = $clock.ElapsedMilliseconds
        [void][KaleoCi.Native]::ShowWindow($hwnd, 5)
        [void][KaleoCi.LookDesk]::SetForegroundWindow($hwnd)
        Start-Sleep -Milliseconds 3500
        $goes = $clock.ElapsedMilliseconds
        [void][KaleoCi.Native]::ShowWindow($hwnd, 0)
        Start-Sleep -Milliseconds 3500
        $shots = @($film.Cut() | Where-Object Pixels)
        if ($shots.Count -lt 4) { throw "only $($shots.Count) pictures" }
        $across = $film.Width
        $y = [int]($At / 2)
        # Four rows on each side, one off the edge; the middle of a row is the
        # ground, whatever letters stand on it.
        $apart = {
            param($Pixels, [int]$A, [int]$B)
            $over = [KaleoCi.Bars]::Ground((Get-Cut $Pixels $across @{ Left = $A; Right = $B; Top = $y - 5; Bottom = $y - 1 }))
            $under = [KaleoCi.Bars]::Ground((Get-Cut $Pixels $across @{ Left = $A; Right = $B; Top = $y + 1; Bottom = $y + 5 }))
            [Math]::Abs($over[1] - $under[1])
        }
        $covers = @(foreach ($shot in $shots) {
                $out = & $apart $shot.Pixels 2 14
                if ($out -lt 60) { continue }
                [pscustomobject]@{ Ms = [int]($shot.At - $comes); Covers = [int](100 * (1 - (& $apart $shot.Pixels ([int](($left - $from) / 2)) ([int](($right - $from) / 2))) / $out)) }
            })
        $came = @($shots | Where-Object { $_.At -ge $comes -and $_.At -lt $goes })
        $went = @($shots | Where-Object { $_.At -ge $goes })
        $some = @(@($shots | Where-Object { $_.At -lt $comes } | Select-Object -Last 1) + @($came | Select-Object -First 7) + @($came | Select-Object -Last 1) + @($went | Select-Object -First 6) + @($went | Select-Object -Last 1) | Where-Object { $_ })
        Save-Film @($some | ForEach-Object { [pscustomobject]@{ Ms = [int]($_.At - $comes); Pixels = $_.Pixels } }) $across $film.Height "$Name-film"
        Write-Host "  EDGE ${Name}: the edge comes at 0 ms and goes at $($goes - $comes) ms. Of it the pill covers, by ms: $(($covers | Select-Object -First 40 | ForEach-Object { "$($_.Ms):$($_.Covers)%" }) -join ' ')"
        (Read-LogSince $since) -split "`r?`n" | Where-Object { $_ -match 'island: look' } | Select-Object -First 8 | ForEach-Object { Write-Host "    $("$_".Trim())" }
        # The pill's ground before the edge came and a while after it went.
        $ground = { param($Pixels) [KaleoCi.Bars]::Ground((Get-Cut $Pixels $across @{ Left = [int](($left - $from) / 2); Right = [int](($right - $from) / 2); Top = $y - 5; Bottom = $y + 5 })) }
        $was = & $ground (@($shots | Where-Object { $_.At -lt $comes })[-1]).Pixels
        $is = & $ground $shots[-1].Pixels
        $off = (0..2 | ForEach-Object { [Math]::Abs($was[$_] - $is[$_]) } | Measure-Object -Maximum).Maximum
        $line = "EDGE GONE ${Name}: the pill's ground is $($is -join ',') three seconds after the edge went, $($was -join ',') before it came (at most 3 apart)"
        if ($off -gt 3) { Write-Wrong "$line (KD-557)" } else { Write-Host "  $line" }
    } catch { Write-NotJudged "EDGE ${Name}: $_ (KD-557)" }
    finally { if ($film) { $film.Dispose() }; Close-Words; Start-Sleep -Seconds 1 }
}
function Test-MixedWindow {
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $high = [KaleoCi.Native]::GetSystemMetrics(1)
    $judged = 0
    # The song alone has its title and artist; beside a timer only its bars.
    # The timer runs on from one start to the next, so the song comes first.
    foreach ($case in @(foreach ($what in 'song', 'timer') { foreach ($tone in 'auto', 'dark', 'light') { , @($what, $tone) } })) {
        $what, $tone = $case
        $script:state = "mixed-window-$what-$tone"
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings $tone
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            [KaleoCi.Walls]::Set($script:own.light, 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-LookDock
            Start-Sleep -Seconds 4
            if ($what -eq 'timer') {
                # The Focus timer in the dock, pressed.
                $tile = [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ClassName -match '\bdock-w\b' -and $_.Current.Name -match '^Focus' } | Select-Object -First 1
                if (-not $tile) { throw 'the dock tells of no Focus timer' }
                if ($tile.Current.Name -notmatch 'Pause$') {
                    $r = $tile.Current.BoundingRectangle
                    Send-Click ([int]($r.Left + $r.Width / 2)) ([int]($r.Top + $r.Height / 2))
                }
            }
            Send-PointerAside
            Start-Sleep -Seconds 5
            # One that can't be seen over the plain wallpaper either is said to a
            # screen reader and not drawn ('Timer running').
            Save-Picture "$script:state-before"
            Save-Without "$script:state-before-without" @('Kaleo Dock Island')
            $there = Get-Whole "$script:state-before"
            $away = Get-Whole "$script:state-before-without"
            # Where in its place each one's letters stand, by its place's top.
            $letters = @{}
            $faces = @(foreach ($one in Get-Faces 'Kaleo Dock Island' | Where-Object Kind -eq 'Text') {
                    $line = [KaleoCi.Bars]::Lines((Get-Cut $there $wide $one), (Get-Cut $away $wide $one), $one.Right - $one.Left, $one.Bottom - $one.Top) | Sort-Object { $_[1] } -Descending | Select-Object -First 1
                    if ($line) { $letters[$one.Top] = @([int]$line[0], [int]$line[1]); $one }
                })
            if (-not $faces.Count) { throw 'no text of the closed Island was seen' }
            Write-Host "  the closed Island's texts: $(($faces | ForEach-Object { "'$($_.Name)' at $($_.Left),$($_.Top)-$($_.Right),$($_.Bottom)" }) -join '; ')"
            # One edge through the middle of each line's letters: two texts in
            # one line share it.
            $rows = @($faces | Group-Object Top | ForEach-Object { $its = $letters[[int]$_.Name]; [int]$_.Name + $its[0] + [int]($its[1] / 2) })
            if ($what -eq 'song' -and $tone -eq 'auto') {
                foreach ($pair in @('light over dark', '#18181C', '#F3F3F3'), @('dark over light', '#FAFAF8', '#202020')) {
                    Write-EdgeFilm "$script:state-film-$($pair[0] -replace ' ', '-')" $faces $rows[0] $pair
                }
            }
            foreach ($pair in @('light over dark', '#18181C', '#F3F3F3'), @('dark over light', '#FAFAF8', '#202020')) {
                foreach ($at in $rows) {
                    $name = "$script:state-$($pair[0] -replace ' ', '-')-at-$at"
                    try {
                        $title = "Fieldnote, $($pair[0])"
                        $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $pair[1], '-Over', "$($pair[2]),$at", '-Title', "`"$title`"", '-Box', "0,-40,$wide,$($high + 38)"
                        Wait-Until -TimeoutMs 20000 -What "the window $title" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -ne [IntPtr]::Zero } | Out-Null
                        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
                        [void][KaleoCi.Native]::ShowWindow($hwnd, 5)
                        [void][KaleoCi.LookDesk]::SetForegroundWindow($hwnd)
                        Send-PointerAside
                        Start-Sleep -Seconds 5
                        # The time runs: the texts as they are now.
                        $now = @(Get-Faces 'Kaleo Dock Island' | Where-Object { $_.Kind -eq 'Text' -and $letters[$_.Top] })
                        Save-Picture $name
                        Save-Without "$name-without" @('Kaleo Dock Island')
                        if (-not $now.Count) { throw 'no text of the Island is where it was' }
                        foreach ($one in $now) { Write-Halves $name $one $letters[$one.Top] $at $name "$name-without"; $judged++ }
                    } catch { Write-NotJudged "${name}: $_ (KD-557)" }
                    finally { Close-Words; Start-Sleep -Seconds 1 }
                }
            }
        } catch { Write-NotJudged "${script:state}: $_ (KD-557)" }
        finally { Close-Words; Reset-Dock; Write-Host '::endgroup::' }
    }
    Write-Host "MIXED WINDOW: $judged texts of the closed Island were looked at in two halves."
}
function Test-BellPresses {
    $script:state = 'bell-presses'
    $languages = $null
    $tiles = @{ Search = '^Search$'; Clock = '^\d{1,2}:\d{2}\b'; Notifications = '^Notifications(,|$)'; Language = '^Keyboard: ' }
    $sums = @()
    $shown = { param($At, $Kind, $Ms) try { Wait-Until -TimeoutMs $Ms -What "$Kind shown" -Condition { (Read-LogSince $At) -match "panels: shown.* kind=$Kind\b" } | Out-Null; $true } catch { $false } }
    Write-Host "::group::$script:state"
    try {
        Set-StartSettings 'light'
        [KaleoCi.Walls]::Set($script:own.light, 4)
        Set-Windows
        try {
            $languages = Get-WinUserLanguageList
            $two = New-WinUserLanguageList 'en-US'
            $two.Add('de-DE')
            Set-WinUserLanguageList $two -Force -WarningAction SilentlyContinue
        } catch { Write-Host "  no second keyboard layout: $_" }
        Start-LookDock
        Start-Sleep -Seconds 8
        foreach ($pair in @('Search', 'Notifications', 20), @('', 'Notifications', 10), @('Clock', 'Notifications', 10), @('Notifications', 'Language', 10)) {
            $came = 0
            $of = 0
            foreach ($n in 1..$pair[2]) {
                $name = "bell-presses-$(if ($pair[0]) { "$($pair[0])-then-" })$($pair[1])-$n".ToLowerInvariant()
                try {
                    Show-Dock
                    if ($pair[0]) {
                        $at = Get-LogLength
                        $point = Get-DockPoint $tiles[$pair[0]]
                        Send-Click $point[0] $point[1]
                        if (-not (& $shown $at $pair[0] 5000)) { Write-Wrong "BELL ${name}: $($pair[0]) itself did not come (KD-551)"; Save-Picture "$name-first"; Send-Escape; Start-Sleep -Seconds 1; continue }
                        Start-Sleep -Milliseconds 1200
                        Send-Escape
                        Show-Dock
                    }
                    $at = Get-LogLength
                    $point = Get-DockPoint $tiles[$pair[1]]
                    Send-Click $point[0] $point[1]
                    $under = [KaleoCi.LookDesk]::TitleOf((Get-WindowAtPoint $point[0] $point[1]))
                    $of++
                    if (& $shown $at $pair[1] 4000) { $came++; Start-Sleep -Milliseconds 700 }
                    else {
                        $log = Read-LogSince $at
                        Write-Wrong "BELL ${name}: it did not come in 4 s; pressed at $($point -join ','), under it '$under', the tile now at $((Get-DockPoint $tiles[$pair[1]]) -join ','), the press $(if ($log -match 'panels: tile clicked') { 'reached the dock' } else { 'did NOT reach the dock' }) (KD-551)"
                        Save-Picture $name
                        $log -split "`r?`n" | Select-Object -First 40 | ForEach-Object { Write-Host "    $("$_".Trim())" }
                    }
                } catch { Write-NotJudged "BELL ${name}: $_ (KD-551)" }
                Send-Escape
                Start-Sleep -Milliseconds 900
            }
            $sums += "$(if ($pair[0]) { "$($pair[0]) then " })$($pair[1]) $came of $of"
        }
    } catch { Write-NotJudged "the bell: $_ (KD-551)" }
    finally {
        Reset-Dock
        if ($languages) { try { Set-WinUserLanguageList $languages -Force -WarningAction SilentlyContinue } catch { Write-Host "  the languages stay as they are: $_" } }
        Write-Host '::endgroup::'
    }
    Write-Host "BELL PRESSES that brought their panel: $($sums -join ', ')"
}
# On Auto the glass stays as clear as it was on 27 December (8f734e87): more
# of it is only for a tone picked by hand. The guard and the help the app
# tells of in its log, and what the glass does to the screen, each against
# the figures kept from that build. A popup that takes the dock's tone now
# (KD-448) is told of by itself.
function Test-AutoClear {
    $kept = Join-Path $PSScriptRoot 'auto-clear.json'
    $was = if (Test-Path $kept) { Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable } else { @{} }
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $now = [ordered]@{}
    $more = @()
    $tones = @()
    $judged = 0
    $of = 0
    $look = {
        param([string]$Text, [string]$What)
        $line = if ($What -eq 'dock') { @([regex]::Matches($Text, "the dock's look look=Some\(TextLook \{ tone: (?<tone>\w+), guard: (?:Some\((?<guard>\d+)\)|None), help: (?<help>\d+)")) }
        elseif ($What -eq 'widgets') { @([regex]::Matches($Text, "a widget's look in each tone widget=.*?looks=\[InTone \{ texts: \S+ look: TextLook \{ tone: (?<tone>\w+), guard: (?:Some\((?<guard>\d+)\)|None), help: (?<help>\d+)")) }
        else { @([regex]::Matches($Text, "popup tone: picked what=`"$What`" tone=(?<tone>\w+) guard=(?<has>\w+) worst=\S+(?:[^\r\n]*? percent=(?<guard>\d+))?(?:[^\r\n]*? help=(?<help>\d+))?")) }
        if (-not $line.Count) { return $null }
        # A guard with no figure is a line this check can't read, not none.
        if ($line[-1].Groups['has'].Value -eq 'true' -and -not $line[-1].Groups['guard'].Success) {
            Write-Wrong "AUTO CLEAR: the app tells of a guard for the $What and not how much: $($line[-1].Value)"
            return $null
        }
        # The widgets tell one line each: the most of the last four.
        $last = @(if ($What -eq 'widgets') { $line | Select-Object -Last 4 } else { $line[$line.Count - 1] })
        @{ tone = $last[0].Groups['tone'].Value; guard = [int](($last | ForEach-Object { [int]"0$($_.Groups['guard'].Value)" } | Measure-Object -Maximum).Maximum); help = [int](($last | ForEach-Object { [int]"0$($_.Groups['help'].Value)" } | Measure-Object -Maximum).Maximum) }
    }
    $script:state = 'auto-clear'
    foreach ($ground in @('night', ''), @('chill', ''), @('focus', ''), @('grey', ''), @('light-window', '#FAFAF8'), @('dark-window', '#18181C')) {
        $on = "auto-clear-$($ground[0])"
        Write-Host "::group::$on"
        try {
            Set-StartSettings 'auto'
            # On Never a full-size window ends above the dock: over one it has
            # to come up from the edge.
            if (-not $ground[1]) { Edit-Settings { param($settings) $settings.dock.hide = 'never' } }
            if ($ground[0] -eq 'grey') { Set-FlatPaper 'own-grey' '#808080' '#808080' 0 }
            else { [KaleoCi.Walls]::Set($(if ($ground[1]) { $script:own.light } else { Copy-Wallpaper $ground[0] "own-clear-$($ground[0])" }), 4) }
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $false
            $start = Get-LogLength
            Start-LookDock
            Start-Sleep -Seconds 6
            if ($ground[1]) {
                Hide-Dock
                Open-Words $ground[1] $(if ($ground[1] -eq '#18181C') { '#ECECF0' } else { '#1C1C20' }) "Fieldnote in $($ground[0])"
                Show-Dock
                Start-Sleep -Seconds 3
            } else { Send-PointerAside }
            $glass = Get-DockGlassRect
            $boxes = [ordered]@{}
            $boxes['dock'] = @('dock', 'Kaleo Dock', $glass)
            # Between its rim and what stands in it.
            $boxes['dock-rim'] = @('dock', 'Kaleo Dock', [pscustomobject]@{ Left = $glass.Left + [int](24 * $script:scale); Right = $glass.Right - [int](24 * $script:scale); Top = $glass.Top + 3; Bottom = $glass.Top + [int](6 * $script:scale) })
            $boxes['island'] = @('island', 'Kaleo Dock Island', (Get-WindowRect (Get-Island)))
            if (-not $ground[1]) {
                $x = [int]($script:near * $script:scale)
                $y = [int](24 * $script:scale)
                $boxes['widgets'] = @('widgets', 'Kaleo Dock widgets', [pscustomobject]@{ Left = $x; Top = $y; Right = $x + [int](344 * $script:scale); Bottom = $y + [int](344 * $script:scale) })
            }
            $shot = "$on-calm"
            Save-Picture $shot
            Save-Without "$shot-without" @('Kaleo Dock', 'Kaleo Dock widgets', 'Kaleo Dock Island')
            $dockTone = $null
            foreach ($key in @($boxes.Keys) + 'menu', 'panel', 'previews', 'tooltip') {
                $name = "$($ground[0])/$key"
                # Kept from 8f734e87 for the others alone: these two are held
                # to the dock's tone and to the most KD-448 may give them.
                if ($key -in 'previews', 'tooltip') {
                    $line = "AUTO CLEAR $name"
                    try {
                        if ($ground[1]) { Show-Dock }
                        $at = Get-LogLength
                        $point = Get-DockPoint $(if ($key -eq 'previews') { '^File Explorer, ' } else { '^Search$' })
                        Send-PointerTo $point[0] $point[1]
                        Wait-Open "Kaleo Dock $key"
                        Save-Picture "$on-$key"
                        $said = & $look (Read-LogSince $at) $key
                        if (-not $said) { throw 'the log tells of no tone and guard' }
                        $most = @{ previews = 65; tooltip = 70 }[$key]
                        $line = "${line}: $($said.tone), guard $($said.guard), help $($said.help); the dock is $dockTone (at most $most)"
                        if ($said.guard -gt $most) { $more += $name; Write-Wrong "$line (KD-448)" }
                        elseif ($said.tone -ne $dockTone) { $tones += $name; Write-Wrong "$line; not the dock's tone (KD-448)" }
                        else { Write-Host "  $line" }
                    } catch { Write-NotJudged "${line}: $_ (KD-448)" }
                    Send-PointerAside
                    Start-Sleep -Seconds 1
                    continue
                }
                $of++
                try {
                    $at = $start
                    if ($key -in 'menu', 'panel') {
                        $title = if ($key -eq 'menu') { 'Kaleo Dock menu' } else { 'Kaleo Dock clock' }
                        if ($ground[1]) { Show-Dock }
                        $at = Get-LogLength
                        $point = Get-DockPoint $(if ($key -eq 'menu') { '^File Explorer, ' } else { '^\d{1,2}:\d{2}\b' })
                        Send-Click $point[0] $point[1] ($key -eq 'menu')
                        Wait-Open $title
                        $shot = "$on-$key"
                        $rect = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, $title))
                        Save-Picture $shot
                        Save-Without "$shot-without" @($title)
                        Send-Escape
                        Send-PointerAside
                        Start-Sleep -Seconds 1
                        $box = @($key, $title, $rect)
                    } else { $box = $boxes[$key] }
                    $cut = @{ Left = [Math]::Max(0, $box[2].Left); Right = [Math]::Min($wide, $box[2].Right); Top = [Math]::Max(0, $box[2].Top); Bottom = [Math]::Min([KaleoCi.Native]::GetSystemMetrics(1), $box[2].Bottom) }
                    $has = [KaleoCi.Bars]::Covers((Get-Cut (Get-Whole $shot) $wide $cut), (Get-Cut (Get-Whole "$shot-without") $wide $cut))
                    $said = & $look (Read-LogSince $at) $box[0]
                    if (-not $said) { throw 'the log tells of no tone and guard' }
                    if ($key -eq 'dock') { $dockTone = $said.tone }
                    $is = [ordered]@{ tone = $said.tone; guard = $said.guard; help = $said.help; covers = [Math]::Round($has[0], 1); moves = [Math]::Round($has[1], 1) }
                    $now[$name] = $is
                    $words = { param($One) "$($One.tone), guard $($One.guard), help $($One.help), covers $(if ($One.covers -lt 0) { '-' } else { "$($One.covers) %" }), moves $($One.moves) %" }
                    $old = $was[$name]
                    if (-not $old) { throw "no figure kept from 27 December; now $(& $words $is)" }
                    $judged++
                    $line = "AUTO CLEAR ${name}: then $(& $words $old); now $(& $words $is)"
                    if ($old.tone -ne $is.tone) {
                        $tones += $name
                        if ($key -in 'menu', 'panel' -and $is.tone -eq $dockTone) {
                            # KD Tester, 2026-12-27: no more than this at 125%.
                            $most = @{ menu = 70; panel = 89 }[$key]
                            if ($is.guard -gt $most) { $more += $name; Write-Wrong "$line; the dock's tone now (KD-448), and more guard than $most" }
                            else { Write-Host "  $line; the dock's tone now, by itself (KD-448)" }
                        }
                        else { Write-Wrong "$line; another tone than then" }
                        continue
                    }
                    $grown = @('guard', 'help', 'covers', 'moves' | Where-Object { $old[$_] -ge 0 -and $is[$_] - $old[$_] -gt 2 })
                    if ($grown.Count) { $more += $name; Write-Wrong "$line; more $($grown -join ', ') than 2 points$(if ($name -eq 'dark-window/island') { ' (KD-557, agreed: a window''s edge lies behind the pill)' })" } else { Write-Host "  $line" }
                } catch { Write-NotJudged "AUTO CLEAR ${name}: $_"; Send-Escape; Send-PointerAside }
            }
        } catch { Write-NotJudged "${on}: $_" }
        finally { Close-Words; Reset-Dock; Write-Host '::endgroup::' }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    Write-Host "AUTO CLEAR FIGURES $($now | ConvertTo-Json -Compress -Depth 4)"
    Write-Host "AUTO CLEAR: $judged of $of cells judged, more glass than on 27 December in $($more.Count)$(if ($more.Count) { ": $($more -join ', ')" }), another tone in $($tones.Count)$(if ($tones.Count) { ": $($tones -join ', ')" })"
}
function Write-Surfaces([string]$Name, [switch]$NoWidgets) {
    $texts = @(Get-DockLines)
    $widgets = @(if (-not $NoWidgets) { try { Get-Faces 'Kaleo Dock widgets' } catch { Write-NotJudged "${Name}: $_" } })
    $island = @(try { Get-Faces 'Kaleo Dock Island' } catch { Write-NotJudged "${Name}: $_" })
    Save-Picture $Name
    Save-Without "$Name-without" @('Kaleo Dock', 'Kaleo Dock widgets', 'Kaleo Dock Island')
    Write-Reads "$Name, the dock" $texts $Name "$Name-without" 'KD-484' -Twice
    Write-Ring $Name
    [void](Test-StartSquare $Name $Name)
    if ($widgets.Count) { Write-Faces "$Name, its widgets" $widgets $Name "$Name-without" }
    if ($island.Count) { Write-Faces "$Name, the closed Island" $island $Name "$Name-without" }
    # The song's moving bars are a sign with no name of their own: the 42 DIP
    # right of its texts, when the pill holds the song alone.
    $all = @(try { Get-AllFaces 'Kaleo Dock Island' } catch { })
    if ($island.Count -and @($all | Where-Object { $_.Name -match '^Music, .*playing$' }).Count) {
        $end = ($island | Measure-Object Right -Maximum).Maximum + 4 * $script:scale
        $bars = [pscustomobject]@{ Left = [int]$end; Top = [int](21 * $script:scale); Right = [int]($end + 42 * $script:scale); Bottom = [int](47 * $script:scale) }
        $sign = [KaleoCi.Bars]::Accent((Get-Cut (Get-Whole $Name) ([KaleoCi.Native]::GetSystemMetrics(0)) $bars), $bars.Right - $bars.Left, $bars.Bottom - $bars.Top)
        if (-not $sign) { Write-NotJudged "BARS ${Name}: the Island's moving bars were not found" }
        else {
            $said = 'BARS {0}: the Island''s moving bars {1:0.0} to 1 (#{2:X2}{3:X2}{4:X2} on #{5:X2}{6:X2}{7:X2}, limit 3)' -f $Name, $sign[0], [int]$sign[1], [int]$sign[2], [int]$sign[3], [int]$sign[4], [int]$sign[5], [int]$sign[6]
            if ($sign[0] -lt 3) { Write-Wrong $said } else { Write-Host "  $said" }
        }
    }
}
# A wallpaper of two flat colours with its edge at $X, or of one.
function Set-FlatPaper([string]$Name, [string]$Left, [string]$Right, [int]$X) {
    $paper = Join-Path $desk "$Name.png"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $bitmap = New-Object Drawing.Bitmap $width, $height
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $brush = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml($Right))
    try {
        $g.Clear([Drawing.ColorTranslator]::FromHtml($Left))
        $g.FillRectangle($brush, $X, 0, $width - $X, $height)
        $bitmap.Save($paper, [Drawing.Imaging.ImageFormat]::Png)
    } finally { $brush.Dispose(); $g.Dispose(); $bitmap.Dispose() }
    [KaleoCi.Walls]::Set($paper, 4)
}
# For the launch table: half and half wallpapers with the edge in the middle of
# the Island, through a widget and in the dock's right end, in every tone, and
# Prism, Frost and Solid over a plain light and a plain dark one. Plain, for
# there Windows' blur changes nothing, and none is here.
function Test-MoreTexts {
    $light = '#F2F0EA'
    $dark = '#18181C'
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $cells = 0
    $of = 0
    foreach ($style in 'clear', 'prism', 'frost', 'solid') {
        foreach ($tone in 'auto', 'dark', 'light') {
            $script:state = "more-texts-$style-$tone"
            Write-Host "::group::$script:state"
            # It also says where the widgets are.
            Set-StartSettings $tone $style
            $papers = @(
                if ($style -eq 'clear') {
                    foreach ($edge in @('island', ($width / 2)), @('widget', (($script:far + 82) * $script:scale)), @('dock-end', (1230 * $script:scale))) {
                        @{ Name = "$($edge[0])-light-then-dark"; Left = $light; Right = $dark; X = [int]$edge[1] }
                        @{ Name = "$($edge[0])-dark-then-light"; Left = $dark; Right = $light; X = [int]$edge[1] }
                    }
                } else {
                    @{ Name = 'plain-light'; Left = $light; Right = $light; X = 1 }
                    @{ Name = 'plain-dark'; Left = $dark; Right = $dark; X = 1 }
                }
            )
            $of += $papers.Count
            try {
                Edit-Settings { param($settings) $settings.dock.hide = 'never' }
                Set-FlatPaper $papers[0].Name $papers[0].Left $papers[0].Right $papers[0].X
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Switch-DeskIcons $false
                Start-LookDock
                Start-Sleep -Seconds 3
                foreach ($paper in $papers) {
                    $name = "$script:state-$($paper.Name)"
                    try {
                        Set-FlatPaper $paper.Name $paper.Left $paper.Right $paper.X
                        Send-PointerAside
                        Start-Sleep -Seconds 4
                        Wait-Until -TimeoutMs 10000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
                        Write-Surfaces $name
                        $cells++
                    } catch { Write-NotJudged "${name}: $_" }
                }
            } catch { Write-NotJudged "${script:state}: $_" }
            finally {
                Reset-Dock
                Write-Host '::endgroup::'
            }
        }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    Write-Host "MORE TEXTS: $cells of $of cells were judged: the dock's lines, four widgets in S and the closed Island."
}
# KD-582: a word's figure moves by up to 1.1 with where its strokes fall on
# the screen's pixels. So every text of the widgets is drawn at four places, a
# quarter of a pixel apart, and the middle of the four counts (KD Tester,
# 2026-12-27): under 4.3 is red, 4.3 and 4.4 are a named exception.
function Test-WordsFourTimes([string]$Tones = 'dark,light,auto', [string]$Style = 'clear', [string]$Paper = '', [double]$Lowest = 4.3, [string]$Sizes = 'S,M,L', [scriptblock]$Draw) {
    $script:collect = [Collections.Generic.List[object]]::new()
    try {
        foreach ($at in 0..3) { $script:shift = $at; if ($Draw) { & $Draw } else { Test-WidgetSizes $Tones $Style $Paper $Sizes } }
        $all = foreach ($one in $script:collect) {
            if ($one.Of -notmatch '^(.*)-at-(\d), (\w+)$') { continue }
            $page, $at, $kind = $Matches[1], [int]$Matches[2], $Matches[3]
            [pscustomobject]@{ Key = "$page|$kind|$($one.Read.Name -replace '\d', '#')"; At = $at; Page = $page; Kind = $kind; Read = $one.Read }
        }
        # More of a name, a calendar's days and letters: by their row and their
        # turn in it. A row is told by the step down to it, as a quarter of a
        # pixel can move its top by one.
        $all = foreach ($same in $all | Group-Object Key, At) {
            $row = 0; $top = $null
            $rows = foreach ($one in $same.Group | Sort-Object { $_.Read.Top }) {
                if ($null -ne $top -and $one.Read.Top - $top -gt 3) { $row++ }
                $top = $one.Read.Top
                [pscustomobject]@{ Row = $row; One = $one }
            }
            foreach ($line in $rows | Group-Object Row) {
                $turn = 0
                foreach ($in in $line.Group | Sort-Object { $_.One.Read.Left }) { $in.One.Key += "|$($in.Row)|$turn"; $turn++; $in.One }
            }
        }
        # Not $Named for the limit: PowerShell knows no case, and this count put it to 0.
        $words = 0; $named = 0; $faint = 0; $few = 0
        $ratios = [Collections.Generic.List[double]]::new()
        foreach ($group in $all | Group-Object Key) {
            $words++
            $its = @($group.Group | Sort-Object { $_.Read.Contrast })
            $first = $its[0]
            $limit = $first.Read.Limit
            # How far a small word stays behind its own colour (KD-510).
            if ($its.Count -eq 4 -and $limit -eq 4.5 -and $first.Read.Own -lt 8) { $ratios.Add((($its[1].Read.Contrast + $its[2].Read.Contrast) / 2) / ($its | ForEach-Object { $_.Read.Own } | Measure-Object -Average).Average) }
            if ($first.Read.Contrast -ge $limit) { continue }
            $figures = ($group.Group | Sort-Object At | ForEach-Object { $_.Read.Contrast }) -join ', '
            $said = "WORD $($first.Page), $($first.Kind), '$($first.Read.Name.Substring(0, [Math]::Min(28, $first.Read.Name.Length)))': $figures at $($its.Count) places, $(($group.Group | ForEach-Object { $_.Read.Own } | Measure-Object -Average).Average.ToString('0.0')) by its own colour"
            if ($its.Count -ne 4) {
                $few++
                if ($first.Read.Contrast -lt [Math]::Min($Lowest, $limit)) { Write-NotJudged "${said}: not drawn at four places (KD-582)" } else { Write-Host "  $said, not drawn at four places" }
                continue
            }
            $middle = [Math]::Round(($its[1].Read.Contrast + $its[2].Read.Contrast) / 2, 2)
            if ($middle -ge $limit) { Write-Host "  $said; the middle is $middle and reads" }
            elseif ($limit -eq 4.5 -and $middle -ge $Lowest) { $named++; Write-Host "  $said; the middle is $middle (KD-582, named exception)" }
            else { $faint++; Write-Wrong "$said; the middle is $middle (limit $limit, KD-582)" }
        }
        if ($ratios.Count) {
            $sorted = @($ratios | Sort-Object)
            Write-Host ("  RATIO of the middle to a word's own colour, {0} small words: a tenth under {1:0.00}, half under {2:0.00}, a tenth over {3:0.00}" -f $sorted.Count, $sorted[[int][Math]::Floor($sorted.Count / 10)], $sorted[[int][Math]::Floor($sorted.Count / 2)], $sorted[[int][Math]::Floor($sorted.Count * 0.9)])
        }
        Write-Host "WORDS AT FOUR PLACES: $words texts; faint $faint, named exceptions $named, under their limit once and not drawn four times $few."
    } finally { $script:collect = $null; $script:shift = 0 }
}
# KD-582, #551: Frost with Light picked on a flat dark and a middle grey
# wallpaper. Every small word 4.5 or more, no named exception here; the closed
# Island; and the densest two beside Focus, to be looked at. Clear and Auto on
# the same places once, with each widget's figures and its glass printed, so
# that two builds can be laid side by side: nothing may have changed there.
# KD-510: on Auto and Clear, what a new user has, over a plain grey between
# light and dark: the widgets' small words at four places, and how wide the
# band of greys is.
function Test-GreyWords {
    foreach ($paper in '#808080', '#909090', '#707070') {
        Write-Host "  GREY WORDS over $paper"
        Test-WordsFourTimes 'auto' 'clear' $paper 4.3
    }
}
# The widgets on Auto with a half light, half dark wallpaper's edge through
# them or beside them, each word at four places.
function Test-EdgeWords {
    $title = 'Kaleo Dock widgets'
    Test-WordsFourTimes -Draw {
        $script:state = "edge-words-$script:shift"
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.hide = 'never'; foreach ($one in $settings.widgets.items) { $one.x += $script:shift } }
            $edge = [int](($script:far + 82) * $script:scale)
            Set-FlatPaper 'edge-words-first' '#F2F0EA' '#F2F0EA' 1
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $false
            Start-LookDock
            Start-Sleep -Seconds 3
            foreach ($paper in @('widget-light-then-dark', '#F2F0EA', '#18181C', $edge), @('widget-dark-then-light', '#18181C', '#F2F0EA', $edge), @('dock-end-light-then-dark', '#F2F0EA', '#18181C', [int](1230 * $script:scale)), @('dock-end-dark-then-light', '#18181C', '#F2F0EA', [int](1230 * $script:scale))) {
                $name = "edge-words-$($paper[0])-at-$script:shift"
                try {
                    Set-FlatPaper "edge-words-$($paper[0])" $paper[1] $paper[2] $paper[3]
                    Send-PointerAside
                    Start-Sleep -Seconds 4
                    $faces = @(Get-Faces $title)
                    Save-Picture $name
                    Save-Without "$name-without" @($title)
                    if (-not $faces.Count) { throw 'the widgets tell Windows of no text' }
                    Write-Faces "$name, widgets" $faces $name "$name-without" -NoVerdict
                } catch { Write-NotJudged "${name}: $_ (KD-582)" }
            }
        } catch { Write-NotJudged "${script:state}: $_ (KD-582)" }
        finally { Reset-Dock; Write-Host '::endgroup::' }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
}
# KD-510: the widgets that lie worst on Kaleo's own pictures by lane 4's
# reckoning, on Auto and Clear, each word at four places. Picture, kind, size
# and place in Kaleo's own units on 1536 x 864, one at a time: they share the
# place under the Scene's own two widgets. Last the word it is about: without
# it on the screen the cell isn't judged.
$WallWords = @(
    , @('focus', 'exchangeRates', 'L', 1168, 384, '%')
    , @('focus', 'contrastChecker', 'M', 1168, 384, ':\s*1')
    , @('focus', 'rssFeed', 'S', 1348, 384, 'Feed')
    , @('focus', 'onThisDay', 'M', 1168, 384, '\b\d{4}\b')
    , @('focus', 'uvIndex', 'M', 1168, 384, 'Peak')
    , @('chill', 'screenTime', 'L', 1168, 384, '\d\d:00|\d ?[AP]M')
    , @('chill', 'focus', 'L', 1168, 384, 'of ')
)
# Words Windows is told of only as a part of their row, or not at all: where
# they stand in their widget, in Kaleo's units (left, top, right, bottom).
$WordsWithin = @{
    'exchangeRates-L' = @{ 'EUR per cent' = 292, 93, 330, 108; 'GBP per cent' = 292, 115, 330, 130; 'JPY per cent' = 292, 137, 330, 152; 'CAD per cent' = 292, 159, 330, 174; 'CHF per cent' = 292, 181, 330, 196 }
    'uvIndex-M' = @{ 'first hour' = 136, 131, 166, 144; 'middle hour' = 215, 131, 245, 144; 'last hour' = 294, 131, 330, 144 }
    'onThisDay-M' = @{ 'first year' = 16, 51, 50, 65; 'middle year' = 16, 77, 50, 91; 'last year' = 16, 118, 50, 132 }
}
# The three services those ask, answered on this machine from the recorded
# files: the hosts file leads their names here, a certificate of its own is
# trusted meanwhile. Both go again at the end, and nothing asks the real ones.
$ServiceHosts = 'www.ecb.europa.eu', 'api.met.no', 'en.wikipedia.org'
function Start-Recorded {
    $made = @{ Hosts = "$env:WINDIR\System32\drivers\etc\hosts"; Out = Join-Path $env:RUNNER_TEMP 'recorded.log' }
    $made.HostsWas = Get-Content $made.Hosts -Raw
    $script:recorded = $made
    # First, so that nothing goes out even when the rest fails.
    Set-Content $made.Hosts -Value ($made.HostsWas + "`r`n" + (($ServiceHosts | ForEach-Object { "127.0.0.1 $_" }) -join "`r`n") + "`r`n") -NoNewline
    Clear-DnsClientCache
    $made.Certificate = New-SelfSignedCertificate -DnsName $ServiceHosts -CertStoreLocation 'Cert:\LocalMachine\My' -NotAfter (Get-Date).AddDays(1)
    $password = [guid]::NewGuid().ToString('N')
    $pfx = Join-Path $env:RUNNER_TEMP 'recorded.pfx'
    $cer = Join-Path $env:RUNNER_TEMP 'recorded.cer'
    Export-PfxCertificate -Cert $made.Certificate -FilePath $pfx -Password (ConvertTo-SecureString $password -AsPlainText -Force) -CryptoAlgorithmOption AES256_SHA256 | Out-Null
    Export-Certificate -Cert $made.Certificate -FilePath $cer | Out-Null
    $made.Trusted = Import-Certificate -FilePath $cer -CertStoreLocation 'Cert:\LocalMachine\Root'
    $fixtures = (Resolve-Path "$PSScriptRoot\..\..\crates\core\src\online\fixtures").Path
    $made.Server = Start-Process -FilePath 'node' -PassThru -NoNewWindow -RedirectStandardOutput $made.Out -RedirectStandardError "$($made.Out).err" -ArgumentList "`"$PSScriptRoot\recorded-answers.mjs`"", "`"$fixtures`"", "`"$pfx`"", $password
    Wait-Until -TimeoutMs 20000 -What 'the recorded answers' -Condition { "$(Get-Content $made.Out -Raw -ErrorAction SilentlyContinue)" -match 'ready' } | Out-Null
}
function Stop-Recorded {
    $made = $script:recorded
    if (-not $made) { return }
    foreach ($file in $made.Out, "$($made.Out).err") { if (Test-Path $file) { Get-Content $file | Group-Object | ForEach-Object { Write-Host "  recorded answers: $($_.Name) ($($_.Count) times)" } } }
    if ($made.Server -and -not $made.Server.HasExited) { $made.Server.Kill() }
    foreach ($one in @($made.Certificate, $made.Trusted) | Where-Object { $_ }) { Remove-Item $one.PSPath -ErrorAction SilentlyContinue }
    Set-Content $made.Hosts -Value $made.HostsWas -NoNewline
    Clear-DnsClientCache
}
function Test-WallWords {
    $title = 'Kaleo Dock widgets'
    # UTC has no city; the weather widgets start with the time zone's own.
    $zone = (Get-TimeZone).Id
    try { Start-Recorded; Set-TimeZone -Id 'GMT Standard Time' } catch { Write-NotJudged "the recorded answers: $_ (KD-510)" }
    foreach ($cell in $WallWords) {
        $scene = $cell[0]
        $file = if ($scene -match '[\\]') { Join-Path $env:SystemRoot $scene } else { Copy-Wallpaper $scene "own-words-$scene" }
        $short = "own-words-$(($scene -split '[\\]')[-1] -replace '[^\w]', '')-$($cell[1])-$($cell[2])"
        Test-WordsFourTimes -Draw {
            $script:state = $short
            $name = "$short-at-$script:shift"
            Write-Host "::group::$name"
            try {
                [KaleoCi.Walls]::Set($file, 4)
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Switch-DeskIcons $false
                Set-StartSettings 'auto'
                Set-Widgets @([pscustomobject]@{ id = 1; kind = $cell[1]; size = $cell[2]; x = $cell[3] + $script:shift; y = $cell[4] })
                Start-LookDock
                Start-Sleep -Seconds 6
                [void][KaleoCi.Native]::ShowWindow((Get-Island), 0)
                $watch = [Diagnostics.Stopwatch]::StartNew()
                do { Start-Sleep -Milliseconds 800; $faces = @(Get-Faces $title) } while (-not @($faces | Where-Object { $_.Name -match $cell[5] }).Count -and $watch.Elapsed.TotalSeconds -lt 20)
                if (-not @($faces | Where-Object { $_.Name -match $cell[5] }).Count) { Write-NotJudged "${name}: no '$($cell[5])' in it, only '$(@($faces | ForEach-Object { $_.Name }) -join "', '")' (KD-510)" }
                Save-Picture $name
                Save-Without "$name-without" @($title)
                foreach ($item in (Read-Settings).widgets.items) {
                    $dip = $WidgetDips[$item.size]
                    $left = $item.x * $script:scale; $top = $item.y * $script:scale
                    $its = @($faces | Where-Object { $_.Left -ge $left - 2 -and $_.Top -ge $top - 2 -and $_.Right -le $left + $dip[0] * $script:scale + 2 -and $_.Bottom -le $top + $dip[1] * $script:scale + 2 })
                    if (-not $its.Count) { Write-NotJudged "$name, $($item.kind) $($item.size) at $($item.x),$($item.y): it tells Windows of no text (KD-510)"; continue }
                    $within = $WordsWithin["$($item.kind)-$($item.size)"]
                    if ($within) {
                        $its += @(foreach ($word in $within.GetEnumerator()) {
                                $at = $word.Value
                                [pscustomobject]@{ Name = $word.Key; Kind = 'Text'; Left = [int]($left + $at[0] * $script:scale); Top = [int]($top + $at[1] * $script:scale); Right = [int]($left + $at[2] * $script:scale); Bottom = [int]($top + $at[3] * $script:scale) }
                            })
                    }
                    Write-Faces "$name, $($item.kind)" $its $name "$name-without" -NoVerdict
                }
            } catch { Write-NotJudged "${name}: $_ (KD-510)" }
            finally { Reset-Dock; Write-Host '::endgroup::' }
        }
    }
    try { Set-TimeZone -Id $zone; Stop-Recorded } catch { Write-NotJudged "the recorded answers are put away: $_" }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
}
function Test-FrostWords {
    $title = 'Kaleo Dock widgets'
    $island = 'Kaleo Dock Island'
    $cells = 0
    foreach ($paper in '#121212', '#808080') {
        foreach ($look in @('frost', 'light'), @('clear', 'light'), @('clear', 'auto'), @('frost', 'auto')) {
            $style, $tone = $look
            $name = "frost-words-$style-$tone-on-$($paper.TrimStart('#'))"
            $script:state = $name
            Write-Host "::group::$name"
            try {
                Set-StartSettings $tone $style
                Edit-Settings { param($settings) $settings.dock.island = 'always' }
                Set-Widgets @(
                    [pscustomobject]@{ id = 1; kind = 'nextEvent'; size = 'M'; x = 60; y = 180 }
                    [pscustomobject]@{ id = 2; kind = 'focus'; size = 'M'; x = 420; y = 180 }
                    [pscustomobject]@{ id = 3; kind = 'month'; size = 'L'; x = 780; y = 180 }
                    [pscustomobject]@{ id = 4; kind = 'date'; size = 'M'; x = 60; y = 360 }
                    [pscustomobject]@{ id = 5; kind = 'memory'; size = 'M'; x = 420; y = 360 }
                )
                Set-FlatPaper $name $paper $paper 1
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Switch-DeskIcons $false
                Start-LookDock
                Send-PointerAside
                Start-Sleep -Seconds 7
                $lies = @(Get-Faces $title)
                $closed = @(Get-Faces $island | Where-Object Kind -eq 'Text')
                Save-Picture $name
                Save-Without "$name-without" @($title, $island)
                $wide = [KaleoCi.Native]::GetSystemMetrics(0)
                $whole = Get-Whole $name
                foreach ($item in (Read-Settings).widgets.items) {
                    $dip = $WidgetDips[$item.size]
                    # Six in from the left edge, half way down: glass alone.
                    $x = [int](($item.x + 6) * $script:scale); $y = [int](($item.y + $dip[1] / 2) * $script:scale)
                    $at = 4 * ($y * $wide + $x)
                    Write-Host "  GLASS ${name}, $($item.kind) $($item.size): $($whole[$at + 2]),$($whole[$at + 1]),$($whole[$at])"
                }
                Write-Faces "$name, widgets" $lies $name "$name-without" -NoVerdict
                Write-Faces "$name, the closed Island" $closed $name "$name-without" -EveryOne
                $cells++
            } catch { Write-NotJudged "${name}: $_ (KD-582)" }
            finally { Reset-Dock; Write-Host '::endgroup::' }
        }
        Test-WordsFourTimes 'light' 'frost' $paper 4.5
        foreach ($look in @('light', 'clear'), @('auto', 'clear'), @('auto', 'frost')) {
            $script:collect = [Collections.Generic.List[object]]::new()
            try {
                $script:shift = 0
                Test-WidgetSizes $look[0] $look[1] $paper
                foreach ($of in $script:collect | Group-Object Of) { Write-Host "  FIGURES $($of.Name): $(($of.Group | ForEach-Object { $_.Read.Contrast }) -join ' ')" }
            } finally { $script:collect = $null }
        }
    }
    Test-CalendarForm
    Write-Host "FROST WORDS: $cells of 8 cells were judged (KD-582)."
}
# KD-582: the calendar's link form in Next event M: the red 'Remove' on its
# button at four places, and the red line for a link that can't be read. The
# calendar is this repository's own test file.
function Test-CalendarForm {
    $title = 'Kaleo Dock widgets'
    $calendar = Join-Path $script:DataDir 'calendar.json'
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $ref = if ($env:GITHUB_HEAD_REF) { $env:GITHUB_HEAD_REF } else { $env:GITHUB_REF_NAME }
    $script:state = 'frost-words-calendar'
    Write-Host "::group::$script:state"
    $middle = { param($Face) Send-Click ([int](($Face.Left + $Face.Right) / 2)) ([int](($Face.Top + $Face.Bottom) / 2)) }
    $find = {
        param([string]$Pattern)
        $watch = [Diagnostics.Stopwatch]::StartNew()
        do {
            $all = @(Get-Faces $title)
            $one = $all | Where-Object Name -match $Pattern | Select-Object -First 1
            if (-not $one) { Start-Sleep -Milliseconds 500 }
        } while (-not $one -and $watch.Elapsed.TotalSeconds -lt 15)
        if (-not $one) { throw "nothing in it is called '$Pattern': $(($all | ForEach-Object Name) -join ' | ')" }
        $one
    }
    try {
        foreach ($at in 0..3) {
            $name = "frost-words-calendar-at-$at"
            try {
                Set-StartSettings 'light' 'frost'
                Set-Widgets @([pscustomobject]@{ id = 1; kind = 'nextEvent'; size = 'M'; x = 480 + $at; y = 240 })
                @{ link = "https://raw.githubusercontent.com/$($env:GITHUB_REPOSITORY)/$ref/scripts/ci/half-hourly.ics" } | ConvertTo-Json -Compress | Set-Content $calendar
                Set-FlatPaper $name '#121212' '#121212' 1
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Switch-DeskIcons $false
                Start-LookDock
                Send-PointerAside
                Start-Sleep -Seconds 7
                & $middle (& $find 'Change the calendar link')
                [void](& $find '^Remove$')
                Send-PointerAside
                Start-Sleep -Seconds 1
                $faces = @(Get-Faces $title)
                Save-Picture $name
                Save-Without "$name-without" @($title)
                Write-Faces "$name (KD-582)" $faces $name "$name-without" -NoVerdict
                foreach ($one in $faces | Where-Object Name -eq 'Remove') { Write-Faces "$name, Remove as a $($one.Kind)" @($one) $name "$name-without" -NoVerdict }
                if ($at) { continue }
                & $middle (& $find '^Secret iCal link$')
                Start-Sleep -Milliseconds 400
                Set-Clipboard 'https://example.invalid/a.ics'
                foreach ($key in 0x41, 0x56) { [KaleoCi.LookDesk]::Key(0x11, $false); [KaleoCi.LookDesk]::Key([byte]$key, $false); [KaleoCi.LookDesk]::Key([byte]$key, $true); [KaleoCi.LookDesk]::Key(0x11, $true); Start-Sleep -Milliseconds 200 }
                & $middle (& $find '^Connect$')
                Send-PointerAside
                Start-Sleep -Seconds 12
                $faces = @(Get-Faces $title)
                Save-Picture "$name-refused"
                Save-Without "$name-refused-without" @($title)
                Write-Faces "$name-refused (KD-582)" $faces "$name-refused" "$name-refused-without" -NoVerdict
                foreach ($one in $faces | Where-Object Kind -eq 'Text') { Write-Faces "$name-refused, '$($one.Name)'" @($one) "$name-refused" "$name-refused-without" -NoVerdict }
            } catch { Write-NotJudged "${name}: $_ (KD-582)" }
            finally { Reset-Dock; Remove-Item $calendar -ErrorAction SilentlyContinue }
        }
    } finally { Write-Host '::endgroup::' }
}
# KD-582: 'Memory' was read as 3.7 where 'Focus' beside it, with the same ink
# on the same ground, passed. The same words here at four places a quarter of
# a pixel apart, so that it shows what a stroke's place on the screen's pixels
# does to the figure. It judges nothing: each word's figures are printed.
function Test-WordPlaces {
    $title = 'Kaleo Dock widgets'
    $script:state = 'word-places'
    foreach ($style in 'frost', 'clear') {
        $name = "word-places-$style"
        Write-Host "::group::$name"
        try {
            Set-StartSettings 'light' $style
            Set-Widgets (0..7 | ForEach-Object { [pscustomobject]@{ id = $_ + 1; kind = $(if ($_ -lt 4) { 'memory' } else { 'focus' }); size = 'S'; x = 60 + 201 * ($_ % 4); y = $(if ($_ -lt 4) { 100 } else { 300 }) } })
            Set-FlatPaper $name '#18181C' '#18181C' 1
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $false
            Start-LookDock
            Send-PointerAside
            Start-Sleep -Seconds 6
            $faces = @(Get-Faces $title | Where-Object { $_.Name -in 'Memory', 'Focus', 'of 25 min' })
            Save-Picture $name
            Save-Without "$name-without" @($title)
            $wide = [KaleoCi.Native]::GetSystemMetrics(0)
            $there = Get-Whole $name
            $away = Get-Whole "$name-without"
            foreach ($one in $faces | Sort-Object Name, Left) {
                $line = @([KaleoCi.Bars]::Lines((Get-Cut $there $wide $one), (Get-Cut $away $wide $one), $one.Right - $one.Left, $one.Bottom - $one.Top)) | Sort-Object { $_[9] } | Select-Object -First 1
                Write-Host ("  WORD {0}, '{1}' at {2},{3}-{4},{5}: {6:0.00}, {7:0.00} by its own colour" -f $name, $one.Name, $one.Left, $one.Top, $one.Right, $one.Bottom, $line[9], $line[3])
            }
            if ($faces.Count -ne 12) { Write-NotJudged "${name}: $($faces.Count) of 12 words were there" }
        } catch { Write-NotJudged "${name}: $_" }
        finally {
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
}
# KD-569: a toast that stands while the wallpaper turns from dark to light and
# the other way round. Three seconds after it the toast has the desk's tone
# and reads; what it showed on the way there is printed.
function Test-ToastTurns($Toast, $Gone) {
    foreach ($to in 'light', 'dark') {
        $name = "rest-texts-auto-toast-turns-$to"
        try {
            [KaleoCi.Walls]::Set($script:own[$(if ($to -eq 'light') { 'dark' } else { 'light' })], 4)
            foreach ($hwnd in $script:windows) { if (-not [KaleoCi.Native]::IsIconic($hwnd)) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) } }
            Send-PointerAside
            Start-Sleep -Seconds 5
            & $Toast.Open
            Wait-Until -TimeoutMs 10000 -What $Toast.Title -Condition { -not (& $Gone $Toast.Title) } | Out-Null
            Start-Sleep -Milliseconds 700
            $faces = @(Get-Faces $Toast.Title)
            if (-not $faces.Count) { throw 'the toast tells Windows of no text' }
            [KaleoCi.Walls]::Set($script:own.$to, 4)
            $since = [Diagnostics.Stopwatch]::StartNew()
            $at = @()
            foreach ($ms in 200, 600, 1000, 1500, 3000) {
                if ($since.ElapsedMilliseconds -lt $ms) { Start-Sleep -Milliseconds ($ms - $since.ElapsedMilliseconds) }
                if (& $Gone $Toast.Title) { break }
                $at += [pscustomobject]@{ Name = "$name-$ms"; Ms = $since.ElapsedMilliseconds }
                Save-Picture "$name-$ms"
            }
            Wait-Until -TimeoutMs 20000 -What 'the toast gone' -Condition { & $Gone $Toast.Title } | Out-Null
            Start-Sleep -Milliseconds 700
            Save-Picture "$name-without"
            if (-not $at.Count -or $at[-1].Name -ne "$name-3000") { throw "the toast had gone before 3 s, the last picture is $(if ($at.Count) { "$($at[-1].Ms) ms" } else { 'none' })" }
            $wide = [KaleoCi.Native]::GetSystemMetrics(0)
            $inks = foreach ($one in $at) { $whole = Get-Whole $one.Name; $most = $faces | ForEach-Object { Get-InkOf $whole $wide $_ } | Group-Object | Sort-Object Count -Descending | Select-Object -First 1; "$($one.Ms) ms: $($most.Name)" }
            Write-Host "  TURNS ${name}: the toast's ink after the new wallpaper: $($inks -join ', ')"
            foreach ($one in $at | Select-Object -SkipLast 1) { Write-Faces $one.Name $faces $one.Name "$name-without" -NoVerdict }
            Write-Faces "$name-3000" $faces "$name-3000" "$name-without"
            Write-DeskTone "$name-3000" $faces $to
            # Its tone counts from 600 ms on, in the first picture in which the
            # new wallpaper stands: a corner of the desk without a widget.
            $spot = [pscustomobject]@{ Left = 40; Top = 160; Right = 440; Bottom = 560 }
            $last = Get-Cut (Get-Whole "$name-3000") $wide $spot
            $stood = $at | Where-Object { [KaleoCi.Bars]::Unlike((Get-Cut (Get-Whole $_.Name) $wide $spot), $last, 12) -lt 2 } | Select-Object -First 1
            Write-Host "  TURNS ${name}: the new wallpaper stands in the picture at $($stood.Ms) ms"
            $due = $at | Where-Object { $_.Ms -ge 600 -and $_.Ms -ge $stood.Ms } | Select-Object -First 1
            if ($due.Name -ne "$name-3000") { Write-DeskTone $due.Name $faces $to }
        } catch { Write-NotJudged "${name}: $_ (KD-569)" }
    }
}
# Settings, minimised and opened again from the dock's menu: in front, where it
# was, and it reads.
function Test-SettingsAgain($Settings, $Gone) {
    foreach ($wall in 'light', 'dark') {
        $name = "rest-texts-auto-$wall-wallpaper-settings"
        try {
            [KaleoCi.Walls]::Set($script:own.$wall, 4)
            Send-PointerAside
            Start-Sleep -Seconds 4
            & $Settings.Open
            Wait-Until -TimeoutMs 10000 -What $Settings.Title -Condition { -not (& $Gone $Settings.Title) } | Out-Null
            Start-Sleep -Seconds 1
            $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Settings.Title)
            $was = Get-WindowRect $hwnd
            # Kaleo's own button: it hides the window. Windows can't minimise
            # it, the window refuses that.
            $button = Get-Faces $Settings.Title | Where-Object Name -eq 'Minimise' | Select-Object -First 1
            if (-not $button) { throw 'Settings has no button to minimise it' }
            Send-Click ([int](($button.Left + $button.Right) / 2)) ([int](($button.Top + $button.Bottom) / 2))
            Send-PointerAside
            Start-Sleep -Seconds 2
            $down = & $Gone $Settings.Title
            Save-Picture "$name-minimised"
            & $Settings.Open
            Wait-Until -TimeoutMs 10000 -What 'Settings up again' -Condition { -not (& $Gone $Settings.Title) } | Out-Null
            Send-PointerAside
            Start-Sleep -Milliseconds 1500
            $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Settings.Title)
            $is = Get-WindowRect $hwnd
            $front = [KaleoCi.Native]::GetForegroundWindow() -eq $hwnd
            $faces = @(Get-Faces $Settings.Title)
            Save-Picture "$name-again"
            & $Settings.Shut
            Wait-Until -TimeoutMs 15000 -What 'Settings gone' -Condition { & $Gone $Settings.Title } | Out-Null
            Start-Sleep -Milliseconds 700
            Save-Picture "$name-again-without"
            $same = "$($was.Left),$($was.Top),$($was.Right),$($was.Bottom)" -eq "$($is.Left),$($is.Top),$($is.Right),$($is.Bottom)"
            $line = "SETTINGS AGAIN ${name}: $(if ($down) { 'minimised' } else { 'NOT minimised' }), then $(if ($front) { 'in front' } else { 'NOT in front' }), $(if ($same) { 'where it was' } else { "at $($is.Left),$($is.Top) and not at $($was.Left),$($was.Top)" })"
            if ($down -and $front -and $same) { Write-Host "  $line" } else { Write-Wrong $line }
            Write-Faces "$name-again" $faces "$name-again" "$name-again-without"
        } catch { Write-NotJudged "${name}, opened again: $_"; & $Settings.Shut }
    }
}
# A tooltip tells Windows of no text, so its lines are cut out by where its page
# puts them (Flyout.css, measured in the page at 125 %): letters from 2 px under
# their line's top to 1 px over its foot. No taller: Prism's glow lies right under
# them and was taken for a part of them (3.4 for a word at 5.2, run 52203037175).
# `$Kind`: 'name' alone in the middle, 'count' after a name, 'note' two lines.
# `$Wide`, `$Second`: how wide its texts are, in CSS px.
function Get-TipFaces([string]$Kind, [string]$Name, [double]$Wide, [string]$Then = '', [double]$Second = 0) {
    $r = Get-WindowRect (Get-FlyoutHwnd)
    $high = ($r.Bottom - $r.Top) / $script:scale
    $due = if ($Kind -eq 'note') { 48 } else { 32 }
    if ([Math]::Abs($high - $due) -gt 1.5) { throw "the tooltip is $([Math]::Round($high, 1)) high, not $due" }
    $whole = ($r.Right - $r.Left) / $script:scale
    $cut = {
        param($Text, $From, $Width, $Top, $Foot)
        [pscustomobject]@{
            Name = $Text; Kind = 'Text'
            Left = $r.Left + [int][Math]::Floor($From * $script:scale) - 2; Right = $r.Left + [int][Math]::Ceiling(($From + $Width) * $script:scale) + 2
            Top = $r.Top + [int]($Top * $script:scale); Bottom = $r.Top + [int]($Foot * $script:scale)
        }
    }
    if ($Kind -eq 'note') {
        & $cut $Name 13 $Wide 10.1 22.1
        & $cut $Then 13 $Second 28 39.2
        return
    }
    $all = if ($Kind -eq 'count') { $Wide + 6 + $Second } else { $Wide }
    # The room left and right of them is 13 each: with any other their widths
    # here are not the page's, and the glow at the right end would be cut in.
    if ($Kind -eq 'count' -and [Math]::Abs($whole - $all - 26) -gt 3) { throw "the tooltip is $([Math]::Round($whole, 1)) wide, not $($all + 26)" }
    $from = ($whole - $all) / 2
    & $cut $Name $from $Wide 10.1 22.1
    if ($Kind -eq 'count') { & $cut $Then ($from + $Wide + 6) $Second 10.1 22.1 }
}
# KD-626: the second line of a two-line tooltip and the count beside a name, in
# Prism 4.0 to 4.2 and 4.5 by a drawing. No sound and no battery here, so an app's
# own icon has the two lines. A tooltip's letters lie on the same part of a pixel
# wherever it comes up: four different second lines in place of four places. And
# the closed Island with nothing but the song, in the Scenes that put Do not
# disturb beside it.
function Test-LowTips {
    $log = Join-Path $desk 'two-lines.log'
    $app = 'Fieldnote sync'
    $notes = @(@('Online', 33), @('Signed in', 47.5), @('2 hr 10 min left', 76.5), @('Everything is up to date', 120))
    $counts = @(@('Notepad', 46.5, '2 windows', 57.5), @('File Explorer', 67.3, '3 windows', 57.5))
    $helper = $null
    $put = @{}
    $cells = 0; $of = 0
    try {
        Remove-Item "$log*" -ErrorAction SilentlyContinue
        $helper = Start-Process (Get-Process -Id $PID).Path -PassThru -WindowStyle Hidden -ArgumentList "-NoProfile -STA -File `"$(Join-Path $PSScriptRoot 'tray-test-app.ps1')`" -Log `"$log`" -Tip `"$app`""
        Wait-Until -TimeoutMs 30000 -What 'the icon with two lines' -Condition { (Test-Path $log) -and (@(Get-Content $log) -contains 'ready') } | Out-Null
        # Shown in Windows as its Settings do it, and put back at the end.
        $of_it = { @(Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue | Where-Object { (Get-ItemProperty $_.PSPath).InitialTooltip -eq $app }) }
        Wait-Until -TimeoutMs 15000 -What "Windows' record of the icon" -Condition { (& $of_it).Count -gt 0 } | Out-Null
        foreach ($record in (& $of_it)) {
            $put[$record.PSPath] = (Get-ItemProperty $record.PSPath).IsPromoted
            Set-ItemProperty $record.PSPath -Name IsPromoted -Value 1 -Type DWord
        }
        foreach ($style in 'prism', 'clear', 'frost', 'solid') {
            $script:state = "low-tips-$style-dark"
            $scenes = if ($style -eq 'prism') { 'desktop', 'stream' } else { , 'desktop' }
            $of += $scenes.Count * 2 * ($notes.Count + $counts.Count)
            Write-Host "::group::$script:state"
            try {
                Set-StartSettings 'dark' $style
                Edit-Settings { param($settings) $settings.dock.hide = 'never' }
                [KaleoCi.Walls]::Set($script:own['light'], 4)
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Switch-DeskIcons $false
                Start-LookDock
                Start-Sleep -Seconds 6
                foreach ($scene in $scenes) {
                    if ($scene -ne 'desktop') { Switch-Scene $scene }
                    foreach ($ground in 'light-wallpaper', 'light-window') {
                        [KaleoCi.Walls]::Set($script:own[$(if ($ground -eq 'light-window') { 'dark' } else { 'light' })], 4)
                        if ($ground -eq 'light-window') { Open-Plain $Pages[0].Colour }
                        Send-PointerAside
                        Start-Sleep -Seconds 4
                        foreach ($note in $notes) {
                            $its = "$script:state-$scene-$ground-note-$(($note[0] -replace '\W+', '-').ToLower())"
                            try {
                                Set-Content -Path "$log.rename" -Value "$app`n$($note[0])" -NoNewline
                                $pattern = "^$app[\s,]+$([regex]::Escape($note[0]))"
                                Wait-Until -TimeoutMs 15000 -What "the icon named '$($note[0])' in the dock" -Condition { try { [bool](Get-DockPoint $pattern) } catch { $false } } | Out-Null
                                $at = Get-DockPoint $pattern
                                Send-PointerTo $at[0] $at[1]
                                Save-LowTip $its { Get-TipFaces 'note' $app 78.5 $note[0] $note[1] }
                                $cells++
                            } catch { Write-NotJudged "${its}: $_ (KD-626)"; Send-PointerAside }
                        }
                        foreach ($count in $counts) {
                            $its = "$script:state-$scene-$ground-count-$(($count[0] -replace '\W+', '-').ToLower())"
                            try {
                                # A rest shows its previews; a click closes them,
                                # and its name comes if the pointer stays.
                                $at = Get-DockPoint "^$($count[0]), $($count[2])"
                                Send-PointerTo $at[0] $at[1]
                                Wait-Open 'Kaleo Dock previews'
                                Start-Sleep -Milliseconds 500
                                Send-Click $at[0] $at[1]
                                Save-LowTip $its { Get-TipFaces 'count' $count[0] $count[1] $count[2] $count[3] }
                                $cells++
                            } catch { Write-NotJudged "${its}: $_ (KD-626)"; Send-Escape; Send-PointerAside }
                        }
                        Close-Words
                    }
                }
            } catch { Write-NotJudged "${script:state}: $_ (KD-626)" }
            finally { Close-Words; Reset-Dock; Write-Host '::endgroup::' }
        }
    } catch { Write-NotJudged "the icon with two lines: $_ (KD-626)" }
    finally {
        Set-Content -Path "$log.stop" -Value ''
        if ($helper -and -not $helper.WaitForExit(5000)) { $helper | Stop-Process -Force }
        foreach ($path in $put.Keys) {
            if ($null -eq $put[$path]) { Remove-ItemProperty $path -Name IsPromoted -ErrorAction SilentlyContinue }
            else { Set-ItemProperty $path -Name IsPromoted -Value $put[$path] -Type DWord -ErrorAction SilentlyContinue }
        }
    }
    $songs = 0
    $script:state = 'low-tips-island'
    Write-Host "::group::$script:state"
    try {
        Set-StartSettings 'dark' 'prism'
        Edit-Settings {
            param($settings)
            $settings.dock.hide = 'never'
            $settings.scenes | Add-Member -NotePropertyName scenes -NotePropertyValue ([pscustomobject]@{ stream = [pscustomobject]@{ quiet = $false }; night = [pscustomobject]@{ quiet = $false } }) -Force
        }
        [KaleoCi.Walls]::Set($script:own['light'], 4)
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Switch-DeskIcons $false
        Start-LookDock
        Start-Sleep -Seconds 6
        foreach ($scene in 'stream', 'night') {
            $its = "$script:state-$scene-song-hovered"
            try {
                Switch-Scene $scene
                [KaleoCi.Walls]::Set($script:own['light'], 4)
                Send-PointerAside
                Start-Sleep -Seconds 4
                Open-IslandHover
                $faces = @(Get-Faces 'Kaleo Dock Island' | Where-Object Name -ne 'Live now')
                Save-Picture $its
                Send-Escape
                Send-PointerAside
                Save-Without "$its-without" @('Kaleo Dock Island')
                if (-not @($faces | Where-Object Name -match '^-?\d+:\d\d').Count) { throw "no song's time in it, only $($faces.Name -join ', ')" }
                if (@($faces | Where-Object Name -match '^Do not disturb').Count) { throw 'Do not disturb is in it' }
                Write-Faces $its $faces $its "$its-without"
                $songs++
            } catch { Write-NotJudged "${its}: $_"; Send-Escape; Send-PointerAside }
        }
    } catch { Write-NotJudged "${script:state}: $_" }
    finally { Reset-Dock; Write-Host '::endgroup::' }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    Write-Host "LOW TIPS: $cells of $of tooltips and $songs of 2 Islands were looked at (KD-626)."
}
# Its picture with it and without it, and its lines' figures.
function Save-LowTip([string]$Name, [scriptblock]$Faces) {
    Wait-Until -TimeoutMs 6000 -What 'the tooltip' -Condition { $hwnd = Get-FlyoutHwnd; $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd) } | Out-Null
    Start-Sleep -Milliseconds 700
    $its = @(& $Faces)
    Save-Picture $Name
    if (-not [KaleoCi.Native]::IsWindowVisible((Get-FlyoutHwnd))) { throw 'it had gone before its picture was taken' }
    Send-PointerAside
    Wait-Until -TimeoutMs 6000 -What 'the tooltip gone' -Condition { -not [KaleoCi.Native]::IsWindowVisible((Get-FlyoutHwnd)) } | Out-Null
    Start-Sleep -Milliseconds 500
    Save-Picture "$Name-without"
    Write-Faces $Name $its $Name "$Name-without"
}
# What the panels' round leaves out: the tooltip, a toast, Alt+Tab, Settings and
# the license window, against the same place without them.
function Test-RestTexts([string]$Tones = 'auto,dark,light', [string]$Style = 'clear', [switch]$Mild) {
    $its = $script:Dock
    $cued = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $menu = {
        param($Entry)
        $at = Get-DockEmptyPoint
        [void](Open-ContextMenu $at.X $at.Y)
        Invoke-MenuItem $Entry
    }
    $gone = { param($Title) $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title); $hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd) }
    $close = { param($Title) [void][KaleoCi.LookDesk]::PostMessageW([KaleoCi.Native]::FindWindowW([NullString]::Value, $Title), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
    $opens = @(
        @{ Kind = 'tooltip'; Title = 'Kaleo Dock tooltip'; Open = { $at = Get-DockPoint '^Search$'; Send-PointerTo $at[0] $at[1] }; Shut = { Send-PointerAside } }
        @{ Kind = 'toast'; Title = 'Kaleo Dock toast'; Open = { $cue = [Threading.EventWaitHandle]::OpenExisting('Local\KaleoBench.Toast'); try { [void]$cue.Set() } finally { $cue.Dispose() } }; Shut = { } }
        @{ Kind = 'alt-tab'; Title = 'Kaleo Dock switcher'; Open = { [KaleoCi.LookDesk]::Key(0x12, $false); [KaleoCi.LookDesk]::Key(0x09, $false); [KaleoCi.LookDesk]::Key(0x09, $true) }; Shut = { foreach ($key in 0x1B, 0x12) { [KaleoCi.LookDesk]::Key($key, $false); [KaleoCi.LookDesk]::Key($key, $true) } } }
        @{ Kind = 'license'; Title = 'Kaleo Dock license'; Open = { & $menu 'Enter license key' }; Shut = { & $close 'Kaleo Dock license' } }
        @{ Kind = 'settings'; Title = 'Kaleo Dock settings'; Open = { & $menu 'Settings' }; Shut = { & $close 'Kaleo Dock settings' } }
    )
    $grounds = @(
        @{ Name = 'light-wallpaper'; Paper = 'light' }
        @{ Name = 'dark-wallpaper'; Paper = 'dark' }
        @{ Name = 'light-window'; Paper = 'dark'; Page = $Pages[0].Colour }
        @{ Name = 'dark-window'; Paper = 'light'; Page = $Pages[1].Colour }
        # KD-569: a dark picture, bright where the toast lies.
        @{ Name = 'lime-discs'; Paper = 'dark'; Own = 'lime'; Only = 'toast' }
    )
    $script:own.lime = Copy-Wallpaper 'stream' 'own-lime'
    # Settings and the license window have one glass of their own.
    if ($Style -ne 'clear') { $opens = @($opens | Where-Object Kind -notin 'license', 'settings') }
    $of = 0
    $cells = 0
    $settled = 0
    foreach ($tone in $Tones -split ',') {
        $script:state = "rest-texts-$(if ($Style -ne 'clear') { "$Style-" })$tone"
        $these = if ($Mild) { @(Get-MildGrounds $Style $tone) } else { @($grounds | Where-Object { $Style -eq 'clear' -or $_.Name -in (Get-GlassGrounds $Style $tone) }) }
        foreach ($ground in $these) { if (-not $ground.Only) { $of += @($opens | Where-Object { -not $ground.Kinds -or $_.Kind -in $ground.Kinds }).Count } }
        $of += [int]($tone -eq 'auto' -and $Style -eq 'clear')
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings $tone $Style
            Edit-Settings {
                param($settings)
                $settings.dock.hide = 'never'
                $settings | Add-Member -NotePropertyName shortcuts -NotePropertyValue ([pscustomobject]@{ altTab = $true }) -Force
            }
            [KaleoCi.Walls]::Set($script:own[$(if ($tone -eq 'dark') { 'dark' } else { 'light' })], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Switch-DeskIcons $false
            $script:Dock = $cued
            Start-LookDock 'toast-cue'
            Start-Sleep -Seconds 6
            foreach ($ground in $these) {
                try {
                    if ($ground.Only -and $tone -ne 'auto') { continue }
                    if ($ground.Scene) { Switch-Scene $ground.Scene }
                    [KaleoCi.Walls]::Set($script:own[$(if ($ground.Own) { $ground.Own } else { $ground.Paper })], 4)
                    if ($ground.Page) { Open-Plain $ground.Page }
                    Send-PointerAside
                    Start-Sleep -Seconds 4
                } catch { Write-NotJudged "$script:state over the $($ground.Name): $_"; continue }
                foreach ($one in $opens) {
                    if ($ground.Kinds -and $one.Kind -notin $ground.Kinds) { continue }
                    if ($ground.Only -and $one.Kind -ne $ground.Only) { continue }
                    $name = "$script:state-$($ground.Name)-$($one.Kind)"
                    try {
                        foreach ($hwnd in $script:windows) { if (-not [KaleoCi.Native]::IsIconic($hwnd)) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) } }
                        & $one.Open
                        Wait-Until -TimeoutMs 10000 -What $one.Title -Condition { -not (& $gone $one.Title) } | Out-Null
                        Start-Sleep -Milliseconds 700
                        $watch = [Diagnostics.Stopwatch]::StartNew()
                        if ($one.Kind -eq 'tooltip') {
                            # It tells Windows of no text.
                            $faces = @(Get-TipFaces 'name' 'Search' 38)
                        } else {
                            do { $faces = @(Get-Faces $one.Title); if (-not $faces.Count) { Start-Sleep -Milliseconds 200 } } while (-not $faces.Count -and $watch.ElapsedMilliseconds -lt 3000)
                        }
                        Save-Picture $name
                        # Settings' other pages, where the tone is not simply
                        # picked to match what lies behind.
                        $pages = [ordered]@{}
                        if ($one.Kind -eq 'settings' -and ($tone -eq 'auto' -or $ground.Name -notlike "$tone-*")) {
                            $aside = $faces | Where-Object Name -match '^(Dock|Scenes|Glass|Widgets|Wallpapers|Smart moments|Keyboard|License|About)$' | Sort-Object Left | Group-Object Name | ForEach-Object { $_.Group[0] }
                            foreach ($row in $aside) {
                                Send-Click ([int](($row.Left + $row.Right) / 2)) ([int](($row.Top + $row.Bottom) / 2))
                                Send-PointerAside
                                Start-Sleep -Milliseconds 1500
                                $page = "$name-$($row.Name.ToLower() -replace ' ', '-')"
                                $pages[$page] = @(Get-Faces $one.Title | Where-Object { $_.Left -gt $row.Right })
                                Save-Picture $page
                            }
                        }
                        if (& $gone $one.Title) { throw 'it had gone before its picture was taken' }
                        & $one.Shut
                        Wait-Until -TimeoutMs 15000 -What "$($one.Title) gone" -Condition { & $gone $one.Title } | Out-Null
                        Start-Sleep -Milliseconds 700
                        Save-Picture "$name-without"
                        Write-Faces $name $faces $name "$name-without"
                        # Alt+Tab over a window too (the core chat,
                        # 2026-12-27); a toast counts since KD-569. The words
                        # "Test Mode" behind it are the test machine's own.
                        if ($tone -eq 'auto' -and $one.Kind -eq 'tooltip') { Write-SameTone $name $faces }
                        if ($tone -eq 'auto' -and ($one.Kind -eq 'alt-tab' -or -not $ground.Page)) { Write-DeskTone $name $faces $ground.Paper }
                        foreach ($page in $pages.Keys) { Write-Faces $page $pages[$page] $page "$name-without"; $settled++ }
                        $cells++
                    } catch { Write-NotJudged "${name}: $_"; & $one.Shut; Send-PointerAside }
                }
                Close-Words
            }
            if ($tone -eq 'auto' -and $Style -eq 'clear') {
                Test-ToastTurns ($opens | Where-Object Kind -eq 'toast') $gone
                Test-SettingsAgain ($opens | Where-Object Kind -eq 'settings') $gone
            }
        } catch { Write-NotJudged "${script:state}: $_" }
        finally {
            [KaleoCi.LookDesk]::Key(0x12, $true)
            Close-Words
            Reset-Dock
            $script:Dock = $its
            Write-Host '::endgroup::'
        }
    }
    try { Switch-DeskIcons $true } catch { Write-Host "  the desktop's icons: $_" }
    if ($Style -ne 'clear') { Write-Host "REST TEXTS in ${Style}: $cells of $of cells were looked at."; return }
    Write-Host "REST TEXTS: $cells of $of cells were looked at, and $settled more pages of Settings. Beside them a toast that stands while the wallpaper changes, both ways, and Settings minimised and opened again."
}
# KD-548: words on the Scene's own colour, picked ones in Settings and the
# picked card of Alt+Tab, in every Scene. With the installed app, not the
# bench: its Wallpapers page has its small pictures only there.
function Test-SceneBlue([string]$Tones = 'light,dark') {
    $settings = 'Kaleo Dock settings'
    $switcher = 'Kaleo Dock switcher'
    $shown = { param($Title) $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title); $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd) }
    $click = { param($Face) Send-Click ([int](($Face.Left + $Face.Right) / 2)) ([int](($Face.Top + $Face.Bottom) / 2)); Send-PointerAside; Start-Sleep -Milliseconds 1500 }
    $page = { param($Name) $row = Get-Faces $settings | Where-Object Name -eq $Name | Sort-Object Left | Select-Object -First 1; if (-not $row) { throw "Settings has no page $Name" }; & $click $row; $row }
    $cells = 0
    foreach ($tone in $Tones -split ',') {
        $script:state = "scene-blue-$tone"
        Write-Host "::group::$script:state"
        try {
            Set-StartSettings $tone
            Edit-Settings {
                param($settings)
                $settings.dock.hide = 'never'
                $settings | Add-Member -NotePropertyName shortcuts -NotePropertyValue ([pscustomobject]@{ altTab = $true }) -Force
            }
            [KaleoCi.Walls]::Set($script:own[$tone], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-LookDock
            Start-Sleep -Seconds 4
            foreach ($scene in $Numbers.Keys) {
                $name = "$script:state-$scene"
                try {
                    if ($scene -ne 'desktop') { Switch-Scene $scene }
                    [KaleoCi.LookDesk]::Key(0x12, $false); [KaleoCi.LookDesk]::Key(0x09, $false); [KaleoCi.LookDesk]::Key(0x09, $true)
                    Wait-Until -TimeoutMs 10000 -What $switcher -Condition { & $shown $switcher } | Out-Null
                    Start-Sleep -Milliseconds 700
                    $cards = @(Get-Faces $switcher)
                    Save-Picture "$name-alt-tab"
                    foreach ($key in 0x1B, 0x12) { [KaleoCi.LookDesk]::Key($key, $false); [KaleoCi.LookDesk]::Key($key, $true) }
                    Wait-Until -TimeoutMs 10000 -What "$switcher gone" -Condition { -not (& $shown $switcher) } | Out-Null
                    $at = Get-DockEmptyPoint
                    [void](Open-ContextMenu $at.X $at.Y)
                    Invoke-MenuItem 'Settings'
                    Wait-Until -TimeoutMs 10000 -What $settings -Condition { & $shown $settings } | Out-Null
                    Start-Sleep -Seconds 1
                    $row = & $page 'Dock'
                    $dock = @(Get-Faces $settings | Where-Object { $_.Left -gt $row.Right })
                    Save-Picture "$name-settings-dock"
                    if ($scene -in 'desktop', 'night') {
                        $row = & $page 'Wallpapers'
                        Start-Sleep -Seconds 2
                        Save-Picture "$name-settings-wallpapers"
                        $other = Get-Faces $settings | Where-Object { $_.Name -eq 'Chill' -and $_.Left -gt $row.Right } | Sort-Object Top | Select-Object -First 1
                        if ($other) { & $click $other; Start-Sleep -Seconds 2; Save-Picture "$name-settings-wallpapers-chill" } else { Write-NotJudged "${name}: the Wallpapers page tells of no tab Chill" }
                    }
                    [void][KaleoCi.LookDesk]::PostMessageW([KaleoCi.Native]::FindWindowW([NullString]::Value, $settings), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
                    Wait-Until -TimeoutMs 10000 -What "$settings gone" -Condition { -not (& $shown $settings) } | Out-Null
                    Start-Sleep -Milliseconds 700
                    Save-Picture "$name-without"
                    Write-Faces "$name-alt-tab" $cards "$name-alt-tab" "$name-without"
                    Write-Faces "$name-settings-dock" $dock "$name-settings-dock" "$name-without"
                    $cells++
                } catch {
                    Write-NotJudged "${name}: $_ (KD-548)"
                    [KaleoCi.LookDesk]::Key(0x12, $true)
                    Send-Escape
                }
            }
        } catch { Write-NotJudged "${script:state}: $_" }
        finally {
            [KaleoCi.LookDesk]::Key(0x12, $true)
            Send-PointerAside
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
    Write-Host "SCENE BLUE: $cells of $(8 * @($Tones -split ',').Count) Scenes were looked at, Settings' Dock page and Alt+Tab."
}
# The installer's own window, the first thing of Kaleo's that a buyer sees, in
# Windows' light and dark mode: its first page, and once all the way.
function Test-SetupTexts {
    # Its title grows on the later pages ('Kaleo Dock Setup: Installing').
    $window = {
        $one = Get-Process | Where-Object { $_.MainWindowTitle -like 'Kaleo Dock Setup*' } | Select-Object -First 1
        if ($one) { $one.MainWindowHandle } else { [IntPtr]::Zero }
    }
    $pieces = {
        $hwnd = & $window
        if ($hwnd -eq [IntPtr]::Zero) { return }
        foreach ($one in [KaleoCi.LookDesk]::Pieces($hwnd)) {
            if ($one.Class -notin 'Static', 'Button', 'RichEdit20W') { continue }
            $kind = if ($one.Class -eq 'Button') { 'Button' } else { 'Text' }
            $in = if ($kind -eq 'Button') { 4 } else { 0 }
            [pscustomobject]@{ Hwnd = $one.Hwnd; Name = $one.Text -replace '&'; Kind = $kind; Left = $one.Left + $in; Top = $one.Top + $in; Right = $one.Right - $in; Bottom = $one.Bottom - $in; Off = $kind -eq 'Button' -and -not [KaleoCi.LookDesk]::IsWindowEnabled($one.Hwnd) }
        }
    }
    $press = {
        param($Wanted)
        $one = & $pieces | Where-Object { $_.Kind -eq 'Button' -and $_.Name -match $Wanted } | Select-Object -First 1
        if (-not $one) { return $false }
        [void][KaleoCi.LookDesk]::PostMessageW($one.Hwnd, 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero)
        $true
    }
    $pages = 0
    $silence = $null
    foreach ($mode in 'light', 'dark') {
        $script:state = "setup-$mode"
        Write-Host "::group::$script:state"
        $setup = $null
        try {
            Set-Mode $mode
            [KaleoCi.Walls]::Set($script:own[$mode], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            $setup = Start-Process -FilePath $Installer -PassThru
            Wait-Until -TimeoutMs 60000 -What "the installer's window" -Condition { $hwnd = & $window; $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd) } | Out-Null
            Start-Sleep -Seconds 2
            $shots = [ordered]@{}
            $shots['first-page'] = @(& $pieces)
            Save-Picture "$script:state-first-page"
            if ($mode -eq 'dark') {
                $silence = [KaleoCi.Silence]::new((& $window))
                if (-not (& $press '^(Next|Install)')) { throw 'its first page has no button to go on' }
                Start-Sleep -Milliseconds 1200
                if ((& $window) -ne [IntPtr]::Zero) {
                    Save-Picture "$script:state-second-page"
                    # A window that doesn't answer yet has no texts to tell.
                    for ($i = 0; $i -lt 10 -and -not $shots['second-page']; $i++) {
                        if ($i) { Start-Sleep -Milliseconds 500; Save-Picture "$script:state-second-page" }
                        $shots['second-page'] = @(& $pieces)
                    }
                }
                [void](& $press '^(Next|Install)')
                Wait-Until -TimeoutMs 120000 -What 'its last page' -Condition { @(& $pieces | Where-Object { $_.Name -match '^(Finish|Close)$' }).Count -gt 0 } | Out-Null
                $silence.Stop()
                Write-Host "  SETUP ANSWERS: it was asked $($silence.Asked) times from Install to its last page, the longest it left one open is $($silence.Longest) ms, $($silence.At) ms after the click (Windows writes 'Not Responding' on it from 5000 on)"
                Start-Sleep -Seconds 1
                $shots['last-page'] = @(& $pieces)
                Save-Picture "$script:state-last-page"
            }
            $hwnd = & $window
            [void][KaleoCi.Native]::ShowWindow($hwnd, 0)
            Start-Sleep -Seconds 1
            Save-Picture "$script:state-without"
            foreach ($page in $shots.Keys) { Write-Faces "$script:state-$page" $shots[$page] "$script:state-$page" "$script:state-without"; $pages++ }
        } catch {
            $hwnd = & $window
            Save-Picture "$script:state-where-it-stood"
            Write-NotJudged "${script:state}: $_; the installer shows '$([KaleoCi.LookDesk]::TitleOf($hwnd))' with $(@(& $pieces | ForEach-Object { "'$($_.Name)'" }) -join ', ')"
        }
        finally {
            if ($silence) { $silence.Stop(); $silence = $null }
            # The one this script started, and what it started in turn.
            if ($setup -and -not $setup.HasExited) { & taskkill /pid $setup.Id /t /f | Out-Null }
            Start-Sleep -Seconds 1
            Write-Host '::endgroup::'
        }
    }
    Write-Host "SETUP TEXTS: $pages pages of the installer were looked at."
}
# The dock and the closed Island over a plain window in the three glasses the
# rounds over windows leave out. The window goes on under the dock, down to
# two pixels above the screen's end, so that it isn't a full screen's.
function Test-GlassOverWindows([string]$Styles = 'clear,prism,frost,solid', [string]$Tones = 'auto,dark,light') {
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $high = [KaleoCi.Native]::GetSystemMetrics(1)
    $cells = 0
    $all = 2 * @($Styles -split ',').Count * @($Tones -split ',').Count
    foreach ($style in $Styles -split ',') {
        foreach ($tone in $Tones -split ',') {
            $script:state = "over-windows-$style-$tone"
            Write-Host "::group::$script:state"
            try {
                Set-StartSettings $tone $style
                Edit-Settings { param($settings) $settings.dock.hide = 'never' }
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                [KaleoCi.Walls]::Set($script:own.light, 4)
                Start-LookDock
                Start-Sleep -Seconds 4
                foreach ($page in $Pages) {
                    $name = "$script:state-$($page.Name)-window"
                    try {
                        [KaleoCi.Walls]::Set($script:own[$(if ($page.Name -eq 'light') { 'dark' } else { 'light' })], 4)
                        $title = "Fieldnote in full, $($page.Name)"
                        $began = Get-LogLength
                        $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $page.Colour, '-Title', "`"$title`"", '-Box', "0,-40,$wide,$($high + 38)"
                        Wait-Until -TimeoutMs 20000 -What "the window $title" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -ne [IntPtr]::Zero } | Out-Null
                        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
                        [void][KaleoCi.Native]::ShowWindow($hwnd, 5)
                        [void][KaleoCi.LookDesk]::SetForegroundWindow($hwnd)
                        Send-PointerAside
                        Start-Sleep -Seconds 6
                        Wait-Until -TimeoutMs 10000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
                        Write-Host "    behind the dock: $(Get-BehindDock)"
                        Write-Surfaces $name -NoWidgets
                        Write-DockLines $began
                        $cells++
                    } catch { Write-NotJudged "${name}: $_" }
                    finally { Close-Words; Start-Sleep -Seconds 1 }
                }
            } catch { Write-NotJudged "${script:state}: $_" }
            finally {
                Close-Words
                Reset-Dock
                Write-Host '::endgroup::'
            }
        }
    }
    Write-Host "GLASS OVER WINDOWS: $cells of $all cells were judged: the dock's lines and the closed Island."
}
# The launch table's first rows: every Scene on its own wallpaper, on Auto
# and in both picked tones, the dock always there as a new user has it and
# hiding: each line of the dock, every widget and the closed Island.
function Test-SceneWalls([string]$Hides = 'never,always', [string]$Tones = 'auto,dark,light') {
    $cells = 0
    foreach ($hide in $Hides -split ',') {
        foreach ($tone in $Tones -split ',') {
            $script:state = "walls-$hide-$tone"
            $script:step = 0
            Write-Host "::group::$script:state"
            try {
                Set-StartSettings $tone
                Edit-Settings { param($settings) $settings.dock.hide = $hide }
                $script:paper = if ($tone -eq 'dark') { 'dark' } else { 'light' }
                [KaleoCi.Walls]::Set($script:own[$script:paper], 4)
                foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
                Start-LookDock
                Start-Sleep -Seconds 4
                foreach ($scene in 'desktop', 'focus', 'game', 'stream', 'chill', 'night', 'code', 'create') {
                    $name = "$script:state-$scene"
                    try {
                        if ($scene -ne 'desktop') { Switch-Scene $scene }
                        if ($hide -eq 'never') { Send-PointerAside } else { Show-Dock }
                        Wait-Until -TimeoutMs 10000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
                        Start-Sleep -Seconds 1
                        Write-Surfaces $name
                        $cells++
                    } catch { Write-NotJudged "${name}: $_" }
                }
            } catch { Write-NotJudged "${script:state}: $_" }
            finally {
                Send-PointerAside
                Reset-Dock
                Write-Host '::endgroup::'
            }
        }
    }
    Write-Host "WALLS: $cells of $(8 * ($Hides -split ',').Count * ($Tones -split ',').Count) Scenes on their own wallpaper were judged: the dock's lines, the widgets and the closed Island."
}
function Test-Tones {
    $right = 0
    $judged = 0
    $plans = @(
        @{ Name = 'dark'; Paper = 'light'; Colour = '#18181C'; Ink = '#ECECF0' }
        @{ Name = 'light'; Paper = 'dark'; Colour = '#FAFAF8'; Ink = '#1C1C20' }
    )
    foreach ($plan in $plans) {
        $script:state = "tone-over-a-$($plan.Name)-window"
        $script:step = 0
        Write-Host "::group::$script:state"
        try {
            if ($script:hangs) { throw 'a start hung, so no tone was looked at' }
            Set-StartSettings 'auto'
            [KaleoCi.Walls]::Set($script:own[$plan.Paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Open-Words $plan.Colour $plan.Ink "Fieldnote in $($plan.Name)"
            foreach ($way in 'as-it-starts', 'back-again') {
                $name = "$script:state-$way"
                try {
                    if ($way -eq 'as-it-starts') {
                        Send-PointerBelowTray
                        Reset-Looks
                        $script:startedAt = Get-LogLength
                        $script:run = Start-Dock $script:Dock
                    } else {
                        Hide-Dock
                        Send-PointerBelowTray
                    }
                    $at = $script:looksAt
                    # Its page can be a moment later than its window.
                    Wait-Until -TimeoutMs 20000 -What 'the dock at rest' -Condition { (Test-DockAtRest) -and (Get-DockGlassRect) } | Out-Null
                    $out = [Diagnostics.Stopwatch]::StartNew()
                    $outAt = [DateTime]::UtcNow
                    $margin = Get-Margin
                    $bars = [Collections.Generic.List[object]]::new()
                    $bars.Add(@(0, (Get-Bar $margin)))
                    Save-Picture "$name-out"
                    $between = $false
                    while ($out.ElapsedMilliseconds -lt 4000) {
                        $ms = [int]$out.ElapsedMilliseconds
                        $bars.Add(@($ms, (Get-Bar $margin)))
                        if (-not $between -and $ms -ge 800) { Save-Picture "$name-between"; $between = $true }
                        Start-Sleep -Milliseconds 100
                    }
                    if (-not (Test-DockAtRest)) { throw 'the dock did not stay while the pointer was at the edge' }
                    $bars.Add(@([int]$out.ElapsedMilliseconds, (Get-Bar $margin)))
                    # Well above the bar, out of its shadow.
                    $window = Get-Middle $margin.Left ($margin.Top - [int](90 * $script:scale)) $margin.Width ([int](40 * $script:scale)) 4
                    Save-Picture "$name-4-s"
                    Write-Host "  ${name}: out at $($outAt.ToString('HH:mm:ss.fff')) UTC, looked at again until $([DateTime]::UtcNow.ToString('HH:mm:ss.fff')). What the log has of it:"
                    Write-DockLines $at
                    Write-Looks "$name-4-s"
                    if ([Math]::Abs($window - $(if ($plan.Name -eq 'dark') { 25 } else { 249 })) -gt 20) { throw "the $($plan.Name) window is not what lies above the dock (brightness $window)" }
                    $judged++
                    Write-Host "    the bar's brightness by ms after it was out: $(($bars | ForEach-Object { "$($_[0]):$($_[1])" }) -join ' ')"
                    $off = @($bars | Where-Object { $_[0] -ge 300 -and [Math]::Abs($_[1] - $window) -gt $ToneOff })
                    $said = "the $($plan.Name) window has $window, the bar $($bars[0][1]) as it came out and $($bars[$bars.Count - 1][1]) 4 s later"
                    if ($off.Count) { Write-Wrong "${name}: $said; more than $ToneOff apart in $($off.Count) of $($bars.Count) looks, from $($off[0][0]) to $($off[$off.Count - 1][0]) ms (up to $(($off | ForEach-Object { [Math]::Abs($_[1] - $window) } | Measure-Object -Maximum).Maximum)): the wrong tone (KD-478)" }
                    elseif (Test-DockInk $name $plan.Name) { Write-Host "  TONE ${name}: $said"; $right++ }
                } catch {
                    Write-NotJudged "${name}: $_"
                    # The second way needs the dock of the first.
                    if (-not $script:run -or $script:run.Process.HasExited) { throw 'no dock is running' }
                }
            }
        } catch { Write-NotJudged "${script:state}: $_" }
        finally {
            Send-PointerAside
            Reset-Dock
            Close-Words
            Write-Host '::endgroup::'
        }
    }
    Write-Host "TONES: $right of $($plans.Count * 2) are the window's from 0.3 to 4 s after the dock is out, bar and ink, $judged were judged."
    Test-WindowBehind
    Test-FirstInk
    Write-NotSeen 'the battery tile and its number in Dark, NOT JUDGED: this machine has no battery'
}
# All of Kaleo's pages share one light or dark in WebView2 (KD-478), and most
# widgets on the desktop have no other. So a window that comes behind the
# dock alone, and goes again, may turn the dock and nothing else. The texts
# of the four widgets are measured on the screen before it, with it and after
# it: their contrast may fall by a quarter at most. It moves by 2 % as the
# clock goes on, and falls from 9 and more to under 2 in the other tone.
function Get-Light($C) {
    $part = foreach ($v in $C.R, $C.G, $C.B) { $v /= 255; if ($v -le 0.04045) { $v / 12.92 } else { [Math]::Pow(($v + 0.055) / 1.055, 2.4) } }
    return 0.2126 * $part[0] + 0.7152 * $part[1] + 0.0722 * $part[2]
}
# The one in a hundred darkest (or, in Dark, lightest) pixels are the letters;
# half of a widget and more is its ground.
function Get-WidgetContrasts([bool]$DarkInk) {
    $in = [int](12 * $script:scale)
    $side = [int](164 * $script:scale) - 2 * $in
    $seen = [ordered]@{}
    foreach ($widget in @(@('Now playing', $script:near, 24), @('Focus', $script:far, 24), @('Clock', $script:near, 204), @('Memory', $script:far, 204))) {
        $bitmap = Get-ScreenBitmap ([int]($widget[1] * $script:scale) + $in) ([int]($widget[2] * $script:scale) + $in) $side $side
        try { $all = for ($y = 0; $y -lt $side; $y += 3) { for ($x = 0; $x -lt $side; $x += 3) { Get-Light $bitmap.GetPixel($x, $y) } } } finally { $bitmap.Dispose() }
        $sorted = @($all | Sort-Object)
        $ground = $sorted[[int]($sorted.Count / 2)] + 0.05
        $few = [int]($sorted.Count / 100)
        $ink = 0.05 + $(if ($DarkInk) { $sorted[$few] } else { $sorted[$sorted.Count - 1 - $few] })
        $seen[$widget[0]] = [Math]::Round($(if ($DarkInk) { $ground / $ink } else { $ink / $ground }), 1)
    }
    return $seen
}
function Open-Below($Plan, [int]$Top) {
    $title = "Fieldnote below, $($Plan.Name)"
    $script:words += Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'ColourWindow.ps1')`"", '-Color', $Plan.Colour, '-Ink', $Plan.Ink, '-Title', "`"$title`"", '-Box', "0,$Top,$([KaleoCi.Native]::GetSystemMetrics(0)),$([KaleoCi.Native]::GetSystemMetrics(1) - $Top)"
    Wait-Until -TimeoutMs 20000 -What "the window $title" -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -ne [IntPtr]::Zero } | Out-Null
    # Its process was started without a console window, and Windows hides its
    # first window with that unless it is in full size.
    [void][KaleoCi.Native]::ShowWindow([KaleoCi.Native]::FindWindowW([NullString]::Value, $title), 5)
}
function Test-WindowBehind {
    $right = 0
    $judged = 0
    $plans = @(
        @{ Name = 'low-dark'; Paper = 'light'; Colour = '#18181C'; Ink = '#ECECF0'; Has = 25 }
        @{ Name = 'high-dark'; Paper = 'light'; Colour = '#18181C'; Ink = '#ECECF0'; Has = 25; High = $true }
        @{ Name = 'low-light'; Paper = 'dark'; Colour = '#FAFAF8'; Ink = '#1C1C20'; Has = 249 }
    )
    foreach ($plan in $plans) {
        $name = "beside-a-$($plan.Name)-window"
        $script:state = $name
        $script:step = 0
        $darkInk = $plan.Paper -eq 'light'
        Write-Host "::group::$name"
        try {
            if ($script:hangs) { throw 'a start hung, so nothing was looked at' }
            Set-StartSettings 'auto'
            [KaleoCi.Walls]::Set($script:own[$plan.Paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-LookDock
            Start-Sleep -Seconds 6
            Show-Dock
            Send-PointerBelowTray
            Start-Sleep -Seconds 1
            $bars = @(Get-Bar (Get-Margin))
            $texts = @(Get-WidgetContrasts $darkInk)
            Save-Picture "$name-1-before"
            if ([Math]::Abs($bars[0] - $plan.Has) -le $ToneOff) { throw "the bar has $($bars[0]) before the $($plan.Name) window comes, so it has nothing to turn to" }
            $faint = @($texts[0].GetEnumerator() | Where-Object Value -lt 4.5 | ForEach-Object { "$($_.Key) $($_.Value)" })
            if ($faint.Count) { throw "these widgets are not there or can't be read before the window comes: $($faint -join ', ')" }
            $at = Get-LogLength
            # Low: its title bar and a line of words show above the dock, which
            # stayed Light over the dark one (KD-511). High: from right below
            # the widgets.
            $top = if ($plan.High) { [int](400 * $script:scale) } else { (Get-DockGlassRect).Top - [int](60 * $script:scale) }
            Open-Below $plan $top
            Write-Host "  ${name}: shown at $([DateTime]::UtcNow.ToString('HH:mm:ss.fff')) UTC. What the log has of the dock until it is gone:"
            foreach ($next in '2-with-it', '3-gone') {
                if ($next -eq '3-gone') { Close-Words }
                Start-Sleep -Seconds 4
                if (-not (Test-DockAtRest)) { throw "the dock did not stay ($next)" }
                $margin = Get-Margin
                $lies = Get-Middle $margin.Left ($margin.Top - [int](25 * $script:scale)) $margin.Width ([int](10 * $script:scale)) 3
                if (([Math]::Abs($lies - $plan.Has) -le 40) -ne ($next -eq '2-with-it')) { Save-Picture "$name-$next"; throw "right above the dock is $lies ($next), so the $($plan.Name) window ($($plan.Has)) $(if ($next -eq '3-gone') { 'is still there' } else { 'is not on screen' })" }
                $bars += Get-Bar (Get-Margin)
                $texts += Get-WidgetContrasts $darkInk
                Save-Picture "$name-$next"
                Write-Looks "$name-$next"
                if ($next -eq '2-with-it') { $dockTexts = @(Get-DockTexts) }
            }
            Write-DockLines $at
            $faults = @()
            foreach ($widget in $texts[0].Keys) {
                $was = $texts[0][$widget]
                Write-Host "    ${widget}: its text has $was to 1 before, $($texts[1][$widget]) with the window, $($texts[2][$widget]) after it"
                foreach ($n in 0, 1, 2) { if ($texts[$n][$widget] -lt 4.5) { $faults += "$widget reads at $($texts[$n][$widget]) to 1 only, $(('before it', 'with it', 'after it')[$n]) (limit 4.5)" } }
                foreach ($n in 1, 2) { if ($texts[$n][$widget] -lt 0.75 * $was) { $faults += "$widget fell from $was to $($texts[$n][$widget]) $(if ($n -eq 1) { 'with it' } else { 'after it' }) (KD-478)" } }
            }
            $said = "the bar has $($bars[0]) before, $($bars[1]) with the $($plan.Name) window ($($plan.Has)) and $($bars[2]) after it"
            $turned = [Math]::Abs($bars[1] - $plan.Has) -le $ToneOff
            if (-not $turned) { $faults += "the dock did not take the tone of the window$(if (-not $plan.High) { ' (KD-511)' })" }
            if ([Math]::Abs($bars[2] - $bars[0]) -gt $ToneOff) { $faults += 'the dock did not find back to its own tone' }
            if (-not $turned) { Write-NotJudged "${name}: whether the widgets keep their texts as the dock turns, as it did not turn" }
            else { $judged++ }
            # The window once more, with the dock away.
            Hide-Dock
            Open-Below $plan $top
            Start-Sleep -Seconds 1
            Save-Picture "$name-without"
            $has = if ($turned) { $plan.Name -replace '^.*-' } elseif ($plan.Has -lt 128) { 'light' } else { 'dark' }
            if (-not (Test-Ink $name $dockTexts "$name-2-with-it" "$name-without" $has "the $($plan.Name) window, the dock in $has")) { $faults += "the dock's own texts don't read" }
            if ($faults.Count) { Write-Wrong "${name}: $($faults -join '; '); $said" }
            else { Write-Host "  BESIDE ${name}: every widget kept its texts; $said"; $right++ }
        } catch { Write-NotJudged "${name}: $_" }
        finally {
            Close-Words
            Send-PointerAside
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
    Write-Host "BESIDE: with $right of $($plans.Count) windows behind it the dock alone turned, $judged were judged."
}
# KD-478: whether the dock shows in the desk's tone before it has its own, in
# the first second after a start: on Auto, a window full of words of the
# other tone behind it. A film of the screen's lower edge, a frame every 50
# ms from before the start. Per frame, once the dock is there: the bar's
# brightness, and how much of the icons and of the clock's time is drawn as
# on the last frame. Letters in the desk's ink have the window's colour, so
# they show as missing. Red: a bar more than $ToneOff from the window's, or
# the icons drawn and the clock's letters not, in two frames in a row.
# Without a ground of one brightness, what was there before is the ground.
function Get-Part($Shot, [int]$Wide, $Settled, $Before, $Box, [int]$Ground = -1) {
    $ink = 0
    $drawn = 0
    for ($y = $Box.Top; $y -lt $Box.Bottom; $y++) {
        for ($x = $Box.Left; $x -lt $Box.Right; $x++) {
            $i = 4 * ($y * $Wide + $x) + 1
            $under = if ($Ground -ge 0) { $Ground } else { $Before[$i] }
            $far = $Settled[$i] - $under
            # The window's own words were there before the dock.
            if ([Math]::Abs($far) -lt 60 -or [Math]::Abs($Before[$i] - $under) -ge 60) { continue }
            $ink++
            if (($Shot[$i] - $under) / $far -ge 0.5) { $drawn++ }
        }
    }
    return $(if ($ink) { $drawn / $ink } else { -1 })
}
function Save-Film([object[]]$Frames, [int]$Wide, [int]$High, [string]$Name) {
    $sheet = [Drawing.Bitmap]::new($Wide, ($High + 16) * $Frames.Count)
    $draw = [Drawing.Graphics]::FromImage($sheet)
    $font = [Drawing.Font]::new('Arial', 8)
    try {
        $draw.Clear([Drawing.Color]::Black)
        for ($n = 0; $n -lt $Frames.Count; $n++) {
            $one = [Drawing.Bitmap]::new($Wide, $High, [Drawing.Imaging.PixelFormat]::Format32bppRgb)
            $lock = $one.LockBits([Drawing.Rectangle]::new(0, 0, $Wide, $High), [Drawing.Imaging.ImageLockMode]::WriteOnly, $one.PixelFormat)
            [Runtime.InteropServices.Marshal]::Copy($Frames[$n].Pixels, 0, $lock.Scan0, $Frames[$n].Pixels.Length)
            $one.UnlockBits($lock)
            $draw.DrawString("$($Frames[$n].Ms) ms", $font, [Drawing.Brushes]::Yellow, 2, $n * ($High + 16) + 1)
            $draw.DrawImageUnscaled($one, 0, $n * ($High + 16) + 16)
            $one.Dispose()
        }
        Save-Bitmap $sheet $Name
    } finally { $font.Dispose(); $draw.Dispose(); $sheet.Dispose() }
}
# A part of a film's frame, which has half the screen's pixels each way.
# How far an icon's name stands out behind a text, from four whole pictures:
# with the surface and without it, over the icons and over the bare desk.
function Get-Named($There, $Away, $Bare, $Empty, [int]$Wide, $Box) {
    [Math]::Round([KaleoCi.Bars]::Named($There, $Away, $Bare, $Empty, $Wide, [int]($There.Length / 4 / $Wide), [int]$Box.Left, [int]$Box.Top, [int]$Box.Right, [int]$Box.Bottom), 2)
}
function Get-Cut($Pixels, [int]$Wide, $Box) {
    $bytes = [byte[]]::new(($Box.Right - $Box.Left) * ($Box.Bottom - $Box.Top) * 4)
    $row = ($Box.Right - $Box.Left) * 4
    for ($y = $Box.Top; $y -lt $Box.Bottom; $y++) { [Array]::Copy($Pixels, ($y * $Wide + $Box.Left) * 4, $bytes, ($y - $Box.Top) * $row, $row) }
    , $bytes
}
# The places of the dock's apps in a film that begins $Top px down.
function Get-AppCuts([int]$Top) {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    foreach ($one in [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button)) {
        $r = $one.Current.BoundingRectangle
        if ($one.Current.Name -notmatch ', (\d+ windows?|not running)\b' -or $r.Width -le 0) { continue }
        @{ Name = $one.Current.Name; Left = [int](($r.Left + 0.15 * $r.Width) / 2); Right = [int](($r.Right - 0.15 * $r.Width) / 2); Top = [int](($r.Top + 0.15 * $r.Height - $Top) / 2); Bottom = [int](($r.Bottom - 0.15 * $r.Height - $Top) / 2) }
    }
}
# KD-527: from when to when a letter stands where an app's icon belongs. An
# icon has colours, a letter none; apps with a grey icon can't be told.
# $Frames have Ms and Pixels, the last one is the dock as it stays.
function Get-Letters($Frames, [int]$Wide, $Before, $Cuts) {
    $last = $Frames[$Frames.Count - 1].Pixels
    # Letters are in the dock's ink: light where the glass above an icon is dark.
    $glass = $Cuts[0].Clone()
    $glass.Bottom = $glass.Top + 3
    $light = [KaleoCi.Bars]::Ground((Get-Cut $last $Wide $glass))[1] -lt 128
    $apps = @(foreach ($cut in $Cuts) {
        $has = [KaleoCi.Bars]::Colourful((Get-Cut $last $Wide $cut))
        if ($has -ge 8) { [pscustomobject]@{ Cut = $cut; Has = $has; Away = Get-Cut $Before $Wide $cut; Light = $light } }
    })
    $first = -1
    $end = -1
    $most = 0.0
    $seen = $null
    $now = 0
    $row = 0
    foreach ($frame in $Frames) {
        if (-not [object]::ReferenceEquals($frame.Pixels, $seen)) {
            $seen = $frame.Pixels
            $now = 0
            foreach ($app in $apps) {
                $part = Get-Cut $seen $Wide $app.Cut
                if ([KaleoCi.Bars]::Colourful($part) -ge $app.Has / 5) { continue }
                $ink = [KaleoCi.Bars]::Strokes($part, $app.Away, $app.Light)
                if ($ink -ge 2 -and $ink -le 40) { $now++ }
            }
        }
        # The one frame in which the icons still slide up is none.
        $row = if ($now) { $row + 1 } else { 0 }
        if ($row -eq 1) { $from = $frame.Ms }
        if ($row -ge 2) { if ($first -lt 0) { $first = $from }; $end = $frame.Ms; $most = [Math]::Max($most, $now) }
    }
    if ($first -lt 0) { "no letter in place of an app's icon ($($apps.Count) of $(@($Cuts).Count) apps have a colour to tell by)" }
    else { "letters in place of app icons from $first to $end ms, up to $most of $($apps.Count) that have a colour to tell by (KD-527)" }
}
# KD-525: since 3eb39575 the dock stays unseen until its look is known, a
# second at most, and Windows' bar stands there until then. So between the two
# there may be no picture without a bar, and no shadow of a dock that isn't
# drawn yet. Told by every picture since the film began.
function Write-Arrival([string]$Name, $Shots, [double]$First, $Before, $Last, [int]$Wide, [int]$Deep, $Glass, [int]$Top, $Sign, [int]$Own) {
    $corner = @{ Left = 2; Right = [int]($Glass.Left / 2) - 3; Top = $Deep - 16; Bottom = $Deep - 4 }
    $width = $Glass.Right - $Glass.Left
    # Left of the middle: "Starting Kaleo Dock." stands there with a shadow of
    # its own, right above the dock, when a start is slow (run 52118601429).
    $above = @{ Left = [int](($Glass.Left + $width / 16) / 2); Right = [int](($Glass.Left + $width / 2 - 240 * $script:scale) / 2); Top = [int](($Glass.Top - 10 * $script:scale - $Top) / 2); Bottom = [int](($Glass.Top - 3 * $script:scale - $Top) / 2) }
    $bar = Get-Cut $Before $Wide $corner
    $was = [KaleoCi.Bars]::Ground((Get-Cut $Before $Wide $above))[1]
    $falls = $was - [KaleoCi.Bars]::Ground((Get-Cut $Last $Wide $above))[1]
    # A light page is nearly as light as Windows' light bar: by its ground.
    $told = -not (Test-SameGround $bar (Get-Cut $Last $Wide $corner))
    $new = @($Shots | Where-Object Pixels)
    $none = 0
    $empty = 0
    $line = @()
    for ($n = 0; $n -lt $new.Count; $n++) {
        $ms = [int]($new[$n].At - $First)
        $long = $(if ($n + 1 -lt $new.Count) { $new[$n + 1].At } else { $Shots[$Shots.Count - 1].At }) - $new[$n].At
        $foot = Get-Cut $new[$n].Pixels $Wide $corner
        $windows = Test-SameGround $foot $bar
        # The dock is there by Start's sign, as in OWN TONE.
        $ours = $ms -ge 0 -and [KaleoCi.Bars]::Unlike((Get-Cut $new[$n].Pixels $Wide $Sign), (Get-Cut $Before $Wide $Sign)) -ge 8
        $shade = $falls -ge 4 -and $was - [KaleoCi.Bars]::Ground((Get-Cut $new[$n].Pixels $Wide $above))[1] -ge $falls / 2
        if ($told -and -not $windows -and -not $ours) { $none += $long }
        if ($shade -and -not $ours) { $empty += $long }
        if ($ms -ge -1500 -and $ms -le 2000) { $line += "${ms}:$(if ($windows) { 'W' })$(if ($ours) { 'K' })$(if ($shade) { 'S' })" }
    }
    Write-Host "    by ms, W Windows' bar, K the dock, S a dock's shadow (it darkens by $falls of 255 here): $($line -join ' ')"
    if (-not $told) { Write-NotJudged "NO BAR ${Name}: Windows' bar can't be told from what lies behind it (KD-525)" }
    elseif ($none -gt 0) { Write-Wrong "NO BAR ${Name}: neither Windows' bar nor the dock for $([int]$none) ms (KD-525)" }
    else { Write-Host "  NO BAR ${Name}: one of the two bars is there in every picture" }
    if ($falls -lt 4) { Write-Host "    the dock's shadow can't be seen on this window" }
    elseif ($empty -gt 0) { Write-Wrong "SHADOW ${Name}: a dock's shadow with no dock in it for $([int]$empty) ms (KD-525)" }
    else { Write-Host "  SHADOW ${Name}: none before the dock" }
    # KD Tester, 2026-12-27: no fault by itself while Windows' bar stands,
    # which NO BAR above tells. The dock may wait 2 s for its look, its place
    # and its icons, and 4 where the wallpaper was read for the first time or
    # Windows' bar stands in every picture until the dock does (KD-572).
    $slow = [regex]::Match((Read-LogSince $script:startedAt), 'the wallpaper was read ahead of the dock.s first look ms=(\d+)')
    $most = if ($slow.Success -and [int]$slow.Groups[1].Value -ge 1000 -or $told -and $none -le 0) { 4000 } else { 2000 }
    $line = "WAITS ${Name}: the dock's window was there for $Own ms before anything of it was drawn (at most $most)"
    if ($Own -gt $most) { Write-Wrong "$line (KD-525)" } else { Write-Host "  $line" }
}
# When the dock was on screen in the same ten starts of 8f734e87
# (52096055745, filmed as fast as here), over the dark and over the light
# window, by ms.
$DrawnBefore = @{ dark = 1301, 1388, 1542, 1723, 2484; light = 1239, 1358, 1368, 1397, 1545 }
function Test-FirstInk([int]$Starts = 3, [switch]$DockOnly) {
    $drawnAt = @{ dark = @(); light = @() }
    $right = 0
    $turns = @()
    $empty = @()
    $waits = @()
    $slow = 0
    $judged = 0
    $plans = @(
        @{ Name = 'dark'; Paper = 'light'; Colour = '#18181C'; Ink = '#ECECF0'; Has = 25 }
        @{ Name = 'light'; Paper = 'dark'; Colour = '#FAFAF8'; Ink = '#1C1C20'; Has = 249 }
    )
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $high = 2 * [int](70 * $script:scale)
    $top = [KaleoCi.Native]::GetSystemMetrics(1) - $high
    foreach ($plan in $plans) {
        $script:state = "first-ink-over-a-$($plan.Name)-window"
        Write-Host "::group::$script:state"
        try {
            if ($script:hangs) { throw 'a start hung, so no first second was looked at' }
            Set-StartSettings 'auto'
            [KaleoCi.Walls]::Set($script:own[$plan.Paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Open-Words $plan.Colour $plan.Ink "Fieldnote in $($plan.Name)"
            foreach ($start in 1..$Starts) {
                $name = "$script:state-$start"
                $film = $null
                try {
                    Send-PointerBelowTray
                    Reset-Looks
                    $script:startedAt = Get-LogLength
                    # Every 25 ms: a limit of 150 is no use to the nearest 50.
                    $film = [KaleoCi.Film+Camera]::new(0, $top, $width, $high, 'no panel here', 'Kaleo Dock', $false, 25)
                    $script:run = Start-Dock $script:Dock
                    Start-Sleep -Milliseconds 2000
                    if (-not (Test-DockAtRest)) { throw 'the dock was not at rest 2 s after its start' }
                    $shots = @($film.Cut())
                    $wide = $film.Width
                    $deep = $film.Height
                    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
                    # Windows can be told of the clock later than it is drawn; the
                    # film above is cut already, so waiting hides nothing.
                    $told = [Diagnostics.Stopwatch]::StartNew()
                    $clock = $null
                    $late = $false
                    while (-not $clock -and $told.ElapsedMilliseconds -lt 5000) {
                        $clock = [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.Name -match '^\d{1,2}:\d{2}\b' } | Select-Object -First 1
                        if (-not $clock) {
                            if (-not $late) { $late = $true; Save-Picture "$name-no-clock-yet" }
                            Start-Sleep -Milliseconds 100
                        }
                    }
                    if (-not $clock) { throw 'the dock tells Windows of no clock 7 s after its start; the picture no-clock-yet shows if it was drawn' }
                    if ($late) { Write-Host "    to look at: Windows was told of the clock only $($told.ElapsedMilliseconds) ms after the dock was at rest; the picture no-clock-yet shows if it was drawn" }
                    # Told of no sooner than the clock (run 52089295975).
                    $glass = Get-DockGlassRect
                    if (-not $glass) { throw 'the dock tells Windows of no glass' }
                    $r = $clock.Current.BoundingRectangle
                    $letters = @{ Left = [int]($r.Left / 2); Right = [int](($r.Left + $r.Width / 2) / 2); Top = [int](($r.Top + $r.Height / 4 - $top) / 2); Bottom = [int](($r.Bottom - $r.Height / 4 - $top) / 2) }
                    $icons = @{ Left = [int](($glass.Left + 14 * $script:scale) / 2); Right = [int](($glass.Left + 330 * $script:scale) / 2); Top = $letters.Top; Bottom = $letters.Bottom }
                    # A frame that changed nothing has no picture of its own.
                    $first = -1
                    $pixels = $null
                    $before = $null
                    $frames = [Collections.Generic.List[object]]::new()
                    foreach ($shot in $shots) {
                        if ($first -lt 0 -and $shot.Dock.Seen) { $first = $shot.At; $before = $pixels }
                        if ($shot.Pixels) { $pixels = $shot.Pixels }
                        if ($first -ge 0) { $frames.Add([pscustomobject]@{ Ms = [int]($shot.At - $first); Pixels = $pixels; New = [bool]$shot.Pixels; Bar = 0; Icons = 0.0; Letters = 0.0 }) }
                    }
                    if (-not $before) { throw 'no frame from before the dock' }
                    if ($frames.Count -lt 15) { throw "only $($frames.Count) frames have the dock" }
                    $last = $frames[$frames.Count - 1].Pixels
                    # The bar between its rim and what stands in it.
                    $row = [int](($glass.Top + 5 - $top) / 2)
                    foreach ($frame in $frames) {
                        if ($frame.New -or $frame -eq $frames[0]) {
                            $margin = @(for ($x = [int](($glass.Left + 24 * $script:scale) / 2); $x -lt ($glass.Right - 24 * $script:scale) / 2; $x += 3) { $frame.Pixels[4 * ($row * $wide + $x) + 1] }) | Sort-Object
                            $bar = [int]$margin[[int]($margin.Count / 2)]
                            $shown = Get-Part $frame.Pixels $wide $last $before $icons $plan.Has
                            $read = Get-Part $frame.Pixels $wide $last $before $letters $plan.Has
                        }
                        $frame.Bar = $bar
                        $frame.Icons = $shown
                        $frame.Letters = $read
                    }
                    $new = @($frames | Where-Object New | Select-Object -First 14)
                    if (-not $new.Count) { $new = @($frames[0]) }
                    Save-Film $new $wide $deep "$name-film"
                    Save-Picture "$name-after"
                    Write-Host "  ${name}: $($frames.Count) frames from the dock's first, $([int][KaleoCi.Film]::LongestGap($shots)) ms between two at most. By ms, the bar, the icons and the time drawn:"
                    Write-Host "    $(($frames | Where-Object { $_.Ms -le 1500 } | ForEach-Object { "$($_.Ms):$($_.Bar)/$([int](100 * $_.Icons))%/$([int](100 * $_.Letters))%" }) -join ' ')"
                    Write-Host "  ICONS ${name}: $(Get-Letters $frames $wide $before @(Get-AppCuts $top))"
                    # A place kept empty until its icon comes is no letter, and
                    # no icon either.
                    $apps = @(Get-AppCuts $top | Where-Object { [KaleoCi.Bars]::Colourful((Get-Cut $last $wide $_)) -ge 8 } | ForEach-Object { [pscustomobject]@{ Cut = $_; Has = [KaleoCi.Bars]::Colourful((Get-Cut $last $wide $_)) } })
                    $all = $frames | Where-Object { $frame = $_; $_.New -and @($apps | Where-Object { [KaleoCi.Bars]::Colourful((Get-Cut $frame.Pixels $wide $_.Cut)) -lt $_.Has / 3 }).Count -eq 0 } | Select-Object -First 1
                    $came = $frames | Where-Object { $_.Bar -and [Math]::Abs($_.Letters) -ge 0.5 } | Select-Object -First 1
                    Write-Host "    ICONS THERE ${name}: all $($apps.Count) with a colour from $(if ($all) { "$($all.Ms) ms" } else { 'never in this film' }), the time's letters from $(if ($came) { "$($came.Ms) ms" } else { 'never' })"
                    # KD-525: from the first pixel of the dock's own, Start's
                    # sign, to the first picture in which its texts read as
                    # they stay. Before that Windows' bar still stands there.
                    $signs = @(Get-DockTexts | Where-Object { $_.Name -in 'search', 'song', 'network', 'time' } | ForEach-Object {
                            [pscustomobject]@{ Name = $_.Name; Limit = $(if ($_.Name -eq 'search') { 3 } else { 4.5 }); Box = @{ Left = [int]($_.Part.Left / 2); Right = [int]($_.Part.Right / 2); Top = [int](($_.Part.Top - $top) / 2); Bottom = [int](($_.Part.Bottom - $top) / 2) } }
                        })
                    $logo = Get-DockPoint '^Start$'
                    $its = @{ Left = [int]($logo[0] / 2) - 8; Right = [int]($logo[0] / 2) + 8; Top = [int](($logo[1] - $top) / 2) - 8; Bottom = [int](($logo[1] - $top) / 2) + 8 }
                    $own = $null
                    $ready = $null
                    $said = @()
                    foreach ($frame in $frames) {
                        if (-not $frame.New -and $frame -ne $frames[0]) { continue }
                        if (-not $own) {
                            if ([KaleoCi.Bars]::Unlike((Get-Cut $frame.Pixels $wide $its), (Get-Cut $before $wide $its)) -lt 8) { continue }
                            $own = $frame
                        }
                        $not = @($signs | Where-Object {
                                $is = [KaleoCi.Bars]::Own((Get-Cut $frame.Pixels $wide $_.Box), (Get-Cut $before $wide $_.Box), $_.Box.Right - $_.Box.Left, $_.Box.Bottom - $_.Box.Top, $plan.Name -eq 'dark')
                                $is[0] -lt 1 -or $is[0] -gt $InkMost -or $is[1] -lt $_.Limit
                            } | ForEach-Object Name)
                        if (-not $not.Count) { $ready = $frame; break }
                        $said += "$($frame.Ms): not $($not -join ', ')"
                    }
                    Write-Arrival $name $shots $first $before $last $wide $deep $glass $top $its $(if ($own) { $own.Ms } else { 9999 })
                    if (-not $own -or -not $ready) { Write-NotJudged "OWN TONE ${name}: $(if ($own) { "its texts never read in this film ($($said -join '; '))" } else { 'no pixel of its own was found' }) (KD-525)" }
                    else {
                        $line = "OWN TONE ${name}: first pixel of its own at $($own.Ms) ms, its texts read from $($ready.Ms) ms, $($ready.Ms - $own.Ms) ms later (at most 150, KD-525)$(if ($said.Count) { "; $($said -join '; ')" })"
                        $waits += "$($plan.Name) $start $($ready.Ms - $own.Ms) ms"
                        if ($ready.Ms - $own.Ms -gt 150) { $slow++; Write-Wrong $line } else { Write-Host "  $line" }
                    }
                    $empty += [pscustomobject]@{ Name = "$($plan.Name) $start"; Ms = $(if (-not $all) { -1 } elseif ($came) { [Math]::Max(0, $all.Ms - $came.Ms) } else { $all.Ms }) }
                    (Read-LogSince $script:startedAt) -split "`r?`n" | Where-Object { $_ -match 'apps: icons read|drawn_on_screen' } | ForEach-Object { Write-Host "    $("$_".Trim())" }
                    Write-DockLines $script:startedAt
                    # KD-525: a wrong first frame that turns later can be a
                    # wallpaper not read yet as the dock was drawn.
                    $log = Read-LogSince $script:startedAt
                    $drawn = $log.IndexOf('step="drawn_on_screen"')
                    $mark = [regex]::Match($log, 'step="drawn_on_screen" at_ms=(\d+)')
                    if ($mark.Success) { $drawnAt[$plan.Name] += [int]$mark.Groups[1].Value }
                    $picked = [regex]::Match($log, 'tone: picked')
                    Write-Host "    the wallpaper's tone was picked $(if (-not $picked.Success) { 'without a line in the log' } elseif ($drawn -lt 0) { 'and no mark says when the dock was drawn' } elseif ($picked.Index -gt $drawn) { 'only AFTER the dock was drawn (KD-525)' } else { 'before the dock was drawn' })"
                    if ($read -lt 0) { throw "the clock's letters do not stand out in the last frame" }
                    $judged++
                    $off = @($frames | Where-Object { [Math]::Abs($_.Bar - $plan.Has) -gt $ToneOff })
                    if ($off.Count) { $turns += "$($plan.Name) $start from $($off[0].Ms) to $($off[$off.Count - 1].Ms) ms" }
                    $faults = @()
                    if ($off.Count) { $faults += "the bar is $($off[0].Bar) at $($off[0].Ms) ms on a window of $($plan.Has), in $($off.Count) frames until $($off[$off.Count - 1].Ms) ms" }
                    # KD Tester, 2026-12-27: over 150 ms is red, the time or
                    # any other sign, by the film's own clock.
                    $since = -1
                    $long = 0
                    $which = @{}
                    foreach ($frame in $frames) {
                        if ($frame.New -or $frame -eq $frames[0]) {
                            $gone = @($signs | Where-Object {
                                    $is = [KaleoCi.Bars]::Own((Get-Cut $frame.Pixels $wide $_.Box), (Get-Cut $before $wide $_.Box), $_.Box.Right - $_.Box.Left, $_.Box.Bottom - $_.Box.Top, $plan.Name -eq 'dark')
                                    $is[0] -lt 1
                                } | ForEach-Object Name)
                            if ($frame.Letters -lt 0.5 -and 'time' -notin $gone) { $gone += 'time' }
                        }
                        if ($frame.Icons -ge 0.7 -and $gone.Count) {
                            if ($since -lt 0) { $since = $frame.Ms }
                            foreach ($name_ in $gone) { $which[$name_] = $true }
                        } elseif ($since -ge 0) { $long = [Math]::Max($long, $frame.Ms - $since); $since = -1 }
                    }
                    if ($since -ge 0) { $long = [Math]::Max($long, $frames[$frames.Count - 1].Ms - $since) }
                    Write-Host "    the icons stand and a sign is missing for at most $long ms$(if ($which.Count) { " ($($which.Keys -join ', '))" })"
                    if ($long -gt 150) { $faults += "the icons are there and $($which.Keys -join ', ') missing for $long ms (at most 150)" }
                    if ($faults.Count) { Write-Wrong "${name}: $($faults -join '; ') (KD-478)" }
                    # The film holds each frame against the last: that one has to be right.
                    $stays = Test-DockInk $name $plan.Name
                    Write-StartIsland $name @("$name-after", "$name-ink")
                    if (-not $faults.Count -and $stays) { Write-Host "  FIRST INK ${name}: from the time's first letters on the dock keeps its tone"; $right++ }
                } catch { Write-NotJudged "${name}: $_" }
                finally {
                    if ($film) { $film.Dispose() }
                    Send-PointerAside
                    Reset-Dock
                }
            }
        } catch { Write-NotJudged "${script:state}: $_" }
        finally {
            Close-Words
            Write-Host '::endgroup::'
        }
    }
    Write-Host "FIRST INK: $right of $($plans.Count * $Starts) starts come in the dock's own tone, $judged were judged."
    Write-Host "  THE OTHER TONE for a while (KD-549): $($turns.Count) of $judged starts$(if ($turns.Count) { ": $($turns -join ', ')" })"
    Write-Host "  OWN TONE (KD-525): later than 150 ms in $slow of $($waits.Count) starts: $($waits -join ', ')"
    $late = @($empty | Where-Object { $_.Ms -lt 0 -or $_.Ms -gt 300 })
    $line = "EMPTY PLACES (KD-550): the apps' icons came later than 300 ms after the dock's own time in $($late.Count) of $($empty.Count) starts; by start: $(($empty | ForEach-Object { "$($_.Name) $(if ($_.Ms -lt 0) { 'not in the film' } else { "$($_.Ms) ms" })" }) -join ', ')"
    if ($late.Count) { Write-Wrong $line } elseif ($empty.Count) { Write-Host "  $line" }
    if ($DockOnly) {
        # Held against the older build start by start from the fastest on, for
        # a machine has slow moments of its own.
        foreach ($plan in $plans) {
            $now = @($drawnAt[$plan.Name] | Sort-Object)
            $then = @($DrawnBefore[$plan.Name] | Sort-Object)
            if ($now.Count -lt 3) { Write-NotJudged "ON SCREEN over a $($plan.Name) window: only $($now.Count) starts have the time in the log (KD-525)"; continue }
            $line = "ON SCREEN over a $($plan.Name) window: the dock came $($now -join ', ') ms after its start; 8f734e87 $($then -join ', ') ms"
            if ($now[0] - $then[0] -gt 200) { Write-Wrong "$line (its fastest at most 200 ms later, KD-525)" } else { Write-Host "  $line" }
        }
        return
    }
    foreach ($plan in $plans) { Test-FirstWidgets $plan }
}
# The same second of the four widgets, with the window from right below them
# down, so that it lies behind the dock alone. Their letters are looked for
# where the last frame has them and the wallpaper had none. Red: a widget
# that is there for more than 300 ms before its letters are as they stay (in
# build 4e59f52e they came in the other tone's ink and stood so for 0.9 s),
# or whose letters go again.
function Test-FirstWidgets($Plan) {
    $name = "first-ink-of-the-widgets-$($Plan.Name)-window-below"
    $script:state = $name
    $film = $null
    Write-Host "::group::$name"
    try {
        if ($script:hangs) { throw 'a start hung, so no first second was looked at' }
        Set-StartSettings 'auto'
        [KaleoCi.Walls]::Set($script:own[$Plan.Paper], 4)
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Open-Below $Plan ([int](400 * $script:scale))
        Start-Sleep -Seconds 1
        Send-PointerBelowTray
        Reset-Looks
        $script:startedAt = Get-LogLength
        $left = [int]($script:near * $script:scale)
        $side = [int](164 * $script:scale)
        $film = [KaleoCi.Film+Camera]::new($left, 0, 2 * [int]((($script:far - $script:near) * $script:scale + $side) / 2), 2 * [int](190 * $script:scale), 'no panel here', 'Kaleo Dock')
        $script:run = Start-Dock $script:Dock
        Start-Sleep -Milliseconds 3000
        $shots = @($film.Cut())
        $new = @($shots | Where-Object { $_.Pixels })
        $bare = $new[0].Pixels
        $last = $new[$new.Count - 1].Pixels
        $first = @($shots | Where-Object { $_.Dock.Seen })[0].At
        $cards = [ordered]@{ 'Now playing' = @($script:near, 24); Focus = @($script:far, 24); Clock = @($script:near, 204); Memory = @($script:far, 204) }
        $were = @{}
        $came = @{}
        $right = @{}
        $faults = @()
        foreach ($shot in $new) {
            $shares = foreach ($card in $cards.Keys) {
                $x = [int](($cards[$card][0] - $script:near) * $script:scale / 2)
                $y = [int]($cards[$card][1] * $script:scale / 2)
                $half = [int]($side / 2)
                $box = @{ Left = $x + 6; Right = [Math]::Min($x + $half - 6, $film.Width); Top = $y + 6; Bottom = [Math]::Min($y + $half - 6, $film.Height) }
                $share = Get-Part $shot.Pixels $film.Width $last $bare $box
                if (-not $came.ContainsKey($card)) {
                    $other = 0
                    $all = 0
                    for ($py = $box.Top; $py -lt $box.Bottom; $py += 3) {
                        for ($px = $box.Left; $px -lt $box.Right; $px += 3) {
                            $all++
                            $i = 4 * ($py * $film.Width + $px) + 1
                            if ([Math]::Abs([int]$shot.Pixels[$i] - [int]$bare[$i]) -ge 6) { $other++ }
                        }
                    }
                    if ($other -ge 0.05 * $all) { $came[$card] = $shot.At }
                }
                # Eight in ten: the song's cover and a new minute aside.
                if ($share -ge 0.8) { if (-not $right.ContainsKey($card)) { $right[$card] = $shot.At } }
                elseif ($share -ge 0 -and $right.ContainsKey($card)) {
                    $faults += "$card's letters go again at $([int]($shot.At - $first)) ms"
                    $right.Remove($card)
                }
                if ($share -ge 0.7) { $were[$card] = $true }
                "$([int](100 * $share))%"
            }
            Write-Host "    $([int]($shot.At - $first)) ms from the dock's first frame: $(@($cards.Keys) -join ', ') $($shares -join ' ')"
        }
        Save-Film @($new | Select-Object -First 8 | ForEach-Object { [pscustomobject]@{ Ms = [int]($_.At - $first); Pixels = $_.Pixels } }) $film.Width $film.Height "$name-film"
        Save-Picture "$name-after"
        Write-DockLines $script:startedAt
        # The film holds each frame against the last: that one has to read.
        $stays = Get-WidgetContrasts ($Plan.Paper -eq 'light')
        Write-Host "    as they stay, to 1: $(@($stays.Keys | ForEach-Object { "$_ $($stays[$_])" }) -join ', ') (limit 4.5)"
        foreach ($card in $stays.Keys) { if ($stays[$card] -lt 4.5) { $faults += "$card stays at $($stays[$card]) to 1" } }
        $unseen = @($cards.Keys | Where-Object { -not $were[$_] })
        if ($unseen.Count) { throw "no letters of these widgets stood out: $($unseen -join ', ')" }
        foreach ($card in $cards.Keys) {
            if (-not $right.ContainsKey($card) -or -not $came.ContainsKey($card)) { throw "$card was not seen to come" }
            $late = [int]($right[$card] - $came[$card])
            Write-Host "    ${card}: there at $([int]($came[$card] - $first)) ms, its letters as they stay $late ms later"
            if ($late -gt 300) { $faults += "$card stands $late ms before its letters are as they stay" }
        }
        if ($faults.Count) { Write-Wrong "${name}: $($faults -join '; ') (KD-478)" }
        else { Write-Host "  FIRST INK ${name}: every widget's letters come as they stay" }
    } catch { Write-NotJudged "${name}: $_" }
    finally {
        if ($film) { $film.Dispose() }
        Close-Words
        Send-PointerAside
        Reset-Dock
        Write-Host '::endgroup::'
    }
}

# KD-512: on Auto the dock stayed Light with dark ink for over 8 s after a
# Scene took the wallpaper from a light one to a dark one, once in two. So:
# the bare desktop with the dock out, and Scenes with a light and a dark
# wallpaper in turn, 32 changes, both ways as often. In every other round the
# dock has only just come out. After each at 1, 4 and 9 s: the clock's
# contrast on the screen and the ink it has there, beside the log's tone. At
# 4 and 9 s under 4.5 is WRONG, and so is another ink than the log's.
function Get-ClockOnScreen {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    foreach ($one in [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button)) {
        $r = $one.Current.BoundingRectangle
        if ($one.Current.Name -notmatch '^\d{1,2}:\d{2}\b' -or $r.Width -le 0) { continue }
        # The time alone, the left half of it: the date is smaller.
        $bitmap = Get-ScreenBitmap ([int]$r.Left) ([int]($r.Top + $r.Height / 4)) ([int]($r.Width / 2)) ([int]($r.Height / 2))
        try { $all = for ($y = 0; $y -lt $bitmap.Height; $y++) { for ($x = 0; $x -lt $bitmap.Width; $x += 2) { Get-Light $bitmap.GetPixel($x, $y) } } } finally { $bitmap.Dispose() }
        $sorted = @($all | Sort-Object)
        $few = [int]($sorted.Count / 50)
        $ground = $sorted[[int]($sorted.Count / 2)] + 0.05
        $dark = $ground / ($sorted[$few] + 0.05)
        $light = ($sorted[$sorted.Count - 1 - $few] + 0.05) / $ground
        # A dock in Light has dark ink.
        return [pscustomobject]@{ Tone = $(if ($dark -ge $light) { 'Light' } else { 'Dark' }); Contrast = [Math]::Round([Math]::Max($dark, $light), 2) }
    }
    throw 'the dock has no clock'
}
function Test-SceneTones([int]$Rounds = 4) {
    $ring = 'focus', 'night', 'chill', 'code', 'create', 'game', 'desktop', 'stream'
    $right = 0
    $judged = 0
    Set-StartSettings 'auto'
    $script:paper = 'light'
    $script:state = 'scene-tones'
    try {
        Start-State 'desktop'
        foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
        Start-Sleep -Seconds 8
        $was = 'desktop'
        foreach ($round in 1..$Rounds) {
            foreach ($scene in $ring) {
                $name = "round-$round-$was-to-$scene"
                Write-Host "::group::$name"
                $at = $null
                try {
                    if ($round % 2 -eq 0) { Hide-Dock; Start-Sleep -Milliseconds 400 }
                    Send-PointerBelowTray
                    Wait-Until -TimeoutMs 10000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
                    Start-Sleep -Milliseconds 700
                    $before = Get-ClockOnScreen
                    $at = Get-LogLength
                    $clockwork = [Diagnostics.Stopwatch]::StartNew()
                    Write-Host "  the key at $([DateTime]::UtcNow.ToString('HH:mm:ss.fff')) UTC, the clock before it: $($before.Tone), $($before.Contrast) to 1"
                    Send-SceneKey $scene
                    $looks = foreach ($second in 1, 4, 9) {
                        while ($clockwork.ElapsedMilliseconds -lt 1000 * $second) { Start-Sleep -Milliseconds 20 }
                        if (-not (Test-DockAtRest)) { throw "the dock was not at rest $second s after the key" }
                        $now = Get-ClockOnScreen
                        $said = [regex]::Matches((Read-LogSince $script:startedAt), "glass: the dock's look.*?tone: (Light|Dark)") | Select-Object -Last 1
                        $log = if ($said) { $said.Groups[1].Value } else { '-' }
                        Write-Host "    at $second s: the clock is $($now.Tone), $($now.Contrast) to 1; the log says $log"
                        [pscustomobject]@{ Second = $second; Seen = $now.Tone; Log = $log; Contrast = $now.Contrast }
                    }
                    $on = (Read-Settings).scenes.on
                    if ($on -ne $(if ($scene -eq 'desktop') { $null } else { $scene })) { throw "the Scene is '$on'" }
                    $judged++
                    $bad = @($looks | Where-Object { $_.Second -gt 1 -and ($_.Contrast -lt 4.5 -or $_.Seen -ne $_.Log) })
                    if ($bad.Count) {
                        Write-Wrong "${name}: $(($bad | ForEach-Object { "at $($_.Second) s the clock is $($_.Seen) with $($_.Contrast) to 1, the log says $($_.Log)" }) -join '; ') (KD-512)"
                        Save-Picture "$name-9-s"
                    } else { $right++ }
                } catch { Write-NotJudged "${name}: $_" }
                finally {
                    if ($null -ne $at) { (Read-LogSince $at) -split "`r?`n" | Where-Object { $_ -match "tone: |wallpaper|glass: the dock's look|dock: read |scenes: switched" } | Select-Object -First 40 | ForEach-Object { Write-Host "    $("$_".Trim())" } }
                    $was = $scene
                    Write-Host '::endgroup::'
                }
            }
        }
    } finally {
        Send-PointerAside
        Reset-Dock
    }
    Write-Host "SCENE TONES: after $right of $($ring.Count * $Rounds) Scene changes the clock reads in the dock's own tone at 4 and 9 s, $judged were judged."
}

# Edit dock from the dock's menu, three times after each of six fresh
# starts, closed with Done in between: is it opened every time its row is
# pressed? The first of a start takes longer (KD-487), so the times are
# printed and not judged. Red: the press was heard as "Edit dock" (choice
# 20, src-tauri/src/menu.rs) and no panel came, or the menu closed without a
# choice although its page had that row under the pointer. Its picture is
# taken when it is there and once more when it has faded in, over windows
# full of words too: KD Tester judges whether it reads.
function Test-EditDock {
    $title = 'Kaleo Dock Edit dock'
    $came = 0
    $asked = 0
    $starts = @(
        @{ Name = '1-dock-always-there'; Hide = 'never' }
        @{ Name = '2-dock-always-there'; Hide = 'never' }
        @{ Name = '3-over-an-app-window'; Hide = 'never'; Window = $true }
        @{ Name = '4-dock-hides-always'; Hide = 'always' }
        @{ Name = '5-over-a-dark-window'; Hide = 'never'; Dark = $true }
        @{ Name = '6-dark-over-a-light-window'; Hide = 'never'; Window = $true; Tone = 'dark' }
    )
    foreach ($start in $starts) {
        $script:state = "edit-$($start.Name)"
        $script:step = 0
        Write-Host "::group::$script:state"
        try {
            $itsTone = if ($start.Tone) { $start.Tone } else { 'light' }
            Set-StartSettings $itsTone
            Edit-Settings { param($settings) $settings.dock.hide = $start.Hide }
            [KaleoCi.Walls]::Set($script:own[$itsTone], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            if ($start.Window) { Open-Words '#FAFAF8' '#1C1C20' 'Fieldnote in light' }
            if ($start.Dark) { Open-Words '#18181C' '#ECECF0' 'Fieldnote in dark' }
            Start-LookDock
            Start-Sleep -Seconds 8
            foreach ($n in 1..3) {
                $name = "$script:state, opening $n"
                $asked++
                $at = Get-LogLength
                $row = $null
                try {
                    Show-Dock
                    $point = Get-DockEmptyPoint
                    [void](Open-ContextMenu $point.X $point.Y)
                    $row = Set-PointerOnMenuItem 'Edit dock'
                } catch { Write-NotJudged "${name}: its row could not be pressed: $_"; Send-Escape; continue }
                $at = Get-LogLength
                Send-Click $row.X $row.Y
                $seen = try { Wait-Until -TimeoutMs 5000 -What 'the panel' -Condition { (Read-LogSince $at) -match 'panels: shown.* kind=Edit\b' } | Out-Null; $true } catch { $false }
                $lines = @((Read-LogSince $at) -split "`r?`n" | Where-Object { $_ -match 'menus: (closed|chosen)|panels: (opened|shown|closed|keyboard)|the UI did not draw' })
                $lines | ForEach-Object { Write-Host "    $("$_".Trim())" }
                $said = $lines -join "`n"
                $choice = [regex]::Match($said, 'menus: closed.*?\bchoice=(\d+)')
                $had = if ($row.On) { "the page had '$($row.On)' under the pointer" } else { 'the page did not say what was under the pointer' }
                if ($seen) {
                    $ms = [regex]::Match($said, 'panels: shown.* kind=Edit\b.* ms=(\d+)').Groups[1].Value
                    Write-Host "  EDIT DOCK ${name}: on screen $ms ms after the choice; $had"
                    $came++
                    if ($asked -eq 1) {
                        # Kaleo has never run here before: when are all of the
                        # apps' icons there (KD-515)?
                        $open = [Diagnostics.Stopwatch]::StartNew()
                        foreach ($when in 300, 1000, 2000, 4000, 8000) {
                            while ($open.ElapsedMilliseconds -lt $when) { Start-Sleep -Milliseconds 20 }
                            $began = $open.ElapsedMilliseconds
                            Save-Picture "$script:state-$n-after-$when-ms"
                            Write-Host "  taken $began ms after the panel was there"
                        }
                    }
                    Save-Picture "$script:state-$n"
                    Start-Sleep -Milliseconds 1200
                    Save-Picture "$script:state-$n-open"
                } elseif ($choice.Success -and [int]$choice.Groups[1].Value -eq 20) { Write-Wrong "${name}: 'Edit dock' was chosen and no panel came within 5 s" }
                elseif ($choice.Success) { Write-NotJudged "${name}: the press chose row $($choice.Groups[1].Value); $had" }
                elseif ($said -match 'menus: closed' -and $row.On) { Write-Wrong "${name}: the menu closed without a choice, and $had" }
                elseif ($said -match 'menus: closed') { Write-NotJudged "${name}: the menu closed without a choice; $had" }
                else { Write-Wrong "${name}: the menu neither closed nor chose after the press; $had" }
                if (-not $seen) { Save-Picture "$script:state-$n-not-there"; Send-Escape; continue }
                try {
                    $done = [Windows.Automation.AndCondition]::new(
                        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button),
                        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, 'Done'))
                    Start-Sleep -Milliseconds 800
                    $button = [Windows.Automation.AutomationElement]::FromHandle([KaleoCi.Native]::FindWindowW([NullString]::Value, $title)).FindFirst([Windows.Automation.TreeScope]::Descendants, $done)
                    if (-not $button) { throw 'the panel has no Done' }
                    $r = $button.Current.BoundingRectangle
                    $shut = Get-LogLength
                    Send-Click ([int]($r.Left + $r.Width / 2)) ([int]($r.Top + $r.Height / 2))
                    Wait-Until -TimeoutMs 5000 -What 'the panel to close' -Condition { (Read-LogSince $shut) -match 'panels: closed' } | Out-Null
                    Start-Sleep -Seconds 1
                } catch { Write-NotJudged "${name}: Done did not close it: $_"; Send-Escape }
            }
        } catch { Write-NotJudged "${script:state}: $_" }
        finally {
            Reset-Dock
            Close-Words
            Write-Host '::endgroup::'
        }
    }
    Write-Host "EDIT DOCK: $came of $($starts.Count * 3) presses brought the panel, $asked were made."
}
# KD-563: a window that reaches 40 px under the dock's right end, and the
# patches of Start and search, at its other end, where none lies.
function Test-LowWindow {
    foreach ($plan in @{ Page = $Pages[1]; Paper = 'light' }, @{ Page = $Pages[0]; Paper = 'dark' }) {
        $script:state = "low-window-$($plan.Page.Name)"
        $script:step = 0
        Write-Host "::group::$script:state"
        try {
            if ($script:hangs) { throw 'a start hung' }
            Set-StartSettings 'auto'
            Edit-Settings { param($settings) $settings.dock.hide = 'never' }
            [KaleoCi.Walls]::Set($script:own[$plan.Paper], 4)
            foreach ($hwnd in $script:windows) { [void][KaleoCi.Native]::ShowWindow($hwnd, 6) }
            Start-LookDock
            Send-PointerAside
            Wait-Until -TimeoutMs 20000 -What 'the dock at rest' -Condition { (Test-DockAtRest) -and (Get-DockGlassRect) } | Out-Null
            Start-Sleep -Seconds 4
            $glass = Get-DockGlassRect
            $half = [int](($glass.Left + $glass.Right) / 2)
            $high = [int](400 * $script:scale)
            Open-Words $plan.Page.Colour $plan.Page.Ink "Fieldnote low, $($plan.Page.Name)" @('-Box', "$half,$high,$([KaleoCi.Native]::GetSystemMetrics(0) - $half),$($glass.Top + 40 - $high)")
            [void][KaleoCi.Native]::ShowWindow([KaleoCi.Native]::FindWindowW([NullString]::Value, "Fieldnote low, $($plan.Page.Name)"), 5)
            Start-Sleep -Seconds 5
            Save-Picture "$script:state-after-5-s"
            Write-Smudges "$script:state-after-5-s" (Get-PatchPlaces) "$script:state-after-5-s"
            Write-LonePatches $script:state @([pscustomobject]@{ Left = $half; Right = [KaleoCi.Native]::GetSystemMetrics(0) })
        } catch { Write-NotJudged "PATCH ${script:state}: $_ (KD-563)" }
        finally {
            Close-Words
            Reset-Dock
            Write-Host '::endgroup::'
        }
    }
}
function Test-Starts {
    $script:hangs = 0
    $script:sound = 0
    $plans = @(
        @{ Name = '1-island-from-the-first-second'; Tone = 'light'; To = 'focus' }
        @{ Name = '2-music-after-five-seconds'; Tone = 'light'; To = 'chill'; LateMusic = $true }
        @{ Name = '3-a-window-in-full-size'; Tone = 'light'; To = 'code'; Full = $true }
        @{ Name = '4-bare-desktop-dark'; Tone = 'dark'; To = 'night'; Bare = $true; Stay = $true }
        @{ Name = '5-starts-in-the-scene-it-quit-in'; Tone = ''; To = 'desktop' }
    )
    foreach ($plan in $plans) {
        if ($plan.Tone) {
            Set-StartSettings $plan.Tone
            [KaleoCi.Walls]::Set($script:own[$plan.Tone], 4)
        }
        Test-Start $plan
    }
    Write-Host "START CHECK: $script:sound of $($plans.Count) starts are sound, $script:hangs hang, ended or did not quit."
    Test-Panels
    Test-LowWindow
    # The pictures run behind it only on a build that stays up and opens its
    # panels in time. A panel that nobody could judge is red, but holds
    # nothing up.
    if (-not $script:hangs -and -not $script:late -and $env:GITHUB_OUTPUT) { Add-Content $env:GITHUB_OUTPUT 'answers=yes' }
    # The wrong tone is red too, and holds no picture up: they show it.
    Test-Tones
    # KD-608: a build whose page stood still once words were typed over an icon
    # was sound in everything above. No build goes on without this.
    Test-PageFields 'window-dark', 'small-dark'
}
# Kaleo's settings for one tone and one glass: always hiding, and music and
# the Focus timer in the dock, as on the owner's PC.
function Set-StartSettings([string]$Tone, [string]$Style = 'clear') {
    $script:style = $Style
    $script:picked = $Tone
    $wide = [int]([KaleoCi.Native]::GetSystemMetrics(0) / $script:scale)
    $script:far = $wide - 24 - 164
    $script:near = $script:far - 180
    Edit-Settings {
        param($settings)
        $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'always' -Force
        $settings | Add-Member -NotePropertyName glass -NotePropertyValue ([pscustomobject]@{ style = $Style; tone = $Tone }) -Force
        $widgets = [pscustomobject]@{
            items = @(
                [pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'S'; x = $script:near; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'focus'; size = 'S'; x = $script:far; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'clock'; size = 'S'; x = $script:near; y = 204 }
                [pscustomobject]@{ id = 4; kind = 'memory'; size = 'S'; x = $script:far; y = 204 }
            )
            dock = @(1, 2)
        }
        $settings | Add-Member -NotePropertyName widgets -NotePropertyValue $widgets -Force
        # The toast that comes once per PC with the first Scene by its key.
        $settings.scenes | Add-Member -NotePropertyName keyHint -NotePropertyValue $true -Force
    }
    $script:start = Get-Content $SettingsFile -Raw
    $settings = Read-Settings
    Write-Host "Kaleo's settings: glass $($settings.glass | ConvertTo-Json -Compress), hide $($settings.dock.hide), dock size $($settings.dock.size), edge $($settings.dock.edge)"
    # On Auto, Windows is in its own first mode, light.
    Set-Mode $(if ($Tone -eq 'dark') { 'dark' } else { 'light' })
}

$script:run = $null
$script:player = $null
$script:words = @()
$clock = [Diagnostics.Stopwatch]::StartNew()
try {
    Set-Desk
    $null = Install-Dock $Installer
    $script:Dock = Find-InstalledDock
    Invoke-WarmUpIfSkipped $script:Dock | Out-Null
    $env:KALEO_LOG = 'debug'
    # No graphics card here, so a dock left to itself is solid (KD-071).
    # This is its glass without Windows' blur.
    $env:KALEO_BLUR = 'off'
    Set-AnimationEffects $true
    # Before anything else of Kaleo has run here.
    if ($FirstStart -or $BarChange) { Test-FirstStart }
    $first = Start-Dock $script:Dock
    Wait-Until -What 'settings.json' -Condition { $null -ne (Read-Settings) } | Out-Null
    Stop-Dock $script:Dock $first.Process
    $script:own = @{ light = Copy-Wallpaper 'desktop' 'own-light'; dark = Copy-Wallpaper 'night' 'own-dark' }
    # 105 leave the right third to the widgets, 150 fill it. The desk holds
    # 160 with the programs' own icons: what is over lies in a heap.
    New-DeskFiles $(if ($OverIcons -or $WidgetIcons) { 150 } else { 105 })
    Open-Windows
    try { Start-Music } catch { Write-NotSeen "music playing: $_" }
    if (-not ($SceneTones -or $EditDock)) { Set-SecondKeyboard }
    Write-Host "The desk stands after $([int]$clock.Elapsed.TotalSeconds) s"
    if ($FirstStart) {
        Write-Host 'The first starts were judged before the desk stood.'
        Test-SlowPicture
    } elseif ($LateIcons) {
        Test-LateIcons
    } elseif ($NameGrid) {
        Test-NameGrid
    } elseif ($NameDock) {
        Test-NameGrid -UnderDock
    } elseif ($NameRoom) {
        # The scale was set while Explorer ran. A PC that starts at 125 % has an
        # Explorer that began with it.
        Write-NameRoom
        Test-WidgetIcons 'dark' 'M' 'names-as-set'
        Restart-Explorer
        Write-NameRoom
        Test-WidgetIcons 'dark' 'M' 'names-explorer-anew'
    } elseif ($GreyWords) {
        Test-GreyWords
    } elseif ($OwnWords) {
        Test-WallWords
    } elseif ($EdgeWords) {
        Test-EdgeWords
    } elseif ($FrostWords) {
        Test-FrostWords
    } elseif ($WordPlaces) {
        Test-WordPlaces
        Test-WordsFourTimes
    } elseif ($WidgetCases) {
        Test-WidgetCases
    } elseif ($TypedWords) {
        Test-WidgetCases -WordsOnly
    } elseif ($DarkSmall) {
        Test-DarkSmall
    } elseif ($PageDraws) {
        Test-PageDraws
        Test-PageFields
    } elseif ($WidgetCpu) {
        Test-WidgetCpu
    } elseif ($BarChange) {
        Test-NeverStarts
        Test-StartLabel
        Test-PickedStarts
    } elseif ($MovingHand) {
        Test-MovingHand
    } elseif ($SceneWalls) {
        Test-SceneWalls
    } elseif ($PanelTexts) {
        Test-PanelTexts
    } elseif ($Glass -eq 'tips') {
        Test-LowTips
    } elseif ($Glass -eq 'mild') {
        foreach ($style in 'frost', 'clear', 'prism') {
            Test-PanelTexts 'light,dark' $style -Mild
            Test-RestTexts 'light,dark' $style -Mild
        }
    } elseif ($Glass) {
        $tones = if ($Glass -eq 'solid') { 'light,dark' } else { 'light,dark,auto' }
        Test-PanelTexts $tones $Glass
        Test-RestTexts $tones $Glass
        foreach ($one in 'light', 'dark') {
            Set-StartSettings $one $Glass
            $script:paper = $one
            Test-Sides $one $Glass
        }
        # Never read by itself before (KD Tester, 2026-12-28).
        if ($Glass -eq 'prism') { Test-PanelTexts 'light,dark,auto' 'clear' 'dock-menu' }
    } elseif ($SideTexts) {
        foreach ($one in 'light', 'dark') {
            Set-StartSettings $one
            $script:paper = $one
            Test-Sides $one
        }
        Set-StartSettings 'auto'
        $script:paper = 'light'
        Test-Sides 'auto'
        Test-Edges
    } elseif ($AutoClear) {
        Test-AutoClear
        Test-RunningRing
    } elseif ($SetupTexts) {
        Test-GlassOverWindows 'frost' 'light'
        Test-SetupTexts
    } elseif ($MixedWindow) {
        Test-MixedWindow
    } elseif ($BellPresses) {
        Test-BellPresses
    } elseif ($Mended) {
        Test-Mended
    } elseif ($LateIsland) {
        Test-LateIsland
    } elseif ($WidgetBeside) {
        Test-WidgetNames
        Test-WidgetBeside
    } elseif ($WidgetIcons) {
        Test-WidgetIcons
        Test-TempPlaces
    } elseif ($IslandShape) {
        Test-IslandShape
    } elseif ($LoneDialog) {
        Test-LoneDialog
    } elseif ($NameCloses) {
        Test-NameCloses
    } elseif ($PanelTimes) {
        # Each time on a dock that has just started, as in the start check.
        foreach ($n in 1..4) { Test-Panels }
    } elseif ($TenStarts) {
        Test-FirstInk 5 -DockOnly
    } elseif ($StartLabel) {
        Test-StartLabel
        Write-ShellPopups
    } elseif ($SceneBlue) {
        Test-SceneBlue
    } elseif ($RestTexts) {
        Test-RestTexts
        Test-GlassOverWindows
        Test-SetupTexts
    } elseif ($MoreTexts) {
        Test-MoreTexts
    } elseif ($WidgetSizes) {
        Test-WidgetSizes
        Test-WidgetFilms
    } elseif ($StaysMinimised) {
        Test-StaysMinimised
    } elseif ($NeverHides) {
        Test-NeverHides
        Test-NeverHides 'always'
        Test-NeverStarts
        Test-NeverSettings
    } elseif ($PatchColours) {
        Test-PatchColours
    } elseif ($NameJumps) {
        Test-NameJumps
    } elseif ($OneState) {
        Set-StartSettings 'dark'
        $script:paper = 'dark'
        Test-State 'chill' 'chill-dark'
    } elseif ($PatchStarts) {
        Test-PatchStarts
    } elseif ($SceneTones) {
        Test-SceneTones
    } elseif ($EditDock) {
        Test-EditDock
    } elseif ($Starts) {
        Test-Starts
    } elseif ($Beside) {
        foreach ($one in 'light', 'dark') { Set-StartSettings $one; Test-Beside $one }
        Set-StartSettings 'light'
        Test-Ways
    } elseif ($OverIcons) {
        foreach ($one in 'light', 'dark') {
            Set-StartSettings $one
            $script:paper = $one
            foreach ($scene in ($Scenes -split ',' | ForEach-Object { $_.Trim() })) { Test-OverIcons $scene $one }
            Test-Sides $one
        }
        Set-StartSettings 'auto'
        $script:paper = 'light'
        Test-Edges
        Write-NotSeen 'the battery sign: this machine has no battery'
    } else {
        Set-StartSettings $Tone
        foreach ($scene in ($Scenes -split ',' | ForEach-Object { $_.Trim() })) {
            if (-not $Numbers.Contains($scene)) { Write-NotTaken $scene 'no such Scene'; continue }
            Test-State $scene "$scene-$Tone" -Short:($Tone -eq 'auto')
            Write-Host "  $scene done after $([int]$clock.Elapsed.TotalSeconds) s in all"
        }
        if ($Tone -eq 'auto') {
            foreach ($one in 'light', 'dark') {
                foreach ($style in 'clear', 'prism', 'frost', 'solid') {
                    Set-StartSettings $one $style
                    $script:paper = $one
                    Test-State 'desktop' "glass-$one-$style" -Glass
                }
            }
            Test-SceneTones 1
            Set-StartSettings 'dark'
            $script:paper = 'dark'
            $script:state = 'icons-set-under-the-dock-create-dark'
            $script:step = 0
            try {
                Start-State 'create'
                Step 'start' { Show-Dock; Set-Icons }
                Write-NotJudged "${script:state}: the names under a dock that is out while its icons move: KD-509, after launch"
            } catch { Write-NotTaken $script:state "$_" }
            Reset-Dock
        }
    }
} catch {
    Write-NotTaken 'the round itself' "$_"
} finally {
    Remove-Item Env:\KALEO_LOG, Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    if ($script:player -and -not $script:player.HasExited) { $script:player.Kill() }
}

# What no picture from here shows, whatever it looks like.
Write-NotSeen "the glass as a graphics card draws it: this machine has none, and the blur is off on purpose. In Clear a real card shows no blur behind the dock and widgets either (KD-462)"
Write-NotSeen "a real screen's colours, HDR, a second screen, and anything that moves: these are still pictures"
Write-NotSeen "the user's own apps (Spotify, Discord, Chrome with pages) and their icons in the tray"
Write-NotSeen "the pointer: Windows leaves it out of a picture of the screen"
Write-Host ''
Write-Host "NOT SEEN here, $($unseen.Count):"
$unseen | ForEach-Object { Write-Host "  $_" }
Add-Content -Path $sheet -Value (@('', 'NOT SEEN here:') + @($unseen | ForEach-Object { "  $_" })) -Encoding utf8NoBOM
Write-Host "$(if ($script:panelsCame) { "PANELS in ms, at most ${PanelMs}: $($script:panelsCame -join ', '). " })$($script:taken) pictures taken in $([int]$clock.Elapsed.TotalSeconds) s, none judged here: KD Tester judges them. NOT TAKEN: $($missing.Count)$(if ($missing.Count) { " ($($missing -join '; '))" }). WRONG: $($wrong.Count)$(if ($wrong.Count) { " ($($wrong -join '; '))" }). NOT JUDGED: $($unjudged.Count)$(if ($unjudged.Count) { " ($($unjudged -join '; '))" })"
if ($missing.Count -or $wrong.Count -or $unjudged.Count) { exit 1 }
