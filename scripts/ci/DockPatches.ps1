# KD-479 and KD-499: what lies right behind the dock's texts. Loaded by
# dock-over-windows.ps1, whose helpers it uses. Clear glass, Hide on Always,
# on a flat and on a busy wallpaper, light and dark:
#
# - a desktop icon's name under the clock: the clock alone has a patch, and
#   the Now playing tile looks as it did (every tile was filled before);
# - one under the search button: that one alone (nothing helped it before);
# - one between the search button and Now playing, under the apps: none;
# - the clock on an icon's picture, a text file's pale page: 60 percent of a
#   patch on the dark dock, where it would be too faint, and none on the
#   light one, where it reads as it is;
# - a window over the left half of the dock, with a name under the clock:
#   the texts over the window have one and the clock on its name, and none of
#   those that have only the wallpaper behind them (KD-563). The window closes,
#   with the dock at rest: at once the clock alone;
# - a window whose page turns from light to dark at a key (dark to light on
#   the dark wallpaper): the patches take the bar's new colour, filmed;
# - a wallpaper light on one side of the clock's middle and dark on the
#   other, with a name under it: it reads on both halves;
# - the wallpaper changes while the dock shows over a name, set by another
#   program and by a Scene of Kaleo's: the patch has the new bar's colour;
# - the icon is moved away and back, renamed and deleted: the patch goes
#   with the name and none stays behind; and dragged there with the mouse
#   while the dock stays;
# - a name under the clock on a dock of size S and L;
# - Light picked by hand on the dark wallpaper and Dark on the light one,
#   with a name under the clock (KD-484): search, the arrow for hidden icons,
#   the input language and the clock read, on tiles as the widgets have, all
#   of one strength and no stronger than it takes. On a wallpaper that is dark
#   under search and light under the clock, Dark leaves search without one.
#
# Measured in the screenshot, not in what Kaleo says: the text has 4.5:1 (the
# search sign 3:1) against the lightest and the darkest there is around it,
# and nothing in the rows above and below its letters stands out by more than
# 1.3:1.
#
# The icon is a file of the check's own whose name takes two lines: the first
# runs through the clock's letters, the second right under them. Windows moved
# it once ("Align icons to grid", run 52049632810: 24 px to the side and 22
# up, and no case had a name behind the letters), so its place is asked for
# again after it is set, and the name is looked for on the screen before the
# dock comes. Where it isn't there, or not strong (3:1), the check has nothing
# to judge and says so.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
[StructLayout(LayoutKind.Sequential)] public struct Spot { public int X, Y; }
// The desktop's own view, as a program is meant to ask it: the places of its
// icons and the two ticks "Auto arrange icons" and "Align icons to grid". A
// message to the list alone left the grid on. The methods before the ones
// used only hold their places.
[ComImport, Guid("85cb6900-4d95-11cf-960c-0080c7f4ee85"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellWindows {
    void D1(); void D2(); void D3(); void D4();
    void Count(); void Item(); void NewEnum(); void Register(); void RegisterPending(); void Revoke(); void OnNavigate(); void OnActivated();
    [return: MarshalAs(UnmanagedType.IUnknown)] object FindWindowSW([In] ref object place, [In] ref object root, int kind, out int hwnd, int options);
}
[ComImport, Guid("6d5140c1-7436-11ce-8034-00aa006009fa"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IServices {
    [return: MarshalAs(UnmanagedType.IUnknown)] object QueryService([In] ref Guid service, [In] ref Guid kind);
}
[ComImport, Guid("000214e2-0000-0000-c000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellBrowser {
    void GetWindow(); void ContextSensitiveHelp(); void InsertMenusSB(); void SetMenuSB(); void RemoveMenusSB(); void SetStatusTextSB();
    void EnableModelessSB(); void TranslateAcceleratorSB(); void BrowseObject(); void GetViewStateStream(); void GetControlWindow(); void SendControlMsg();
    [return: MarshalAs(UnmanagedType.IUnknown)] object QueryActiveShellView();
}
[ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellItem {
    void BindToHandler(); void GetParent();
    [return: MarshalAs(UnmanagedType.LPWStr)] string GetDisplayName(int form);
}
[ComImport, Guid("1af3a467-214f-4298-908e-06b03e0b39f9"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IFolderView2 {
    void GetCurrentViewMode(); void SetCurrentViewMode(); void GetFolder();
    IntPtr Item(int nth);
    int ItemCount(uint which);
    void Items(); void GetSelectionMarkedItem(); void GetFocusedItem();
    Spot GetItemPosition(IntPtr item);
    void GetSpacing(); void GetDefaultSpacing(); void GetAutoArrange(); void SelectItem();
    void SelectAndPositionItems(uint count, [In, MarshalAs(UnmanagedType.LPArray)] IntPtr[] items, [In, MarshalAs(UnmanagedType.LPArray)] Spot[] places, uint flags);
    void SetGroupBy(); void GetGroupBy(); void SetViewProperty(); void GetViewProperty(); void SetTileViewProperties(); void SetExtendedTileViewProperties(); void SetText();
    void SetCurrentFolderFlags(uint mask, uint flags);
    uint GetCurrentFolderFlags();
    void GetSortColumnCount(); void SetSortColumns(); void GetSortColumns();
    [return: MarshalAs(UnmanagedType.IUnknown)] object GetItem(int nth, [In] ref Guid kind);
}
public static class DesktopView {
    // On a thread of its own with an apartment of its own: the view refuses
    // one that has none (KD-471).
    static T With<T>(Func<IFolderView2, T> work) {
        T said = default(T);
        Exception failed = null;
        var thread = new System.Threading.Thread(() => {
            try {
                var windows = (IShellWindows)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("9ba05972-f6a8-11cf-a442-00a0c90a8f39")));
                object desktop = 0, nowhere = null;
                int hwnd;
                var services = (IServices)windows.FindWindowSW(ref desktop, ref nowhere, 8, out hwnd, 1);
                Guid top = new Guid("4c96be40-915c-11cf-99d3-00aa004ae837"), kind = typeof(IShellBrowser).GUID;
                said = work((IFolderView2)((IShellBrowser)services.QueryService(ref top, ref kind)).QueryActiveShellView());
            } catch (Exception wrong) { failed = wrong; }
        });
        thread.SetApartmentState(System.Threading.ApartmentState.STA);
        thread.Start();
        thread.Join();
        if (failed != null) throw new InvalidOperationException("the desktop's view: " + failed.Message, failed);
        return said;
    }
    static string Name(IFolderView2 view, int nth) {
        Guid kind = typeof(IShellItem).GUID;
        // SIGDN_PARENTRELATIVEPARSING: with its ending, also where the
        // desktop hides that.
        return ((IShellItem)view.GetItem(nth, ref kind)).GetDisplayName(unchecked((int)0x80018001));
    }
    public static int Count() { return With(view => view.ItemCount(2)); }
    // Both ticks, FWF_AUTOARRANGE and FWF_SNAPTOGRID. Gives what there was.
    public static uint Ticks(uint ticks) {
        return With(view => { uint was = view.GetCurrentFolderFlags() & 5; view.SetCurrentFolderFlags(5, ticks); return was; });
    }
    // Where the corner of its picture is now.
    public static Spot Where(string name) {
        return With(view => {
            for (int nth = 0; nth < view.ItemCount(2); nth++) {
                if (Name(view, nth) != name) continue;
                IntPtr item = view.Item(nth);
                try { return view.GetItemPosition(item); } finally { Marshal.FreeCoTaskMem(item); }
            }
            throw new InvalidOperationException("'" + name + "' is not on the desktop");
        });
    }
    // The corner of each picture, in the order of the view; `name` alone goes
    // to `own` where that is one. Gives where that one stands afterwards.
    public static Spot Place(Spot[] homes, string name, Spot own, bool placed) {
        return With(view => {
            int mine = -1;
            var items = new System.Collections.Generic.List<IntPtr>();
            try {
                var spots = new System.Collections.Generic.List<Spot>();
                for (int nth = 0; nth < view.ItemCount(2) && nth < homes.Length; nth++) {
                    items.Add(view.Item(nth));
                    bool it = placed && Name(view, nth) == name;
                    if (it) mine = nth;
                    spots.Add(it ? own : homes[nth]);
                }
                // SVSI_POSITIONITEM and nothing selected.
                view.SelectAndPositionItems((uint)items.Count, items.ToArray(), spots.ToArray(), 0x80);
                if (placed && mine < 0) throw new InvalidOperationException("'" + name + "' is not on the desktop");
                return mine < 0 ? new Spot { X = -1, Y = -1 } : view.GetItemPosition(items[mine]);
            } finally { foreach (IntPtr item in items) Marshal.FreeCoTaskMem(item); }
        });
    }
}
public static class DesktopIcons {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string kind, string title);
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool InvalidateRect(IntPtr hwnd, IntPtr rect, bool erase);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hwnd, ref Spot spot);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    static IntPtr List() {
        foreach (string kind in new[] { "Progman", "WorkerW" })
            for (IntPtr top = FindWindowExW(IntPtr.Zero, IntPtr.Zero, kind, null); top != IntPtr.Zero; top = FindWindowExW(IntPtr.Zero, top, kind, null)) {
                IntPtr view = FindWindowExW(top, IntPtr.Zero, "SHELLDLL_DefView", null);
                if (view != IntPtr.Zero) return FindWindowExW(view, IntPtr.Zero, "SysListView32", null);
            }
        return IntPtr.Zero;
    }
    // The colour of the names, 0xBBGGRR. Gives the one there was.
    public static int Ink(int colour) {
        IntPtr list = List();
        int was = (int)(long)SendMessageW(list, 0x1023, IntPtr.Zero, IntPtr.Zero);
        SendMessageW(list, 0x1024, IntPtr.Zero, new IntPtr(colour));
        InvalidateRect(list, IntPtr.Zero, true);
        return was;
    }
    // Where the list's own corner is on the screen: places are from there.
    public static Spot Corner() {
        var corner = new Spot();
        ClientToScreen(List(), ref corner);
        return corner;
    }
    public static void PressPageDown() {
        keybd_event(0x22, 0, 1, UIntPtr.Zero);
        keybd_event(0x22, 0, 3, UIntPtr.Zero);
    }
    public static void PressAlt(byte key) {
        keybd_event(0x12, 0, 0, UIntPtr.Zero);
        keybd_event(key, 0, 0, UIntPtr.Zero);
        System.Threading.Thread.Sleep(30);
        keybd_event(key, 0, 2, UIntPtr.Zero);
        keybd_event(0x12, 0, 2, UIntPtr.Zero);
    }
    static double Linear(int c) {
        double v = c / 255.0;
        return v <= 0.04045 ? v / 12.92 : Math.Pow((v + 0.055) / 1.055, 2.4);
    }
    static double[] Sorted(System.Drawing.Bitmap picture, int left, int right, int[] rows) {
        var all = new System.Collections.Generic.List<double>();
        for (int part = 0; part < rows.Length; part += 2)
            for (int y = rows[part]; y < rows[part + 1]; y++)
                for (int x = left; x < right; x++) {
                    var c = picture.GetPixel(x, y);
                    all.Add(0.2126 * Linear(c.R) + 0.7152 * Linear(c.G) + 0.0722 * Linear(c.B));
                }
        all.Sort();
        return all.ToArray();
    }
    static double Apart(double one, double other) {
        return (Math.Max(one, other) + 0.05) / (Math.Min(one, other) + 0.05);
    }
    // Of a text's box: how much what is behind stands out, in the rows of
    // `free` that have no letters; the text's contrast against the worst of
    // these; and the middle one of them, as a luminance.
    public static double[] Read(System.Drawing.Bitmap picture, int side, int[] free, bool lightInk) {
        double[] ground = Sorted(picture, side, picture.Width - side, free);
        double[] all = Sorted(picture, side, picture.Width - side, new[] { free[1], free[2] });
        int last = ground.Length - 1;
        double dark = ground[last / 100], bright = ground[last - last / 100];
        double ink = lightInk ? all[all.Length - 1 - all.Length / 200] : all[all.Length / 200];
        return new[] { Apart(dark, bright), Math.Min(Apart(ink, dark), Apart(ink, bright)), ground[last / 2] };
    }
    // How much the lightest and the darkest there is in `rows` are apart.
    public static double Stands(System.Drawing.Bitmap picture, int side, int[] rows) {
        double[] all = Sorted(picture, side, picture.Width - side, rows);
        int last = all.Length - 1;
        return Math.Round(Apart(all[last / 100], all[last - last / 100]), 2);
    }
    public static double Middle(System.Drawing.Bitmap picture) {
        double[] all = Sorted(picture, 0, picture.Width, new[] { 0, picture.Height });
        return all[all.Length / 2];
    }
    static bool[] Grown(bool[] mask, int w, int h, int by) {
        var grown = new bool[mask.Length];
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++)
                if (mask[y * w + x])
                    for (int v = Math.Max(0, y - by); v <= Math.Min(h - 1, y + by); v++)
                        for (int u = Math.Max(0, x - by); u <= Math.Min(w - 1, x + by); u++) grown[v * w + u] = true;
        return grown;
    }
    // A sign or a few letters on a flat ground: their contrast to what is
    // right beside the strokes, `from` to `to` pixels from them, in the worst
    // quarter. A shade counts as far as it is there, and so does a gap in it.
    public static double Sign(System.Drawing.Bitmap picture, bool lightInk, int from, int to) {
        int w = picture.Width, h = picture.Height;
        var all = new double[w * h];
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++) {
                var c = picture.GetPixel(x, y);
                all[y * w + x] = 0.2126 * Linear(c.R) + 0.7152 * Linear(c.G) + 0.0722 * Linear(c.B);
            }
        var sorted = (double[])all.Clone();
        Array.Sort(sorted);
        double ground = sorted[sorted.Length / 2];
        double ink = lightInk ? sorted[sorted.Length - 1 - sorted.Length / 100] : sorted[sorted.Length / 100];
        if (Apart(ink, ground) < 1.2) return Apart(ink, ground);
        double low = Math.Sqrt(ground), span = Math.Sqrt(ink) - low;
        var strokes = new bool[all.Length];
        var core = new System.Collections.Generic.List<double>();
        for (int n = 0; n < all.Length; n++) {
            double share = (Math.Sqrt(all[n]) - low) / span;
            strokes[n] = share > 0.12;
            if (share > 0.8) core.Add(all[n]);
        }
        core.Sort();
        double own = core[core.Count / 2], worst = 21;
        bool[] near = Grown(strokes, w, h, to), taken = Grown(strokes, w, h, from);
        int left = w, right = 0, top = h, bottom = 0;
        for (int n = 0; n < all.Length; n++)
            if (strokes[n]) { left = Math.Min(left, n % w); right = Math.Max(right, n % w); top = Math.Min(top, n / w); bottom = Math.Max(bottom, n / w); }
        for (int part = 0; part < 4; part++) {
            var there = new System.Collections.Generic.List<double>();
            for (int n = 0; n < all.Length; n++)
                if (near[n] && !taken[n] && (n % w > (left + right) / 2) == (part % 2 == 1) && (n / w > (top + bottom) / 2) == (part > 1)) there.Add(Apart(all[n], own));
            if (there.Count < 12) continue;
            there.Sort();
            worst = Math.Min(worst, there[there.Count / 10]);
        }
        return worst;
    }
    // The widest gap without letters in the middle rows of a text, from and
    // to: in the clock's tile the one between the time and the date. The
    // fine line in it is fainter than half the ink.
    public static int[] Gap(System.Drawing.Bitmap picture, bool lightInk) {
        int w = picture.Width, h = picture.Height;
        double[] all = Sorted(picture, 0, w, new[] { 0, h });
        double low = Math.Sqrt(all[all.Length / 2]);
        double span = Math.Sqrt(lightInk ? all[all.Length - 1 - all.Length / 100] : all[all.Length / 100]) - low;
        int last = -1;
        var widest = new[] { 0, 0 };
        for (int x = 0; x < w; x++) {
            double[] column = Sorted(picture, x, x + 1, new[] { h * 3 / 10, h * 7 / 10 });
            double ink = Math.Sqrt(lightInk ? column[column.Length - 1] : column[0]);
            if ((ink - low) / span <= 0.5) continue;
            if (last >= 0 && x - last - 1 > widest[1] - widest[0]) widest = new[] { last + 1, x };
            last = x;
        }
        return widest;
    }
    // What stands out in a strip in which only what is behind shows: row by
    // row, as the glass is shaded towards its edge, the most between two
    // pixels `apart` from each other.
    public static double Rows(System.Drawing.Bitmap picture, int apart) {
        double most = 1;
        for (int y = 0; y < picture.Height; y++) {
            double[] row = new double[picture.Width];
            for (int x = 0; x < picture.Width; x++) {
                var c = picture.GetPixel(x, y);
                row[x] = 0.2126 * Linear(c.R) + 0.7152 * Linear(c.G) + 0.0722 * Linear(c.B);
                if (x >= apart) most = Math.Max(most, Apart(row[x], row[x - apart]));
            }
        }
        return most;
    }
    public static double Between(double one, double other) { return Apart(one, other); }
}
}
'@ -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Collections, System.Threading.Thread, System.Runtime.InteropServices

# Set by Test-PickedTone where the scale was changed while this process runs:
# Get-DisplayScale knows the one it was started at.
$script:scaleHere = 0
function Get-ScaleHere { if ($script:scaleHere) { $script:scaleHere } else { Get-DisplayScale } }
# How many pixels a DIP of the design has in a text's place $High pixels high.
# A tile is 40 of them. In a dock of size S it is smaller than the screen's
# scale says, and the rows read beside the letters ran through them.
function Get-ScaleIn([int]$High) { return [math]::Min((Get-ScaleHere), $High / 40.0) }

# Blots of a few colours, the same ones each time.
function New-BusyWallpaper([string[]]$Colours, [string]$Name) {
    $path = Join-Path $OutDir "wallpaper-busy-$Name.bmp"
    $bitmap = New-Object Drawing.Bitmap 1920, 1080
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.ColorTranslator]::FromHtml($Colours[0]))
    $chance = New-Object Random 7
    foreach ($n in 1..420) {
        $brush = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml($Colours[$chance.Next($Colours.Count)]))
        $g.FillEllipse($brush, $chance.Next(1920), $chance.Next(1080), 30 + $chance.Next(110), 20 + $chance.Next(60))
        $brush.Dispose()
    }
    $g.Dispose()
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    return $path
}

