# KD-404 and KD-411: with "Hide the dock" on Always or on "When a window is
# in the way" the dock keeps no room and comes in over whatever is there.
# Its ink was picked from the wallpaper all the same: over a dark window on
# a light wallpaper its clock, its tray and its Now playing and Focus tiles
# stood in dark ink on dark, and the app's words stood sharp through the
# Clear glass (the owner's PC, 26 December). The orchestrator: "its text
# reads and the words behind it don't".
#
# On a plain light wallpaper, with Now playing and Focus timer in the dock,
# the dock is brought in at the screen's edge over:
#
# - a dark window full of light words, and a light one full of dark words,
#   in Clear, Prism and Frost with Hide on Always, and in Clear with Hide on
#   "When a window is in the way";
# - a flat dark window, in Clear (nothing to read behind: no more glass);
# - the bare desktop with files on it, in Clear, Prism and Frost (the names
#   of its icons).
#
# For each: the log says the dock read what is behind it before it came
# in, and how long that took; the look it logs last has the tone that reads
# there (Clear and Prism: Dark over the dark window, Light over the light
# one; Frost draws the wallpaper's picture and stays in the wallpaper's
# tone) and, over words, glass; on the screen, at rest, the clock, the Now
# playing tile and the Focus tile each stand out from the glass in that
# ink; and the words behind, measured in the glass's own top margin where
# the dock draws nothing, are fainter than a mark has to be to be made out
# (3:1), where they were strong before the dock came in.
#
# Without the mend the dock stays Light with no more glass over the dark
# window: no log line, no light figure, and the words at full strength.
#
# Pictures: what is behind (the dock away), the first moment (three in a
# row as the glass begins to come in) and the dock at rest, to $OutDir and
# into the log (KALEO_SHOT). Whether the ink is already right in the very
# first frames is seen in those pictures and judged by no number here:
# that line says NOT JUDGED.
#
# Then Hide on Never (KD-524). Kaleo starts with the dark window in full size
# already there, once more with the card of a slow start: Windows ends the
# window at the dock's band, so nothing is read and the ink doesn't turn, not
# even for a moment. A small window dragged under the dock counts, and one
# that only touches the glass doesn't.
#
# Then windows that come behind a dock that shows: an app's (KD-470), and a
# small one the taskbar doesn't show, as a dialog is (KD-496), which also
# moves away, comes back and is hidden. And a gadget that is clear where the
# dock lies: over the bare desktop the dock stays as it is there, and an app's
# window that comes under the gadget is still seen.
# And Kaleo's own Settings (KD-516), dragged behind it and away with the
# mouse, minimised, opened again and closed, in Light over a dark wallpaper
# and in Dark over a pale one, both picked by hand. It is not in the dock's
# way, so on "When a window is in the way" the dock shows over it all the
# time. Before the mend (922ede1a) the dock kept the wallpaper's look.
#
# First of all, on a dark wallpaper, Win+D (KD-461): Windows lifts the
# desktop over a light window, and the window is still there under it. The
# dock has to be as on the wallpaper then, Dark with 30 % more glass at
# most, and on "When a window is in the way" it has to come and stay; with
# the second Win+D the window is behind it, or in its way, again.
#
# Then a dock that comes to be over a window without sliding in (KD-478):
# Kaleo starts with a window in full size already there, Hide goes from
# Never to Always, the dock gets another size, and another edge. Each time
# it has the look for that window; at the start before the first frame that
# is drawn. It had the wallpaper's look until it had been away once.
# So has a slow start, whose card stands where the dock will be: it is not
# what the dock is read on. And a dock that nobody could see for a while: a
# full-screen app had the screen, or its page was drawn again (the memory
# recycle). It is read once more after that. The slow start and the recycle
# need the test build (-BenchDir).
#
# And what lies right behind the dock's texts, an icon's name or a window's
# words: DockPatches.ps1 says how that is judged (KD-479, KD-499).
#
# All of that is about glass, and a dock that starts solid stops the check
# at once with one line that says so. Last, on purpose, the solid dock
# (transparency effects off, or no blur drawn here): it keeps the
# wallpaper's ink whatever window is behind it, Light on the light wallpaper
# over the dark window and Dark on a dark wallpaper over the light one,
# reads in it, takes no guard and lets nothing through.
#
# A case that can't be judged says NOT JUDGED, never ok; the last line
# counts them. A red whose fault has a number is as red as any other and says
# the number, only where it looks as that fault does; the last line counts
# those with a number and those without one.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [string]$BenchDir = '',
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'dock-over-windows')
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\FullWindow.ps1"
. "$PSScriptRoot\DockPatches.ps1"
. "$PSScriptRoot\SettingsWindow.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
public static class OverWindows {
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr hwnd, out RECT box);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    // Win (0x5B, an extended key) and D.
    public static void ShowDesktop() {
        keybd_event(0x5B, 0, 1, UIntPtr.Zero);
        keybd_event(0x44, 0, 0, UIntPtr.Zero);
        System.Threading.Thread.Sleep(30);
        keybd_event(0x44, 0, 2, UIntPtr.Zero);
        keybd_event(0x5B, 0, 3, UIntPtr.Zero);
    }
    // The strip a hidden dock keeps is 2 px (autohide.rs, STRIP_PX): its
    // window is clipped to it. 0 where the window has no clip.
    public static int ClipDepth(IntPtr hwnd) {
        RECT box;
        if (GetWindowRgnBox(hwnd, out box) < 2) return 0;
        return Math.Min(box.Bottom - box.Top, box.Right - box.Left);
    }
    static double Linear(int c) {
        double v = c / 255.0;
        return v <= 0.04045 ? v / 12.92 : Math.Pow((v + 0.055) / 1.055, 2.4);
    }
    // The contrast between the dark and the light of a picture's pixels:
    // its 2nd and its 98th of a hundred, by luminance (WCAG).
    public static double Contrast(System.Drawing.Bitmap picture) {
        var all = new double[picture.Width * picture.Height];
        if (all.Length == 0) return 1;
        for (int y = 0; y < picture.Height; y++)
            for (int x = 0; x < picture.Width; x++) {
                var c = picture.GetPixel(x, y);
                all[y * picture.Width + x] = 0.2126 * Linear(c.R) + 0.7152 * Linear(c.G) + 0.0722 * Linear(c.B);
            }
        Array.Sort(all);
        double dark = all[(all.Length - 1) * 2 / 100], light = all[(all.Length - 1) * 98 / 100];
        return (light + 0.05) / (dark + 0.05);
    }
}
}
'@ -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Threading.Thread

$script:passed = 0
$script:failures = [System.Collections.Generic.List[string]]::new()
$script:known = [System.Collections.Generic.List[string]]::new()
$script:notJudged = [System.Collections.Generic.List[string]]::new()
# $Known: the number of the fault this would be, '' for one nobody knows.
function Assert([bool]$Condition, [string]$What, [string]$Known = '') {
    if ($Condition) { Write-Host "  ok   $What"; $script:passed++ }
    elseif ($Known) { Write-Host "  FAIL $What [known: $Known]"; $script:known.Add("$What [known: $Known]") }
    else { Write-Host "  FAIL $What"; $script:failures.Add($What) }
}
function Write-NotJudged([string]$What) {
    Write-Host "  NOT JUDGED: $What"
    $script:notJudged.Add($What)
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
function Save-Band([string]$Name, [int]$High = 140) {
    # The lowest part of the screen, where a bottom dock is.
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $bitmap = Get-ScreenBitmap 0 ($height - $High) $width $High
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
}
function Write-Shots {
    Get-ChildItem $OutDir -Filter '*.png' | Sort-Object Name | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName))
        $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) {
            Write-Host "KALEO_SHOT $($_.BaseName) $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))"
        }
    }
}

function New-PlainWallpaper([string]$Colour, [string]$Name = 'light') {
    $path = Join-Path $OutDir "wallpaper-plain-$Name.bmp"
    $bitmap = New-Object Drawing.Bitmap 1920, 1080
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.ColorTranslator]::FromHtml($Colour))
    $g.Dispose()
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    return $path
}
# SPI_SETDESKWALLPAPER, saved and broadcast, as Settings does.
function Set-Wallpaper([string]$Path) { [void][KaleoCi.OverWindows]::SystemParametersInfoW(0x0014, 0, $Path, 3) }

# Windows' transparency effects, as the setting stands: every dock here
# starts after it is set, so nobody has to be told. $null: not there.
$script:personalize = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
function Set-Transparency($Value) {
    if ($null -eq $Value) { Remove-ItemProperty -Path $script:personalize -Name EnableTransparency -ErrorAction SilentlyContinue }
    else { Set-ItemProperty -Path $script:personalize -Name EnableTransparency -Value ([int]$Value) -Type DWord }
}

