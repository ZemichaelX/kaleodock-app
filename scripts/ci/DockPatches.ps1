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
#   every text has one, in one change. The window closes, with the dock at
#   rest: at once the clock alone;
# - a window whose page turns from light to dark at a key (dark to light on
#   the dark wallpaper): the patches take the bar's new colour, filmed;
# - a wallpaper light on one side of the clock's middle and dark on the
#   other, with a name under it: it reads on both halves;
# - the wallpaper changes while the dock shows over a name, set by another
#   program and by a Scene of Kaleo's: the patch has the new bar's colour;
# - the icon is moved away and back, renamed and deleted: the patch goes
#   with the name and none stays behind;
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
# 1.3:1. Where the name wasn't strong there before the dock came, the check
# has nothing to judge and says so.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
public static class DesktopIcons {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string kind, string title);
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr GetWindowLongPtrW(IntPtr hwnd, int index);
    [DllImport("user32.dll")] static extern IntPtr SetWindowLongPtrW(IntPtr hwnd, int index, IntPtr value);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    static long style, more;
    static IntPtr List() {
        foreach (string kind in new[] { "Progman", "WorkerW" })
            for (IntPtr top = FindWindowExW(IntPtr.Zero, IntPtr.Zero, kind, null); top != IntPtr.Zero; top = FindWindowExW(IntPtr.Zero, top, kind, null)) {
                IntPtr view = FindWindowExW(top, IntPtr.Zero, "SHELLDLL_DefView", null);
                if (view != IntPtr.Zero) return FindWindowExW(view, IntPtr.Zero, "SysListView32", null);
            }
        return IntPtr.Zero;
    }
    public static int Count() { return (int)SendMessageW(List(), 0x1004, IntPtr.Zero, IntPtr.Zero); }
    // "Auto arrange icons" and "Align icons to grid" off, for this check.
    public static void Loosen() {
        IntPtr list = List();
        style = (long)GetWindowLongPtrW(list, -16);
        more = (long)SendMessageW(list, 0x1037, IntPtr.Zero, IntPtr.Zero);
        SetWindowLongPtrW(list, -16, new IntPtr(style & ~0x100L));
        SendMessageW(list, 0x1036, new IntPtr(0x80000), IntPtr.Zero);
    }
    public static void PutBack() {
        IntPtr list = List();
        SetWindowLongPtrW(list, -16, new IntPtr(style));
        SendMessageW(list, 0x1036, new IntPtr(0x80000), new IntPtr(more & 0x80000L));
    }
    // An icon's position is the corner of its picture.
    public static void Place(int nth, int x, int y) {
        SendMessageW(List(), 0x100F, new IntPtr(nth), new IntPtr((y << 16) | (x & 0xFFFF)));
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
'@ -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Collections, System.Threading.Thread

# Set by Test-PickedTone where the scale was changed while this process runs:
# Get-DisplayScale knows the one it was started at.
$script:scaleHere = 0
function Get-ScaleHere { if ($script:scaleHere) { $script:scaleHere } else { Get-DisplayScale } }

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

# Every icon in the upper left of the desktop, and one of them with the
# middle of its name (or of its picture) at a place on the screen.
function Set-Icons([int]$X = -1, [int]$Y = -1, [switch]$Picture) {
    $scale = Get-ScaleHere
    $count = [KaleoCi.DesktopIcons]::Count()
    for ($n = 0; $n -lt $count; $n++) {
        [KaleoCi.DesktopIcons]::Place($n, [int]((40 + 90 * ($n % 8)) * $scale), [int]((30 + 110 * [math]::Floor($n / 8)) * $scale))
    }
    if ($X -ge 0 -and $count -gt 0) {
        # 48 DIP of picture, 4 to the name, and two lines of 15.
        $up = if ($Picture) { 24 } else { 67 }
        [KaleoCi.DesktopIcons]::Place($count - 1, [int]($X - 24 * $scale), [int]($Y - $up * $scale))
    }
    Start-Sleep -Milliseconds 900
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
function Format-Patches($Patches) { "[$($Patches -join ' ')]" }

# A text in $Rect as the screen shows it now, or as Save-Band kept it.
function Read-Text($Rect, [string]$Tone, [string]$Band = '') {
    $scale = Get-ScaleHere
    $w = $Rect.Right - $Rect.Left; $h = $Rect.Bottom - $Rect.Top
    if ($Band) {
        $whole = [Drawing.Bitmap]::FromFile((Join-Path $OutDir "$Band.png"))
        $bitmap = New-Object Drawing.Bitmap $w, $h
        $g = [Drawing.Graphics]::FromImage($bitmap)
        try {
            $g.DrawImage($whole, (New-Object Drawing.Rectangle 0, 0, $w, $h), (New-Object Drawing.Rectangle $Rect.Left, ($Rect.Top - ([KaleoCi.Native]::GetSystemMetrics(1) - 140)), $w, $h), [Drawing.GraphicsUnit]::Pixel)
        } finally { $g.Dispose(); $whole.Dispose() }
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
# the text on it, 'second' (search, after Start), 'last' (the clock) or
# 'none'; $Strength of its patch.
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
        $was = if ($Rect) { Read-Text $Rect $Tone "$Case-a-behind" } else { $null }
        Show-DockHere
        Save-Band "$Case-b-dock"
        $patches = Get-Patches
        # A name under search reaches under Start beside it.
        $from = if ($Which -eq 'second') { 1 } else { 0 }
        $there = @($patches | Select-Object -Skip $from | Where-Object { $_ -gt 0 })
        if ($Which -eq 'none') {
            Assert ($there.Count -eq 0) "$Case`: no text lies on the icon and none has a patch ($(Format-Patches $patches))"
        } else {
            $mine = if ($patches.Count -eq 0) { 0 } elseif ($Which -eq 'second') { $patches[1] } else { $patches[$patches.Count - 1] }
            if ($Strength) {
                Assert ($there.Count -eq 1 -and $mine -eq $Strength) "$Case`: the text on it alone has a patch, $Strength percent ($(Format-Patches $patches))"
            } else {
                Assert ($there.Count -eq 0) "$Case`: the text reads on the picture as it is and has no patch ($(Format-Patches $patches))"
            }
            if (-not $Picture -and $was.Behind -lt 3) {
                Write-NotJudged "$Case`: KD-479, lane 2, the next run of this job: the check itself, no name was strong there before the dock came ($($was.Behind) to 1)"
            } else {
                $now = Read-Text $Rect $Tone
                Assert ($now.Text -ge $Needs) "$Case`: it has $($now.Text) to 1 on the screen ($Needs or more)"
                if (-not $Picture) { Assert ($now.Behind -le 1.3) "$Case`: the name had $($was.Behind) to 1 there and stands out by $($now.Behind) to 1 behind it (1.3 at most)" }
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
        Set-Icons ([int](($Clock.Left + $Clock.Right) / 2)) ([int](($Clock.Top + $Clock.Bottom) / 2))
        Show-DockHere
        $window = Open-ColourWindow $Colour $Ink -Box "0,$($height - 400),$([int]($width / 2)),400"
        # It is read once it stands still, and once more for one that draws late.
        Start-Sleep -Milliseconds 2500
        Save-Band "$Case-a-window"
        $patches = Get-Patches
        Assert ($patches.Count -ge 5 -and @($patches | Where-Object { $_ -ne 100 }).Count -eq 0) "$Case`: a window over half of the dock, and every text has a patch ($(Format-Patches $patches))"
        $now = Read-Text $Clock $Tone
        Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case`: the clock, beside the window on a name: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        $gone = [Diagnostics.Stopwatch]::StartNew()
        $window | Stop-Process -Force
        while (@(Get-Patches | Where-Object { $_ -gt 0 }).Count -ne 1 -and $gone.ElapsedMilliseconds -lt 4000) { Start-Sleep -Milliseconds 40 }
        $ms = $gone.ElapsedMilliseconds
        Start-Sleep -Milliseconds 500
        Save-Band "$Case-b-window-gone"
        $patches = Get-Patches
        Assert ($ms -lt 1000 -and $patches[$patches.Count - 1] -eq 100) "$Case`: the window closes and the clock alone, on the name, has one, after $ms ms ($(Format-Patches $patches))"
        $now = Read-Text $Clock $Before
        Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case`: the clock then: $($now.Text) to 1, $($now.Behind) to 1 behind it"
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
        Save-Band "$Case-a-before"
        $glass = Get-DockGlassRect
        $look = Get-LoggedLook
        $film = New-Object Drawing.Bitmap 420, (24 * 70)
        $g = [Drawing.Graphics]::FromImage($film)
        $grounds = @(); $times = @(); $bars = @()
        $clockwork = [Diagnostics.Stopwatch]::StartNew()
        [KaleoCi.DesktopIcons]::PressPageDown()
        foreach ($n in 0..23) {
            $frame = Get-ScreenBitmap ($Clock.Right - 400) ($glass.Top + 2) 420 70
            $times += $clockwork.ElapsedMilliseconds
            $g.DrawImage($frame, 0, $n * 70)
            $frame.Dispose()
            $grounds += (Read-Text $Clock $Tone).Ground
            $margin = Get-ScreenBitmap ($glass.Left + 30) ($glass.Top + 3) ($glass.Right - $glass.Left - 60) 5
            $bars += [KaleoCi.DesktopIcons]::Middle($margin)
            $margin.Dispose()
            Start-Sleep -Milliseconds 60
        }
        $g.Dispose()
        $film.Save((Join-Path $OutDir "$Case-b-film.png"), [Drawing.Imaging.ImageFormat]::Png)
        $film.Dispose()
        Start-Sleep -Milliseconds 800
        Save-Band "$Case-c-after"
        $turned = [KaleoCi.DesktopIcons]::Between($bars[0], $bars[23])
        if ($turned -lt 1.5) {
            Write-NotJudged "$Case`: KD-479, lane 2, the next run of this job: the check itself, the page did not turn ($([math]::Round($turned, 2)) to 1)"
            return
        }
        $match = 0..23 | Where-Object { [KaleoCi.DesktopIcons]::Between($grounds[$_], $bars[$_]) -gt 1.3 }
        $late = if ($match) { $times[@($match)[-1]] } else { 0 }
        Assert ([KaleoCi.DesktopIcons]::Between($grounds[23], $bars[23]) -le 1.3) "$Case`: the patch behind the clock has the bar's colour again ($([math]::Round([KaleoCi.DesktopIcons]::Between($grounds[23], $bars[23]), 2)) to 1, 1.3 at most), $late ms after the key"
        # From one colour to the next and never back: a flicker goes back.
        $way = [math]::Sign($grounds[23] - $grounds[0])
        $back = 1..23 | Where-Object { ($grounds[$_ - 1] - $grounds[$_]) * $way -gt 0.01 }
        Assert (-not $back) "$Case`: in one move, without a step back in 24 pictures"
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

# The clock alone has a patch, or none has one.
function Test-ClockAlone([string]$What, $Patches, [bool]$Has = $true) {
    $Patches = @($Patches)
    $there = @($Patches | Where-Object { $_ -gt 0 })
    if ($Has) { Assert ($there.Count -eq 1 -and $Patches[-1] -eq 100) "$What`: the clock alone has a patch ($(Format-Patches $Patches))" }
    else { Assert ($there.Count -eq 0) "$What`: none stays behind ($(Format-Patches $Patches))" }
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
        Set-Icons $x $y
        Save-Band "$Case-b-name"
        $was = Read-Text $clock $tone "$Case-b-name"
        Show-DockHere
        Save-Band "$Case-c-dock"
        Test-ClockAlone $Case (Get-Patches)
        foreach ($half in $halves.Keys) {
            $now = Read-Text $halves[$half] $tone
            Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case, $tone, the $half half of the clock on a name: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        }
        if ($was.Behind -lt 3) { Write-NotJudged "$Case`: KD-479, lane 2, the next run of this job: the check itself, no halves and no name were strong there ($($was.Behind) to 1)" }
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
        Show-DockHere
        Test-ClockAlone "$Case, before" (Get-Patches)
        Save-Band "$Case-a-before"
        $before = (Get-LoggedLook).Tone
        if ($before -eq $Tone) { Write-NotJudged "$Case`: KD-479, lane 2, the next run of this job: the check itself, the dock was $Tone already" }
        $clockwork = [Diagnostics.Stopwatch]::StartNew()
        & $Change
        while ((Get-LoggedLook).Tone -ne $Tone -and $clockwork.ElapsedMilliseconds -lt 8000) { Start-Sleep -Milliseconds 50 }
        $ms = $clockwork.ElapsedMilliseconds
        Start-Sleep -Milliseconds 1500
        Save-Band "$Case-b-after"
        Assert ((Get-LoggedLook).Tone -eq $Tone) "$Case`: the dock is $Tone on the new one, after $ms ms"
        Test-ClockAlone "$Case, after" (Get-Patches)
        $clock = Get-Clock
        $now = Read-Text $clock $Tone
        Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case`: the clock on the name: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        $glass = Get-DockGlassRect
        $margin = Get-ScreenBitmap $clock.Left ($glass.Top + 3) ($clock.Right - $clock.Left) 5
        $apart = [KaleoCi.DesktopIcons]::Between($now.Ground, [KaleoCi.DesktopIcons]::Middle($margin))
        $margin.Dispose()
        Assert ($apart -le 1.3) "$Case`: the patch has the colour of the bar above it ($([math]::Round($apart, 2)) to 1, 1.3 at most)"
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
        $count = [KaleoCi.DesktopIcons]::Count()
        Set-Content -Path $file -Value 'A file for the dock check.'
        Wait-Until -TimeoutMs 10000 -What 'its icon on the desktop' -Condition { [KaleoCi.DesktopIcons]::Count() -gt $count } | Out-Null
        Hide-DockHere
        Set-Icons
        Show-DockHere
        Test-ClockAlone "$Case, no icon there" (Get-Patches) $false
        $clock = Get-Clock
        $x, $y = Get-Middle $clock
        $bare = Read-Text $clock $Tone
        Set-Icons $x $y
        $ms = & $wait $true
        Save-Band "$Case-a-moved-there"
        Test-ClockAlone "$Case, moved under the clock, $ms ms after it stood there" (Get-Patches)
        $now = Read-Text $clock $Tone
        Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case, moved there: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        Set-Icons
        $ms = & $wait $false
        Save-Band "$Case-b-moved-away"
        Test-ClockAlone "$Case, moved away, $ms ms after it stood elsewhere" (Get-Patches) $false
        $now = Read-Text $clock $Tone
        $apart = [KaleoCi.DesktopIcons]::Between($now.Ground, $bare.Ground)
        Assert ($apart -le 1.02) "$Case, moved away: the clock's ground is as before ($([math]::Round($apart, 3)) to 1 apart, 1.02 at most)"
        Set-Icons $x $y
        [void](& $wait $true)
        Rename-Item -LiteralPath $file -NewName (Split-Path $new -Leaf)
        Start-Sleep -Seconds 3
        Save-Band "$Case-c-renamed"
        Test-ClockAlone "$Case, renamed" (Get-Patches)
        $now = Read-Text $clock $Tone
        Assert ($now.Text -ge 4.5 -and $now.Behind -le 1.3) "$Case, renamed: $($now.Text) to 1, $($now.Behind) to 1 behind it"
        Hide-DockHere
        Save-Band "$Case-d-renamed-name"
        $was = Read-Text $clock $Tone "$Case-d-renamed-name"
        if ($was.Behind -lt 3) { Write-NotJudged "$Case, renamed: KD-479, lane 2, the next run of this job: the check itself, the new name was not strong there ($($was.Behind) to 1)" }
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

# KD-484: a tone picked by hand against the wallpaper. What is too faint on
# the bare glass stands on a tile, as strong as it takes and no more. $Wanted:
# 'all'; 'half', where search is on the part of the wallpaper that goes with
# the tone, reads there and has none; 'none', as on Auto; or 'any', where only
# what can be read counts. Each with no name there, with one behind the clock,
# and with one whose second line lies in the bar under it.
function Test-PickedTone([string]$Case, [string]$Tone, [string]$Wanted = 'all', [double]$At = 0, [string]$Size = 'M') {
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
        foreach ($name in 'a-no-name', 'b-name', 'c-name-low') {
            $when = "$Case-$name"
            Hide-DockHere
            # Between the clock's tile and the rim, where only the bar is.
            $low = [pscustomobject]@{ Left = $script:clockAt.Left; Top = $script:clockAt.Bottom + [int](2 * $scale); Width = $script:clockAt.Right - $script:clockAt.Left; Height = 0 }
            if ($name -eq 'a-no-name') { Set-Icons }
            elseif ($name -eq 'b-name') { Set-Icons $x $y }
            else { Set-Icons $x ($y + [int](($script:clockAt.Bottom - $script:clockAt.Top) * 0.35)) }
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
            $there = @($tiles | Where-Object { $_ -ge 0 })
            if ($tiles.Count -lt 3) {
                Assert ($Wanted -in 'none', 'any' -and $name -eq 'a-no-name') "$when`: the core says what stands behind each text ($said)"
            } elseif ($Wanted -eq 'none') {
                Assert ($there.Count -eq 0) "$when`: every text reads on the bare glass and none has a tile ($said)"
            } else {
                Assert ($tiles[0] -eq -1) "$when`: Start has none ($said)"
                if ($Wanted -eq 'all') { Assert ($there.Count -eq $tiles.Count - 1) "$when`: all others have one ($said)" }
                if ($Wanted -eq 'half') { Assert ($tiles[1] -eq -1) "$when`: search reads there and has none ($said)" }
                if ($Wanted -ne 'any') { Assert ($tiles[$tiles.Count - 1] -ge 0) "$when`: the clock has one ($said)" }
                if ($there.Count) { Assert (@($there | Select-Object -Unique).Count -eq 1 -and $there[0] -le 60) "$when`: they are one look and none a thick one, 60 percent denser at most ($said)" }
            }
            $last = if ($tiles.Count) { @(Get-Patches)[-1] } else { 0 }
            if ($name -eq 'a-no-name') { Assert ($last -eq 0) "$when`: nothing is covered where nothing lies ($last percent)" }
            else { Assert ($last -eq 100) "$when`: the name behind the clock is covered ($last percent)" }
            foreach ($sign in @(
                    @{ What = 'the search sign'; Name = '^Search$'; Needs = 3 }
                    @{ What = 'the arrow'; Name = '^Show hidden icons$'; Needs = 3 }
                    @{ What = 'the input language'; Name = '^Keyboard: '; Needs = 4.5 })) {
                $rect = Get-NamedRect $sign.Name
                if ($null -eq $rect) { Write-NotJudged "$when`: KD-484, lane 2, the next run of this job: the check itself, $($sign.What) was not in the dock"; continue }
                # The sign alone, without the rim of its tile.
                $x0, $y0 = Get-Middle $rect
                $around = [int](0.33 * [math]::Min($rect.Right - $rect.Left, $rect.Bottom - $rect.Top))
                $bitmap = Get-ScreenBitmap ($x0 - $around) ($y0 - $around) (2 * $around) (2 * $around)
                $is = [math]::Round([KaleoCi.DesktopIcons]::Sign($bitmap, $Tone -eq 'Dark', [int][math]::Round(1.2 * $scale), [int][math]::Round(3.2 * $scale)), 2)
                $close = [math]::Round([KaleoCi.DesktopIcons]::Sign($bitmap, $Tone -eq 'Dark', 0, [int][math]::Round(1.6 * $scale)), 2)
                $bitmap.Dispose()
                Assert ($is -ge $sign.Needs) "$when, $Tone, $($sign.What) with nothing behind it: $is to 1 ($($sign.Needs) or more; $close right at its strokes)"
            }
            $now = Read-Text (Get-Clock) $Tone
            Assert ($now.Text -ge 4.5) "$when, $Tone, the clock: $($now.Text) to 1 (4.5 or more)"
            if ($name -ne 'a-no-name') { Assert ($now.Behind -le 1.3) "$when, $Tone, the name behind the clock: $($now.Behind) to 1 (1.3 at most)" }
            if ($name -eq 'c-name-low') {
                $under = Get-ScreenBitmap $low.Left $low.Top $low.Width $low.Height
                $rest = [math]::Round([KaleoCi.DesktopIcons]::Rows($under, [int](2 * $scale)), 2)
                $under.Dispose()
                if ($was -lt 3) { Write-NotJudged "$when`: KD-484, lane 2, the next run of this job: the check itself, no line of the name was strong under the clock before the dock came ($was to 1)" }
                else { Assert ($rest -le 1.3) "$when, $Tone, the name's second line in the bar under the clock: $rest to 1, $was before the dock came (1.3 at most)" }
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
        Test-IconBehind $Case $Tone $x $y 'last' $script:clockAt 4.5 100 $playing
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
    Test-IconBehind "patch-$Name-clock" $Tone $x $y 'last' $clock 4.5 100 $playing
    Test-IconBehind "patch-$Name-picture" $Tone $x $y 'last' $clock 4.5 $(if ($Tone -eq 'Dark') { 60 } else { 0 }) $playing -Picture
    $x, $y = & $middle $search
    Test-IconBehind "patch-$Name-search" $Tone $x $y 'second' $search 3 100 $playing
    # The apps begin right of the search button; the name is 76 DIP at most.
    Test-IconBehind "patch-$Name-apps" $Tone ($x + [int](90 * (Get-ScaleHere))) $y 'none' $null 0 100 $playing
    Test-HalfWindow "patch-$Name-half" $paper $ink $Tone $Tone $clock
    if ($Name -like 'flat*') { Test-PageTurns "patch-$Name-turns" $paper $ink $Tone $clock }
    Write-Host "  (the other tone, $other, is on the other wallpaper)"
    Hide-DockHere
}