# The check's own icon. Its name takes two lines, each about as wide as there
# is room for (76 DIP).
$script:iconName = 'Kaleo check has a long name.txt'
$script:iconAt = ''

# "Auto arrange icons" and "Align icons to grid" off, for this check, and its
# own icon there.
function Start-Icons {
    $script:ticksBefore = [KaleoCi.DesktopView]::Ticks(0)
    $script:inkBefore = $null
    $before = [KaleoCi.DesktopView]::Count()
    Set-Content -Path (Join-Path ([Environment]::GetFolderPath('Desktop')) $script:iconName) -Value 'A file for the dock check.'
    Wait-Until -TimeoutMs 10000 -What "the check's own icon on the desktop" -Condition { [KaleoCi.DesktopView]::Count() -gt $before } | Out-Null
}
function Stop-Icons {
    Remove-Item -LiteralPath (Join-Path ([Environment]::GetFolderPath('Desktop')) $script:iconName) -Force -ErrorAction SilentlyContinue
    if ($null -ne $script:inkBefore) { [void][KaleoCi.DesktopIcons]::Ink($script:inkBefore) }
    if ($null -ne $script:ticksBefore) { [void][KaleoCi.DesktopView]::Ticks($script:ticksBefore) }
}

# Windows writes the names light or dark, as it takes the wallpaper for, and
# on a test machine without the shadow a PC has: here in what stands out on
# the wallpaper where the name goes, or in $Ink, 0xBBGGRR.
function Set-NameInk([int]$X, [int]$Y, [int]$Ink = -1) {
    if ($Ink -lt 0) {
        $under = Get-ScreenBitmap ($X - 60) ($Y - 20) 120 40
        $Ink = if ([KaleoCi.DesktopIcons]::Middle($under) -gt 0.18) { 0x181410 } else { 0xFFF4EE }
        $under.Dispose()
    }
    $was = [KaleoCi.DesktopIcons]::Ink($Ink)
    if ($null -eq $script:inkBefore) { $script:inkBefore = $was }
}

