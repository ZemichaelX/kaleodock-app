# The dock keeps its place on top of the plain windows (KD-405), on real
# Windows. On the owner's PC it came in under a maximised window. With "Hide the dock automatically: Always" the
# dock keeps no room, a maximised window fills the whole screen, Windows
# calls that busy, and the dock stepped back as for a game and came in
# under the window. The runner's Windows never says busy there, so the test
# build gives that answer itself (shell=busy):
#
# - busy said over a maximised window that draws its own title bar, the
#   dock hidden: it comes in at the screen's edge over that window;
#
# and the net under it: the check takes the dock's place away itself, the
# way any program can (SetWindowPos with HWND_NOTOPMOST), and looks at what
# Windows says is at the dock's place:
#
# - a plain window clicked over the dock;
# - the same after a clear window over the whole screen came and went;
# - the dock hidden, a maximised window in front: it comes in at the
#   screen's edge over that window;
# and, for this build only:
# - its place taken again and again: it takes it back at most ten times,
#   says so once and rests, and a reveal still brings it in on top;
# - an open menu stays over the dock as the dock takes its place back.
#
# -Expect caught runs the test build with the faults put back (on-top-once:
# the dock asks once and never looks, and busy counts over a maximised
# window) and passes only if every case it judged went red. A case this PC
# can't set up is NOT JUDGED, which is not a pass: either run fails for it,
# and the last line names them.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [ValidateSet('clean', 'caught')] [string]$Expect = 'clean'
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
public static class Order {
    [DllImport("user32.dll", SetLastError = true)] static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int w, int h, uint flags);
    [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr hwnd, int index);
    // HWND_NOTOPMOST; SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE.
    public static bool TakePlace(IntPtr dock) { return SetWindowPos(dock, new IntPtr(-2), 0, 0, 0, 0, 0x13); }
    // GWL_EXSTYLE, WS_EX_TOPMOST.
    public static bool Topmost(IntPtr hwnd) { return (GetWindowLongW(hwnd, -20) & 0x8) != 0; }
    // GWL_STYLE.
    public static uint StyleOf(IntPtr hwnd) { return unchecked((uint)GetWindowLongW(hwnd, -16)); }
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr hwnd);
}
}
'@

$script:rows = [System.Collections.Generic.List[string]]::new()
$script:red = [System.Collections.Generic.List[string]]::new()
$script:green = [System.Collections.Generic.List[string]]::new()
$script:unjudged = [System.Collections.Generic.List[string]]::new()
$tookBack = 'it was not on top of the plain windows; it is again'
$rests = "something keeps taking the dock's place on top"

function Say([string]$Word, [string]$Case, [string]$Why) {
    $line = "$Word | $Case | $Why"
    Write-Host "  $line"
    $script:rows.Add($line)
}
function Pass([string]$Case, [string]$Why) { $script:green.Add($Case); Say 'PASS' $Case $Why }
function Fail([string]$Case, [string]$Why) { $script:red.Add($Case); Say 'FAIL' $Case $Why }
function Skip([string]$Case, [string]$Why) { $script:unjudged.Add($Case); Say 'NOT JUDGED' $Case $Why }

function Get-Dock { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Test-DockAt($At) { (Get-WindowAtPoint $At.X $At.Y) -eq (Get-Dock) }
function Get-Lines([long]$From, [string]$Text) { @((Read-LogSince $From) -split "`n" | Where-Object { $_.Contains($Text) }) }

# Whether the dock is at $At for all of 2 s, given 2 s to get there.
function Test-Stays($At) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not (Test-DockAt $At)) {
        if ($clock.ElapsedMilliseconds -gt 2000) { return $false }
        Start-Sleep -Milliseconds 20
    }
    $clock.Restart()
    while ($clock.ElapsedMilliseconds -lt 2000) {
        if (-not (Test-DockAt $At)) { return $false }
        Start-Sleep -Milliseconds 20
    }
    return $true
}

# Takes the dock's place away. $true once it was really gone: Windows shows
# the dock without it, or the dock has already said that it took it back.
function Take-Place([long]$From) {
    $dock = Get-Dock
    $said = @(Get-Lines $From $tookBack).Count
    if (-not [KaleoCi.Order]::TakePlace($dock)) { return $false }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 1500) {
        if (-not [KaleoCi.Order]::Topmost($dock)) { return $true }
        if (@(Get-Lines $From $tookBack).Count -gt $said) { return $true }
        Start-Sleep -Milliseconds 10
    }
    return $false
}

