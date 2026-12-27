# KD-441 (docs/island-hover.md, "Tone"): the Island keeps its look while it
# is open, and takes a new one with a new wallpaper.
#
# On the owner's PC, over the bare desktop with a dark Scene, it opened dark
# and turned into a nearly solid light card a moment after it was open: the
# strip it could still read, under its lower edge, ran through the names of
# the desktop's icons. And after a change of Scene it kept the look of the
# Scene before. With the test build's own timer in the Island:
#
# 1. A dark wallpaper with icons under the Island. The pointer opens it ten
#    times: no look told is Light, the open card is dark on the screen, and
#    the glass stays clear: 30 percent at most closed, 60 open (KD-443).
# 2. The Scene changes ten times between a pale and a dark picture, with
#    nothing else moved: each time the Island's look follows.
# 3. A dark window under it, then a light one over that while the Island is
#    open: it stays Dark with the glass that reads over anything and lets no
#    words through (KD-446), and turns Light once it has closed.
#
# 4. A window the taskbar doesn't show comes under it (KD-496), as a dialog,
#    a floating panel or a small video is: over a dark wallpaper a light one,
#    over a pale one a dark one. The closed Island takes the look for it, its
#    text reads on the screen at 4.5 to 1, and once the window is gone it is
#    clear again: also for one that never came to the front, and for one that
#    closes while another window is in front. Guards: under a clear overlay
#    the pointer goes through, and over a smaller window that is clear where
#    the Island stands (a gadget, a recorder's controls), it stays as on the
#    desktop.
# 5. Kaleo's own Settings, with no icon under the Island (KD-516), in Light on
#    a dark wallpaper and in Dark on a pale one: opened for the first time
#    after a start and under the Island before its page has drawn, dragged
#    away and back with the mouse, minimised, opened again and closed. Each
#    time the Island takes the look for what is under it now. And the license
#    window. How many events of Kaleo's own windows reach the watch in a
#    minute of use is counted, and that its own looks bring none.
#
# On a build without the change (a6c0bf9f) the first three fail; on aae92bc8
# the fourth does; on 922ede1a the fifth: Settings was taken for a part of
# the dock and no word of it was heard.
#
# A case that can't be judged here says NOT JUDGED, never ok; the last line
# counts them.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'island-look')
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\SettingsWindow.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Walls.cs')
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
public static class Icons {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string name, string title);
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr hwnd, int index);
    [DllImport("user32.dll")] static extern int SetWindowLongW(IntPtr hwnd, int index, int value);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    // The list of icons on the desktop: under Progman, or under one of the
    // WorkerW windows once Windows has drawn a wallpaper's fade.
    public static IntPtr List() {
        foreach (var name in new[] { "Progman", "WorkerW" }) {
            var top = IntPtr.Zero;
            while ((top = FindWindowExW(IntPtr.Zero, top, name, null)) != IntPtr.Zero) {
                var view = FindWindowExW(top, IntPtr.Zero, "SHELLDLL_DefView", null);
                if (view == IntPtr.Zero) continue;
                var list = FindWindowExW(view, IntPtr.Zero, "SysListView32", null);
                if (list != IntPtr.Zero) return list;
            }
        }
        return IntPtr.Zero;
    }
    public static int Count(IntPtr list) { return (int)SendMessageW(list, 0x1004, IntPtr.Zero, IntPtr.Zero); }
    // Neither arranged by themselves nor to a grid. Gives the style there was.
    public static int LetLie(IntPtr list) {
        int was = GetWindowLongW(list, -16);
        SetWindowLongW(list, -16, was & ~0x0100);
        SendMessageW(list, 0x1036, (IntPtr)0x80000, IntPtr.Zero);
        return was;
    }
    public static void Restore(IntPtr list, int style) { SetWindowLongW(list, -16, style); }
    public static void Move(IntPtr list, int item, int x, int y) {
        SendMessageW(list, 0x100F, (IntPtr)item, (IntPtr)((y << 16) | (x & 0xFFFF)));
    }
}
}
'@

$script:passed = 0
$script:failures = [System.Collections.Generic.List[string]]::new()
$script:notJudged = [System.Collections.Generic.List[string]]::new()
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What"; $script:passed++ } else { Write-Host "  FAIL $What"; $script:failures.Add($What) }
}
function Write-NotJudged([string]$What) {
    Write-Host "  NOT JUDGED: $What"
    $script:notJudged.Add($What)
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$width = [KaleoCi.Native]::GetSystemMetrics(0)
$middle = [int]($width / 2)
$scale = Get-DisplayScale
# The place the Island opens to, and a little around it.
function Save-Place([string]$Name) {
    $bitmap = Get-ScreenBitmap ($middle - [int](240 * $scale)) 0 ([int](480 * $scale)) ([int](460 * $scale))
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
}
function Write-Shots {
    Get-ChildItem $OutDir -Filter '*.png' | Sort-Object Name | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName))
        $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) {
            Write-Host "KALEO_SHOT island-look-$($_.BaseName) $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))"
        }
    }
}
# How light each block of 16 px in a box of the screen is, 0 to 255.
function Get-Blocks([int]$Left, [int]$Top, [int]$Wide, [int]$High) {
    $across = [math]::Max(1, [int]($Wide / 16)); $down = [math]::Max(1, [int]($High / 16))
    $bitmap = Get-ScreenBitmap $Left $Top $Wide $High
    for ($y = 0; $y -lt $down; $y++) {
        for ($x = 0; $x -lt $across; $x++) {
            $sum = 0.0
            foreach ($i in 2, 6, 10, 14) {
                foreach ($j in 2, 6, 10, 14) {
                    $c = $bitmap.GetPixel([math]::Min($Wide - 1, $x * 16 + $i), [math]::Min($High - 1, $y * 16 + $j))
                    $sum += 0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B
                }
            }
            $sum / 16
        }
    }
    $bitmap.Dispose()
}