# Every icon in the upper left of the desktop, and the check's own (or the
# one called $Name) with the first line of its name, or with its picture, at a
# place on the screen: the middle of both.
function Set-Icons([int]$X = -1, [int]$Y = -1, [switch]$Picture, [string]$Name = $script:iconName, [int]$Ink = -1) {
    $scale = Get-ScaleHere
    $corner = [KaleoCi.DesktopIcons]::Corner()
    $spot = { param($left, $top) $one = New-Object KaleoCi.Spot; $one.X = [int]$left - $corner.X; $one.Y = [int]$top - $corner.Y; $one }
    $homes = [KaleoCi.Spot[]]@(0..63 | ForEach-Object { & $spot ((40 + 90 * ($_ % 8)) * $scale) ((30 + 110 * [math]::Floor($_ / 8)) * $scale) })
    $placed = $X -ge 0
    # 48 DIP of picture, and the first line's middle 9 under it.
    $up = if ($Picture) { 24 } else { 57 }
    $own = & $spot ($X - 24 * $scale) ($Y - $up * $scale)
    # First away, so that the wallpaper is what the ink is taken from.
    if ($placed) {
        [void][KaleoCi.DesktopView]::Place($homes, $Name, $own, $false)
        Start-Sleep -Milliseconds 300
        Set-NameInk $X $Y $Ink
    }
    $is = [KaleoCi.DesktopView]::Place($homes, $Name, $own, $placed)
    $script:iconAt = if (-not $placed) { '' } elseif ([math]::Abs($is.X - $own.X) -le 2 -and [math]::Abs($is.Y - $own.Y) -le 2) { 'there' } else { "moved by Windows: set to $($own.X),$($own.Y), stands at $($is.X),$($is.Y)" }
    if ($placed -and $script:iconAt -ne 'there') { Write-Host "  the icon was $($script:iconAt)" }
    Start-Sleep -Milliseconds 900
}

# Whether the name, on the screen with the dock away, runs through the letters
# of the text in $Rect and through the rows above or below them that are read
# later. Nothing else is worth judging, and where it doesn't this says so.
function Test-NameThere([string]$What, $Rect, [string]$Number = 'KD-479') {
    $w = $Rect.Right - $Rect.Left; $h = $Rect.Bottom - $Rect.Top
    $scale = Get-ScaleIn $h
    $middle = [int]($h / 2); $half = [int](5 * $scale); $near = [int](4 * $scale); $far = [int](10 * $scale)
    $bitmap = Get-ScreenBitmap $Rect.Left $Rect.Top $w $h
    try {
        $side = [int]([math]::Min(10 * $scale, $w / 5))
        $through = [KaleoCi.DesktopIcons]::Stands($bitmap, $side, [int[]]@(($middle - $half), ($middle + $half)))
        $beside = [KaleoCi.DesktopIcons]::Stands($bitmap, $side, [int[]]@($near, $far, ($h - $far), ($h - $near)))
    } finally { $bitmap.Dispose() }
    Write-Host "  the name before the dock comes: $through to 1 where the letters will be, $beside to 1 beside them; the icon stands $($script:iconAt)"
    if ($script:iconAt -eq 'there' -and $through -ge 3 -and $beside -ge 3) { return $true }
    Write-NotJudged "$What`: $Number, lane 2, the next run of this job: the check itself, no name ran through these letters before the dock came ($through to 1 there, $beside beside them, 3 or more needed; the icon stands $($script:iconAt))"
    return $false
}

# How strong the patch behind each text is, first to last along the dock, as
# last logged; none where nothing was ever behind one.
function Get-Patches {
    $said = [regex]::Matches([string](Read-LogSince $script:lookAt), "glass: behind the dock's texts.*?strengths=\[([\d, ]*)\]")
    if (-not $said.Count) { return @() }
    return @($said[$said.Count - 1].Groups[1].Value -split ',\s*' | Where-Object { $_ -ne '' } | ForEach-Object { [int]$_ })
}
# How much denser each one's tile is, in percent; -1 where it has none.
function Get-Tiles {
    $said = [regex]::Matches([string](Read-LogSince $script:lookAt), "glass: behind the dock's texts.*?tiles=\[([-\d, ]*)\]")
    if (-not $said.Count) { return @() }
    return @($said[$said.Count - 1].Groups[1].Value -split ',\s*' | Where-Object { $_ -ne '' } | ForEach-Object { [int]$_ })
}
# Where the middle of each text is, in pixels from the left of the screen.
function Get-TextsAt {
    $said = [regex]::Matches([string](Read-LogSince $script:lookAt), "glass: behind the dock's texts.*?\bat=\[([-\d, ]*)\]")
    if (-not $said.Count) { return @() }
    return @($said[$said.Count - 1].Groups[1].Value -split ',\s*' | Where-Object { $_ -ne '' } | ForEach-Object { [int]$_ })
}
# Which of them belongs to the text in $Rect: by its place on the screen. The
# last one is the bell's, not the clock's.
function Get-NthAt($Rect) {
    $at = @(Get-TextsAt)
    if (-not $at.Count) { return -1 }
    foreach ($nth in 0..([math]::Max(0, $at.Count - 1))) { if ($at.Count -and $at[$nth] -ge $Rect.Left -and $at[$nth] -le $Rect.Right) { return $nth } }
    throw "none of the dock's texts stands between $($Rect.Left) and $($Rect.Right) (they are at $($at -join ' '))"
}
function Get-PatchAt($Patches, $Rect) {
    $nth = Get-NthAt $Rect
    if ($nth -lt 0 -or $nth -ge @($Patches).Count) { return 0 }
    return @($Patches)[$nth]
}
function Format-Patches($Patches) { "[$($Patches -join ' ')]" }