# Clicks the plain window's title bar, as the user does: it comes in front.
function Click-Plain($Process) {
    $r = Get-FrameBounds $Process.MainWindowHandle
    Send-Click ([int]($r.Left + 120)) ([int]($r.Top + 12))
    Start-Sleep -Milliseconds 400
    return [KaleoCi.Native]::GetForegroundWindow() -eq $Process.MainWindowHandle
}

function Open-Plain {
    $process = Start-Process notepad -PassThru
    Wait-Until -What 'the plain window' -Condition { $process.Refresh(); $process.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    return $process
}

# The plain window over the middle of the dock: its title bar above it.
function Set-OverDock($Process, $At) {
    [void][KaleoCi.Native]::ShowWindow($Process.MainWindowHandle, 9)
    [void][KaleoCi.Native]::MoveWindow($Process.MainWindowHandle, $At.X - 240, $At.Y - 220, 480, 300, $true)
    Start-Sleep -Milliseconds 300
    $r = Get-FrameBounds $Process.MainWindowHandle
    return $r.Left -lt $At.X -and $r.Right -gt $At.X -and $r.Top -lt $At.Y -and $r.Bottom -gt $At.Y
}

function Judge([string]$Case, $At, [string]$What) {
    if (Test-Stays $At) { Pass $Case "the dock is $What" }
    else { Fail $Case "Windows finds another window at the dock's place; the dock is topmost: $([KaleoCi.Order]::Topmost((Get-Dock)))" }
}

function Test-Plain($Plain, $At) {
    $case = 'a plain window clicked over the dock'
    $from = Get-LogLength
    if (-not (Set-OverDock $Plain $At)) { Skip $case 'the plain window did not go over the dock'; return }
    if (-not (Test-DockAt $At)) { Skip $case 'the dock was not on top before the case began'; return }
    if (-not (Take-Place $from)) { Skip $case "Windows did not take the dock's place away"; return }
    if (-not (Click-Plain $Plain)) { Skip $case 'the plain window did not come in front'; return }
    Judge $case $At 'on top of it'
}

function Test-Overlay($Plain, $At) {
    $case = 'a clear window over the whole screen came and went'
    $from = Get-LogLength
    $pwsh = (Get-Process -Id $PID).Path
    $overlay = Start-Process $pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'over-all.ps1')`"", '-Look', 'clear'
    try {
        Wait-Until -TimeoutMs 30000 -What 'the clear window' -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI over all') -ne [IntPtr]::Zero } | Out-Null
        # Past what the dock does about it: its five looks take 1 s.
        Start-Sleep -Seconds 3
        if (-not (Take-Place $from)) { Skip $case "Windows did not take the dock's place away"; return }
    } catch {
        Skip $case "the clear window did not come up: $_"
        return
    } finally {
        if (-not $overlay.HasExited) { Stop-Process -Id $overlay.Id -Force -ErrorAction SilentlyContinue }
    }
    Start-Sleep -Seconds 2
    if (-not (Set-OverDock $Plain $At)) { Skip $case 'the plain window did not go over the dock'; return }
    if (-not (Click-Plain $Plain)) { Skip $case 'the plain window did not come in front'; return }
    Judge $case $At 'on top of the plain window after it'
}

function Test-Menu($Plain) {
    $case = 'an open menu stays over the dock'
    [void][KaleoCi.Native]::ShowWindow($Plain.MainWindowHandle, 6)
    Start-Sleep -Milliseconds 500
    try {
        $empty = Get-DockEmptyPoint
        [void](Open-ContextMenu $empty.X $empty.Y)
    } catch { Skip $case "no menu opened: $_"; return }
    $from = Get-LogLength
    $menu = Get-MenuWindow
    $before = Get-WindowRect $menu
    if (-not (Take-Place $from)) { Skip $case "Windows did not take the dock's place away" }
    else {
        Start-Sleep -Milliseconds 600
        $after = Get-WindowRect $menu
        if (-not [KaleoCi.Order]::Topmost((Get-Dock))) { Fail $case 'the dock did not take its place back with a menu open' }
        elseif (-not (Test-MenuShown)) { Fail $case 'the menu closed, or the dock lies over it' }
        elseif ("$($before.Left),$($before.Top)" -ne "$($after.Left),$($after.Top)") { Fail $case 'the menu moved' }
        else { Pass $case 'the dock has its place again and the menu is still open over it' }
    }
    Send-Click 100 60
    Start-Sleep -Milliseconds 500
}

function Set-DockHide([string]$Mode) {
    $file = Join-Path $script:DataDir 'settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue $Mode -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
}

# The pointer away and the dock gone by itself.
function Wait-Hidden($At) {
    Send-PointerTo 100 60
    try { Wait-Until -TimeoutMs 10000 -What 'the dock hidden' -Condition { -not (Test-DockAt $At) } | Out-Null } catch { return $false }
    # Its slide is over.
    Start-Sleep -Milliseconds 800
    return $true
}

function Test-Reveal($Plain, $At) {
    $case = 'the dock comes in over a maximised window'
    $from = Get-LogLength
    [void][KaleoCi.Native]::ShowWindow($Plain.MainWindowHandle, 3)
    if (-not (Wait-Hidden $At)) { Skip $case 'the dock did not hide by itself'; return }
    if (-not (Take-Place $from)) { Skip $case "Windows did not take the dock's place away"; return }
    if (-not (Click-Plain $Plain)) { Skip $case 'the maximised window did not come in front'; return }
    if ((Get-WindowAtPoint $At.X $At.Y) -ne $Plain.MainWindowHandle) { Skip $case "the maximised window is not at the dock's place"; return }
    Send-PointerTo $At.X ([KaleoCi.Native]::GetSystemMetrics(1) - 1)
    Judge $case $At 'on top of it'
}

# The owner's case (KD-405). Starts the dock itself, with the window
# already there, and leaves it running in $script:run.
function Test-Busy([string]$Bench, [string]$Scenario, $At) {
    $case = 'Windows says busy over a maximised window with its own title bar'
    $pwsh = (Get-Process -Id $PID).Path
    $app = Start-Process $pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'over-all.ps1')`"", '-Look', 'frame'
    try {
        try {
            Wait-Until -TimeoutMs 30000 -What 'the maximised window' -Condition {
                $script:made = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI over all')
                $script:made -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:made)
            } | Out-Null
        } catch { Skip $case "the maximised window did not come up: $_"; return }
        $hwnd = $script:made
        $from = Get-LogLength
        $script:run = Start-Dock $Bench "$Scenario,shell=busy"
        # Past start-up, the first hide and the looks for a full-screen app.
        Start-Sleep -Seconds 5
        $style = [KaleoCi.Order]::StyleOf($hwnd)
        $box = Get-FrameBounds $hwnd
        $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
        $whole = Get-WindowRect $hwnd
        Write-Host ("  the window: style 0x{0:x8}, maximised {1}, seen at {2},{3}-{4},{5}, its box {6},{7}-{8},{9}, on {10} x {11}" -f $style, [KaleoCi.Order]::IsZoomed($hwnd), $box.Left, $box.Top, $box.Right, $box.Bottom, $whole.Left, $whole.Top, $whole.Right, $whole.Bottom, $w, $h)
        # WS_THICKFRAME without all of WS_CAPTION, over the whole screen.
        $staged = [KaleoCi.Order]::IsZoomed($hwnd) -and ($style -band 0x40000) -ne 0 -and ($style -band 0xC00000) -ne 0xC00000 -and
            $box.Left -le 0 -and $box.Top -le 0 -and $box.Right -ge $w -and $box.Bottom -ge $h
        if (-not $staged) { Skip $case 'this PC did not make the window as meant (the line above)'; return }
        if (-not (Wait-Hidden $At)) { Skip $case 'the dock did not hide by itself'; return }
        if ((Get-WindowAtPoint $At.X $At.Y) -ne $hwnd) { Skip $case "the maximised window is not at the dock's place"; return }
        if (@(Get-Lines $from "Windows' word on full screen is given").Count -eq 0) { Skip $case 'the test build did not give the answer busy'; return }
        Send-PointerTo $At.X ($h - 1)
        Judge $case $At 'on top of it, and a click there reaches it'
        foreach ($line in @(Get-Lines $from 'asked again whether an app has the whole screen') | Select-Object -Last 2) { Write-Host "  the dock's log: $("$line".Trim())" }
    } finally {
        if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
        Send-PointerTo 100 60
    }
}