function Get-Dock { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Test-DockAway { [KaleoCi.OverWindows]::ClipDepth((Get-Dock)) -in 1, 2 }
function Test-DockAtRest {
    $shadow = Get-ShadowWindow
    $shadow -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($shadow)
}

# The place on the screen of the first thing in the dock whose name (what
# Narrator reads) matches $Pattern and not $Not, or $null.
function Get-NamedRect([string]$Pattern, [string]$Not = '^$') {
    $root = [Windows.Automation.AutomationElement]::FromHandle((Get-Dock))
    $all = $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    foreach ($element in $all) {
        $name = $element.Current.Name
        if ($name -match $Pattern -and $name -notmatch $Not) {
            $r = $element.Current.BoundingRectangle
            if ($r.Width -ge 16 -and $r.Height -ge 10) {
                return [pscustomobject]@{ Left = [int]$r.Left; Top = [int]$r.Top; Right = [int]$r.Right; Bottom = [int]$r.Bottom }
            }
        }
    }
    return $null
}

# What stands in $Rect: its glass (the middle of its pixels' brightness)
# and how far its lightest and its darkest pixel are from that.
function Get-Ink($Rect) {
    $w = $Rect.Right - $Rect.Left; $h = $Rect.Bottom - $Rect.Top
    $bitmap = Get-ScreenBitmap $Rect.Left $Rect.Top $w $h
    $all = for ($y = 0; $y -lt $h; $y++) { for ($x = 0; $x -lt $w; $x++) { $c = $bitmap.GetPixel($x, $y); [int](($c.R + $c.G + $c.B) / 3) } }
    $bitmap.Dispose()
    $sorted = @($all | Sort-Object)
    $glass = $sorted[[int]($sorted.Count / 2)]
    return [pscustomobject]@{ Glass = $glass; Lighter = $sorted[$sorted.Count - 1] - $glass; Darker = $glass - $sorted[0] }
}

# One of the dock's own texts, in the ink of $Tone on its glass.
function Assert-InInk([string]$What, [string]$Part, $Rect, [string]$Tone) {
    if ($null -eq $Rect) {
        Write-NotJudged "$What`: KD-404, lane 4, the next run of this job: $Part on the screen: it was not found in the dock"
        return
    }
    $ink = Get-Ink $Rect
    $seen = "glass $($ink.Glass), its lightest pixel $($ink.Lighter) above and its darkest $($ink.Darker) below"
    if ($Tone -eq 'Dark') {
        Assert ($ink.Lighter -ge 90) "$What`: $Part is light on its glass ($seen)"
    } else {
        Assert ($ink.Darker -ge 90) "$What`: $Part is dark on its glass ($seen)"
    }
}

# The glass's own top margin, where the dock draws nothing: rows 3 to 7
# inside it, its rounded ends left out. What shows there is what is behind.
# On the screen as it is, or in the picture of Save-Band called $Band.
function Get-MarginContrast($Glass, [string]$Band) {
    $inset = 24
    $left = $Glass.Left + $inset; $top = $Glass.Top + 3; $width = $Glass.Right - $Glass.Left - 2 * $inset
    if ($Band) {
        $whole = [Drawing.Bitmap]::FromFile((Join-Path $OutDir "$Band.png"))
        $inBand = $top - ([KaleoCi.Native]::GetSystemMetrics(1) - 140)
        $bitmap = New-Object Drawing.Bitmap $width, 5
        $g = [Drawing.Graphics]::FromImage($bitmap)
        try {
            $g.DrawImage($whole, (New-Object Drawing.Rectangle 0, 0, $width, 5), (New-Object Drawing.Rectangle $left, $inBand, $width, 5), [Drawing.GraphicsUnit]::Pixel)
        } finally { $g.Dispose(); $whole.Dispose() }
    } else {
        $bitmap = Get-ScreenBitmap $left $top $width 5
    }
    try { return [math]::Round([KaleoCi.OverWindows]::Contrast($bitmap), 2) } finally { $bitmap.Dispose() }
}

function Edit-Settings([scriptblock]$Change) {
    $file = Join-Path $script:DataDir 'settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    & $Change $settings
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
}

# The settings know the sizes as s, m and l. 'S' is none of them, and the
# dock stays as it was: two checks of a small dock had looked at a middle one.
function Set-DockSize([string]$Size) {
    Edit-Settings { param($settings) $settings.dock.size = $Size.ToLowerInvariant() }
}

# That it took: the bar's height, in the design's pixels.
function Test-DockSize([string]$Case, [string]$Size) {
    $wants = @{ S = 48; M = 62; L = 76 }[$Size]
    $glass = Get-DockGlassRect
    $scale = [KaleoCi.Native]::GetDpiForWindow([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')) / 96.0
    $is = if ($null -eq $glass) { 0 } else { ($glass.Bottom - $glass.Top) / $scale }
    Assert ([math]::Abs($is - $wants) -le 1.5) "$Case`: the dock is of size $Size ($([math]::Round($is, 1)) high, $wants wanted)"
}

function Open-ColourWindow([string]$Colour, [string]$Ink, [switch]$NoMinimize, [string]$Title = 'Kaleo CI window', [string]$Box, [switch]$Behind, [switch]$Turns) {
    $arguments = @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'ColourWindow.ps1'), '-Color', $Colour)
    if ($Ink) { $arguments += '-Ink', $Ink }
    if ($NoMinimize) { $arguments += '-NoMinimize' }
    if ($Title -ne 'Kaleo CI window') { $arguments += '-Title', ('"{0}"' -f $Title) }
    # A small one, that the taskbar doesn't show.
    if ($Box) { $arguments += '-Box', $Box, '-NoButton' }
    if ($Behind) { $arguments += '-Behind' }
    if ($Turns) { $arguments += '-Turns' }
    $window = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList $arguments
    Wait-Until -TimeoutMs 20000 -What "the $Colour window" -Condition {
        [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title) -ne [IntPtr]::Zero
    } | Out-Null
    return $window
}

# The last look the dock logged since $script:lookAt: its tone and its
# guard ('' where it has none).
function Get-LoggedLook {
    $looks = [regex]::Matches((Read-LogSince $script:lookAt), "glass: the dock's look look=Some\(TextLook \{ tone: (Light|Dark), guard: (None|Some\((\d+)\))(?:, help: (\d+))?")
    if (-not $looks.Count) { return [pscustomobject]@{ Tone = ''; Guard = ''; Help = 0 } }
    $last = $looks[$looks.Count - 1]
    return [pscustomobject]@{ Tone = $last.Groups[1].Value; Guard = $last.Groups[3].Value; Help = [int]"0$($last.Groups[4].Value)" }
}

# The middle of an app on the dock that has no window, so that its name shows
# and not a preview of one, and that doesn't stand at $X.
function Get-NextIcon([int]$X) {
    $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    foreach ($one in [Windows.Automation.AutomationElement]::FromHandle((Get-Dock)).FindAll([Windows.Automation.TreeScope]::Descendants, $button)) {
        $at = $one.Current.BoundingRectangle
        if ($at.Width -ge 16 -and $one.Current.Name -match ', not running\b' -and ($X -lt $at.Left -or $X -gt $at.Right)) { return [int](($at.Left + $at.Right) / 2) }
    }
    return -1
}

# KD-517: the pointer comes to $X, $Y on the dock, and the name of the icon
# there has to show within 0.9 s, 0.4 of which it rests.
function Test-NameComes([string]$What, [string]$Shot, [int]$X, [int]$Y) {
    $since = Get-LogLength
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Send-PointerTo $X $Y
    $came = $false
    while (-not $came -and $clock.ElapsedMilliseconds -lt 3000) {
        Start-Sleep -Milliseconds 25
        $came = (Read-LogSince $since) -match 'tooltip: shown' -and (Test-FlyoutShown)
    }
    $ms = $clock.ElapsedMilliseconds
    Start-Sleep -Milliseconds 200
    Save-Band $Shot 200
    Assert ($came -and $ms -le 900) "$What and its name shows ($(if ($came) { "after $ms ms" } else { 'not within 3 s' }), 900 at most)"
}

# The dock's glass, waited for: right after a start its page may not have told
# Windows yet what is in it (comes-dark-flat, job 161282369250). If it doesn't
# come, the picture says whether the dock was there.
function Wait-Glass([string]$Case) {
    $script:glassIs = $null
    try {
        Wait-Until -TimeoutMs 8000 -What "the dock's glass" -Condition { $script:glassIs = Get-DockGlassRect; $null -ne $script:glassIs } | Out-Null
    } catch {
        Save-Band "$Case-no-glass" 200
        throw
    }
    return $script:glassIs
}

# KD-470: the dock shows over the bare desktop, the pointer on one of its
# icons, and a window of the other tone comes behind it. The dock takes the
# look it would come in with there, in one change, without going away; and
# the desktop's again when the window goes. It kept the desktop's tone and
# took 72 % more glass, a milky bar over a black window.
function Test-ComesBehind([string]$Case, [string]$Colour, [string]$Ink, [string]$Tone) {
    Write-Host "== $Case"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $before = if ($Tone -eq 'Dark') { 'Light' } else { 'Dark' }
    $wait = {
        param($is)
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while (-not (& $is (Get-LoggedLook)) -and $clock.ElapsedMilliseconds -lt 6000) { Start-Sleep -Milliseconds 50 }
        # Past the second read, for a window that draws late.
        Start-Sleep -Milliseconds 2000
        Get-LoggedLook
    }
    $said = { param($look) "logged last: $($look.Tone), guard '$($look.Guard)'" }
    $window = $null
    $wasLookAt = $script:lookAt
    try {
        Send-PointerTo ([int]($width / 2)) ($height - 1)
        Wait-Until -TimeoutMs 8000 -What 'the dock at rest over the desktop' -Condition { Test-DockAtRest } | Out-Null
        $glass = Wait-Glass $Case
        # On the third icon: it is magnified, and its name is up.
        $x = $glass.Left + 133; $y = [int](($glass.Top + $glass.Bottom) / 2)
        Send-PointerTo $x $y
        Start-Sleep -Milliseconds 700
        Save-Band "$Case-a-desktop" 200
        $named = Test-FlyoutShown
        $script:lookAt = Get-LogLength
        $window = Open-ColourWindow $Colour $Ink
        $look = & $wait { param($look) $look.Tone -eq $Tone }
        Save-Band "$Case-b-window" 200
        Assert (Test-DockAtRest) "$Case`: the dock is still there"
        # KD-488: the icon's name was read on the desktop. It goes when the
        # window comes, and the next one is there again.
        if ($named) {
            Assert (-not (Test-FlyoutShown)) "$Case`: the window came and the icon's name, in the look for the desktop, is gone"
            $next = Get-NextIcon $x
            if ($next -lt 0) { Write-NotJudged "$Case`: KD-517, lane 2, the next run of this job: the name of the next icon. No other app without a window is in the dock" }
            else { Test-NameComes "$Case`: the pointer moves on to another icon" "$Case-b-window-next-name" $next $y }
            Test-NameComes "$Case`: the pointer goes back to the first icon" "$Case-b-window-first-name" $x $y
            # Out for less than the 0.3 s after which the dock goes.
            Send-PointerTo $x ($glass.Top - 200)
            Start-Sleep -Milliseconds 150
            Assert (-not (Test-FlyoutShown)) "$Case`: the pointer leaves the dock and the name goes"
            Test-NameComes "$Case`: the pointer comes back in on the same icon" "$Case-b-window-back-name" $x $y
            Assert (Test-DockAtRest) "$Case`: the dock was there all along"
        } else {
            Write-NotJudged "$Case`: KD-488, lane 2, the next run of this job: the icon's name when a window comes. No name showed over the desktop"
        }
        if ($Ink) {
            Assert ($look.Tone -eq $Tone -and $look.Guard -ne '' -and [int]$look.Guard -ge 55) "$Case`: the window came and the dock is $Tone, with glass over its words ($(& $said $look))"
        } else {
            Assert ($look.Tone -eq $Tone -and $look.Guard -eq '') "$Case`: the window came and the dock is $Tone, as clear as before ($(& $said $look))"
        }
        # With the time of each, and of what it was read from: how long the
        # first of two stood there says whether anybody can see it.
        $since = Read-LogSince $script:lookAt
        $changes = [regex]::Matches($since, "[^\n]*glass: the dock's look look=[^\n]*")
        # KD-566: over a window with no words the right tone comes at once, with
        # thicker glass that goes again a moment later.
        $steps = @($changes | ForEach-Object { [regex]::Match($_.Value, 'tone: (\w+), guard: (None|Some)').Value }) -join ' | '
        $known = if (-not $Ink -and $steps -eq "tone: $Tone, guard: Some | tone: $Tone, guard: None") { 'KD-566, after launch' }
        Assert ($changes.Count -eq 1) "$Case`: in one change ($($changes.Count): $(($changes | ForEach-Object { $_.Value -replace '^\s*\S*T([\d:]+\.\d{3})\S*.*tone: (\w+), guard: ([^,}]+).*$', '$2 $3 at $1' }) -join ', '))" $known
        if ($changes.Count -ne 1) {
            [regex]::Matches($since, "[^\n]*(dock: read |another window is behind|glass: the dock's look)[^\n]*") | ForEach-Object { Write-Host "  log | $($_.Value.Trim())" }
        }
        Assert-InInk $Case 'the clock' (Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. ') $Tone
        $script:lookAt = Get-LogLength
        $window | Stop-Process -Force
        $look = & $wait { param($look) $look.Tone -eq $before }
        Save-Band "$Case-c-desktop-again"
        Assert ($look.Tone -eq $before -and ($look.Guard -eq '' -or [int]$look.Guard -le 30)) "$Case`: the window went and the dock is $before again, as on the desktop ($(& $said $look))"
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        $script:lookAt = $wasLookAt
        Send-PointerTo 100 60
        if ($window -and -not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 1200
    }
}

# KD-478: Kaleo starts, the pointer already at the dock's edge so that it
# stays, and a window in full size is there before it.
$script:movedPast = @{}
function Test-StartsOver([string]$Case, [string]$Colour, [string]$Ink, [string]$Tone, [string]$Program = $script:dock, [string]$Bench = '') {
    Write-Host "== $Case"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $wasLookAt = $script:lookAt
    $window = $null
    $run = $null
    try {
        Edit-Settings { param($settings) $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'always' -Force }
        $window = Open-ColourWindow $Colour $Ink
        Start-Sleep -Milliseconds 1000
        Save-Band "$Case-a-before"
        # At the screen's edge, so that the dock stays, and beside Windows'
        # taskbar buttons: over one of them its large preview opens, and a
        # slow start read that for the window (run 52046190702).
        Send-PointerTo ([int]($width * 0.77)) ($height - 1)
        $script:lookAt = Get-LogLength
        $run = Start-Dock $Program $Bench
        foreach ($n in 1..3) { Save-Band "$Case-b-first-moment-$n"; Start-Sleep -Milliseconds 200 }
        Start-Sleep -Milliseconds 2500
        Save-Band "$Case-c-at-rest"
        $log = [string](Read-LogSince $script:lookAt)
        @($log -split "`n" | Where-Object { $_ -match "dock: read |glass: the dock's look|another window is behind|surfaces: web view built|startup dock_visible_ms|step=`"(drawn_on_screen|taskbar_hidden)" }) | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        $read = [regex]::Match($log, 'dock: read what is behind it before it comes in.*?\bms=([\d.]+)')
        Assert $read.Success "$Case`: what is behind the dock was read as it started"
        # On a thread of its own, so the start doesn't wait for it.
        if ($read.Success) { Assert ($read.Index -lt $log.IndexOf('step="drawn_on_screen"')) "$Case`: before its first frame, in $($read.Groups[1].Value) ms beside the start" }
        # How far from the dock's place it was read: past the taskbar, and
        # past the card of a slow start as well.
        $moved = [regex]::Match($log, 'dock: read what is behind it before it comes in.*?\bmoved=(-?\d+)')
        if ($moved.Success) { $script:movedPast[$Case] = [Math]::Abs([int]$moved.Groups[1].Value) }
        Assert ($script:movedPast[$Case] -gt 0) "$Case`: read $($script:movedPast[$Case]) px from its place, clear of the taskbar and the dock"
        if ($Bench) {
            if ($log -notmatch 'starting: slow, so a card says so') { Write-NotJudged "$Case`: KD-478, lane 2, the next run of this job: the start showed no card" }
            else { Assert ($script:movedPast[$Case] -ge $script:movedPast['starts-over-dark-words'] + 30) "$Case`: and clear of the card, $($script:movedPast[$Case]) px against $($script:movedPast['starts-over-dark-words']) without one" }
        }
        $words = { param($look) $look.Tone -eq $Tone -and $look.Guard -ne '' -and [int]$look.Guard -ge 55 }
        $drawn = $log.IndexOf('step="drawn_on_screen"')
        $first = [regex]::Matches($log.Substring(0, [Math]::Max(0, $drawn)), "glass: the dock's look look=Some\(TextLook \{ tone: (Light|Dark), guard: (None|Some\((\d+)\))")
        $look = if ($first.Count) { [pscustomobject]@{ Tone = $first[$first.Count - 1].Groups[1].Value; Guard = $first[$first.Count - 1].Groups[3].Value } } else { [pscustomobject]@{ Tone = ''; Guard = '' } }
        Assert (& $words $look) "$Case`: drawn for the first time it is $Tone, with glass over the words ($($look.Tone), guard '$($look.Guard)')"
        $look = Get-LoggedLook
        Assert (& $words $look) "$Case`: and so it stays ($($look.Tone), guard '$($look.Guard)')"
        Assert ($log -match 'dock: read the window behind it while it shows') "$Case`: it is read again once the taskbar has gone from behind it"
        Assert (Test-DockAtRest) "$Case`: the dock is there"
        Assert-InInk $Case 'the clock' (Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. ') $Tone
        $glass = Get-DockGlassRect
        $after = if ($null -ne $glass) { Get-MarginContrast $glass } else { $null }
        if ($null -eq $after) { Write-NotJudged "$Case`: KD-478, lane 2, the next run of this job: the words behind in the glass's margin: the glass was not found" }
        else { Assert ($after -lt 3) "$Case`: the words behind have $after to 1 through the dock (under 3)" }
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        $script:lookAt = $wasLookAt
        Send-PointerTo 100 60
        if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $Program $run.Process } catch { Assert $false "$Case`: $($_.Exception.Message)" } }
        if ($window -and -not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 800
    }
}

# KD-524: Kaleo starts with Hide on Never and a window in full size there. It
# lies under the dock until Windows has given the dock its band.
function Test-StartsOnNever([string]$Case, [string]$Colour, [string]$Ink, [string]$Program, [string]$Bench) {
    Write-Host "== $Case"
    $window = $null; $run = $null
    $wasLookAt = $script:lookAt
    try {
        Edit-Settings { param($settings) $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'never' -Force }
        $window = Open-ColourWindow $Colour $Ink
        Start-Sleep -Milliseconds 1000
        $script:lookAt = Get-LogLength
        $run = Start-Dock $Program $Bench
        foreach ($n in 1..3) { Save-Band "$Case-a-first-moment-$n"; Start-Sleep -Milliseconds 200 }
        Start-Sleep -Milliseconds 3500
        Save-Band "$Case-b-at-rest"
        $log = [string](Read-LogSince $script:lookAt)
        if ($Bench -and $log -notmatch 'starting: slow, so a card says so') { Write-NotJudged "$Case`: KD-524, lane 2, the next run of this job: the start showed no card" }
        Assert (-not ($log -match 'dock: read |another window is behind')) "$Case`: nothing behind the dock is read"
        $looks = [regex]::Matches($log, "glass: the dock's look look=Some\(TextLook \{ tone: (Light|Dark), guard: (None|Some\((\d+)\))")
        $said = ($looks | ForEach-Object { "$($_.Groups[1].Value) $($_.Groups[2].Value)" }) -join ', '
        $other = @($looks | Where-Object { $_.Groups[1].Value -ne 'Light' -or $_.Groups[2].Value -ne 'None' })
        Assert ($looks.Count -gt 0 -and $other.Count -eq 0) "$Case`: the dock is as on the wallpaper from its first look on, Light with no more glass ($said)"
        Assert-InInk $Case 'the clock' (Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. ') 'Light'
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        $script:lookAt = $wasLookAt
        if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $Program $run.Process } catch { Assert $false "$Case`: $($_.Exception.Message)" } }
        if ($window -and -not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 800
    }
}

# KD-561: the very first start, on a dark wallpaper with Windows in Light, and
# the picture takes $SlowMs to read. The dock may not be drawn in a look it
# drops again, and Windows' taskbar is there until it is drawn. A read that
# takes longer than anybody should wait doesn't keep the dock away.
function Test-FirstStart([string]$Case, [string]$Program, [int]$SlowMs, [switch]$TooLong) {
    Write-Host "== $Case"
    $run = $null
    $wasLookAt = $script:lookAt
    try {
        Edit-Settings { param($settings) $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'never' -Force }
        Remove-Item (Join-Path $script:DataDir 'tone.json') -ErrorAction SilentlyContinue
        $script:lookAt = Get-LogLength
        $run = Start-Dock $Program "slow-wallpaper=$SlowMs"
        foreach ($n in 1..12) { Save-Band "$Case-$('{0:d2}' -f $n)"; Start-Sleep -Milliseconds 300 }
        $wait = [Diagnostics.Stopwatch]::StartNew()
        while ($wait.ElapsedMilliseconds -lt $SlowMs + 4000 -and [string](Read-LogSince $script:lookAt) -notmatch "glass: the dock's look look=Some") { Start-Sleep -Milliseconds 100 }
        Start-Sleep -Milliseconds 500
        Save-Band "$Case-at-rest"
        $log = [string](Read-LogSince $script:lookAt)
        @($log -split "`n" | Where-Object { $_ -match "glass: the dock's look|before the wallpaper was read|read ahead of the dock|step=`"(page_loaded|drawn_on_screen|taskbar_hidden)" }) | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        if ($log -notmatch 'the dock starts before the wallpaper was read') { throw 'the check itself: this was no first start, an ink was kept' }
        $drawn = $log.IndexOf('step="drawn_on_screen"')
        $gone = $log.IndexOf('step="taskbar_hidden"')
        $look = $log.IndexOf("glass: the dock's look look=Some")
        Assert ($drawn -ge 0) "$Case`: the dock was drawn"
        Assert ($gone -gt $drawn) "$Case`: Windows' taskbar went after that"
        if ($TooLong) {
            Assert ($drawn -ge 0 -and ($look -lt 0 -or $drawn -lt $look)) "$Case`: it didn't wait for a picture that takes $SlowMs ms"
        } else {
            Assert ($look -ge 0 -and $look -lt $drawn) "$Case`: its look was known before it was drawn"
        }
        $look = Get-LoggedLook
        Assert ($look.Tone -eq 'Dark' -and $look.Guard -eq '') "$Case`: it ends Dark and clear ($($look.Tone), guard '$($look.Guard)')"
        Assert-InInk $Case 'the clock' (Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. ') 'Dark'
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        $script:lookAt = $wasLookAt
        if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $Program $run.Process } catch { Assert $false "$Case`: $($_.Exception.Message)" } }
        Start-Sleep -Milliseconds 800
    }
}

# KD-550: Windows gives the icons of the dock's apps $SlowMs after its page asked.
# The dock comes with all of them, and Windows' taskbar stands until then. It
# doesn't wait for good. Its own icons aren't read in the background.
function Test-SlowIcons([string]$Case, [string]$Program, [int]$SlowMs, [switch]$TooLong) {
    Write-Host "== $Case"
    $run = $null
    try {
        Edit-Settings { param($settings) $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'never' -Force }
        $offset = Get-LogLength
        $run = Start-Dock $Program "slow-icons=$SlowMs"
        foreach ($n in 1..10) { Save-Band "$Case-$('{0:d2}' -f $n)"; Start-Sleep -Milliseconds 300 }
        Wait-Until -TimeoutMs ($SlowMs + 6000) -What 'the icons and the taskbar' -Condition {
            $now = [string](Read-LogSince $offset)
            $now -match 'apps: icons read' -and $now -match 'step="taskbar_hidden"'
        } | Out-Null
        Save-Band "$Case-at-rest"
        $log = [string](Read-LogSince $offset)
        @($log -split "`n" | Where-Object { $_ -match "apps: icons read|step=`"(page_loaded|apps_listed|drawn_on_screen|taskbar_hidden)" }) | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        $drawn = $log.IndexOf('step="drawn_on_screen"')
        $gone = $log.IndexOf('step="taskbar_hidden"')
        $read = $log.IndexOf('step="apps_listed"')
        Assert ($drawn -ge 0 -and $gone -gt $drawn) "$Case`: the dock was drawn, and Windows' taskbar went after that"
        if ($TooLong) {
            Assert ($drawn -ge 0 -and ($read -lt 0 -or $drawn -lt $read)) "$Case`: it didn't wait for icons that take $SlowMs ms"
        } else {
            Assert ($read -ge 0 -and $read -lt $drawn) "$Case`: its icons were there before it was drawn"
        }
        Assert ($log -match 'apps: icons read asked=\d+ ms=\d+ background=false') "$Case`: its own icons were not read in the background"
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $Program $run.Process } catch { Assert $false "$Case`: $($_.Exception.Message)" } }
        Start-Sleep -Milliseconds 800
    }
}

# KD-524: a small window whose lower edge is 4 px into the glass.
function Test-OnlyTouches([string]$Case, [string]$Colour) {
    Write-Host "== $Case"
    $window = $null
    $wasLookAt = $script:lookAt
    try {
        $script:lookAt = Get-LogLength
        $glass = Wait-Glass $Case
        $left = $glass.Left - 60; $top = $glass.Top - 260
        $window = Open-ColourWindow $Colour '' -Title 'Kaleo CI dialog' -Box "$left,$top,$($glass.Right - $glass.Left + 120),264"
        Start-Sleep -Milliseconds 3000
        Save-Band $Case
        $log = [string](Read-LogSince $script:lookAt)
        Assert (-not ($log -match "dock: read |another window is behind|glass: the dock's look")) "$Case`: the dock doesn't turn for it"
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        $script:lookAt = $wasLookAt
        if ($window -and -not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 1200
    }
}

# KD-478: the dock changes while a window is there and shows on. $Change is
# a setting, as Settings would save it.
function Test-ChangesOver([string]$Case, [string]$Tone, [scriptblock]$Change, [string]$Reads = 'dock: read the window behind it while it shows') {
    $at = Get-LogLength
    Edit-Settings $Change
    Start-Sleep -Milliseconds 3000
    Save-Band $Case
    $log = [string](Read-LogSince $at)
    @($log -split "`n" | Where-Object { $_ -match "dock: read |glass: the dock's look|dock settings changed|dock: on its new edge" }) | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Assert ($log.Contains($Reads)) "$Case`: what is behind the dock is read"
    $look = Get-LoggedLook
    Assert ($look.Tone -eq $Tone -and $look.Guard -ne '' -and [int]$look.Guard -ge 55) "$Case`: the dock is $Tone, with glass over the words (logged last: $($look.Tone), guard '$($look.Guard)')"
}

# KD-478: nobody sees the dock for a while. $Hide begins that, and gives
# $Show what it needs to end it once the log has $Began. After $Ended what is
# behind the dock is read, and the look is the window's again. $Paper: the
# colour of that window, which nothing else may stand in front of.
function Test-Unseen([string]$Case, [string]$Tone, [scriptblock]$Hide, [scriptblock]$Show, [string]$Began, [string]$Ended, [string]$Paper = '') {
    Write-Host "== $Case"
    $at = Get-LogLength
    $reads = 'dock: read (the window behind it while it shows|what is behind it before it comes in)'
    try {
        $what = & $Hide
        try {
            Wait-Until -TimeoutMs 30000 -What "'$Began'" -Condition { (Read-LogSince $at).Contains($Began) } | Out-Null
            # Longer than any read waits.
            Start-Sleep -Milliseconds 2500
        } finally { & $Show $what }
        Wait-Until -TimeoutMs 30000 -What "'$Ended'" -Condition { (Read-LogSince $at).Contains($Ended) } | Out-Null
        Start-Sleep -Milliseconds 3000
        Save-Band $Case
        $log = [string](Read-LogSince $at)
        @($log -split "`n" | Where-Object { $_ -match "$reads|glass: the dock's look|a full-screen app opened or closed|memory: (recycled|the dock page)|dock: (hidden|revealed)" }) | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        $from = $log.IndexOf($Began); $to = $log.IndexOf($Ended)
        # The recycle says that it is done after the page has drawn again.
        if ($to -gt $from) { Assert ($log.Substring($from, $to - $from) -notmatch $reads) "$Case`: nothing is read while nobody sees the dock" }
        Assert ($log.Substring($to) -match $reads) "$Case`: what is behind the dock is read after it"
        if ($Paper) {
            $strange = @(Get-StrangePlaces (Get-DockGlassRect) $Paper)
            if ($strange.Count) { throw "the check itself: something else than the $Paper window stands behind the dock, at x $($strange -join ', ')" }
        }
        $look = Get-LoggedLook
        Assert ($look.Tone -eq $Tone -and $look.Guard -ne '' -and [int]$look.Guard -ge 55) "$Case`: the dock is $Tone, with glass over the words (logged last: $($look.Tone), guard '$($look.Guard)')"
    } catch { Assert $false "$Case`: $($_.Exception.Message)" }
}

# Where along the dock something else than a window in the colour $Paper
# stands: seen in the 60 DIP right above the $Glass, block by block. A line of
# words leaves most of a block as it is. The x of each such block.
function Get-StrangePlaces($Glass, [string]$Paper) {
    if ($null -eq $Glass) { throw 'the check itself: the glass was not found' }
    $scale = Get-DisplayScale
    $side = [int](28 * $scale)
    $top = $Glass.Top - 2 * $side - [int](8 * $scale)
    $from = [Drawing.ColorTranslator]::FromHtml($Paper)
    $paperIs = ($from.R + $from.G + $from.B) / 3
    $picture = Get-ScreenBitmap $Glass.Left $top ($Glass.Right - $Glass.Left) (2 * $side)
    try {
        for ($x = 0; $x + $side -le $picture.Width; $x += $side) {
            foreach ($y in 0, $side) {
                $all = for ($dy = 0; $dy -lt $side; $dy += 4) { for ($dx = 0; $dx -lt $side; $dx += 4) { $c = $picture.GetPixel($x + $dx, $y + $dy); ($c.R + $c.G + $c.B) / 3 } }
                if ([math]::Abs(@($all | Sort-Object)[[int]($all.Count / 2)] - $paperIs) -gt 60) { $Glass.Left + $x; break }
            }
        }
    } finally { $picture.Dispose() }
}

# KD-581: the pointer rests on the taskbar's Task View button until Windows' own
# large preview stands open over the dark window, where the dock comes, and then
# Kaleo starts. The pointer moves on: the preview has to go, and the dock has to
# be Dark with glass over the words, within 2 s. $Glass: where the dock's is.
function Test-StartsUnderPreview([string]$Case, [string]$Paper, $Glass) {
    Write-Host "== $Case"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $wasLookAt = $script:lookAt
    $run = $null
    $dark = { param($look) $look.Tone -eq 'Dark' -and $look.Guard -ne '' -and [int]$look.Guard -ge 55 }
    try {
        if ($null -eq $Glass) { throw "the check itself: where the dock's glass is was not found before the start" }
        # Off the bar first: a preview opens when the pointer comes to its button.
        Send-PointerTo 100 60
        Wait-Until -TimeoutMs 15000 -What "Windows' taskbar back" -Condition { Test-TaskbarVisible } | Out-Null
        Start-Sleep -Milliseconds 1500
        $x = [int]($width / 2)
        $id = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty, 'TaskViewButton')
        $bar = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
        $button = if ($bar -ne [IntPtr]::Zero) { [Windows.Automation.AutomationElement]::FromHandle($bar).FindFirst([Windows.Automation.TreeScope]::Descendants, $id) }
        if ($button) { $at = $button.Current.BoundingRectangle; $x = [int](($at.Left + $at.Right) / 2) }
        Write-Host "  the Task View button: $(if ($button) { "at x $x" } else { "not found by its id, so the middle, x $x" })"
        Send-PointerTo $x ($height - 1)
        # The dock is there within a second, and Windows opens none by then: the
        # preview has to stand first.
        $clock = [Diagnostics.Stopwatch]::StartNew()
        # Wider than a button's small name, which stands there as well.
        while (@(Get-StrangePlaces $Glass $Paper).Count -lt 4 -and $clock.ElapsedMilliseconds -lt 15000) { Start-Sleep -Milliseconds 50 }
        $opened = $clock.ElapsedMilliseconds -lt 15000
        Write-Host "  Windows' preview: $(if ($opened) { "open after $($clock.ElapsedMilliseconds) ms" } else { 'none within 15 s' })"
        Save-Band "$Case-0-before-the-start" $height
        $script:lookAt = Get-LogLength
        $run = Start-Dock $script:dock
        Start-Sleep -Milliseconds 5000
        $glass = Wait-Glass $Case
        $before = @(Get-StrangePlaces $glass $Paper)
        $look = Get-LoggedLook
        Write-Host "  before the pointer moves: $(if ($before.Count) { "something stands behind the dock, at x $($before -join ', ')" } else { 'nothing there' }); the dock is $($look.Tone), guard '$($look.Guard)'"
        Save-Band "$Case-a-pointer-rests" $height
        if (-not $opened) {
            Write-NotJudged "$Case`: KD-581, lane 2, the next run of this job: no preview of Windows' own opened before Kaleo started. The picture $Case-0-before-the-start shows what stood there"
            return
        }
        # Along the screen's edge, so that the dock stays.
        Send-PointerTo ([int]($width * 0.77)) ($height - 1)
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $goneAfter = -1; $darkAfter = -1
        while ($clock.ElapsedMilliseconds -lt 6000 -and ($goneAfter -lt 0 -or $darkAfter -lt 0)) {
            $at = $clock.ElapsedMilliseconds
            if ($darkAfter -lt 0 -and (& $dark (Get-LoggedLook))) { $darkAfter = $at }
            if ($goneAfter -lt 0 -and -not @(Get-StrangePlaces $glass $Paper).Count) { $goneAfter = $at }
            Start-Sleep -Milliseconds 50
        }
        Start-Sleep -Milliseconds 1500
        Save-Band "$Case-b-pointer-away" $height
        @([string](Read-LogSince $script:lookAt) -split "`n" | Where-Object { $_ -match "dock: read |another window is behind|glass: the dock's look|step=`"(drawn_on_screen|taskbar_hidden)" }) | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        # Gone already, by itself as the dock came, is as right.
        Assert ($goneAfter -ge 0 -and $goneAfter -le 2000) "$Case`: the pointer moves on and Windows' preview goes (KD-581; $(if ($goneAfter -ge 0) { "after $goneAfter ms" } else { 'not within 6 s' }), 2000 at most)"
        Assert ($darkAfter -ge 0 -and $darkAfter -le 2000) "$Case`: the dock is Dark, with glass over the words (KD-581; $(if ($darkAfter -ge 0) { "after $darkAfter ms" } else { 'not within 6 s' }), 2000 at most)"
        $look = Get-LoggedLook
        Assert (& $dark $look) "$Case`: and so it stays (logged last: $($look.Tone), guard '$($look.Guard)')"
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        $script:lookAt = $wasLookAt
        Send-PointerTo 100 60
        if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $script:dock $run.Process } catch { Assert $false "$Case`: $($_.Exception.Message)" } }
        Start-Sleep -Milliseconds 800
    }
}
function Send-Bench([string]$Name) {
    $handle = [Threading.EventWaitHandle]::OpenExisting("Local\$Name")
    try { [void]$handle.Set() } finally { $handle.Dispose() }
}

# KD-496: a small window the taskbar doesn't show, as a dialog or a video in
# a window of its own, comes behind a dock that shows, moves away, comes
# back and is hidden. The dock takes the look for it each time, and the one
# it had before when the window is gone: over the bare desktop, or over an
# app's window in full size ($Under, its colour). Only an app's own window
# counted before, so a dark dialog left the dock's dark ink on it.
# -Behind: it comes without being in front, and nothing but the window itself
# says that it is there.
function Test-Small([string]$Case, [string]$Colour, [string]$Tone, [string]$Under, [switch]$Behind) {
    Write-Host "== $Case"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $before = if ($Tone -eq 'Dark') { 'Light' } else { 'Dark' }
    $title = 'Kaleo CI dialog'
    $said = { param($look) "logged last: $($look.Tone), guard '$($look.Guard)'" }
    $app = $null; $window = $null
    $wasLookAt = $script:lookAt
    try {
        if ($Under) { $app = Open-ColourWindow $Under '' }
        Send-PointerTo ([int]($width / 2)) ($height - 1)
        Wait-Until -TimeoutMs 8000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
        $script:smallOver = $null
        Wait-Until -TimeoutMs 8000 -What "the dock's glass" -Condition { $script:smallOver = Get-DockGlassRect; $null -ne $script:smallOver } | Out-Null
        $glass = $script:smallOver
        $look = Wait-Look { param($look) $look.Tone -eq $before } 4000
        if ($look.Tone -ne $before) { throw "the check itself: the dock is $before before the small window comes ($(& $said $look))" }
        Save-Band "$Case-a-before"
        # All of the dock and 60 px to its sides, and well over its upper
        # edge, so there is a place to ask whose window is there.
        $left = $glass.Left - 60; $top = $glass.Top - 260
        $wide = $glass.Right - $glass.Left + 120; $high = $height - $top
        $front = [KaleoCi.Native]::GetForegroundWindow()
        $window = Open-ColourWindow $Colour '' -Title $title -Box "$left,$top,$wide,$high" -Behind:$Behind
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
        $shows = $false
        try { $shows = Wait-Until -TimeoutMs 5000 -What 'the small window on the screen' -Condition { (Get-WindowAtPoint ($left + 40) ($top + 120)) -eq $hwnd } } catch { }
        if (-not $shows) { throw 'the check itself: the small window has to lie over the others, and does not' }
        if ($Behind -and [KaleoCi.Native]::GetForegroundWindow() -ne $front) {
            Write-NotJudged "$Case`: KD-496, lane 2, the next run of this job: a window that comes without being in front. Windows brought this one to the front"
        }
        $steps = @(
            [pscustomobject]@{ Name = 'came'; Tone = $Tone; Do = { } }
            [pscustomobject]@{ Name = 'moved away'; Tone = $before; Do = { [void][KaleoCi.Native]::MoveWindow($hwnd, $left, 0, $wide, 200, $true) } }
            [pscustomobject]@{ Name = 'moved back'; Tone = $Tone; Do = { [void][KaleoCi.Native]::MoveWindow($hwnd, $left, $top, $wide, $high, $true) } }
            [pscustomobject]@{ Name = 'was hidden'; Tone = $before; Do = { [void][KaleoCi.Native]::ShowWindow($hwnd, 0) } }
        )
        foreach ($step in $steps) {
            & $step.Do
            $want = $step.Tone
            $look = Wait-Look { param($look) $look.Tone -eq $want } 4000
            Save-Band "$Case-b-$($step.Name -replace ' ', '-')"
            Assert (Test-DockAtRest) "$Case`: the small window $($step.Name) and the dock is still there"
            Assert ($look.Tone -eq $want) "$Case`: the small window $($step.Name) and the dock is $want ($(& $said $look))"
            Assert-InInk "$Case, $($step.Name)" 'the clock' (Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. ') $want
        }
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        $script:lookAt = $wasLookAt
        Send-PointerTo 100 60
        foreach ($one in $window, $app) {
            if ($one -and -not $one.HasExited) { $one | Stop-Process -Force -ErrorAction SilentlyContinue }
        }
        Start-Sleep -Milliseconds 1200
    }
}

# KD-516, with $Tone picked by hand and a wallpaper that goes against it: on
# the desktop the dock's texts have help, over Settings none (SettingsWindow.ps1).
function Test-SettingsBehind([string]$Tone, [string]$Wallpaper) {
    $case = "settings-$($Tone.ToLowerInvariant())"
    Write-Host "== $case"
    $wasLookAt = $script:lookAt
    $said = { param($look) "logged last: $($look.Tone), guard '$($look.Guard)', help $($look.Help)" }
    $onDesktop = { param($look) $look.Tone -eq $Tone -and $look.Help -gt 0 }
    $overIt = { param($look) $look.Tone -eq $Tone -and $look.Help -eq 0 }
    try {
        Set-Wallpaper $Wallpaper
        $script:run = $run = Start-Styled 'clear' 'inTheWay' -Tone $Tone.ToLowerInvariant()
        Wait-Until -TimeoutMs 8000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
        $look = Wait-Look $onDesktop
        if (-not (& $onDesktop $look)) { throw "the check itself: $Tone against this wallpaper has to have help on the desktop, and has none ($(& $said $look))" }
        [void](Open-Settings)
        Send-PointerTo 100 60
        Start-Sleep -Milliseconds 300
        if ((Test-SettingsDark) -ne ($Tone -eq 'Dark')) { throw "the check itself: Settings has to be $Tone here, and is not" }
        $script:settingsOver = $null
        Wait-Until -TimeoutMs 8000 -What "the dock's glass" -Condition { $script:settingsOver = Get-DockGlassRect; $null -ne $script:settingsOver } | Out-Null
        $glass = $script:settingsOver
        $r = Get-WindowRect (Get-SettingsWindow)
        if ($r.Left -gt $glass.Left -or $r.Right -lt $glass.Right) { throw "the check itself: Settings ($($r.Left) to $($r.Right)) has to reach past the dock ($($glass.Left) to $($glass.Right)), and does not" }
        $away = [int](4 * (Get-DisplayScale))
        $behind = $glass.Top - [int](300 * (Get-DisplayScale))
        Write-Host "  Settings is $($r.Right - $r.Left) by $($r.Bottom - $r.Top), the glass begins at $($glass.Top)"
        if ($away + $r.Bottom - $r.Top -gt $glass.Top) { throw 'the check itself: there is no room for Settings clear of the dock on this screen' }
        $steps = @(
            [pscustomobject]@{ Name = 'dragged clear of it'; Over = $false; Do = { Move-SettingsTo $away } }
            [pscustomobject]@{ Name = 'dragged behind it'; Over = $true; Do = { Move-SettingsTo $behind } }
            [pscustomobject]@{ Name = 'dragged away again'; Over = $false; Do = { Move-SettingsTo $away } }
            [pscustomobject]@{ Name = 'dragged back'; Over = $true; Do = { Move-SettingsTo $behind } }
            [pscustomobject]@{ Name = 'minimised'; Over = $false; Do = { Invoke-SettingsButton 'Minimise' } }
            [pscustomobject]@{ Name = 'opened again where it was'; Over = $true; Do = { [void](Open-Settings) } }
            [pscustomobject]@{ Name = 'closed'; Over = $false; Do = { Invoke-SettingsButton 'Close' } }
        )
        foreach ($step in $steps) {
            & $step.Do
            Send-PointerTo 100 60
            $want = if ($step.Over) { $overIt } else { $onDesktop }
            $look = Wait-Look $want 4000
            Save-Band "$case-$($step.Name -replace ' ', '-')"
            if ($step.Name -like 'opened again*') {
                # What a buyer does: minimise it and open it from the dock again.
                Save-Band "$case-$($step.Name -replace ' ', '-')-whole-screen" ([KaleoCi.Native]::GetSystemMetrics(1))
                Assert ([KaleoCi.Native]::GetForegroundWindow() -eq (Get-SettingsWindow)) "$case`: Settings $($step.Name) is in front of every other window"
                $now = Get-WindowRect (Get-SettingsWindow)
                Assert ([math]::Abs($now.Left - $r.Left) -le 4 -and [math]::Abs($now.Top - $behind) -le 4) "$case`: Settings $($step.Name) stands there ($($now.Left), $($now.Top); $($r.Left), $behind wanted)"
            }
            Assert (Test-DockAtRest) "$case`: Settings $($step.Name) and the dock is there"
            Assert (& $want $look) "$case`: Settings $($step.Name) and the dock has the look for $(if ($step.Over) { 'it' } else { 'the bare desktop' }) ($(& $said $look))"
            Assert-InInk "$case, $($step.Name)" 'the clock' (Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. ') $Tone
        }
    } catch {
        Assert $false "$case`: $($_.Exception.Message)"
    } finally {
        Close-OwnWindow 'Kaleo Dock settings'
        Send-PointerTo 100 60
        Start-Sleep -Milliseconds 800
        if ($run) { Stop-Dock $script:dock $run.Process; $script:run = $null }
        $script:lookAt = $wasLookAt
    }
}

# A light wallpaper with as much to read in it as a page of words, so a dock
# that takes it for a window has the glass for one.
function New-BlocksWallpaper {
    $path = Join-Path $OutDir 'wallpaper-blocks.bmp'
    $bitmap = New-Object Drawing.Bitmap 1920, 1080
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.ColorTranslator]::FromHtml('#F2F0EA'))
    $ink = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml('#6E7480'))
    for ($y = 0; $y -lt 1080; $y += 24) {
        # Not where Windows Server writes its own name and build, near white:
        # those are no wallpaper, and can't be read on the plain ground.
        $end = if ($y -gt 860) { 1300 } else { 1920 }
        for ($x = ($y % 72); $x -lt $end; $x += 26) { $g.FillRectangle($ink, $x, $y, 9, 12) }
    }
    $ink.Dispose()
    $g.Dispose()
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    return $path
}

# KD-496: a gadget lies over the dock's place and is clear there. The desktop
# is bare all the same, so the dock has 30 % more glass at most, while it
# shows and when it comes again. A dark window that comes under the gadget
# turns the dock dark, and its going turns it back: the gadget is on top all
# the time and must not hide that.
function Test-Gadget([string]$Case) {
    Write-Host "== $Case"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $title = 'Kaleo CI clear window'
    $gadget = $null; $app = $null
    $wasLookAt = $script:lookAt
    $said = { param($look) "logged last: $($look.Tone), guard '$($look.Guard)'" }
    $clear = { param($look) $look.Tone -eq 'Light' -and ($look.Guard -eq '' -or [int]$look.Guard -le 30) }
    try {
        Send-PointerTo ([int]($width / 2)) ($height - 1)
        Wait-Until -TimeoutMs 8000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
        $script:gadgetOver = $null
        Wait-Until -TimeoutMs 8000 -What "the dock's glass" -Condition { $script:gadgetOver = Get-DockGlassRect; $null -ne $script:gadgetOver } | Out-Null
        $glass = $script:gadgetOver
        $look = Wait-Look $clear 4000
        if (-not (& $clear $look)) { throw "the check itself: the dock is on the bare desktop before the gadget comes ($(& $said $look))" }
        Save-Band "$Case-a-before"
        # Its one bar is at its lower edge, and that is below the screen's.
        $left = $glass.Left - 60; $top = $glass.Top - 260
        $wide = $glass.Right - $glass.Left + 120; $high = $height - $top + 60
        $gadget = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', (Join-Path $PSScriptRoot 'ClearWindow.ps1'), '-Box', "$left,$top,$wide,$high"
        Wait-Until -TimeoutMs 20000 -What 'the gadget' -Condition {
            $script:gadgetWindow = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
            $script:gadgetWindow -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:gadgetWindow)
        } | Out-Null
        # It is heard, waited for and read: nothing may come of it, so there
        # is nothing to wait for but the time.
        Start-Sleep -Milliseconds 3000
        $look = Get-LoggedLook
        Save-Band "$Case-b-came"
        Assert (Test-DockAtRest) "$Case`: the gadget came and the dock is still there"
        Assert (& $clear $look) "$Case`: over a gadget that is clear there the dock stays clear glass, 30 percent at most ($(& $said $look))"
        Send-PointerTo 100 60
        Wait-Until -TimeoutMs 8000 -What 'the dock away' -Condition { Test-DockAway } | Out-Null
        Send-PointerTo ([int]($width / 2)) ($height - 1)
        Wait-Until -TimeoutMs 8000 -What 'the dock at rest again' -Condition { Test-DockAtRest } | Out-Null
        Start-Sleep -Milliseconds 1000
        $look = Get-LoggedLook
        Save-Band "$Case-c-again"
        Assert (& $clear $look) "$Case`: and so it is when the dock comes again ($(& $said $look))"
        $app = Open-ColourWindow $dark ''
        $look = Wait-Look { param($look) $look.Tone -eq 'Dark' } 6000
        Save-Band "$Case-d-window-under-it"
        Assert ($look.Tone -eq 'Dark') "$Case`: a dark window came under the gadget and the dock is Dark ($(& $said $look))"
        $app | Stop-Process -Force -ErrorAction SilentlyContinue
        $look = Wait-Look $clear 6000
        Save-Band "$Case-e-window-gone"
        Assert (& $clear $look) "$Case`: the window went and the dock is as on the desktop ($(& $said $look))"
    } catch {
        Assert $false "$Case`: $($_.Exception.Message)"
    } finally {
        $script:lookAt = $wasLookAt
        Send-PointerTo 100 60
        foreach ($one in $app, $gadget) {
            if ($one -and -not $one.HasExited) { $one | Stop-Process -Force -ErrorAction SilentlyContinue }
        }
        Start-Sleep -Milliseconds 1200
    }
}

# What is behind the dock in one case, and what the dock has to be there.
# $Colour '' is the bare desktop. $Tone: the tone that reads there. $Words:
# 'yes' (something to read behind: glass), 'no' (flat: none for that),
# 'picture' (Frost draws the wallpaper: nothing shows through), 'desktop'
# (no window at all: Clear is clear there, whatever the icons' names, KD-443)
# or 'solid' (the dock is a solid card: nothing shows through at all).
function Test-Over([string]$Case, [string]$Colour, [string]$Ink, [string]$Tone, [string]$Words) {
    Write-Host "== $Case"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    Send-PointerTo 100 60
    $window = if ($Colour) { Open-ColourWindow $Colour $Ink } else { $null }
    try {
        try {
            Wait-Until -TimeoutMs 15000 -What 'the dock away past the edge' -Condition { Test-DockAway } | Out-Null
        } catch {
            Assert $false "$Case`: the dock goes away ($($_.Exception.Message))"
            return
        }
        Start-Sleep -Milliseconds 700
        Save-Band "$Case-a-behind"
        $at = Get-LogLength
        # The pointer rests at the edge, moved there as real input: the
        # dock comes in.
        Send-PointerTo ([int]($width / 2)) ($height - 1)
        try {
            Wait-Until -TimeoutMs 8000 -What 'the dock coming in' -Condition { -not (Test-DockAway) } | Out-Null
        } catch {
            Assert $false "$Case`: the dock comes in when the pointer rests at the edge ($($_.Exception.Message))"
            return
        }
        foreach ($n in 1..3) { Save-Band "$Case-b-first-moment-$n" }
        # A solid dock's ink is the same whatever is behind it: there is
        # no new one that could come late.
        if ($Words -ne 'solid') { Write-NotJudged "$Case`: KD-404, lane 4, real PC list: the ink in the very first frames of the slide. Shown in the pictures $Case-b-first-moment-1 to 3, judged by no number here" }
        try {
            Wait-Until -TimeoutMs 8000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
        } catch {
            Assert $false "$Case`: the dock comes to rest ($($_.Exception.Message))"
            return
        }
        Start-Sleep -Milliseconds 400
        Save-Band "$Case-c-at-rest"
        $log = [string](Read-LogSince $at)
        @($log -split "`n" | Where-Object { $_ -match "dock: read what is behind|glass: the dock's look|another window is behind" }) | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        $read = [regex]::Match($log, 'dock: read what is behind it before it comes in.*?\bms=([\d.]+)')
        # A solid dock has no need of the read, so it may go without.
        if ($Words -ne 'solid') { Assert $read.Success "$Case`: the dock read what is behind it before it came in" }
        if ($read.Success) {
            $ms = [double]$read.Groups[1].Value
            Assert ($ms -lt 100) "$Case`: the read held the dock's reveal for $ms ms (under 100; a stall is 250)"
        }
        $look = Get-LoggedLook
        Assert ($look.Tone -eq $Tone) "$Case`: the dock's look is $Tone (logged last: $($look.Tone), guard '$($look.Guard)')"
        switch ($Words) {
            'yes' { Assert ($look.Guard -ne '' -and [int]$look.Guard -ge 55) "$Case`: with words behind it the dock has glass (guard '$($look.Guard)')" }
            'solid' { Assert ($look.Guard -eq '') "$Case`: a solid dock has no guard (guard '$($look.Guard)')" }
            'desktop' { Assert ($look.Guard -eq '' -or [int]$look.Guard -le 30) "$Case`: on the desktop the dock stays clear glass, 30 percent at most (guard '$($look.Guard)')" }
            'no' { Assert ($look.Guard -eq '') "$Case`: with nothing to read behind it the dock has no more glass (guard '$($look.Guard)')" }
        }
        Assert-InInk $Case 'the clock' (Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. ') $Tone
        Assert-InInk $Case 'the Now playing tile' (Get-NamedRect '^Nothing playing') $Tone
        Assert-InInk $Case 'the Focus tile' (Get-NamedRect ' left\. (Start|Pause)$') $Tone
        # The words behind, in the glass's own top margin.
        # The same rows before the dock came in are in the first picture.
        $glass = Get-DockGlassRect
        $before = if ($null -ne $glass) { Get-MarginContrast $glass "$Case-a-behind" } else { $null }
        $after = if ($null -ne $glass) { Get-MarginContrast $glass } else { $null }
        if ($Words -eq 'desktop') {
            Write-Host "  (a text on an icon's name is judged below, 'patch-': KD-479)"
        } elseif ($Words -in 'yes', 'picture', 'solid') {
            if ($null -eq $before -or $null -eq $after) {
                Write-NotJudged "$Case`: KD-411, lane 4, the next run of this job: the words behind in the glass's margin: the glass was not found (before: '$before', after: '$after')"
            } elseif ($before -lt 4.5) {
                Assert $false "$Case`: the check itself: words cross the glass's margin before the dock comes in (they had $before to 1 there, 4.5 or more is needed)"
            } elseif ($Words -eq 'solid') {
                # The card's own shading, measured in run 51932711557: 1.06
                # at most in Light.
                Assert ($after -lt 1.2) "$Case`: the words behind had $before to 1 in the card's margin and nothing of them shows on it ($after to 1, under 1.2)"
            } else {
                Assert ($after -lt 3) "$Case`: the words behind had $before to 1 in the glass's margin and have $after to 1 through the dock (under 3)"
            }
        }
    } finally {
        Send-PointerTo 100 60
        if ($window -and -not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 1200
    }
}

# Waits up to $TimeoutMs for the look $Is wants, then half a second more:
# the look has to stay.
function Wait-Look([scriptblock]$Is, [int]$TimeoutMs = 3000) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $Is (Get-LoggedLook)) -and $clock.ElapsedMilliseconds -lt $TimeoutMs) { Start-Sleep -Milliseconds 50 }
    Start-Sleep -Milliseconds 500
    return Get-LoggedLook
}
# KD-461: a window full of words over a wallpaper of the other tone, and
# Win+D, there and back. $Wallpaper: the tone the dock has on the desktop.
# On the dark one Windows Server's own name and build stand in near white
# right where the dock comes in, and a dock that came back over them took
# 67 % more glass (run 51960852804): on the desktop it is 30 % at most,
# whatever words are there (KD-443). On the light one they can't be read.
# -StaysOpen: a window without a minimise button. Windows can only lift the
# desktop over it, so it is still open under it, which is what KD-461 is
# about; one that Windows minimised says nothing of that.
function Test-ShownDesktop([string]$Hide, [string]$Wallpaper = 'Light', [switch]$StaysOpen) {
    $case = "win-d-$Hide$(if ($Wallpaper -eq 'Dark') { '-dark-wallpaper' })$(if ($StaysOpen) { '-stays-open' })"
    $over = if ($Wallpaper -eq 'Dark') { 'Light' } else { 'Dark' }
    Write-Host "== $case"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $onWallpaper = { param($look) $look.Tone -eq $Wallpaper -and ($look.Guard -eq '' -or [int]$look.Guard -le 30) }
    $said = { param($look) "logged last: $($look.Tone), guard '$($look.Guard)'" }
    Send-PointerTo 100 60
    $colours = if ($over -eq 'Dark') { $dark, $darkInk } else { $light, $lightInk }
    $window = Open-ColourWindow $colours[0] $colours[1] -NoMinimize:$StaysOpen
    try {
        Wait-Until -TimeoutMs 15000 -What 'the dock away past the edge' -Condition { Test-DockAway } | Out-Null
        if ($Hide -eq 'always') {
            Send-PointerTo ([int]($width / 2)) ($height - 1)
            Wait-Until -TimeoutMs 8000 -What 'the dock at rest over the window' -Condition { Test-DockAtRest } | Out-Null
            $look = Wait-Look { param($look) $look.Guard -ne '' }
            Save-Band "$case-a-window"
            Assert ($look.Tone -eq $over -and $look.Guard -ne '' -and [int]$look.Guard -ge 55) "$case`: over the window the dock is $over with more glass ($(& $said $look))"
        } else { Save-Band "$case-a-window" }
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI window')
        [KaleoCi.OverWindows]::ShowDesktop()
        # The Windows key alone brings a hidden dock for a moment. One that
        # finds nothing in its way is still there after it.
        if ($Hide -ne 'always') { Start-Sleep -Seconds 6 }
        $look = Wait-Look $onWallpaper
        Save-Band "$case-b-desktop"
        $minimised = [KaleoCi.Native]::IsIconic($hwnd)
        Write-Host "  the window under the shown desktop: minimised $minimised, shown $([KaleoCi.Native]::IsWindowVisible($hwnd))"
        if ($StaysOpen -and $minimised) {
            Write-NotJudged "$case`: KD-461, lane 2, real PC list: the dock with a window still open under the shown desktop. Windows minimised this one too, though it has no minimise button"
            return
        }
        Assert (Test-DockAtRest) "$case`: with the desktop shown the dock is there"
        Assert (& $onWallpaper $look) "$case`: with the desktop shown the dock is as on the wallpaper, $Wallpaper with 30 % more glass at most ($(& $said $look))"
        Assert-InInk $case 'the clock' (Get-NamedRect '\b\d{1,2}:\d{2}\b' ' left\. ') $Wallpaper
        [KaleoCi.OverWindows]::ShowDesktop()
        if ($Hide -eq 'always') {
            $look = Wait-Look { param($look) $look.Guard -ne '' -and [int]$look.Guard -ge 55 }
            Save-Band "$case-c-window-again"
            Assert ($look.Guard -ne '' -and [int]$look.Guard -ge 55) "$case`: with the window back behind it the dock has more glass again ($(& $said $look))"
        } else {
            $away = $false
            try { $away = Wait-Until -TimeoutMs 9000 -What 'the dock away again' -Condition { Test-DockAway } } catch { }
            Save-Band "$case-c-window-again"
            Assert $away "$case`: with the window back in its way the dock goes again"
        }
    } catch {
        Assert $false "$case`: $($_.Exception.Message)"
    } finally {
        Send-PointerTo 100 60
        if (-not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 1200
    }
}

# A dock in one glass style and one way of hiding, started fresh, as glass
# or as the solid card; if it is not what was asked for, the check stops.
function Start-Styled([string]$Style, [string]$Hide, [switch]$Solid, [string]$Tone = 'auto') {
    Edit-Settings {
        param($settings)
        $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue $Hide -Force
        $settings | Add-Member -NotePropertyName glass -NotePropertyValue ([pscustomobject]@{ style = $Style; tone = $Tone }) -Force
    }
    Send-PointerTo 100 60
    $script:lookAt = Get-LogLength
    $run = Start-Dock $script:dock
    # Past start-up, whose first hide waits 1.5 s, and the first look.
    Start-Sleep -Seconds 4
    $want = if ($Solid) { 'solid' } else { 'glass' }
    $said = @((Read-LogSince $script:lookAt) -split "`n" | Where-Object { $_ -match 'transparency effects.*surfaces (solid|glass)' }) | Select-Object -Last 1
    if ($said -notmatch "surfaces $want\b") {
        $script:run = $run
        throw "the dock has to start $want here, and says: '$("$said".Trim())'. Nothing after this is judged"
    }
    return $run
}

$script:dock = try { Find-InstalledDock } catch { Install-Dock $Installer }
$dock = $script:dock
$settingsFile = Join-Path $script:DataDir 'settings.json'
$wasWallpaper = (Get-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
$wasSettings = if (Test-Path $settingsFile) { Get-Content $settingsFile -Raw } else { $null }
$desktop = [Environment]::GetFolderPath('Desktop')
$made = @()
$run = $null
# The read's line is a debug one: the installed build writes those when
# asked (logging.rs).
$env:KALEO_LOG = 'debug'
# The runner has no graphics card, so the dock is solid there (KD-071), and
# a solid dock shows nothing of what is behind it: the first run of this
# check (51932711557) judged that one, not the glass. Glass without Windows'
# blur, as the design shots ask for it; the dock itself has no blur of
# Windows' to lose.
$env:KALEO_BLUR = 'off'
$wasTransparency = (Get-ItemProperty -Path $script:personalize -Name EnableTransparency -ErrorAction SilentlyContinue).EnableTransparency
$dark = '#18181C'; $darkInk = '#ECECF0'
$light = '#FAFAF8'; $lightInk = '#1C1C20'
try {
    if ($null -eq $wasSettings) {
        # A first start writes the settings.
        $run = Start-Dock $dock
        Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
        Stop-Dock $dock $run.Process
        $run = $null
        $wasSettings = Get-Content $settingsFile -Raw
    }
    # Now playing and the Focus timer in the dock, as on the owner's.
    Edit-Settings {
        param($settings)
        $widgets = [pscustomobject]@{
            items = @(
                [pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'focus'; size = 'S'; x = 204; y = 24 }
            )
            dock = @(1, 2)
        }
        $settings | Add-Member -NotePropertyName widgets -NotePropertyValue $widgets -Force
    }
    Set-Transparency 1
    # Before the files below: their names under the dock would ask for glass.
    Set-Wallpaper (New-PlainWallpaper '#16181D' 'dark')
    (New-Object -ComObject Shell.Application).MinimizeAll()
    $run = Start-Styled 'clear' 'inTheWay'
    Test-ShownDesktop 'inTheWay' 'Dark'
    Stop-Dock $dock $run.Process
    $run = $null
    Set-Wallpaper (New-PlainWallpaper '#F2F0EA')
    foreach ($hide in 'always', 'inTheWay') {
        # A dock of its own for each: the look logged last is the case's.
        foreach ($staysOpen in $false, $true) {
            $run = Start-Styled 'clear' $hide
            Test-ShownDesktop $hide -StaysOpen:$staysOpen
            Stop-Dock $dock $run.Process
            $run = $null
        }
    }
    # Files on the desktop, so that icons with names stand on it; whether
    # one lies under the dock is Windows' own arrangement.
    $made = 1..14 | ForEach-Object {
        $file = Join-Path $desktop "Kaleo check note $_.txt"
        Set-Content -Path $file -Value 'A file for the dock check.'
        $file
    }
    (New-Object -ComObject Shell.Application).MinimizeAll()
    foreach ($style in 'clear', 'prism', 'frost') {
        $run = Start-Styled $style 'always'
        # Frost draws the wallpaper's picture, whatever is behind it.
        $over = if ($style -eq 'frost') { 'picture' } else { 'yes' }
        $onDark = if ($style -eq 'frost') { 'Light' } else { 'Dark' }
        Test-Over "always-$style-dark-words" $dark $darkInk $onDark $over
        Test-Over "always-$style-light-words" $light $lightInk 'Light' $over
        if ($style -eq 'clear') { Test-Over "always-$style-dark-flat" $dark '' 'Dark' 'no' }
        Test-Over "always-$style-desktop" '' '' 'Light' 'desktop'
        Stop-Dock $dock $run.Process
        $run = $null
    }
    $run = Start-Styled 'clear' 'inTheWay'
    Test-Over 'inTheWay-clear-dark-words' $dark $darkInk 'Dark' 'yes'
    Test-Over 'inTheWay-clear-light-words' $light $lightInk 'Light' 'yes'
    Stop-Dock $dock $run.Process
    $run = $null
    # Never: a window in full size keeps clear of the dock, and any other can
    # lie under it (KD-524).
    Test-StartsOnNever 'never-starts-over-dark-words' $dark $darkInk $dock ''
    $run = Start-Styled 'clear' 'never'
    Test-Small 'never-small-dark-over-desktop' $dark 'Dark'
    Test-Small 'never-small-dark-over-light-app' $dark 'Dark' $light
    Test-OnlyTouches 'never-small-dark-only-touches' $dark
    Stop-Dock $dock $run.Process
    $run = $null
    # A window that comes behind a dock that shows, in each tone.
    $run = Start-Styled 'clear' 'always'
    Test-ComesBehind 'comes-dark-flat' $dark '' 'Dark'
    Test-ComesBehind 'comes-dark-words' $dark $darkInk 'Dark'
    Test-Small 'small-dark-over-desktop' $dark 'Dark'
    Test-Small 'small-dark-over-desktop-not-in-front' $dark 'Dark' -Behind
    Test-Small 'small-dark-over-light-app' $dark 'Dark' $light
    Stop-Dock $dock $run.Process
    $run = $null
    Set-Wallpaper (New-BlocksWallpaper)
    $run = Start-Styled 'clear' 'always'
    Test-Gadget 'clear-gadget-over-desktop'
    Stop-Dock $dock $run.Process
    $run = $null
    Set-Wallpaper (New-PlainWallpaper '#16181D' 'dark')
    $run = Start-Styled 'clear' 'always'
    Test-ComesBehind 'comes-light-flat' $light '' 'Light'
    Test-ComesBehind 'comes-light-words' $light $lightInk 'Light'
    Test-Small 'small-light-over-dark-app' $light 'Light' $dark
    Stop-Dock $dock $run.Process
    $run = $null
    # A small dock: Settings has to stand clear above it. The dock is as wide
    # as the screen lets it be, and Settings 960: it reaches past both its ends
    # on the machine's own screen, 1024 wide, and on no wider one.
    Set-DockSize 'S'
    $paleWall = New-PlainWallpaper '#F2F0EA'
    $darkWall = New-PlainWallpaper '#16181D' 'dark'
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Test-SettingsBehind 'Light' $darkWall
    Test-SettingsBehind 'Dark' $paleWall
    Set-DockSize 'M'
    Set-Wallpaper (New-PlainWallpaper '#F2F0EA')
    # Over a window without a slide (KD-478), on the light wallpaper and on
    # the dark one, so that the wallpaper's look is always the wrong one.
    Test-StartsOver 'starts-over-dark-words' $dark $darkInk 'Dark'
    Write-Host '== changes, a dark window full of words'
    $run = Start-Styled 'clear' 'never'
    $window = Open-ColourWindow $dark $darkInk
    try {
        Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) ([KaleoCi.Native]::GetSystemMetrics(1) - 1)
        Start-Sleep -Milliseconds 1000
        Test-ChangesOver 'changes-never-to-always' 'Dark' { param($settings) $settings.dock.hide = 'always' }
        Test-ChangesOver 'changes-size' 'Dark' { param($settings) $settings.dock.size = 's' }
        Test-DockSize 'changes-size' 'S'
        Test-Unseen 'unseen-full-screen' 'Dark' { Start-FullWindow } { param($full) Stop-FullWindow $full } 'a full-screen app opened or closed open=true' 'a full-screen app opened or closed open=false'
        Test-ChangesOver 'changes-edge' 'Dark' { param($settings) $settings.dock | Add-Member -NotePropertyName edge -NotePropertyValue 'top' -Force } 'dock: read what is behind it before it comes in'
    } finally {
        Send-PointerTo 100 60
        if (-not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
    }
    Stop-Dock $dock $run.Process
    $run = $null
    Edit-Settings { param($settings) $settings.dock.size = 'm'; $settings.dock.edge = 'bottom' }
    if ($BenchDir) {
        $testBuild = Join-Path $BenchDir 'kaleo-dock-bench.exe'
        Test-StartsOver 'starts-slowly-over-dark-words' $dark $darkInk 'Dark' $testBuild 'start-slow=4000'
        Test-StartsOnNever 'never-starts-slowly-over-dark-words' $dark $darkInk $testBuild 'start-slow=4000'
        Set-Wallpaper (New-PlainWallpaper '#16181D' 'dark')
        Test-FirstStart 'first-start-slow-picture' $testBuild 2600
        Test-SlowIcons 'starts-with-slow-icons' $testBuild 700
        Test-SlowIcons 'starts-with-icons-too-late' $testBuild 3000 -TooLong
        Test-FirstStart 'first-start-picture-too-late' $testBuild 9000 -TooLong
        Set-Wallpaper (New-PlainWallpaper '#F2F0EA')
        $window = Open-ColourWindow $dark $darkInk
        try {
            # The pointer stays off Windows' taskbar until that has gone: over
            # one of its buttons Windows' own large preview opens, and it lay
            # behind the dock in run 161219532333.
            Send-PointerTo 100 60
            # The start on Never above leaves that in the settings.
            Edit-Settings { param($settings) $settings.dock.hide = 'always' }
            $script:lookAt = Get-LogLength
            $run = Start-Dock $testBuild 'renderer-limit,recycle-now'
            Wait-Until -TimeoutMs 15000 -What "Windows' taskbar gone" -Condition { -not (Test-TaskbarVisible) } | Out-Null
            Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) ([KaleoCi.Native]::GetSystemMetrics(1) - 1)
            Start-Sleep -Seconds 8
            Test-Unseen 'unseen-page-drawn-again' 'Dark' { Send-Bench 'KaleoBenchRecycle' } { Send-Bench 'KaleoBenchUnlock' } 'memory: recycled page process' 'memory: the dock page drew again' $dark
            # Without it the case fails and says so.
            $place = try { Wait-Glass 'starts-under-a-preview' } catch { $null }
            Stop-Dock $testBuild $run.Process
            $run = $null
            Test-StartsUnderPreview 'starts-under-a-preview' $dark $place
        } finally {
            Send-PointerTo 100 60
            if (-not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
            if ($run) { try { Stop-Dock $testBuild $run.Process } catch { Assert $false "the test build: $($_.Exception.Message)" }; $run = $null }
        }
    } else {
        Write-NotJudged 'starts-slowly-over-dark-words, never-starts-slowly-over-dark-words, first-start-slow-picture, starts-with-slow-icons, starts-with-icons-too-late, first-start-picture-too-late and unseen-page-drawn-again: KD-478, lane 2, the next run of this job with -BenchDir: they need the test build'
    }
    Set-Wallpaper (New-PlainWallpaper '#16181D' 'dark')
    Test-StartsOver 'starts-over-light-words' $light $lightInk 'Light'
    Set-Wallpaper (New-PlainWallpaper '#F2F0EA')
    # What lies right behind the dock's texts (KD-479, KD-499).
    try {
        Start-Icons
        $wallpapers = [ordered]@{
            'flat-light' = New-PlainWallpaper '#DCE4E6' 'patch-light'
            'busy-light' = New-BusyWallpaper '#DFE7E2', '#B9CFC4', '#F1E6D2', '#9FBFB2', '#E9D3B8', '#C9D8E6' 'light'
            'flat-dark' = New-PlainWallpaper '#1B2338' 'patch-dark'
            'busy-dark' = New-BusyWallpaper '#1D2B3A', '#31475A', '#0F1A24', '#3A4A3C', '#26313C', '#4A3C2F' 'dark'
        }
        foreach ($name in $wallpapers.Keys) {
            Set-Wallpaper $wallpapers[$name]
            $run = Start-Styled 'clear' 'always'
            $tone = if ($name -like '*light') { 'Light' } else { 'Dark' }
            $look = Get-LoggedLook
            Assert ($look.Tone -eq $tone) "patch-$name`: the dock is $tone on it (logged: $($look.Tone))"
            Test-Patches $name $tone
            if ($name -eq 'flat-light') {
                # What changes while the dock shows.
                Test-IconChanges 'patch-icon-changes' 'Light'
                Find-ClockHere
                Test-OtherWallpaper 'patch-wallpaper-outside-dark' 'Dark' { Set-Wallpaper $wallpapers['flat-dark'] }
                Test-OtherWallpaper 'patch-wallpaper-outside-light' 'Light' { Set-Wallpaper $wallpapers['flat-light'] }
                Test-HalfWallpaper 'patch-half-light-dark' '#F2F0EA' '#18181C'
                Test-HalfWallpaper 'patch-half-dark-light' '#18181C' '#F2F0EA'
            }
            Stop-Dock $dock $run.Process
            $run = $null
        }
        # On a dock of another size the widgets and the tray are zoomed, and
        # their patches have to be where they are drawn.
        Set-Wallpaper $wallpapers['flat-light']
        $run = Start-Styled 'clear' 'inTheWay'
        Test-IconDragged 'patch-icon-dragged' 'Light'
        Stop-Dock $dock $run.Process
        $run = $null
        foreach ($size in 'S', 'L') {
            Set-DockSize $size
            $run = Start-Styled 'clear' 'always'
            Test-OtherSize "patch-size-$($size.ToLowerInvariant())" 'Light' $size
            Stop-Dock $dock $run.Process
            $run = $null
        }
        Set-DockSize 'M'
        # The other tone than the wallpaper's, picked by hand; the same three
        # on Auto; and the picked ones on a dock of size S and L and on a
        # screen at 125 percent.
        Start-Neighbours
        try {
            $middle = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)
            $half = New-HalfWallpaper $middle '#1B2338' '#DCE4E6' 'picked-half'
            $flatLight = $wallpapers['flat-light']; $flatDark = $wallpapers['flat-dark']
            $size = 'M'; $percent = 100; $wasScreen = $null
            foreach ($picked in @(
                    @{ Case = 'patch-picked-dark'; On = $flatLight; Tone = 'Dark'; Tiles = 'all' }
                    @{ Case = 'patch-picked-light'; On = $flatDark; Tone = 'Light'; Tiles = 'all' }
                    @{ Case = 'patch-picked-dark-half'; On = $half; Tone = 'Dark'; Tiles = 'half' }
                    @{ Case = 'patch-auto-light'; On = $flatLight; Tone = 'Light'; Auto = $true; Tiles = 'none' }
                    @{ Case = 'patch-auto-dark'; On = $flatDark; Tone = 'Dark'; Auto = $true; Tiles = 'none' }
                    @{ Case = 'patch-auto-half'; On = $half; Tone = ''; Auto = $true; Tiles = 'any' }
                    @{ Case = 'patch-picked-dark-s'; On = $flatLight; Tone = 'Dark'; Tiles = 'all'; Size = 'S' }
                    @{ Case = 'patch-picked-light-s'; On = $flatDark; Tone = 'Light'; Tiles = 'all'; Size = 'S' }
                    @{ Case = 'patch-picked-dark-l'; On = $flatLight; Tone = 'Dark'; Tiles = 'all'; Size = 'L' }
                    @{ Case = 'patch-picked-light-l'; On = $flatDark; Tone = 'Light'; Tiles = 'all'; Size = 'L' }
                    @{ Case = 'patch-picked-dark-125'; On = $flatLight; Tone = 'Dark'; Tiles = 'all'; Percent = 125 }
                    @{ Case = 'patch-picked-light-125'; On = $flatDark; Tone = 'Light'; Tiles = 'all'; Percent = 125 }
                    @{ Case = 'patch-picked-light-s-125'; On = $flatDark; Tone = 'Light'; Tiles = 'all'; Size = 'S'; Percent = 125 }
                    @{ Case = 'patch-picked-dark-wide'; On = $flatLight; Tone = 'Dark'; Tiles = 'all'; Wide = $true }
                    @{ Case = 'patch-picked-light-wide'; On = $flatDark; Tone = 'Light'; Tiles = 'all'; Wide = $true })) {
                $wants = if ($picked.Percent) { $picked.Percent } else { 100 }
                if ($wants -ne $percent) { Set-DisplayScale $wants; $percent = $wants; Start-Sleep -Seconds 2 }
                $wants = if ($picked.Size) { $picked.Size } else { 'M' }
                if ($wants -ne $size) { $size = $wants; Set-DockSize $size }
                # A screen on which the dock has room for the date.
                if ($picked.Wide -and -not $wasScreen) {
                    $wasScreen = Get-DisplayResolution
                    $answer = Set-DisplayResolution 1920 1080
                    Start-Sleep -Seconds 3
                    $wide = Get-DisplayResolution
                    Write-Host "  the screen: 1920 x 1080 asked for (Windows answered $answer), $($wide.Width) x $($wide.Height) now"
                }
                Set-Wallpaper $picked.On
                $tone = if ($picked.Auto) { 'auto' } else { $picked.Tone.ToLowerInvariant() }
                $run = Start-Styled 'clear' 'always' -Tone $tone
                Test-PickedTone $picked.Case $picked.Tone $picked.Tiles ($percent / 100) $size -Wide:([bool]$picked.Wide)
                Stop-Dock $dock $run.Process
                $run = $null
            }
        } finally {
            if ($wasScreen) { [void](Set-DisplayResolution $wasScreen.Width $wasScreen.Height); Start-Sleep -Seconds 3 }
            Set-DisplayScale 100
            Set-DockSize 'M'
            Stop-Neighbours
        }
        # A Scene's own wallpaper: the test build, with the made-up pictures
        # beside it, a light one at Alt+4 and a dark one at Alt+6.
        if ($BenchDir) {
            # Filling the screen: with Windows' Fit a screen that isn't 16:9
            # has a black bar right behind the dock.
            Add-Type -Path (Join-Path $PSScriptRoot 'Walls.cs')
            [KaleoCi.Walls]::Set($wallpapers['flat-dark'], 4)
            Start-Sleep -Seconds 1
            $library = Join-Path $BenchDir 'wallpapers'
            $pictures = Join-Path $PSScriptRoot '..\..\crates\core\src\wallpapers\test'
            New-Item -ItemType Directory -Force -Path $library | Out-Null
            Copy-Item (Join-Path $pictures '*.jpg'), (Join-Path $pictures 'library.json') $library -Force
            $testBuild = Join-Path $BenchDir 'kaleo-dock-bench.exe'
            # On Auto again: the cases before this pick a tone by hand, and a
            # dock with Light picked stays Light over any wallpaper (KD-512).
            Edit-Settings {
                param($settings)
                $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'always' -Force
                $settings | Add-Member -NotePropertyName glass -NotePropertyValue ([pscustomobject]@{ style = 'clear'; tone = 'auto' }) -Force
            }
            # The second time the page hears, half a second after each change,
            # the patches from before it once more, as when an answer comes
            # late: they must not come back (KD-514).
            foreach ($bench in 'renderer-limit', 'renderer-limit,older-answer') {
                $case = if ($bench -match 'older') { 'patch-older-answer' } else { 'patch-wallpaper-scene' }
                Send-PointerTo 100 60
                $script:lookAt = Get-LogLength
                $run = Start-Dock $testBuild $bench
                try {
                    Wait-Until -TimeoutMs 15000 -What 'the Scene keys' -Condition { (Read-LogSince $script:lookAt) -match 'scenes: Alt\+1' } | Out-Null
                    Start-Sleep -Seconds 4
                    Find-ClockHere
                    foreach ($again in '', '-again') {
                        foreach ($to in @{ Tone = 'Light'; Key = 4 }, @{ Tone = 'Dark'; Key = 6 }) {
                            $began = Get-LogLength
                            Test-OtherWallpaper "$case-$($to.Tone.ToLowerInvariant())$again" $to.Tone { Send-SceneKey $to.Key }
                            if ($bench -notmatch 'older') { continue }
                            $late = [regex]::Matches((Read-LogSince $began), 'patches: an older answer was sent once more on purpose').Count
                            if ($late) { Write-Host "  $late older answers came late" }
                            else { Write-NotJudged "$case-$($to.Tone.ToLowerInvariant())$again`: KD-514, lane 2, the next run of this job: no older answer came late" }
                        }
                    }
                    Send-SceneKey 0
                    Start-Sleep -Seconds 3
                } catch {
                    Assert $false "$case`: $($_.Exception.Message)"
                } finally {
                    Stop-Dock $testBuild $run.Process
                    $run = $null
                }
            }
        } else {
            Write-NotJudged 'patch-wallpaper-scene-light and -dark, patch-older-answer: KD-479, KD-514, lane 2, the next run of this job with -BenchDir: they need the test build'
        }
    } finally {
        Stop-Icons
        Set-Wallpaper (New-PlainWallpaper '#F2F0EA')
    }
    # The solid dock, as it is on a PC without a graphics card or with
    # transparency effects off.
    Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    Set-Transparency 0
    $run = Start-Styled 'clear' 'always' -Solid
    Test-Over 'solid-light-dark-words' $dark $darkInk 'Light' 'solid'
    Stop-Dock $dock $run.Process
    $run = $null
    Set-Wallpaper (New-PlainWallpaper '#16181D' 'dark')
    $run = Start-Styled 'clear' 'always' -Solid
    Test-Over 'solid-dark-light-words' $light $lightInk 'Dark' 'solid'
    Stop-Dock $dock $run.Process
    $run = $null
} catch {
    Assert $false "the check itself: $($_.Exception.Message)"
} finally {
    Remove-Item Env:\KALEO_LOG, Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $dock $run.Process } catch { Write-Host "  the dock did not quit: $($_.Exception.Message)" } }
    if ($null -ne $wasSettings) { Set-Content -Path $settingsFile -Value $wasSettings -Encoding utf8NoBOM -NoNewline }
    # None before: the next check in this job starts as on a new PC.
    elseif (Test-Path $settingsFile) { Remove-Item $settingsFile -Force -ErrorAction SilentlyContinue }
    if ($wasWallpaper) { Set-Wallpaper $wasWallpaper }
    Set-Transparency $wasTransparency
    $made | Where-Object { Test-Path $_ } | Remove-Item -Force -ErrorAction SilentlyContinue
    Write-Shots
}

$failed = $script:failures.Count + $script:known.Count
$line = "The dock over windows: $($script:passed) check(s) passed, $failed failed ($($script:known.Count) known by a number, $($script:failures.Count) not known), $($script:notJudged.Count) judged nothing"
Write-Host $line
if ($script:notJudged.Count) { $script:notJudged | ForEach-Object { Write-Host "  judged nothing: $_" } }
if ($env:GITHUB_STEP_SUMMARY) { "### $line" | Out-File -Append $env:GITHUB_STEP_SUMMARY }
if ($failed) { throw "$failed failed, $($script:failures.Count) of them not known:`n$(@($script:failures) + @($script:known) -join "`n")" }