# A text in $Rect as the screen shows it now, or as it is in $From, a picture
# of the screen that begins at $Left, $Top.
function Read-Text($Rect, [string]$Tone, $From = $null, [int]$Left = 0, [int]$Top = 0) {
    $w = $Rect.Right - $Rect.Left; $h = $Rect.Bottom - $Rect.Top
    $scale = Get-ScaleIn $h
    if ($From) {
        $bitmap = $From.Clone((New-Object Drawing.Rectangle ($Rect.Left - $Left), ($Rect.Top - $Top), $w, $h), $From.PixelFormat)
    } else {
        $bitmap = Get-ScreenBitmap $Rect.Left $Rect.Top $w $h
    }
    try {
        $near = [int](4 * $scale); $far = [int](10 * $scale)
        $read = [KaleoCi.DesktopIcons]::Read($bitmap, [int](10 * $scale), [int[]]@($near, $far, ($h - $far), ($h - $near)), $Tone -eq 'Dark')
        return [pscustomobject]@{ Behind = [math]::Round($read[0], 2); Text = [math]::Round($read[1], 2); Ground = $read[2] }
    } finally { $bitmap.Dispose() }
}

function Show-DockHere {
    Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) ([KaleoCi.Native]::GetSystemMetrics(1) - 1)
    Wait-Until -TimeoutMs 8000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
    Start-Sleep -Milliseconds 700
}
function Hide-DockHere {
    Send-PointerTo 100 60
    Wait-Until -TimeoutMs 15000 -What 'the dock away past the edge' -Condition { Test-DockAway } | Out-Null
    Start-Sleep -Milliseconds 400
}

# One icon behind the dock, and the texts it may have a patch under. $Which:
# the text on it, 'search', 'clock' or 'none'; $Strength of its patch.
function Test-IconBehind([string]$Case, [string]$Tone, [int]$X, [int]$Y, [string]$Which, $Rect, [double]$Needs, [int]$Strength, $Other, [switch]$Picture) {
    Write-Host "== $Case"
    try {
        Hide-DockHere
        Set-Icons
        Show-DockHere
        $alone = Get-ScreenBitmap $Other.Left $Other.Top ($Other.Right - $Other.Left) ($Other.Bottom - $Other.Top)
        Hide-DockHere
        Set-Icons $X $Y -Picture:$Picture
        Save-Band "$Case-a-behind"
        $there = if ($Rect -and -not $Picture) { Test-NameThere $Case $Rect } else { $script:iconAt -eq 'there' }
        if (-not $there -and ($Picture -or -not $Rect)) { Write-NotJudged "$Case`: KD-479, lane 2, the next run of this job: the check itself, the icon stands $($script:iconAt)" }
        Show-DockHere
        Save-Band "$Case-b-dock"
        $patches = Get-Patches
        # A name under search reaches under Start beside it.
        $from = if ($Which -eq 'search') { 1 } else { 0 }
        $covered = @($patches | Select-Object -Skip $from | Where-Object { $_ -gt 0 })
        if ($Which -eq 'none') {
            Assert ($covered.Count -eq 0) "$Case`: no text lies on the icon and none has a patch ($(Format-Patches $patches))"
        } else {
            $mine = Get-PatchAt $patches $Rect
            if ($Strength) {
                Assert ($covered.Count -eq 1 -and $mine -eq $Strength) "$Case`: the text on it alone has a patch, $Strength percent ($(Format-Patches $patches))"
            } else {
                $known = if ($Case -like '*-light-picture' -and $covered.Count -eq 1 -and $mine -eq 60) { 'KD-535, after launch' }
                Assert ($covered.Count -eq 0) "$Case`: the text reads on the picture as it is and has no patch ($(Format-Patches $patches))" $known
            }
            if ($there) {
                $now = Read-Text $Rect $Tone
                Assert ($now.Text -ge $Needs) "$Case`: it has $($now.Text) to 1 on the screen ($Needs or more)"
                $known = if ($Case -like '*-dark-search' -and $now.Behind -le 1.4) { 'KD-580' }
                if (-not $Picture) { Assert ($now.Behind -le 1.3) "$Case`: the name stands out by $($now.Behind) to 1 behind it (1.3 at most)" $known }
            }
        }
        # The rest of the dock is as it is with no icon near it.
        $after = Get-ScreenBitmap $Other.Left $Other.Top ($Other.Right - $Other.Left) ($Other.Bottom - $Other.Top)
        $apart = [KaleoCi.DesktopIcons]::Between([KaleoCi.DesktopIcons]::Middle($alone), [KaleoCi.DesktopIcons]::Middle($after))
        $alone.Dispose(); $after.Dispose()
        Assert ($apart -le 1.02) "$Case`: the Now playing tile looks as without the icon ($([math]::Round($apart, 3)) to 1 apart, 1.02 at most)"
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    }
}

