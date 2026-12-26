# KD-404: with "Hide the dock" on Always or on "When a window is in the
# way" the dock keeps no room and comes in over whatever is there. Its ink
# was picked from the wallpaper all the same: over a dark window on a light
# wallpaper its clock and its tray stood in dark ink on dark (the owner's
# PC, 26 December).
#
# On a plain light wallpaper, for each of the two choices, a dark window
# and then a light one are opened in full size, and the dock is brought in
# at the screen's edge. For each of the four:
#
# - the log says the dock read what is behind it before it came in, and
#   the look it logs last is the one that reads there (Dark over the dark
#   window, Light over the light one);
# - on the screen, once the dock rests, its clock stands out from its
#   glass in that ink: light figures over the dark window, dark ones over
#   the light window. Without the mend the dock stays Light over the dark
#   window: no log line, and no light figure.
#
# Pictures of the first moment (as the glass begins to come in, three in a
# row) and of the dock at rest go to $OutDir and into the log (KALEO_SHOT).
# Whether the ink is already right in the very first frames is seen in
# those pictures and judged by no number here: that line says NOT JUDGED.
#
# Then Hide on Never, the dark window open: nothing is read at all.
#
# A case that can't be judged says NOT JUDGED, never ok; the last line
# counts them.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'dock-over-windows')
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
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
    // The strip a hidden dock keeps is 2 px (autohide.rs, STRIP_PX): its
    // window is clipped to it. 0 where the window has no clip.
    public static int ClipDepth(IntPtr hwnd) {
        RECT box;
        if (GetWindowRgnBox(hwnd, out box) < 2) return 0;
        return Math.Min(box.Bottom - box.Top, box.Right - box.Left);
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
function Save-Band([string]$Name) {
    # The lowest part of the screen, where a bottom dock is.
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $bitmap = Get-ScreenBitmap 0 ($height - 140) $width 140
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

function New-PlainWallpaper([string]$Colour) {
    $path = Join-Path $OutDir 'wallpaper-plain-light.bmp'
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

function Get-Dock { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Test-DockAway { [KaleoCi.OverWindows]::ClipDepth((Get-Dock)) -in 1, 2 }
function Test-DockAtRest {
    $shadow = Get-ShadowWindow
    $shadow -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($shadow)
}

# The clock's place on the screen, by the name Narrator reads (it has the
# time in it), or $null.
function Get-ClockRect {
    $root = [Windows.Automation.AutomationElement]::FromHandle((Get-Dock))
    $all = $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    foreach ($element in $all) {
        if ($element.Current.Name -match '\b\d{1,2}:\d{2}\b') {
            $r = $element.Current.BoundingRectangle
            if ($r.Width -ge 20 -and $r.Height -ge 10) {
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

function Set-Hide([string]$Mode) {
    $file = Join-Path $script:DataDir 'settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue $Mode -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
}

function Open-ColourWindow([string]$Colour) {
    $window = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', (Join-Path $PSScriptRoot 'ColourWindow.ps1'), '-Color', $Colour
    Wait-Until -TimeoutMs 20000 -What "the $Colour window" -Condition {
        [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI window') -ne [IntPtr]::Zero
    } | Out-Null
    return $window
}

# One window behind the dock: the dock away, then brought in at the edge.
function Test-Over([string]$Mode, [string]$Name, [string]$Colour, [string]$Tone) {
    $what = "$Mode, a $Name window"
    Write-Host "== Hide on $what"
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    [void][KaleoCi.Native]::SetCursorPos(100, 60)
    $window = Open-ColourWindow $Colour
    try {
        try {
            Wait-Until -TimeoutMs 15000 -What 'the dock away past the edge' -Condition { Test-DockAway } | Out-Null
        } catch {
            Assert $false "$what`: the dock goes away with the window in full size ($($_.Exception.Message))"
            return
        }
        Start-Sleep -Milliseconds 700
        $at = Get-LogLength
        # The pointer rests at the edge, moved there as real input: the
        # dock comes in.
        Send-PointerTo ([int]($width / 2)) ($height - 1)
        try {
            Wait-Until -TimeoutMs 8000 -What 'the dock coming in' -Condition { -not (Test-DockAway) } | Out-Null
        } catch {
            Assert $false "$what`: the dock comes in when the pointer rests at the edge ($($_.Exception.Message))"
            return
        }
        foreach ($n in 1..3) { Save-Band "$Mode-$Name-a-first-moment-$n" }
        Write-NotJudged "$what`: KD-404, lane 4, real PC list: the ink in the very first frames of the slide. Shown in the pictures $Mode-$Name-a-first-moment-1 to 3, judged by no number here"
        try {
            Wait-Until -TimeoutMs 8000 -What 'the dock at rest' -Condition { Test-DockAtRest } | Out-Null
        } catch {
            Assert $false "$what`: the dock comes to rest ($($_.Exception.Message))"
            return
        }
        Start-Sleep -Milliseconds 400
        Save-Band "$Mode-$Name-b-at-rest"
        $log = [string](Read-LogSince $at)
        @($log -split "`n" | Where-Object { $_ -match "dock: read what is behind|glass: the dock's look|dock: revealed|another window is behind" }) | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        Assert ($log -match 'dock: read what is behind it before it comes in') "$what`: the dock read what is behind it before it came in"
        $looks = [regex]::Matches((Read-LogSince $script:lookAt), "glass: the dock's look look=Some\(TextLook \{ tone: (Light|Dark)")
        $logged = if ($looks.Count) { $looks[$looks.Count - 1].Groups[1].Value } else { '' }
        Assert ($logged -eq $Tone) "$what`: the dock's look is $Tone (logged last: $logged)"
        $clock = Get-ClockRect
        if ($null -eq $clock) {
            Write-NotJudged "$what`: the clock's figures on the screen: the clock was not found in the dock"
        } else {
            $ink = Get-Ink $clock
            $seen = "glass $($ink.Glass), its lightest pixel $($ink.Lighter) above and its darkest $($ink.Darker) below"
            if ($Tone -eq 'Dark') {
                Assert ($ink.Lighter -ge 90) "$what`: the clock's figures are light on its glass ($seen)"
            } else {
                Assert ($ink.Darker -ge 90) "$what`: the clock's figures are dark on its glass ($seen)"
            }
        }
    } finally {
        Send-PointerTo 100 60
        if (-not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 1200
    }
}

$dock = try { Find-InstalledDock } catch { Install-Dock $Installer }
$settingsFile = Join-Path $script:DataDir 'settings.json'
$wasWallpaper = (Get-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
$wasSettings = if (Test-Path $settingsFile) { Get-Content $settingsFile -Raw } else { $null }
$run = $null
try {
    if ($null -eq $wasSettings) {
        # A first start writes the settings.
        $run = Start-Dock $dock
        Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
        Stop-Dock $dock $run.Process
        $run = $null
        $wasSettings = Get-Content $settingsFile -Raw
    }
    Set-Wallpaper (New-PlainWallpaper '#F2F0EA')
    (New-Object -ComObject Shell.Application).MinimizeAll()
    foreach ($mode in 'always', 'inTheWay') {
        Set-Hide $mode
        [void][KaleoCi.Native]::SetCursorPos(100, 60)
        $script:lookAt = Get-LogLength
        $run = Start-Dock $dock
        # Past start-up, whose first hide waits 1.5 s, and the first look.
        Start-Sleep -Seconds 4
        Test-Over $mode 'dark' '#18181C' 'Dark'
        Test-Over $mode 'light' '#FAFAF8' 'Light'
        Stop-Dock $dock $run.Process
        $run = $null
    }
    # Never: windows keep clear of the dock, and it is read on the
    # wallpaper as it always was.
    Write-Host '== Hide on never, a dark window'
    Set-Hide 'never'
    $at = Get-LogLength
    $run = Start-Dock $dock
    Start-Sleep -Seconds 4
    $window = Open-ColourWindow '#18181C'
    try {
        Start-Sleep -Seconds 3
        Save-Band 'never-dark-at-rest'
        $log = [string](Read-LogSince $at)
        Assert (-not ($log -match 'dock: read what is behind|another window is behind')) 'never: the dock reads nothing behind it and watches nothing'
        $looks = [regex]::Matches($log, "glass: the dock's look look=Some\(TextLook \{ tone: (Light|Dark)")
        $logged = if ($looks.Count) { $looks[$looks.Count - 1].Groups[1].Value } else { '' }
        Assert ($logged -eq 'Light') "never: the dock is in the wallpaper's ink, Light (logged last: $logged)"
    } finally {
        if (-not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
    }
} catch {
    Assert $false "the check itself: $($_.Exception.Message)"
} finally {
    if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $dock $run.Process } catch { Write-Host "  the dock did not quit: $($_.Exception.Message)" } }
    if ($null -ne $wasSettings) { Set-Content -Path $settingsFile -Value $wasSettings -Encoding utf8NoBOM -NoNewline }
    if ($wasWallpaper) { Set-Wallpaper $wasWallpaper }
    Get-Process pwsh -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -eq 'Kaleo CI window' } | Stop-Process -Force -ErrorAction SilentlyContinue
    Write-Shots
}

$line = "The dock over windows: $($script:passed) check(s) passed, $($script:failures.Count) failed, $($script:notJudged.Count) judged nothing"
Write-Host $line
if ($script:notJudged.Count) { $script:notJudged | ForEach-Object { Write-Host "  judged nothing: $_" } }
if ($env:GITHUB_STEP_SUMMARY) { "### $line" | Out-File -Append $env:GITHUB_STEP_SUMMARY }
if ($script:failures.Count) { throw "$($script:failures.Count) failed:`n$($script:failures -join "`n")" }