function Test-Fight($Plain, $At) {
    $case = 'its place taken again and again'
    if (-not (Wait-Hidden $At)) { Skip $case 'the dock did not hide by itself'; return }
    # Past the five seconds the case before counts in.
    Start-Sleep -Seconds 6
    $from = Get-LogLength
    $dock = Get-Dock
    $refused = 0
    foreach ($turn in 1..40) {
        if (-not [KaleoCi.Order]::TakePlace($dock)) { $refused++ }
        Start-Sleep -Milliseconds 60
    }
    Start-Sleep -Seconds 1
    $back = @(Get-Lines $from $tookBack).Count
    $rest = @(Get-Lines $from $rests).Count
    if ($refused -gt 0 -or $back -eq 0) { Skip $case "Windows refused $refused of 40, and the dock took its place back $back times: nothing to count"; return }
    if ($back -gt 10 -or $rest -ne 1) { Fail $case "taken 40 times in 2.4 s, taken back $back times (at most 10), rested $rest time(s) (once)" }
    elseif ([KaleoCi.Order]::Topmost($dock)) { Fail $case 'the dock says it rests and has its place all the same' }
    else { Pass $case "taken 40 times in 2.4 s, taken back $back times, then it rests" }

    # It rests, so only the reveal itself can put it on top.
    $case = 'a reveal while it rests'
    if ([KaleoCi.Order]::Topmost($dock)) { Skip $case 'the dock does not rest'; return }
    if (-not (Click-Plain $Plain)) { Skip $case 'the maximised window did not come in front'; return }
    Send-PointerTo $At.X ([KaleoCi.Native]::GetSystemMetrics(1) - 1)
    Judge $case $At 'on top of the maximised window'
}