function Send-Cue([string]$Name) {
    $script:cue = $null
    Wait-Until -TimeoutMs 5000 -What "the bench cue $Name" -Condition {
        try { $script:cue = [Threading.EventWaitHandle]::OpenExisting("Local\$Name"); $true } catch { $false }
    } | Out-Null
    try { [void]$script:cue.Set() } finally { $script:cue.Dispose() }
}
function Send-SceneKey([int]$Number) {
    $key = [byte](0x30 + $Number)
    [KaleoCi.Icons]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Icons]::keybd_event($key, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 30
    [KaleoCi.Icons]::keybd_event($key, 0, 2, [UIntPtr]::Zero)
    [KaleoCi.Icons]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
}

# The looks the Island was told since $Offset, in order.
function Get-Looks([long]$Offset) {
    @([regex]::Matches([string](Read-LogSince $Offset), 'island: look dark=(true|false) guard=(\d+)(?: help=(\d+))?') | ForEach-Object {
            [pscustomobject]@{ Dark = $_.Groups[1].Value -eq 'true'; Guard = [int]$_.Groups[2].Value; Help = [int]"0$($_.Groups[3].Value)" }
        })
}
function Format-Looks($Looks) {
    if (-not @($Looks).Count) { return 'none' }
    return (@($Looks) | ForEach-Object { "$(if ($_.Dark) { 'Dark' } else { 'Light' }) $($_.Guard)$(if ($_.Help) { ", $($_.Help) help" })" }) -join ', '
}
# The surface at rest that was logged last since $Offset, or $null.
function Get-Surface([long]$Offset) {
    $found = [regex]::Matches([string](Read-LogSince $Offset), 'island: surface spans=\[(.*?)\] top=(-?\d+) bottom=(-?\d+)')
    if (-not $found.Count) { return $null }
    $one = $found[$found.Count - 1]
    $ends = [regex]::Matches($one.Groups[1].Value, '-?\d+') | ForEach-Object { [int]$_.Value } | Measure-Object -Minimum -Maximum
    return [pscustomobject]@{ Left = [int]$ends.Minimum; Right = [int]$ends.Maximum; Top = [int]$one.Groups[2].Value; Bottom = [int]$one.Groups[3].Value }
}
function Test-Open($Surface) { $null -ne $Surface -and $Surface.Bottom - $Surface.Top -gt 46 * $scale }
# The pointer goes to the pill and rests; gives the open surface or $null.
function Open-Island([long]$Offset) {
    Send-PointerTo ($middle - 30) ($script:pill.Top + [int](60 * $scale))
    Start-Sleep -Milliseconds 40
    Send-PointerTo $middle ($script:pill.Top + [int](22 * $scale))
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.ElapsedMilliseconds -lt 4000) {
        $surface = Get-Surface $Offset
        if (Test-Open $surface) { return $surface }
        Start-Sleep -Milliseconds 25
    }
    return $null
}
function Close-Island([long]$Offset) {
    Send-PointerTo 100 300
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.ElapsedMilliseconds -lt 5000) {
        $surface = Get-Surface $Offset
        if ($null -ne $surface -and -not (Test-Open $surface)) { return $true }
        Start-Sleep -Milliseconds 25
    }
    return $false
}
# How light the open card is on the screen: the middle one of its blocks,
# clear of its edge.
function Get-CardLight($Surface) {
    $edge = [int](12 * $scale)
    $blocks = @(Get-Blocks ($Surface.Left + $edge) ($Surface.Top + $edge) ($Surface.Right - $Surface.Left - 2 * $edge) ($Surface.Bottom - $Surface.Top - 2 * $edge) | Sort-Object)
    return [int]$blocks[[int]($blocks.Count / 2)]
}
function Open-Window([string]$Color, [string]$Title, [string[]]$More = @()) {
    $window = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList (@('-NoProfile', '-File', (Join-Path $PSScriptRoot 'ColourWindow.ps1'), '-Color', $Color, '-Title', "`"$Title`"") + $More)
    Wait-Until -TimeoutMs 20000 -What "the window '$Title'" -Condition {
        [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title) -ne [IntPtr]::Zero
    } | Out-Null
    return $window
}

# The look the Island has now: the last it was told since this start.
function Get-LastLook { @(Get-Looks $script:started)[-1] }
function Wait-Look([scriptblock]$Is, [int]$TimeoutMs = 4000) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        $look = Get-LastLook
        if ($null -ne $look -and (& $Is $look)) { break }
        Start-Sleep -Milliseconds 50
    } while ($watch.ElapsedMilliseconds -lt $TimeoutMs)
    # And it stays so.
    Start-Sleep -Milliseconds 900
    return Get-LastLook
}
function Get-Light($Colour) {
    $parts = foreach ($c in $Colour.R, $Colour.G, $Colour.B) { $x = $c / 255.0; if ($x -le 0.04045) { $x / 12.92 } else { [math]::Pow(($x + 0.055) / 1.055, 2.4) } }
    0.2126 * $parts[0] + 0.7152 * $parts[1] + 0.0722 * $parts[2]
}
# What the closed Island's text has over its glass, from the screen: the
# middle light of the pill is its glass, and what stands out most from that,
# but for the outermost half percent of its pixels, is its ink.
function Get-PillContrast {
    $on = Get-Surface $script:started
    $edge = [int](8 * $scale)
    $wide = $on.Right - $on.Left - 2 * $edge; $high = $on.Bottom - $on.Top - 2 * $edge
    $bitmap = Get-ScreenBitmap ($on.Left + $edge) ($on.Top + $edge) $wide $high
    $lights = for ($y = 0; $y -lt $high; $y++) { for ($x = 0; $x -lt $wide; $x++) { Get-Light $bitmap.GetPixel($x, $y) } }
    $bitmap.Dispose()
    $glass = @($lights | Sort-Object)[[int]($lights.Count / 2)]
    $each = @($lights | ForEach-Object { ([math]::Max($_, $glass) + 0.05) / ([math]::Min($_, $glass) + 0.05) } | Sort-Object -Descending)
    return [math]::Round($each[[int]($each.Count / 200)], 2)
}
# The Scene's picture is up, and the Island has the look for it.
function Set-ScenePicture($Scene) {
    $file = [KaleoCi.Walls]::File()
    if (-not $file -or (Split-Path $file -Leaf) -notlike "$($Scene.Name)-*") {
        Send-SceneKey $Scene.Key
        Wait-Until -TimeoutMs 15000 -What "$($Scene.Name)'s picture" -Condition {
            $file = [KaleoCi.Walls]::File()
            $file -and (Split-Path $file -Leaf) -like "$($Scene.Name)-*"
        } | Out-Null
        Start-Sleep -Milliseconds 2600
    }
}
function Close-Window($Window) {
    if ($Window -and -not $Window.HasExited) { $Window | Stop-Process -Force -ErrorAction SilentlyContinue; [void]$Window.WaitForExit(5000) }
}
# KD-496. $Scene: the picture on the desktop, as dark or pale as the window
# is not. -InFront: another window is in front when it closes.
function Test-NoButton([string]$Case, $Scene, [string]$Color, [string[]]$More = @(), [switch]$InFront) {
    Write-Host "  -- $Case"
    $one = $null; $other = $null
    $title = 'Kaleo CI small window'
    # How the Island is on the desktop: the picture's tone, and clear.
    $onDesktop = { param($look) $look.Dark -eq $Scene.Dark -and $look.Guard -le 30 }
    try {
        Set-ScenePicture $Scene
        $look = Wait-Look $onDesktop
        if (-not (& $onDesktop $look)) { throw "the check itself: on the desktop it has to be $(if ($Scene.Dark) { 'Dark' } else { 'Light' }) and clear before the window comes ($(Format-Looks $look))" }
        $box = "$($middle - [int](330 * $scale)),0,$([int](660 * $scale)),$([int](480 * $scale))"
        $before = [KaleoCi.Native]::GetForegroundWindow()
        $one = Open-Window $Color $title (@('-Box', $box, '-NoButton') + $More)
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
        Wait-Until -TimeoutMs 5000 -What 'the small window on the screen' -Condition { (Get-WindowAtPoint ($middle - [int](300 * $scale)) ([int](300 * $scale))) -eq $hwnd } | Out-Null
        if ($More -contains '-Behind' -and [KaleoCi.Native]::GetForegroundWindow() -ne $before) {
            Write-NotJudged "KD-496, lane 4, the next run of this job: $Case`: Windows brought it to the front"
        }
        $look = Wait-Look { param($look) $look.Dark -ne $Scene.Dark }
        $reads = Get-PillContrast
        Save-Place "4-$($Case -replace '[^a-z]+', '-')"
        Assert ($look.Dark -ne $Scene.Dark) "$Case`: the Island has the look for it ($(Format-Looks $look))"
        Assert ($reads -ge 4.5) "$Case`: on the screen its text stands out at $reads to 1 (4.5 at least)"
        if ($InFront) {
            $other = Open-Window '#808080' 'Kaleo CI window in front' @('-Box', "40,$([int](520 * $scale)),$([int](300 * $scale)),$([int](160 * $scale))")
            Wait-Until -TimeoutMs 5000 -What 'the other window in front' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI window in front') } | Out-Null
            Start-Sleep -Milliseconds 1200
        }
        Close-Window $one
        $look = Wait-Look $onDesktop
        Assert (& $onDesktop $look) "$Case`: it is gone and the Island is as on the desktop again ($(Format-Looks $look))"
        Save-Place "4-$($Case -replace '[^a-z]+', '-')-gone"
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        Close-Window $one
        Close-Window $other
        Start-Sleep -Milliseconds 800
    }
}
# A window with nothing to be seen where the Island stands: the Island has to
# stay as on the desktop, 30 % glass at most. $File and $More start it.
# -Under: then a light window comes under it and goes again. The one on top
# must not hide that.
function Test-SeeThrough([string]$Case, [string]$File, [string[]]$More, [string]$Title, [switch]$Under) {
    Write-Host "  -- $Case"
    $over = $null; $light = $null
    try {
        Set-ScenePicture $scenes[1]
        $before = Wait-Look { param($look) $look.Guard -le 30 }
        if ($null -eq $before -or $before.Guard -gt 30) { throw "the check itself: on the desktop it has to be clear before the window comes ($(Format-Looks $before))" }
        $at = Get-LogLength
        $over = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList (@('-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot $File)`"") + $More)
        Wait-Until -TimeoutMs 30000 -What 'the see-through window' -Condition { $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title); $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd) } | Out-Null
        Start-Sleep -Milliseconds 2500
        $r = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, $Title))
        $on = Get-Surface $script:started
        if ($r.Left -gt $on.Left -or $r.Right -lt $on.Right -or $r.Top -gt $on.Top -or $r.Bottom -lt $on.Bottom) { throw 'the check itself: the window has to lie under all of the Island, and does not' }
        $looks = @(Get-Looks $at)
        $island = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
        if (-not [KaleoCi.Native]::IsWindowVisible($island)) {
            Write-NotJudged "KD-496, lane 4, the next run of this job: the Island under $Case`: it was not on the screen"
        } else {
            Save-Place "4-$($Case -replace '[^a-z]+', '-')"
            Assert (@($looks | Where-Object { $_.Guard -gt 30 -or $_.Dark -ne $before.Dark }).Count -eq 0) "$Case`: the Island stays as on the desktop ($(Format-Looks $before), then $(Format-Looks $looks))"
            if ($Under) {
                $light = Open-Window '#F4F4F6' 'Kaleo CI light window'
                $look = Wait-Look { param($look) -not $look.Dark } 6000
                Save-Place "4-$($Case -replace '[^a-z]+', '-')-window-under-it"
                Assert (-not $look.Dark) "$Case`: a light window came under it and the Island is Light ($(Format-Looks $look))"
                Close-Window $light
                $look = Wait-Look { param($look) $look.Dark -eq $before.Dark -and $look.Guard -le 30 } 6000
                Assert ($look.Dark -eq $before.Dark -and $look.Guard -le 30) "$Case`: the window went and the Island is as on the desktop ($(Format-Looks $look))"
            }
        }
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        Close-Window $light
        Close-Window $over
        Start-Sleep -Milliseconds 800
    }
}
# KD-516. A minute as a person has it: names of icons, the dock's menu, the
# Island opened and closed. And twenty seconds with nothing done, while
# Settings lies under the Island: a look that set off an event of its own
# would come back every half second.
function Test-OwnEvents([switch]$AtRest) {
    $count = [KaleoCi.OwnEvents]::new($script:run.Process.Id)
    try {
        if ($count.Hooks -ne 8) { throw "the check itself: Windows gave $($count.Hooks) of 8 hooks" }
        $at = Get-LogLength
        $clock = [Diagnostics.Stopwatch]::StartNew()
        if ($AtRest) {
            Start-Sleep -Seconds 20
        } else {
            $dock = Get-DockGlassRect
            $row = [int](($dock.Top + $dock.Bottom) / 2)
            while ($clock.ElapsedMilliseconds -lt 60000) {
                for ($x = $dock.Left + [int](30 * $scale); $x -lt $dock.Right -and $clock.ElapsedMilliseconds -lt 60000; $x += [int](50 * $scale)) { Send-PointerTo $x $row; Start-Sleep -Milliseconds 600 }
                $empty = Get-DockEmptyPoint
                [void](Open-ContextMenu $empty.X $empty.Y)
                Start-Sleep -Milliseconds 500
                [KaleoCi.Icons]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero); [KaleoCi.Icons]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
                [void](Open-Island $at)
                [void](Close-Island $at)
            }
        }
        $what = if ($AtRest) { "in $([int]$clock.Elapsed.TotalSeconds) s at rest over Settings" } else { "in $([int]$clock.Elapsed.TotalSeconds) s of use" }
        Write-Host "  own events $what`: $($count.AlwaysHeard) reach the watch, and $($count.WhileFollowed) more only while Settings or the license window is followed"
        if ($AtRest) {
            $looks = @(Get-Looks $at)
            Assert ($count.AlwaysHeard -le 10) "$what Kaleo's own windows make no event for its watch again and again ($($count.AlwaysHeard), 10 at most)"
            Assert ($looks.Count -eq 0) "$what the Island keeps its look ($(Format-Looks $looks))"
        }
    } finally { $count.Stop() }
}
# The app started again with $Tone picked by hand, and the Island at rest.
function Start-InTone([string]$Tone) {
    if ($script:run) { Stop-Dock $bench $script:run.Process; $script:run = $null }
    $settings = Get-Content $settingsFile -Raw | ConvertFrom-Json
    $settings | Add-Member -NotePropertyName glass -NotePropertyValue ([pscustomobject]@{ style = 'clear'; tone = $Tone.ToLowerInvariant() }) -Force
    Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    $script:started = Get-LogLength
    $script:run = Start-Dock $bench 'renderer-limit,island-timer-cue'
    Start-Sleep -Seconds 3
    Send-Cue 'KaleoBench.IslandTimer'
    Wait-Until -TimeoutMs 15000 -What 'the Island at rest' -Condition { $null -ne (Get-Surface $script:started) } | Out-Null
    Start-Sleep -Milliseconds 1500
    $script:pill = Get-Surface $script:started
}
function Test-SettingsMoves([string]$Tone) {
    $dark = $Tone -eq 'Dark'
    $under = @($scenes | Where-Object { $_.Dark -ne $dark })[0]
    $case = "$Tone Settings over $($under.Name)"
    Write-Host "  -- $case"
    $away = [int](480 * $scale)
    $onDesktop = { param($look) $look.Dark -eq $dark -and $look.Guard -le 30 -and $look.Help -gt 0 }
    $overIt = { param($look) $look.Dark -eq $dark -and $look.Help -eq 0 }
    try {
        Start-InTone $Tone
        Set-ScenePicture $under
        Send-PointerTo 5 ([int](300 * $scale))
        $look = Wait-Look $onDesktop
        if (-not (& $onDesktop $look)) { throw "the check itself: $Tone against this wallpaper has to have help on the desktop, and has none ($(Format-Looks $look))" }
        if ($dark) { Test-OwnEvents }
        $steps = @(
            [pscustomobject]@{ Name = 'opened for the first time'; Over = $true; Do = {
                    $veiled = Open-SettingsVeiled
                    $ms = [regex]::Match([string](Read-LogSince $script:started), 'settings window: shown ms=\D*(\d+)').Groups[1].Value
                    Write-Host "  its page had drawn after $ms ms"
                    if (-not $veiled) { Write-NotJudged "KD-516, lane 4, the next run of this job: $Tone Settings under the Island before its page has drawn: it had drawn already" }
                } }
            [pscustomobject]@{ Name = 'dragged clear of it'; Over = $false; Do = { Move-SettingsTo $away } }
            [pscustomobject]@{ Name = 'dragged under it'; Over = $true; Do = { Move-SettingsTo 0 } }
            [pscustomobject]@{ Name = 'minimised'; Over = $false; Do = { Invoke-SettingsButton 'Minimise' } }
            [pscustomobject]@{ Name = 'opened again where it was'; Over = $true; Do = { [void](Open-Settings) } }
            [pscustomobject]@{ Name = 'closed'; Over = $false; Do = { Invoke-SettingsButton 'Close' } }
        )
        foreach ($step in $steps) {
            & $step.Do
            Send-PointerTo 5 ([int](300 * $scale))
            $want = if ($step.Over) { $overIt } else { $onDesktop }
            $look = Wait-Look $want
            Save-Place "5-$($Tone.ToLowerInvariant())-settings-$($step.Name -replace '[^a-z]+', '-')"
            if ($step.Over) {
                if ((Get-WindowAtPoint ($middle - [int](200 * $scale)) ([int](30 * $scale))) -ne (Get-SettingsWindow)) { throw 'the check itself: Settings has to lie under the Island, and does not' }
                if ((Test-SettingsDark) -ne $dark) { throw "the check itself: Settings has to be $Tone, and is not" }
                Assert (& $want $look) "$tone Settings $($step.Name): the Island has the look for it ($(Format-Looks $look))"
            } else {
                Assert (& $want $look) "$tone Settings $($step.Name): the Island is as on the bare desktop ($(Format-Looks $look))"
            }
            $reads = Get-PillContrast
            Assert ($reads -ge 4.5) "$tone Settings $($step.Name): the Island's text stands out at $reads to 1 (4.5 at least)"
            if ($dark -and $step.Name -eq 'dragged under it') { Test-OwnEvents -AtRest }
        }
    } catch {
        Assert $false "$case`: $($_.Exception.Message)"
    } finally {
        Close-OwnWindow 'Kaleo Dock settings'
        Start-Sleep -Milliseconds 800
    }
}
# The license window can't be dragged, and on a screen of this size it opens
# below the closed Island: the check puts it there.
function Test-LicenseWindow {
    Write-Host '  -- the license window'
    try {
        Set-ScenePicture $scenes[0]
        $hwnd = Open-FromDockMenu '.*[Ll]icense.*' 'Kaleo Dock license'
        $r = Get-WindowRect $hwnd
        $wide = $r.Right - $r.Left; $high = $r.Bottom - $r.Top
        [void][KaleoCi.Native]::MoveWindow($hwnd, $middle - [int]($wide / 2), 0, $wide, $high, $true)
        Send-PointerTo 5 ([int](300 * $scale))
        Start-Sleep -Milliseconds 1200
        # The window's own colour where it stands under the Island: the middle block.
        $readWindow = {
            $blocks = @(Get-Blocks ($middle - [int](150 * $scale)) ([int](70 * $scale)) ([int](300 * $scale)) ([int](48 * $scale)) | Sort-Object)
            $blocks[[int]($blocks.Count / 2)]
        }
        $dark = (& $readWindow) -lt 128
        $under = @($scenes | Where-Object { $_.Dark -ne $dark })[0]
        Set-ScenePicture $under
        # The license window takes the desk's tone, so with the other wallpaper
        # up it turns as well (job 161118965395, picture 5-license-window-under-it).
        # Read it again once two reads agree, and ask the Island for that one.
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $was = -1.0
        do {
            Start-Sleep -Milliseconds 300
            $now = & $readWindow
            $still = $was -ge 0 -and [math]::Abs($now - $was) -le 4
            $was = $now
        } while (-not $still -and $watch.ElapsedMilliseconds -lt 5000)
        if (-not $still) { throw "the check itself: the license window's colour did not settle within 5 s" }
        $dark = $was -lt 128
        $look = Wait-Look { param($look) $look.Dark -eq $dark }
        Save-Place '5-license-window-under-it'
        Assert ($look.Dark -eq $dark) "the license window, $(if ($dark) { 'dark' } else { 'light' }) there, is under it and the Island has the look for it ($(Format-Looks $look))"
        Close-OwnWindow 'Kaleo Dock license'
        $look = Wait-Look { param($look) $look.Dark -eq $under.Dark -and $look.Guard -le 30 }
        Save-Place '5-license-window-closed'
        Assert ($look.Dark -eq $under.Dark -and $look.Guard -le 30) "the license window closed and the Island is as on the bare desktop ($(Format-Looks $look))"
    } catch {
        Assert $false "the license window: $($_.Exception.Message)"
    } finally {
        Close-OwnWindow 'Kaleo Dock license'
        Start-Sleep -Milliseconds 800
    }
}