function Test-HalfWindow([string]$Case, [string]$Colour, [string]$Ink, [string]$Tone, [string]$Before, $Clock) {
    Write-Host "== $Case"
    $width = [KaleoCi.Native]::GetSystemMetrics(0); $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $window = $null
    try {
        Hide-DockHere
        $x, $y = Get-Middle $Clock
        Set-Icons $x $y
        $there = Test-NameThere $Case $Clock
        Show-DockHere
        $window = Open-ColourWindow $Colour $Ink -Box "0,$($height - 400),$([int]($width / 2)),400"
        # It is read once it stands still, and once more for one that draws late.
        Start-Sleep -Milliseconds 2500
        Save-Band "$Case-a-window"
        $patches = Get-Patches
        # One across the window's end can be either.
        $at = @(Get-TextsAt); $mine = Get-NthAt $Clock; $ends = [int]($width / 2)
        $over = @(); $beside = @()
        for ($nth = 0; $nth -lt [math]::Min($at.Count, $patches.Count); $nth++) {
            if ($at[$nth] -le $ends - 80) { $over += $patches[$nth] } elseif ($at[$nth] -ge $ends + 80 -and $nth -ne $mine) { $beside += $patches[$nth] }
        }
        Assert ($over.Count -ge 2 -and @($over | Where-Object { $_ -ne 100 }).Count -eq 0) "$Case`: a window over half of the dock, and every text over it has a patch ($(Format-Patches $over))"
        Assert ($beside.Count -ge 2 -and @($beside | Where-Object { $_ -ne 0 }).Count -eq 0) "$Case`: none of those beside it has one ($(Format-Patches $beside))"
        Assert ((Get-PatchAt $patches $Clock) -eq 100) "$Case`: the clock has one, on the name"
        if ($there) {
            $now = Read-Text $Clock $Tone
            # The text itself reads, or it is another fault.
            $known = if ($Case -like '*-dark-half' -and $now.Text -ge 4.5 -and $now.Behind -le 2.6) { 'KD-534, after launch' }
            Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case`: the clock, beside the window on a name: $($now.Text) to 1, $($now.Behind) to 1 behind it" $known
        }
        $gone = [Diagnostics.Stopwatch]::StartNew()
        $window | Stop-Process -Force
        while (@(Get-Patches | Where-Object { $_ -gt 0 }).Count -ne 1 -and $gone.ElapsedMilliseconds -lt 4000) { Start-Sleep -Milliseconds 40 }
        $ms = $gone.ElapsedMilliseconds
        Start-Sleep -Milliseconds 500
        Save-Band "$Case-b-window-gone"
        $patches = Get-Patches
        Assert ($ms -lt 1000 -and @($patches | Where-Object { $_ -gt 0 }).Count -eq 1 -and (Get-PatchAt $patches $Clock) -eq 100) "$Case`: the window closes and the clock alone, on the name, has one, after $ms ms ($(Format-Patches $patches))"
        if ($there) {
            $now = Read-Text $Clock $Before
            Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case`: the clock then: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        }
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        if ($window -and -not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
    }
}

function Test-PageTurns([string]$Case, [string]$Colour, [string]$Ink, [string]$Tone, $Clock) {
    Write-Host "== $Case"
    $window = $null
    try {
        Hide-DockHere
        Set-Icons
        $window = Open-ColourWindow $Colour $Ink -Turns
        # A click, so that the key goes to it.
        Send-Click ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) 300
        Show-DockHere
        Start-Sleep -Milliseconds 2500
        # The window's button can take the room the date had: the clock moves.
        $Clock = Get-Clock
        Save-Band "$Case-a-before"
        $glass = Get-DockGlassRect
        $look = Get-LoggedLook
        # The clock and the bar beside it, 0 the last one before the key. They
        # are only taken here and read afterwards, so that they come close
        # together: the page has turned 50 ms after the key.
        $left = $Clock.Right - 400; $top = $glass.Top + 2; $last = 40
        $frames = @(Get-ScreenBitmap $left $top 420 70); $times = @(0)
        $clockwork = [Diagnostics.Stopwatch]::StartNew()
        [KaleoCi.DesktopIcons]::PressPageDown()
        foreach ($n in 1..$last) {
            $times += $clockwork.ElapsedMilliseconds
            $frames += Get-ScreenBitmap $left $top 420 70
            Start-Sleep -Milliseconds 25
        }
        $film = New-Object Drawing.Bitmap 420, (($last + 1) * 70)
        $g = [Drawing.Graphics]::FromImage($film)
        $grounds = @(); $bars = @()
        foreach ($n in 0..$last) {
            $g.DrawImage($frames[$n], 0, ($n * 70))
            $grounds += (Read-Text $Clock $Tone $frames[$n] $left $top).Ground
            $margin = $frames[$n].Clone((New-Object Drawing.Rectangle 0, 1, 400, 5), $frames[$n].PixelFormat)
            $bars += [KaleoCi.DesktopIcons]::Middle($margin)
            $margin.Dispose(); $frames[$n].Dispose()
        }
        $g.Dispose()
        $film.Save((Join-Path $OutDir "$Case-b-film.png"), [Drawing.Imaging.ImageFormat]::Png)
        $film.Dispose()
        Start-Sleep -Milliseconds 800
        Save-Band "$Case-c-after"
        $turned = [KaleoCi.DesktopIcons]::Between($bars[0], $bars[$last])
        if ($turned -lt 1.5) {
            Write-NotJudged "$Case`: KD-479, lane 2, the next run of this job: the check itself, the page did not turn ($([math]::Round($turned, 2)) to 1)"
            return
        }
        $page = 1..$last | Where-Object { [KaleoCi.DesktopIcons]::Between($bars[$_], $bars[0]) -gt 1.3 } | Select-Object -First 1
        $match = 0..$last | Where-Object { [KaleoCi.DesktopIcons]::Between($grounds[$_], $bars[$_]) -gt 1.3 }
        # The first picture in which it is right again.
        $late = if ($match) { $times[[math]::Min($last, @($match)[-1] + 1)] } else { $times[$page] }
        Write-Host "  the bar has the new page $($times[$page]) ms after the key and the patch its colour after $late ms: $($late - $times[$page]) ms apart"
        Assert ([KaleoCi.DesktopIcons]::Between($grounds[$last], $bars[$last]) -le 1.3) "$Case`: the patch behind the clock has the bar's colour again ($([math]::Round([KaleoCi.DesktopIcons]::Between($grounds[$last], $bars[$last]), 2)) to 1, 1.3 at most), $($late - $times[$page]) ms after the page has turned"
        # From one colour to the next and never back: a flicker goes back.
        $way = [math]::Sign($grounds[$last] - $grounds[0])
        $back = 1..$last | Where-Object { ($grounds[$_ - 1] - $grounds[$_]) * $way -gt 0.01 }
        Assert (-not $back) "$Case`: in one move, without a step back in $last pictures"
        $after = Get-LoggedLook
        Assert ($after.Tone -eq $look.Tone -and $after.Guard -eq $look.Guard) "$Case`: the dock's own glass and tone stay as they are ($($after.Tone), guard '$($after.Guard)')"
        $now = Read-Text $Clock $Tone
        Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case`: the clock on the turned page: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        $quiet = Get-LogLength
        Start-Sleep -Seconds 4
        $said = [regex]::Matches([string](Read-LogSince $quiet), "glass: behind the dock's texts").Count
        Assert ($said -eq 0) "$Case`: four seconds without the user doing anything, and nothing is read or drawn again ($said)"
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        if ($window -and -not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
    }
}

# Light left of $Middle and dark right of it, or the other way round, in the
# screen's own size, so that the edge is where it is asked for.
function New-HalfWallpaper([int]$Middle, [string]$Left, [string]$Right, [string]$Name) {
    $width = [KaleoCi.Native]::GetSystemMetrics(0); $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $path = Join-Path $OutDir "wallpaper-half-$Name.bmp"
    $bitmap = New-Object Drawing.Bitmap $width, $height
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.ColorTranslator]::FromHtml($Left))
    $brush = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml($Right))
    $g.FillRectangle($brush, $Middle, 0, $width - $Middle, $height)
    $brush.Dispose(); $g.Dispose()
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    return $path
}

# The texts' places now: a Scene and the dock's tone can move them.
function Get-Clock {
    $clock = Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. '
    if ($null -eq $clock) { throw 'the clock was not found in the dock' }
    return $clock
}
function Get-Middle($Rect) { return [int](($Rect.Left + $Rect.Right) / 2), [int](($Rect.Top + $Rect.Bottom) / 2) }

# The clock alone has a patch, or none has one. $Nth: which of the texts the
# clock is, where the dock may have moved since the app last said where they
# are. It says so with the patches, and only when one of them is news.
# -ByProgram: a program moved the icon while the dock stayed. That it wasn't
# noticed, and the patches are as before, is KD-509; anything else is not.
function Test-ClockAlone([string]$What, $Patches, [bool]$Has = $true, $Clock = $script:clockAt, [int]$Nth = -1, [switch]$ByProgram) {
    $Patches = @($Patches)
    if ($Has -and $Nth -ge 0) {
        Assert (@($Patches | Where-Object { $_ -gt 0 }).Count -eq 1 -and $Nth -lt $Patches.Count -and $Patches[$Nth] -eq 100) "$What`: the clock alone has a patch ($(Format-Patches $Patches), the clock is number $($Nth + 1))"
        return
    }
    $there = @($Patches | Where-Object { $_ -gt 0 })
    $alone = $there.Count -eq 1 -and (Get-PatchAt $Patches $Clock) -eq 100
    $asBefore = if ($Has) { $there.Count -eq 0 } else { $alone }
    $known = if ($ByProgram -and $asBefore) { 'KD-509, after launch' }
    if ($Has) { Assert $alone "$What`: the clock alone has a patch ($(Format-Patches $Patches))" $known }
    else { Assert ($there.Count -eq 0) "$What`: none stays behind ($(Format-Patches $Patches))" $known }
}

# KD-479: one text half on light and half on dark. Each half is measured for
# itself: between them the ground changes, as the wallpaper does.
function Test-HalfWallpaper([string]$Case, [string]$Left, [string]$Right) {
    Write-Host "== $Case"
    try {
        Hide-DockHere
        Set-Icons
        Show-DockHere
        $clock = Get-Clock
        $x, $y = Get-Middle $clock
        Hide-DockHere
        Set-Wallpaper (New-HalfWallpaper $x $Left $Right $Case)
        Start-Sleep -Seconds 2
        Show-DockHere
        $tone = (Get-LoggedLook).Tone
        $halves = [ordered]@{
            left = [pscustomobject]@{ Left = $clock.Left; Top = $clock.Top; Right = $x; Bottom = $clock.Bottom }
            right = [pscustomobject]@{ Left = $x; Top = $clock.Top; Right = $clock.Right; Bottom = $clock.Bottom }
        }
        Save-Band "$Case-a-no-name"
        Test-ClockAlone "$Case, no name there" (Get-Patches) $false
        # The glass's own work, not the patches': for the table. Under what a
        # text needs it stays open there, and this job is not clean.
        foreach ($half in $halves.Keys) {
            $now = Read-Text $halves[$half] $tone
            $seen = "$Case, $tone, no name there, the $half half of the clock by the bar's own glass: $($now.Text) to 1"
            if ($now.Text -ge 4.5) { Assert $true $seen }
            else { Write-NotJudged "$seen, under 4.5: KD Tester gives it a number, docs/tester/text-on-background.md" }
        }
        Hide-DockHere
        # A blue that stands out on both halves.
        Set-Icons $x $y -Ink 0xD7781E
        Save-Band "$Case-b-name"
        $there = @($halves.Keys | Where-Object { Test-NameThere "$Case, the $_ half" $halves[$_] })
        Show-DockHere
        Save-Band "$Case-c-dock"
        Test-ClockAlone $Case (Get-Patches) $true $clock
        foreach ($half in $there) {
            $now = Read-Text $halves[$half] $tone
            Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case, $tone, the $half half of the clock on a name: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        }
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    }
}