$null = Install-Dock $Installer
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$scenario = 'renderer-limit' + $(if ($Expect -eq 'caught') { ',on-top-once' })
$run = $null
$plain = $null
try {
    Send-PointerTo 100 60
    $run = Start-Dock $bench $scenario
    Start-Sleep -Seconds 4
    $glass = Get-DockGlassRect
    if ($null -eq $glass) { throw "the dock's glass was not found" }
    $at = [pscustomobject]@{ X = [int](($glass.Left + $glass.Right) / 2); Y = [int](($glass.Top + $glass.Bottom) / 2) }
    Write-Host "The dock keeps its place ($Expect): looked at $($at.X), $($at.Y), the test build runs with $scenario"
    $plain = Open-Plain
    Test-Plain $plain $at
    if ($Expect -eq 'caught') {
        # The fault leaves the dock where the case put it: a new one for
        # each case, so each begins with the dock on top.
        Stop-Dock $bench $run.Process
        $run = Start-Dock $bench $scenario
        Start-Sleep -Seconds 4
    }
    Test-Overlay $plain $at
    if ($Expect -eq 'clean') { Test-Menu $plain }
    Stop-Dock $bench $run.Process
    Set-DockHide 'always'
    $run = Start-Dock $bench $scenario
    Start-Sleep -Seconds 4
    Test-Reveal $plain $at
    if ($Expect -eq 'clean') { Test-Fight $plain $at }
    [void][KaleoCi.Native]::ShowWindow($plain.MainWindowHandle, 6)
    Stop-Dock $bench $run.Process
    $run = $null
    Test-Busy $bench $scenario $at
    if ($run -and $run.Process.HasExited) { $script:red.Add('the dock ended'); Say 'FAIL' 'the dock' 'it ended during the check' }
} finally {
    Get-Content $script:LogFile -Tail 40 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  log | $_" }
    if ($plain -and -not $plain.HasExited) { Stop-Process -Id $plain.Id -Force -ErrorAction SilentlyContinue }
    if ($run -and -not $run.Process.HasExited) { Stop-Dock $bench $run.Process }
    try { Set-DockHide 'never' } catch { Write-Host "  the dock's hide setting was not put back: $_" }
}

$count = "$($script:unjudged.Count) NOT JUDGED$(if ($script:unjudged.Count) { ": $($script:unjudged -join '; ')" })"
$verdict = if ($Expect -eq 'caught') { "with the fault put back $($script:red.Count) went red as they should, $($script:green.Count) stayed green; $count" }
else { "$($script:green.Count) passed, $($script:red.Count) failed; $count" }
if ($env:GITHUB_STEP_SUMMARY) {
    "### The dock keeps its place on top ($Expect)`n`n| | Case | |`n|---|---|---|`n$(($script:rows | ForEach-Object { "| $_ |" }) -join "`n")`n`n$verdict`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
Write-Host $verdict
$wrong = if ($Expect -eq 'caught') { $script:green.Count } else { $script:red.Count }
if ($wrong -gt 0 -or $script:unjudged.Count -gt 0) { throw $verdict }