$dock = try { Find-InstalledDock } catch { Install-Dock $Installer }
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$settingsFile = Join-Path $script:DataDir 'settings.json'
$wasSettings = if (Test-Path $settingsFile) { Get-Content $settingsFile -Raw } else { $null }
$wasWallpaper = (Get-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
$desktop = [Environment]::GetFolderPath('Desktop')
# The made-up Scene pictures, beside the test build: there it looks for them.
$library = Join-Path $BenchDir 'wallpapers'
$hadLibrary = Test-Path $library
$pictures = Join-Path $PSScriptRoot '..\..\crates\core\src\wallpapers\test' | Resolve-Path
$scenes = @(@{ Name = 'chill'; Key = 4; Dark = $false }, @{ Name = 'code'; Key = 6; Dark = $true })
$made = @()
$run = $null
# The runner has no graphics card, so everything is solid there (KD-071) and
# the Island takes the dock's tone: the first run of this check (job
# 160662463750) judged that, not the glass. Glass without Windows' blur, as
# dock-over-windows.ps1 asks for it.
$env:KALEO_BLUR = 'off'
$windows = [System.Collections.Generic.List[object]]::new()
$list = [IntPtr]::Zero
$style = 0
try {
    if ($null -eq $wasSettings) {
        # A first start writes the settings.
        $run = Start-Dock $dock
        Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
        Stop-Dock $dock $run.Process
        $run = $null
        $wasSettings = Get-Content $settingsFile -Raw
    }
    if (-not $hadLibrary) {
        New-Item -ItemType Directory -Force -Path $library | Out-Null
        Copy-Item (Join-Path $pictures '*.jpg'), (Join-Path $pictures 'library.json') $library -Force
    }
    # As dark a red as the owner's Scene has there, in one colour.
    $paper = Join-Path $OutDir 'dark.jpg'
    $bitmap = [Drawing.Bitmap]::new(1920, 1080)
    $drawing = [Drawing.Graphics]::FromImage($bitmap)
    $drawing.Clear([Drawing.ColorTranslator]::FromHtml('#2A1216'))
    $drawing.Dispose()
    $bitmap.Save($paper, [Drawing.Imaging.ImageFormat]::Jpeg)
    $bitmap.Dispose()
    [KaleoCi.Walls]::Set($paper, 3)

    Write-Host '== The desktop: icons with names where the Island opens'
    $made = 1..28 | ForEach-Object {
        $file = Join-Path $desktop "Kaleo look note $_.txt"
        Set-Content -Path $file -Value 'A file for the Island check.'
        $file
    }
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Send-PointerTo 100 300
    $icons = $false
    try {
        Wait-Until -TimeoutMs 15000 -What 'the icons on the desktop' -Condition {
            $script:list = [KaleoCi.Icons]::List()
            $script:list -ne [IntPtr]::Zero -and [KaleoCi.Icons]::Count($script:list) -ge 28
        } | Out-Null
        $list = $script:list
        $style = [KaleoCi.Icons]::LetLie($list)
        # Four columns, each a quarter of a row lower than the one before:
        # whichever strip across the place is read, icons cross it.
        $row = [int](92 * $scale)
        for ($i = 0; $i -lt 28; $i++) {
            $column = $i % 4
            $x = $middle + [int]((-190 + 98 * $column) * $scale)
            $y = [int](14 * $scale) + [math]::Floor($i / 4) * $row + [int]($column * $row / 4)
            [KaleoCi.Icons]::Move($list, $i, $x, $y)
        }
        Start-Sleep -Seconds 2
        $light = @(Get-Blocks ($middle - [int](200 * $scale)) ([int](16 * $scale)) ([int](400 * $scale)) ([int](424 * $scale)) | Where-Object { $_ -gt 170 }).Count
        Save-Place '0-the-desktop'
        Write-Host "  $light light blocks of 16 px where the Island opens"
        $icons = $light -ge 8
    } catch { Write-Host "  $($_.Exception.Message)" }

    $started = $script:started = Get-LogLength
    $run = Start-Dock $bench 'renderer-limit,island-timer-cue'
    Start-Sleep -Seconds 3
    if ((Read-LogSince $started) -notmatch 'transparency effects.*surfaces glass') { throw 'the app has to start with glass here and does not say so. Nothing after this is judged' }
    Send-Cue 'KaleoBench.IslandTimer'
    Wait-Until -TimeoutMs 15000 -What 'the Island at rest' -Condition { $null -ne (Get-Surface $started) } | Out-Null
    Start-Sleep -Milliseconds 1500
    $script:pill = Get-Surface $started
    Save-Place '1-closed'

    Write-Host '== 1. A dark wallpaper with icons under the Island, opened ten times'
    if (-not $icons) {
        Write-NotJudged 'KD-441, lane 4, the next run of this job: the Island opened over icons on a dark wallpaper: Windows did not put them there'
    } else {
        $opened = 0; $turned = [System.Collections.Generic.List[string]]::new()
        $plates = [System.Collections.Generic.List[string]]::new(); $cards = @()
        $before = @(Get-Looks $started)[-1]
        Assert ($null -ne $before -and $before.Dark) "closed over them it is Dark ($(Format-Looks $before))"
        Assert ($null -ne $before -and $before.Guard -le 30) "closed on the desktop it stays clear, 30 percent at most ($(Format-Looks $before))"
        for ($round = 1; $round -le 10; $round++) {
            $at = Get-LogLength
            $surface = Open-Island $at
            if ($null -eq $surface) { continue }
            $opened++
            # The owner saw it turn a moment after it was fully open.
            Start-Sleep -Milliseconds 1300
            $looks = @(Get-Looks $at)
            if (@($looks | Where-Object { -not $_.Dark }).Count) { $turned.Add("$round ($(Format-Looks $looks))") }
            if (@($looks | Where-Object { $_.Guard -gt 60 }).Count) { $plates.Add("$round ($(Format-Looks $looks))") }
            $cards += Get-CardLight $surface
            if ($round -in 1, 10) { Save-Place "1-open-$round" }
            Write-Host "  opening $round`: looks told: $(Format-Looks $looks); the card on the screen: $($cards[-1])"
            if (-not (Close-Island $at)) { Write-Host '  it did not close within 5 s' }
            Start-Sleep -Milliseconds 700
        }
        Assert ($opened -eq 10) "the pointer opened it $opened times of 10"
        Assert ($turned.Count -eq 0) "no opening told a Light look (those that did: $($turned -join '; '))"
        Assert ($plates.Count -eq 0) "open on the desktop it is no plate, 60 percent at most (openings above: $($plates -join '; '))"
        $lightest = ($cards | Measure-Object -Maximum).Maximum
        Assert ($cards.Count -gt 0 -and $lightest -lt 110) "on the screen the open card is dark every time (the lightest: $lightest of 255)"
    }

    Write-Host '== 2. The Scene changes ten times, with nothing else moved'
    if ($hadLibrary) { Write-Host "  the test build has pictures of its own in $library" }
    $followed = 0; $changed = 0
    for ($round = 1; $round -le 10; $round++) {
        $scene = $scenes[($round - 1) % 2]
        $at = Get-LogLength
        Send-SceneKey $scene.Key
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $up = $null
        while ($watch.ElapsedMilliseconds -lt 15000) {
            $file = [KaleoCi.Walls]::File()
            if ($file -and (Split-Path $file -Leaf) -like "$($scene.Name)-*") { $up = $watch.ElapsedMilliseconds; break }
            Start-Sleep -Milliseconds 20
        }
        if ($null -eq $up) { Write-Host "  change $round`: Windows never showed $($scene.Name)'s picture"; continue }
        $changed++
        $told = $null
        while ($watch.ElapsedMilliseconds -lt $up + 4000) {
            $looks = @(Get-Looks $at)
            if ($looks.Count -and $looks[-1].Dark -eq $scene.Dark) { $told = $watch.ElapsedMilliseconds; break }
            Start-Sleep -Milliseconds 20
        }
        # And it stays: read again once the picture stands still.
        Start-Sleep -Milliseconds 2600
        $looks = @(Get-Looks $at)
        $right = $null -ne $told -and $looks[-1].Dark -eq $scene.Dark
        if ($right) { $followed++ }
        Write-Host "  change $round to $($scene.Name): up after $up ms, the Island's look after $(if ($null -eq $told) { '(not in 4 s)' } else { "$told ms" }): $(Format-Looks $looks)"
        if ($round -le 2) { Save-Place "2-scene-$($scene.Name)" }
    }
    if ($changed -lt 10) { Assert $false "the check itself: Windows showed a Scene's picture $changed times of 10" }
    Assert ($followed -eq $changed -and $changed -gt 0) "the Island's look followed the Scene $followed times of $changed"

    Write-Host '== 3. Another window comes under it while it is open'
    $windows.Add((Open-Window '#18181C' 'Kaleo CI dark window'))
    Start-Sleep -Milliseconds 2000
    $at = Get-LogLength
    $surface = Open-Island $at
    if ($null -eq $surface) {
        Assert $false 'the pointer opened it over the dark window'
    } else {
        Start-Sleep -Milliseconds 600
        $before = Get-CardLight $surface
        $windows.Add((Open-Window '#F4F4F6' 'Kaleo CI light window'))
        Start-Sleep -Milliseconds 2000
        $looks = @(Get-Looks $at)
        $after = Get-CardLight $surface
        Save-Place '3-a-light-window-came-under'
        $still = Get-Surface $at
        if (-not (Test-Open $still)) {
            Write-NotJudged 'KD-441, lane 4, the next run of this job: a window that comes under the open Island: it closed when the window came'
        } else {
            Assert (@($looks | Where-Object { -not $_.Dark }).Count -eq 0) "it kept its tone while it was open ($(Format-Looks $looks))"
            Assert ($looks.Count -gt 0 -and $looks[-1].Guard -ge 80) "it took the glass that reads over anything ($(Format-Looks $looks))"
            Assert ($after -lt 110) "on the screen the card is still dark ($before of 255 before the light window, $after with it)"
        }
        [void](Close-Island $at)
        Start-Sleep -Milliseconds 1500
        $looks = @(Get-Looks $at)
        Assert ($looks.Count -gt 0 -and -not $looks[-1].Dark) "closed again over the light window it is Light ($(Format-Looks $looks))"
        Save-Place '3-b-closed-over-it'
    }

    Write-Host "== 4. A window the taskbar doesn't show"
    foreach ($window in $windows) { Close-Window $window }
    Send-PointerTo 5 ([int](300 * $scale))
    Test-NoButton 'a light dialog' $scenes[1] '#F4F4F6'
    Test-NoButton 'a dark dialog' $scenes[0] '#18181C'
    Test-NoButton 'a floating panel that never came to the front' $scenes[1] '#F4F4F6' @('-Tool', '-Behind')
    Test-NoButton 'a dialog that closes while another window is in front' $scenes[1] '#F4F4F6' -InFront
    Test-SeeThrough 'a clear overlay over the whole screen' 'over-all.ps1' @('-Look', 'clear') 'Kaleo CI over all'
    $box = "$($middle - [int](330 * $scale)),0,$([int](660 * $scale)),$([int](600 * $scale))"
    Test-SeeThrough 'a gadget that is clear where the Island stands' 'ClearWindow.ps1' @('-Box', $box) 'Kaleo CI clear window' -Under

    Write-Host "== 5. Kaleo's own windows, with no icon under the Island"
    if ($list -ne [IntPtr]::Zero -and $icons) {
        # Down the screen's left side: Settings doesn't reach there.
        for ($i = 0; $i -lt 28; $i++) {
            [KaleoCi.Icons]::Move($list, $i, [int]((14 + 98 * ($i % 4)) * $scale), [int](14 * $scale) + [math]::Floor($i / 4) * [int](92 * $scale))
        }
        Start-Sleep -Seconds 2
    }
    # On Auto still, as the parts before.
    Test-LicenseWindow
    Test-SettingsMoves 'Light'
    Test-SettingsMoves 'Dark'
    Stop-Dock $bench $run.Process
    $run = $null

    Write-NotJudged "KD-441, lane 4, real PC list: the owner's own Scenes and icons, opened and changed by hand, at 125% and with both looks"
    Write-NotJudged 'KD-441, lane 4, real PC list: a toast that stands over the bare desktop while the Scene changes'
} catch {
    Assert $false "the check itself: $($_.Exception.Message)"
} finally {
    Get-Content $script:LogFile -Tail 400 -ErrorAction SilentlyContinue | Where-Object { $_ -match 'island: (look|shown|hidden|surface spans|read|a window under it)|popup tone|tone: |wallpapers: |widgets: a window' } | ForEach-Object { Write-Host "  log | $_" }
    Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    Send-PointerTo 100 300
    foreach ($window in $windows) { if (-not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue } }
    if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $bench $run.Process } catch { Write-Host "  the dock did not quit: $($_.Exception.Message)" } }
    if ($list -ne [IntPtr]::Zero) { [KaleoCi.Icons]::Restore($list, $style) }
    $made | Where-Object { Test-Path $_ } | Remove-Item -Force -ErrorAction SilentlyContinue
    if ($null -ne $wasSettings) { Set-Content -Path $settingsFile -Value $wasSettings -Encoding utf8NoBOM -NoNewline }
    if ($wasWallpaper) { try { [KaleoCi.Walls]::Set($wasWallpaper, 3) } catch { Write-Host "  the wallpaper was not put back: $($_.Exception.Message)" } }
    if (-not $hadLibrary -and (Test-Path $library)) { Remove-Item $library -Recurse -Force -ErrorAction SilentlyContinue }
    Write-Shots
}

$line = "The Island's look: $($script:passed) check(s) passed, $($script:failures.Count) failed, $($script:notJudged.Count) judged nothing"
Write-Host $line
if ($script:notJudged.Count) { $script:notJudged | ForEach-Object { Write-Host "  judged nothing: $_" } }
if ($env:GITHUB_STEP_SUMMARY) { "### $line" | Out-File -Append $env:GITHUB_STEP_SUMMARY }
if ($script:failures.Count) { throw "$($script:failures.Count) failed:`n$($script:failures -join "`n")" }