# The dock shows over a name under the clock, and $Change puts another
# wallpaper there. The patch is what the new bar is there, in its tone.
function Test-OtherWallpaper([string]$Case, [string]$Tone, [scriptblock]$Change) {
    Write-Host "== $Case"
    try {
        Hide-DockHere
        $x, $y = Get-Middle $script:clockAt
        Set-Icons $x $y
        [void](Test-NameThere "$Case, before" $script:clockAt)
        Show-DockHere
        Test-ClockAlone "$Case, before" (Get-Patches)
        $nth = Get-NthAt $script:clockAt
        Save-Band "$Case-a-before"
        $before = (Get-LoggedLook).Tone
        if ($before -eq $Tone) { Write-NotJudged "$Case`: KD-479, lane 2, the next run of this job: the check itself, the dock was $Tone already" }
        $changedAt = Get-LogLength
        $clockwork = [Diagnostics.Stopwatch]::StartNew()
        & $Change
        while ((Get-LoggedLook).Tone -ne $Tone -and $clockwork.ElapsedMilliseconds -lt 8000) { Start-Sleep -Milliseconds 50 }
        $ms = $clockwork.ElapsedMilliseconds
        Start-Sleep -Milliseconds 1500
        # The name in what stands out on the new one.
        [void][KaleoCi.DesktopIcons]::Ink($(if ($Tone -eq 'Light') { 0x181410 } else { 0xFFF4EE }))
        Start-Sleep -Milliseconds 300
        Save-Band "$Case-b-after"
        # What the app made of the change, line by line.
        (Read-LogSince $changedAt) -split "`n" | Where-Object { $_ -match ' (tone|glass|scenes|wallpapers?): ' -and $_ -notmatch "behind the dock's texts" } |
            Select-Object -First 25 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        Assert ((Get-LoggedLook).Tone -eq $Tone) "$Case`: the dock is $Tone on the new one, after $ms ms"
        $clock = Get-Clock
        Test-ClockAlone "$Case, after" (Get-Patches) $true $clock $nth
        $now = Read-Text $clock $Tone
        Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case`: the clock on the name: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        $glass = Get-DockGlassRect
        $margin = Get-ScreenBitmap $clock.Left ($glass.Top + 3) ($clock.Right - $clock.Left) 5
        $apart = [KaleoCi.DesktopIcons]::Between($now.Ground, [KaleoCi.DesktopIcons]::Middle($margin))
        $margin.Dispose()
        Assert ($apart -le 1.3) "$Case`: the patch has the colour of the bar above it ($([math]::Round($apart, 2)) to 1, 1.3 at most)"
        Hide-DockHere
        [void](Test-NameThere "$Case, after" $clock)
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    }
}

# One icon of its own, the last on the desktop, under a dock that shows: moved
# away, moved back, renamed, deleted.
function Test-IconChanges([string]$Case, [string]$Tone) {
    Write-Host "== $Case"
    $file = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Kaleo check icon that moves.txt'
    $new = Join-Path (Split-Path $file) 'Another name of the same file.txt'
    $wait = {
        param([bool]$Has)
        $clockwork = [Diagnostics.Stopwatch]::StartNew()
        while ((@(Get-Patches | Where-Object { $_ -gt 0 }).Count -gt 0) -ne $Has -and $clockwork.ElapsedMilliseconds -lt 8000) { Start-Sleep -Milliseconds 50 }
        $clockwork.ElapsedMilliseconds
        Start-Sleep -Milliseconds 700
    }
    try {
        $count = [KaleoCi.DesktopView]::Count()
        Set-Content -Path $file -Value 'A file for the dock check.'
        Wait-Until -TimeoutMs 10000 -What 'its icon on the desktop' -Condition { [KaleoCi.DesktopView]::Count() -gt $count } | Out-Null
        Hide-DockHere
        Set-Icons
        Show-DockHere
        Test-ClockAlone "$Case, no icon there" (Get-Patches) $false
        $clock = Get-Clock
        $x, $y = Get-Middle $clock
        $bare = Read-Text $clock $Tone
        $name = Split-Path $file -Leaf
        Set-Icons $x $y -Name $name
        $ms = & $wait $true
        Save-Band "$Case-a-moved-there"
        Test-ClockAlone "$Case, moved under the clock by a program, $ms ms after it stood there" (Get-Patches) $true $clock -ByProgram
        # Whether or not that was noticed, it is by the time the dock comes.
        Hide-DockHere
        $there = Test-NameThere "$Case, moved there" $clock
        Show-DockHere
        Test-ClockAlone "$Case, moved there, the dock away and back" (Get-Patches) $true $clock
        $now = Read-Text $clock $Tone
        if ($there) { Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case, moved there: $($now.Text) to 1, $($now.Behind) to 1 behind it" }
        Set-Icons
        $ms = & $wait $false
        Save-Band "$Case-b-moved-away"
        Test-ClockAlone "$Case, moved away, $ms ms after it stood elsewhere" (Get-Patches) $false $clock -ByProgram
        $now = Read-Text $clock $Tone
        $apart = [KaleoCi.DesktopIcons]::Between($now.Ground, $bare.Ground)
        Assert ($apart -le 1.02) "$Case, moved away: the clock's ground is as before ($([math]::Round($apart, 3)) to 1 apart, 1.02 at most)"
        Hide-DockHere
        Set-Icons $x $y -Name $name
        Show-DockHere
        [void](& $wait $true)
        Rename-Item -LiteralPath $file -NewName (Split-Path $new -Leaf)
        Start-Sleep -Seconds 3
        Save-Band "$Case-c-renamed"
        Test-ClockAlone "$Case, renamed" (Get-Patches) $true $clock
        $now = Read-Text $clock $Tone
        Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case, renamed: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        Hide-DockHere
        Save-Band "$Case-d-renamed-name"
        [void](Test-NameThere "$Case, renamed" $clock)
        Show-DockHere
        Remove-Item -LiteralPath $new
        $ms = & $wait $false
        Save-Band "$Case-e-deleted"
        Test-ClockAlone "$Case, deleted, after $ms ms" (Get-Patches) $false
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        foreach ($one in $file, $new) { if (Test-Path -LiteralPath $one) { Remove-Item -LiteralPath $one -Force -ErrorAction SilentlyContinue } }
    }
}

# KD-509: an icon dragged there with the mouse, as a person moves one, while
# the dock stays on the desktop (Hide on In the way). It is held by the upper
# part of its picture, which is over the dock.
function Test-IconDragged([string]$Case, [string]$Tone) {
    Write-Host "== $Case"
    try {
        Set-Icons
        Start-Sleep -Seconds 1
        $clock = Get-Clock
        $x, $y = Get-Middle $clock
        $up = [int](260 * (Get-ScaleHere))
        Set-Icons $x ($y - $up)
        $from = [KaleoCi.DesktopView]::Where($script:iconName)
        $corner = [KaleoCi.DesktopIcons]::Corner()
        $handX = $from.X + $corner.X + [int](24 * (Get-ScaleHere)); $handY = $from.Y + $corner.Y + [int](8 * (Get-ScaleHere))
        # The case before this one left it under the clock, and Set-Icons took it
        # away while the dock stayed: a program moved it, not the mouse.
        Test-ClockAlone "$Case, the icon high over the dock" (Get-Patches) $false $clock -ByProgram
        Send-PointerTo $handX $handY
        Start-Sleep -Milliseconds 200
        [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero) # LEFTDOWN
        try {
            foreach ($step in 1..20) { Start-Sleep -Milliseconds 25; Send-PointerTo $handX ($handY + [int]($up * $step / 20)) }
            Start-Sleep -Milliseconds 200
        } finally { [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero) } # LEFTUP
        $clockwork = [Diagnostics.Stopwatch]::StartNew()
        while ((Get-PatchAt (Get-Patches) $clock) -ne 100 -and $clockwork.ElapsedMilliseconds -lt 8000) { Start-Sleep -Milliseconds 50 }
        $ms = $clockwork.ElapsedMilliseconds
        $is = [KaleoCi.DesktopView]::Where($script:iconName)
        # It is selected as it lies there; a click beside it takes that away.
        Send-Click ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) 300
        Start-Sleep -Milliseconds 900
        Save-Band "$Case-dropped"
        if ([math]::Abs($is.X - $from.X) -gt 4 -or [math]::Abs($is.Y - $from.Y - $up) -gt 4) {
            Write-NotJudged "$Case`: KD-509, lane 2, the next run of this job: the check itself, the drag did not put the icon there (from $($from.X),$($from.Y) to $($is.X),$($is.Y), $up down wanted)"
            return
        }
        Test-ClockAlone "$Case, dropped under the clock, $ms ms after the button was let go" (Get-Patches) $true $clock
        Assert ($ms -le 1000) "$Case`: within a second ($ms ms)"
        $now = Read-Text $clock $Tone
        Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case`: the clock on the name: $($now.Text) to 1, $($now.Behind) to 1 behind it"
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    }
}

# The clock is found with no icon near it, before the first change.
function Find-ClockHere {
    Hide-DockHere
    Set-Icons
    Show-DockHere
    $script:clockAt = Get-Clock
}

# Alt+$Number, a Scene; 0 is the desktop's own again.
function Send-SceneKey([int]$Number) {
    [KaleoCi.DesktopIcons]::PressAlt([byte](0x30 + $Number))
}

# What the dock shows only on some PCs: the arrow for hidden icons, with a
# test app's icon turned on in Windows as a person does it, and the input
# language, with a second keyboard. Stop-Neighbours puts both back.
function Start-Neighbours {
    $script:neighbours = [pscustomobject]@{ App = $null; Log = (Join-Path $OutDir 'tray-test-app.log'); Promoted = @{}; Languages = $null }
    $tip = 'Kaleo test icon'
    try {
        $script:neighbours.Languages = Get-WinUserLanguageList
        $two = New-WinUserLanguageList 'en-US'
        $two.Add('de-DE')
        Set-WinUserLanguageList $two -Force -WarningAction SilentlyContinue
        Remove-Item "$($script:neighbours.Log)*" -ErrorAction SilentlyContinue
        $script:neighbours.App = Start-Process -FilePath (Get-Process -Id $PID).Path -PassThru -WindowStyle Hidden `
            -ArgumentList "-NoProfile -STA -File `"$(Join-Path $PSScriptRoot 'tray-test-app.ps1')`" -Log `"$($script:neighbours.Log)`" -Tip `"$tip`""
        Wait-Until -What "Windows' record of the test icon" -Condition {
            $script:records = @(Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue | Where-Object { (Get-ItemProperty $_.PSPath).InitialTooltip -eq $tip })
            $script:records.Count -gt 0
        } | Out-Null
        foreach ($record in $script:records) {
            $script:neighbours.Promoted[$record.PSPath] = (Get-ItemProperty $record.PSPath).IsPromoted
            Set-ItemProperty $record.PSPath -Name IsPromoted -Value 1 -Type DWord
        }
    } catch { Write-Host "  the arrow or the input language may be missing: $($_.Exception.Message)" }
}
function Stop-Neighbours {
    $was = $script:neighbours
    if ($null -eq $was) { return }
    foreach ($path in $was.Promoted.Keys) {
        if ($null -eq $was.Promoted[$path]) { Remove-ItemProperty $path -Name IsPromoted -ErrorAction SilentlyContinue }
        else { Set-ItemProperty $path -Name IsPromoted -Value $was.Promoted[$path] -Type DWord }
    }
    if ($was.App -and -not $was.App.HasExited) {
        New-Item "$($was.Log).stop" -Force | Out-Null
        if (-not $was.App.WaitForExit(5000)) { $was.App | Stop-Process -Force -ErrorAction SilentlyContinue }
    }
    if ($was.Languages) { try { Set-WinUserLanguageList $was.Languages -Force -WarningAction SilentlyContinue } catch { Write-Host "  the languages stay as they are: $($_.Exception.Message)" } }
    $script:neighbours = $null
}

# How wide the date is in the clock's tile, from the middle of the gap after
# the time to the end; -1 where the dock has no room for it.
function Get-DateWidth($Clock, [string]$Tone) {
    $bitmap = Get-ScreenBitmap $Clock.Left $Clock.Top ($Clock.Right - $Clock.Left) ($Clock.Bottom - $Clock.Top)
    try { $from, $to = [KaleoCi.DesktopIcons]::Gap($bitmap, $Tone -eq 'Dark') } finally { $bitmap.Dispose() }
    if ($to - $from -lt 12 * (Get-ScaleHere)) { return -1 }
    return $Clock.Right - $Clock.Left - [int](($from + $to) / 2)
}
# The weekday and, under it, the date, each for itself: the weekday's ink is
# the fainter one. $Named: a name lies behind them.
function Test-DateHere([string]$When, [string]$Tone, $Rect, [bool]$Named) {
    $scale = Get-ScaleHere
    $w = $Rect.Right - $Rect.Left; $half = [int](($Rect.Bottom - $Rect.Top) / 2); $rim = [int](4 * $scale)
    foreach ($line in @(@{ What = 'the weekday'; Top = $Rect.Top + $rim }, @{ What = 'the date'; Top = $Rect.Top + $half })) {
        $bitmap = Get-ScreenBitmap $Rect.Left $line.Top $w ($half - $rim)
        $is = [math]::Round([KaleoCi.DesktopIcons]::Sign($bitmap, $Tone -eq 'Dark', [int][math]::Round(1.2 * $scale), [int][math]::Round(3.2 * $scale)), 2)
        $bitmap.Dispose()
        Assert ($is -ge 4.5) "$When, $Tone, $($line.What): $is to 1 (4.5 or more)"
    }
    if (-not $Named) { return }
    $bitmap = Get-ScreenBitmap $Rect.Left $Rect.Top $w ($Rect.Bottom - $Rect.Top)
    $far = [int](8 * $scale); $high = $Rect.Bottom - $Rect.Top
    $behind = [math]::Round([KaleoCi.DesktopIcons]::Read($bitmap, [int](10 * $scale), [int[]]@($rim, $far, ($high - $far), ($high - $rim)), $Tone -eq 'Dark')[0], 2)
    $bitmap.Dispose()
    Assert ($behind -le 1.3) "$When, $Tone, the name behind the date: $behind to 1 (1.3 at most)"
}

# KD-484: a tone picked by hand against the wallpaper. What is too faint on
# the bare glass stands on a tile, as strong as it takes and no more. $Wanted:
# 'all'; 'half', where search is on the part of the wallpaper that goes with
# the tone, reads there and has none; 'none', as on Auto; or 'any', where only
# what can be read counts. Each with no name there, with one behind the clock,
# and with one whose second line lies in the bar under it. $Wide: on a screen
# with room for the date and for the tiles' texts; each is measured for itself.
function Test-PickedTone([string]$Case, [string]$Tone, [string]$Wanted = 'all', [double]$At = 0, [string]$Size = 'M', [switch]$Wide) {
    Write-Host "== $Case"
    try {
        $script:scaleHere = [KaleoCi.Native]::GetDpiForWindow([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')) / 96.0
        if ($At -and [math]::Abs($script:scaleHere - $At) -gt 0.01) { Write-NotJudged "$Case`: KD-484, lane 2, a real PC: Windows shows the dock at $(100 * $script:scaleHere) percent here and not at $(100 * $At)"; return }
        Find-ClockHere
        Test-DockSize $Case $Size
        $is = (Get-LoggedLook).Tone
        if ($Tone) { Assert ($is -eq $Tone) "$Case`: the dock is $Tone (logged: $is)" } else { $Tone = $is }
        $x, $y = Get-Middle $script:clockAt
        $scale = Get-ScaleHere
        $dateWidth = Get-DateWidth $script:clockAt $Tone
        if ($Wide -and $dateWidth -lt 0) { Write-NotJudged "$Case`: KD-484, lane 2, a real PC: the date and the wide dock's tiles: no date in the clock's tile on a screen of $([KaleoCi.Native]::GetSystemMetrics(0)) x $([KaleoCi.Native]::GetSystemMetrics(1))"; return }
        $signs = @(
            @{ What = 'the search sign'; Name = '^Search$'; Needs = 3 }
            @{ What = 'the arrow'; Name = '^Show hidden icons$'; Needs = 3 }
            @{ What = 'the input language'; Name = '^Keyboard: '; Needs = 4.5 })
        if ($Wide) {
            $signs += @(
                @{ What = 'the network with its name'; Name = '^(Ethernet|Wi-Fi|Internet|Cellular)\b'; Needs = 4.5; Whole = $true }
                @{ What = 'the bell'; Name = '^Notifications\b'; Needs = 3 })
            # Most test machines have no sound, and it is said once.
            if (Get-NamedRect '^(Mute|Unmute) ') { $signs += @{ What = 'the sound sign'; Name = '^(Mute|Unmute) '; Needs = 3 } }
            else { Write-NotJudged "$Case`: KD-484, lane 2, a real PC: the sound sign, this machine has no sound" }
        }
        foreach ($name in 'a-no-name', 'b-name', 'c-name-low') {
            $when = "$Case-$name"
            Hide-DockHere
            # Between the clock's tile and the rim, where only the bar is.
            $low = [pscustomobject]@{ Left = $script:clockAt.Left; Top = $script:clockAt.Bottom + [int](2 * $scale); Width = $script:clockAt.Right - $script:clockAt.Left; Height = 0 }
            $there = $true
            if ($name -eq 'a-no-name') { Set-Icons }
            elseif ($name -eq 'b-name') { Set-Icons $x $y; $there = Test-NameThere $when $script:clockAt 'KD-484' }
            # The second line, 15 under the first, in the middle of that.
            else { Set-Icons $x ($script:clockAt.Bottom + [int](5 * $scale) - [int](15 * $scale)); $there = $script:iconAt -eq 'there' }
            $under = Get-ScreenBitmap $low.Left $low.Top $low.Width ([int](7 * $scale))
            $was = [math]::Round([KaleoCi.DesktopIcons]::Rows($under, [int](2 * $scale)), 2)
            $under.Dispose()
            Show-DockHere
            $glass = Get-DockGlassRect
            $low.Height = $glass.Bottom - [int][math]::Ceiling(2 * $scale) - $low.Top
            Save-Band $when
            # Start, search, ..., the clock.
            $tiles = @(Get-Tiles)
            $said = Format-Patches $tiles
            $tiled = @($tiles | Where-Object { $_ -ge 0 })
            if ($tiles.Count -lt 3) {
                Assert ($Wanted -in 'none', 'any' -and $name -eq 'a-no-name') "$when`: the core says what stands behind each text ($said)"
            } elseif ($Wanted -eq 'none') {
                Assert ($tiled.Count -eq 0) "$when`: every text reads on the bare glass and none has a tile ($said)"
            } else {
                Assert ($tiles[0] -eq -1) "$when`: Start has none ($said)"
                if ($Wanted -eq 'all') { Assert ($tiled.Count -eq $tiles.Count - 1) "$when`: all others have one ($said)" }
                if ($Wanted -eq 'half') { Assert ($tiles[1] -eq -1) "$when`: search reads there and has none ($said)" }
                if ($Wanted -ne 'any') { Assert ((Get-PatchAt $tiles $script:clockAt) -ge 0) "$when`: the clock has one ($said)" }
                if ($tiled.Count) { Assert (@($tiled | Select-Object -Unique).Count -eq 1 -and $tiled[0] -le 60) "$when`: they are one look and none a thick one, 60 percent denser at most ($said)" }
            }
            $last = Get-PatchAt (Get-Patches) $script:clockAt
            if ($name -eq 'a-no-name') { Assert ($last -eq 0) "$when`: nothing is covered where nothing lies ($last percent)" }
            else { Assert ($last -eq 100) "$when`: the name behind the clock is covered ($last percent)" }
            foreach ($sign in $signs) {
                $rect = Get-NamedRect $sign.Name
                if ($null -eq $rect) { Write-NotJudged "$when`: KD-484, lane 2, the next run of this job: the check itself, $($sign.What) was not in the dock"; continue }
                # The sign alone, without the rim of its tile.
                $x0, $y0 = Get-Middle $rect
                $around = [int](0.33 * [math]::Min($rect.Right - $rect.Left, $rect.Bottom - $rect.Top))
                $beside = if ($sign.Whole) { [int](($rect.Right - $rect.Left) / 2 - 10 * $scale) } else { $around }
                $bitmap = Get-ScreenBitmap ($x0 - $beside) ($y0 - $around) (2 * $beside) (2 * $around)
                $is = [math]::Round([KaleoCi.DesktopIcons]::Sign($bitmap, $Tone -eq 'Dark', [int][math]::Round(1.2 * $scale), [int][math]::Round(3.2 * $scale)), 2)
                $close = [math]::Round([KaleoCi.DesktopIcons]::Sign($bitmap, $Tone -eq 'Dark', 0, [int][math]::Round(1.6 * $scale)), 2)
                $bitmap.Dispose()
                Assert ($is -ge $sign.Needs) "$when, $Tone, $($sign.What) with nothing behind it: $is to 1 ($($sign.Needs) or more; $close right at its strokes)"
            }
            $clock = Get-Clock
            if ($dateWidth -ge 0) {
                $dateFrom = $clock.Right - $dateWidth
                Test-DateHere $when $Tone ([pscustomobject]@{ Left = $dateFrom; Top = $clock.Top; Right = $clock.Right; Bottom = $clock.Bottom }) ($name -ne 'a-no-name' -and $there)
                $clock.Right = $dateFrom
            }
            $now = Read-Text $clock $Tone
            Assert ($now.Text -ge 4.5) "$when, $Tone, the clock: $($now.Text) to 1 (4.5 or more)"
            if ($name -ne 'a-no-name' -and $there) { Assert ($now.Behind -le 1.3) "$when, $Tone, the name behind the clock: $($now.Behind) to 1 (1.3 at most)" }
            if ($name -eq 'c-name-low') {
                $under = Get-ScreenBitmap $low.Left $low.Top $low.Width $low.Height
                $rest = [math]::Round([KaleoCi.DesktopIcons]::Rows($under, [int](2 * $scale)), 2)
                $under.Dispose()
                # No text of the dock stands there. The rule is for what lies
                # behind its letters, judged right above (KD Tester, 27 December).
                Write-Host "  the name's second line in the bar under the clock, no verdict: $rest to 1, $was before the dock came; the icon stands $($script:iconAt)"
            }
        }
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally { $script:scaleHere = 0 }
}

# A name under the clock on a dock of size S or L.
function Test-OtherSize([string]$Case, [string]$Tone, [string]$Size) {
    try {
        Find-ClockHere
        Test-DockSize $Case $Size
        $playing = Get-NamedRect '^Nothing playing'
        if ($null -eq $playing) { $playing = Get-NamedRect '^More widgets' }
        if ($null -eq $playing) { throw 'no widget was found in the dock' }
        $x, $y = Get-Middle $script:clockAt
        Test-IconBehind $Case $Tone $x $y 'clock' $script:clockAt 4.5 100 $playing
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    }
}

# All of it on one wallpaper, on which the dock is $Tone.
function Test-Patches([string]$Name, [string]$Tone) {
    $other = if ($Tone -eq 'Light') { 'Dark' } else { 'Light' }
    $paper, $ink = if ($Tone -eq 'Light') { '#FAFAF8', '#1C1C20' } else { '#18181C', '#ECECF0' }
    try {
        Hide-DockHere
        Set-Icons
        Show-DockHere
        $clock = Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. '
        $search = Get-NamedRect '^Search$'
        $playing = Get-NamedRect '^Nothing playing'
        if ($null -eq $clock -or $null -eq $search -or $null -eq $playing) { throw 'the clock, the search button or the Now playing tile was not found in the dock' }
    } catch {
        Assert $false "patch-$Name`: $($_.Exception.Message)"
        return
    }
    $middle = { param($rect) [int](($rect.Left + $rect.Right) / 2); [int](($rect.Top + $rect.Bottom) / 2) }
    $x, $y = & $middle $clock
    Test-IconBehind "patch-$Name-clock" $Tone $x $y 'clock' $clock 4.5 100 $playing
    Test-IconBehind "patch-$Name-picture" $Tone $x $y 'clock' $clock 4.5 $(if ($Tone -eq 'Dark') { 60 } else { 0 }) $playing -Picture
    $x, $y = & $middle $search
    Test-IconBehind "patch-$Name-search" $Tone $x $y 'search' $search 3 100 $playing
    # The apps begin right of the search button; the name is 76 DIP at most.
    Test-IconBehind "patch-$Name-apps" $Tone ($x + [int](90 * (Get-ScaleHere))) $y 'none' $null 0 100 $playing
    Test-HalfWindow "patch-$Name-half" $paper $ink $Tone $Tone $clock
    if ($Name -like 'flat*') { Test-PageTurns "patch-$Name-turns" $paper $ink $Tone $clock }
    Write-Host "  (the other tone, $other, is on the other wallpaper)"
    Hide-DockHere
}
