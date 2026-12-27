# Memory over an hour: does it level off? Starts the installed dock and
# reads its memory (every process: the app, the watchdog, each WebView2
# process) every 2 minutes for 60 minutes.
#
#   -Mode idle    the dock is left alone, with two Notepad windows open.
#   -Mode active  about every 30 s: the Control Center opens and closes,
#                 Notepad's previews open and close, the dock's menu opens
#                 and closes, and the pointer sweeps the icons. UI
#                 Automation finds where once, at the start.
#
# Each reading is taken after 15 s without input, so the dock is in the
# same idle state each time. Fails if, over the last 40 minutes, the
# memory still rises: a least-squares slope above 0.1 MB a minute (4 MB in
# 40 minutes), in the private working set or in committed memory. Names
# the process that grew most either way. 21 readings over 40 minutes, not
# 5 over 20: one reading swings by 1 to 2 MB, enough to flip five.
#
# -RoundsPerMinute keeps the use the same however often it is read: the
# dock is left alone before each reading, so more readings alone would mean
# fewer rounds, less growth and an easier test. 0 is a round about every
# 30 s for as long as there is time.
#
#   -Mode probe-*  one action back to back (the Control Center, the previews,
#                  the menu, the memory level going Low and back, or a UI
#                  Automation client reading the whole dock, with or without
#                  letting go of what it read), to find which one makes
#                  memory grow. Judged over its last 20 minutes by a
#                  limit of its own ($ProbeLimits): over it, the job is
#                  red (KD-321). How each
#                  process grew stands beside it, in one step or over
#                  several readings, as those are two different findings.
#
# The budget, 150 MB, is for the whole process tree: the app, the watchdog
# and every WebView2 process (browser, renderers, GPU, utility, crash
# handler). In the hour-long runs every reading must stay under it in the
# private working set (Task Manager's Memory column, summed): what users see
# and judge. Private memory (committed, Task Manager's Commit size, summed)
# has no cap, as WebView2 commits far more than it uses; it is a leak
# signal: left idle, it may grow by at most $MaxIdleCommitGrowthMB MB from
# the first reading from 5 minutes on to the 60 minute one. Nothing may trim the working set only for
# a test or a reading (decisions.md, memory budget); the dock's idle Low
# memory target is product behaviour and is measured as shipped. The working set with shared pages split between
# the processes sharing them (Memory.ps1) and the summed working set are
# reported beside them, not judged: both count pages the dock's processes
# share with each other and with every other WebView2 app (its runtime's
# code), and the summed one counts each shared page once per process. Where
# there are points to use (active), the dock is also
# read in use at minute 0, 10 and the end: the pointer on it and the
# Control Center open, then Start search open.
#
# -LongRun (the 5.5-hour runs, read every 15 minutes) judges the last
# third of the run against days, not hours. A dock runs for days, so a rise
# the hour-long gate lets through (0.1 MB a minute is 144 MB a day) must
# not: over the last third, the slope less twice its standard error (so
# one noisy reading can't fail it) must stay under the rate that would take
# the tree from its last reading to 150 MB in 7 days. Each process's
# handles, threads and GDI and USER objects are tabled too, so a leak of
# objects shows by its kind.
#
# -BenchDir/-Bench run the bench build with WebView2 options instead
# (bench.rs), to measure what each saves. Judged as the probes are, but for
# the storms, below. With the bench's page-stats, each page's JavaScript
# heap, elements and Tauri listeners are tabled from the dock's log, to
# tell growth in our pages from growth inside WebView2.
#
# The storms (storm-events, storm-invoke: 50 events or commands a second)
# are judged by their floors. Each event leaves garbage in the page, which
# climbs until WebView2 clears it and climbs again, up to 9 MB at the same
# moments in every run. A reading every 5 minutes met that saw at another
# height each time, and a slope through five of them said nothing. The same
# storm in a plain Chromium shows the saw: a clearing about every 4
# minutes, a thorough one every 8. So these are read every minute, and the
# lowest reading of each $FloorMinutes minutes, after a thorough one, is
# what the page keeps. The floors' slope is judged with twice its standard
# error either way: all of it over the limit is red, all of it under is
# held, and a limit in between is NOT JUDGED, as is a run with fewer than
# $MinFloors floors or one whose storm didn't reach the page (the page
# counts it, page-stats writes it down). NOT JUDGED is red: a run that says
# nothing must not read as a pass.
#
# One bench run is judged its own way: `recycle-at-threshold[=MB]` (the long
# runs that prove the page process recycle, recycle.rs). The bench recycles the page
# process whenever it has grown MB (20 if not given) past where it
# settled, seen or not, so the run shows a sawtooth instead of a rise. Each
# recycle and each settled value is read from the dock's log. It fails
# unless:
#   - at least one recycle happened, and none was skipped once begun (an
#     old page process that stayed);
#   - every reading of the whole tree stays under the budget, as above;
#   - after each recycle the page process settles again (its reading 10
#     minutes on, the same age as the first) within -BackWithinMB (3 MB) of
#     where it first settled: the recycle gives the growth back instead of
#     a floor that ratchets up. 3 MB is well under the 20 MB the rule
#     recycles at, and above the wobble of one reading of a settled page
#     process (the 5.5-hour idle runs moved 3.4 MB in all);
#   - over the last third, the tree less its page process passes the long
#     runs' 7-day rule (that part has no sawtooth), and the page process
#     itself never reads above where it first settled plus MB plus 5 MB
#     (the settle tolerance and up to a minute's growth between the bench's
#     looks): together they bound the tree, sawtooth and all.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [ValidateSet('idle', 'active', 'probe-control-center', 'probe-previews', 'probe-menu', 'probe-memory-level', 'probe-uia', 'probe-uia-collected')] [string]$Mode,
    [int]$Minutes = 60,
    [int]$EveryMinutes = 2,
    [int]$JudgeMinutes = 40,
    [double]$RoundsPerMinute = 0,
    # 0: this mode's own, see $ProbeLimits.
    [double]$MaxSlopeMBPerMinute = 0,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'memory-soak'),
    [double]$BudgetMB = 150,
    [double]$MaxIdleCommitGrowthMB = 10,
    [string]$BenchDir = '',
    [string]$Bench = '',
    [switch]$LongRun,
    [int]$DaysAhead = 7,
    [int]$FloorMinutes = 10,
    [int]$MinFloors = 6,
    [double]$BackWithinMB = 3
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
# Idle and memory are measured with the Island as everybody has it, on
# Automatic, not as the other checks hold it (Kaleo.ps1, KD-419).
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
. "$PSScriptRoot\Glass.ps1"
Use-Glass
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# The limit, MB a minute: 0.1 for an hour as the dock is used, under 2
# rounds a minute. A probe does one action 16 to 40 times a minute, so what
# WebView2 keeps of each adds up faster: menu, Control Center and previews
# read 0.10 to 0.14, the UI Automation ones 1.7 (KD-321, the orchestrator's
# ruling of 25 Dec 2026).
$ProbeLimits = @{
    'probe-menu' = 0.2
    'probe-control-center' = 0.2
    'probe-previews' = 0.2
    'probe-uia' = 2.0
    'probe-uia-collected' = 2.0
}
if (-not $MaxSlopeMBPerMinute) {
    $MaxSlopeMBPerMinute = if ($ProbeLimits.ContainsKey($Mode)) { $ProbeLimits[$Mode] } else { 0.1 }
}

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-PreviewHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews') }
function Test-PreviewsShown {
    $p = Get-PreviewHwnd
    return $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
}

function Find-Control([string]$Pattern) {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    return $Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $any) |
        Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
}

function Click-Control([string]$Pattern, [switch]$Right) {
    $element = Find-Control $Pattern
    if ($null -eq $element) { throw "no '$Pattern' in the dock" }
    $r = $element.Current.BoundingRectangle
    $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
    Move-Pointer $x $y
    Start-Sleep -Milliseconds 200
    Send-Click $x $y ([bool]$Right)
    Start-Sleep -Milliseconds 150
}

# One round of use, in parts. Each part that doesn't happen is counted,
# not fatal: the soak is about memory, the other jobs about behaviour.
#
# The rounds drive the dock as a hand does, with the pointer and plain
# window checks. UI Automation finds the points once, before the soak
# (Find-Points): each UI Automation read of the dock grows the web view's
# browser process (about 2 KB a read, kept even once the client lets go),
# which would read as the dock growing. probe-uia and probe-uia-collected
# measure that on its own.
$script:done = 0
$script:missed = [ordered]@{ 'Control Center' = 0; previews = 0; menu = 0 }
# Each miss: what, when, what it waited for, and (for the first few) what
# the dock's log says about that round.
$script:misses = [System.Collections.Generic.List[object]]::new()
$MissesWithLog = 5
function Add-Miss([string]$What, $Failure) {
    $script:missed[$What]++
    $script:misses.Add([pscustomobject]@{ What = $What; AtUtc = [DateTime]::UtcNow; Why = $Failure.Exception.Message; Log = @() })
}
# A log line's own time, UTC. $null: it has none.
function Get-LogTime([string]$Line) {
    $stamp = ($Line.Trim() -split '\s+', 2)[0]
    $at = [DateTimeOffset]::MinValue
    if (-not [DateTimeOffset]::TryParse($stamp, [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::AssumeUniversal, [ref]$at)) { return $null }
    return $at.UtcDateTime
}
# When each recycle in the log began: its line comes 3 s (recycle.rs,
# AFTER_WAIT) after the $ms it took.
function Get-RecycleStarts([string[]]$Lines) {
    foreach ($line in $Lines) {
        if ($line -notmatch 'memory: recycled page process before=.* ms=(\d+)') { continue }
        $took = [int]$Matches[1]
        $at = Get-LogTime $line
        if ($null -ne $at) { $at.AddMilliseconds(-3000 - $took) }
    }
}
# One line for each miss, with the recycle nearest to it: a miss that only
# ever stands beside one says what caused it.
function Get-MissLines([object[]]$Misses, [DateTime[]]$Recycles, [DateTime]$Start) {
    foreach ($miss in $Misses) {
        $near = $Recycles | Sort-Object { [math]::Abs(($miss.AtUtc - $_).TotalSeconds) } | Select-Object -First 1
        $beside = if ($null -eq $near) { 'no recycle in this run' } else {
            $gap = ($miss.AtUtc - $near).TotalSeconds
            [string]::Format([Globalization.CultureInfo]::InvariantCulture, 'the nearest recycle began {0:0.0} s {1}', [math]::Abs($gap), $(if ($gap -ge 0) { 'before' } else { 'after' }))
        }
        $minute = [string]::Format([Globalization.CultureInfo]::InvariantCulture, '{0:0.0}', (($miss.AtUtc - $Start).TotalSeconds - 30) / 60)
        "- $($miss.What), minute $minute ($($miss.AtUtc.ToString('HH:mm:ss')) UTC): $($miss.Why); $beside"
    }
}
$script:points = $null
function Get-Center($Rect) {
    return [pscustomobject]@{ X = [int]($Rect.X + $Rect.Width / 2); Y = [int]($Rect.Y + $Rect.Height / 2) }
}
function Find-Points {
    $network = Find-Control '^(Ethernet|Wi-Fi)'
    $notepad = Find-Control '^Notepad, \d+ windows'
    if ($null -eq $network -or $null -eq $notepad) { throw "the dock has no network tile or no Notepad with 2 windows to use" }
    # Start search's button, where the build has one.
    $search = Find-Control '^Search$'
    $script:points = [pscustomobject]@{
        Network = Get-Center $network.Current.BoundingRectangle
        Notepad = Get-Center $notepad.Current.BoundingRectangle
        Search = if ($null -ne $search) { Get-Center $search.Current.BoundingRectangle } else { $null }
        Empty = Get-DockEmptyPoint
    }
    Write-Host "Points: network $($script:points.Network.X),$($script:points.Network.Y); Notepad $($script:points.Notepad.X),$($script:points.Notepad.Y); empty glass $($script:points.Empty.X),$($script:points.Empty.Y)"
}
function Click-At($At) {
    Move-Pointer $At.X $At.Y
    Start-Sleep -Milliseconds 200
    Send-Click $At.X $At.Y
    Start-Sleep -Milliseconds 150
}
function Use-ControlCenter {
    try {
        Click-At $script:points.Network
        Wait-Until -TimeoutMs 5000 -What 'the Control Center' -Condition { Test-PanelShown } | Out-Null
        Start-Sleep -Milliseconds 800
        Click-At $script:points.Network
        Wait-Until -TimeoutMs 3000 -What 'the Control Center closes' -Condition { -not (Test-PanelShown) } | Out-Null
    } catch { Add-Miss 'Control Center' $_ }
}
# The previews open as the pointer rests on an app with several windows
# and close as it leaves. (A click while they show closes them, as on the
# taskbar.)
function Use-Previews {
    try {
        Move-Pointer $script:points.Notepad.X $script:points.Notepad.Y
        Wait-Until -TimeoutMs 4000 -What 'the previews' -Condition { Test-PreviewsShown } | Out-Null
        Start-Sleep -Milliseconds 800
        Move-Pointer 0 0
        Wait-Until -TimeoutMs 3000 -What 'the previews close' -Condition { -not (Test-PreviewsShown) } | Out-Null
    } catch { Add-Miss 'previews' $_ }
}
function Use-Menu {
    try {
        Send-Click $script:points.Empty.X $script:points.Empty.Y $true
        Wait-Until -TimeoutMs 5000 -What 'the menu' -Condition { Test-MenuShown } | Out-Null
        Start-Sleep -Milliseconds 500
        Send-Click 2 2
        Wait-Until -TimeoutMs 3000 -What 'the menu closes' -Condition { -not (Test-MenuShown) } | Out-Null
    } catch { Add-Miss 'menu' $_ }
}
function Use-Sweep {
    $win = Get-DockWindowRect
    $y = $win.Bottom - [int](($win.Bottom - $win.Top) / 4)
    for ($x = $win.Left + 40; $x -lt $win.Right - 20; $x += 48) {
        Move-Pointer $x $y
        Start-Sleep -Milliseconds 120
    }
    Move-Pointer 0 0
}
# What a screen reader does: read the whole dock. -Collect then lets .NET
# release what it read, as a client that lets go of its elements does.
function Use-Automation([switch]$Collect) {
    $hwnd = Get-DockHwnd
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    $names = @($Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $any) | ForEach-Object { $_.Current.Name })
    if ($names.Count -eq 0) { throw 'UI Automation read nothing in the dock' }
    if ($Collect) {
        [GC]::Collect()
        [GC]::WaitForPendingFinalizers()
        [GC]::Collect()
    }
}
function Use-Dock {
    $logFrom = Get-LogLength
    $before = $script:misses.Count
    switch ($Mode) {
        'active' { Use-ControlCenter; Use-Previews; Use-Menu; Use-Sweep }
        'probe-control-center' { Use-ControlCenter; Move-Pointer 0 0 }
        'probe-previews' { Use-Previews }
        'probe-menu' { Use-Menu; Move-Pointer 0 0 }
        # The web views go to Normal as the pointer arrives and back to Low
        # 10 s after it leaves.
        'probe-memory-level' { Use-Sweep; Start-Sleep -Seconds 12 }
        'probe-uia' { Use-Automation }
        'probe-uia-collected' { Use-Automation -Collect }
    }
    $script:done++
    if ($script:misses.Count -gt $before -and $before -lt $MissesWithLog) {
        $script:misses[$before].Log = @((Read-LogSince $logFrom) -split "`r?`n" |
                Where-Object { $_ -match '\s(previews|menus|panels|popups|handoff|memory): |dock pointer|page process' } | Select-Object -Last 60)
    }
}

# Least-squares slope of $Values over $Minutes, in units a minute, and its
# standard error (0 with fewer than three points).
function Get-SlopeFit([double[]]$Minutes, [double[]]$Values) {
    $n = $Minutes.Count
    $slope = Get-Slope $Minutes $Values
    if ($n -lt 3) { return [pscustomobject]@{ Slope = $slope; Error = 0 } }
    $mx = ($Minutes | Measure-Object -Average).Average
    $my = ($Values | Measure-Object -Average).Average
    $sxx = 0.0; $residual = 0.0
    for ($i = 0; $i -lt $n; $i++) {
        $sxx += ($Minutes[$i] - $mx) * ($Minutes[$i] - $mx)
        $fit = $my + $slope * ($Minutes[$i] - $mx)
        $residual += ($Values[$i] - $fit) * ($Values[$i] - $fit)
    }
    if ($sxx -eq 0) { return [pscustomobject]@{ Slope = $slope; Error = 0 } }
    return [pscustomobject]@{ Slope = $slope; Error = [math]::Sqrt($residual / ($n - 2) / $sxx) }
}

# Least-squares slope of $Values over $Minutes, in units a minute.
function Get-Slope([double[]]$Minutes, [double[]]$Values) {
    $n = $Minutes.Count
    if ($n -lt 2) { return 0 }
    $mx = ($Minutes | Measure-Object -Average).Average
    $my = ($Values | Measure-Object -Average).Average
    $num = 0.0; $den = 0.0
    for ($i = 0; $i -lt $n; $i++) {
        $num += ($Minutes[$i] - $mx) * ($Values[$i] - $my)
        $den += ($Minutes[$i] - $mx) * ($Minutes[$i] - $mx)
    }
    if ($den -eq 0) { return 0 }
    return $num / $den
}

# The lowest of $Values in each $Window minutes, with its minute. A last
# part with less than half the readings is left out: too few to meet a floor.
function Get-Floors([double[]]$Minutes, [double[]]$Values, [int]$Window) {
    $from = ($Minutes | Measure-Object -Minimum).Minimum
    $floors = [ordered]@{}
    $reads = @{}
    for ($i = 0; $i -lt $Minutes.Count; $i++) {
        $part = "$([math]::Floor(($Minutes[$i] - $from + 0.01) / $Window))"
        if (-not $floors.Contains($part) -or $Values[$i] -lt $floors[$part].MB) {
            $floors[$part] = [pscustomobject]@{ Minute = $Minutes[$i]; MB = $Values[$i] }
        }
        $reads[$part] = 1 + $reads[$part]
    }
    $most = ($reads.Values | Measure-Object -Maximum).Maximum
    return @($floors.Keys | Where-Object { $reads[$_] -ge $most / 2 } | ForEach-Object { $floors[$_] })
}

Write-Host "Installing $Installer"
$null = Install-Dock $Installer
$dock = Find-InstalledDock
Get-Process kaleo-dock -ErrorAction SilentlyContinue | ForEach-Object {
    Start-Process -FilePath $dock -ArgumentList '--quit' -Wait
}
$storm = $BenchDir -and @($Bench -split ',' | Where-Object { $_ -like 'storm-*' }).Count
$name = $Mode
if ($BenchDir) {
    $dock = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $name = "$Mode, bench $Bench"
}
$fileName = ($name -replace '[^\w]+', '-').Trim('-')
Start-Sleep -Seconds 3

# Previews need an app with several windows; both modes have the same apps.
$notes = Join-Path $env:RUNNER_TEMP 'soak-notes'
New-Item -ItemType Directory -Force -Path $notes | Out-Null
$opened = @(1..2 | ForEach-Object {
        $file = Join-Path $notes "Window $_.txt"
        Set-Content -Path $file -Value '' -NoNewline
        Start-Process notepad -ArgumentList "`"$file`"" -PassThru
    })
Start-Sleep -Seconds 2

$logStart = Get-LogLength
$run = Start-GlassDock $dock $Bench
$clock = [Diagnostics.Stopwatch]::StartNew()
$clockUtc = [DateTime]::UtcNow
# The log's lines about memory and the bench, kept as the run goes. The app
# starts a new log at 1 MB, and in 5.5 hours of use it does so many times:
# read once, at the end, the recycle run of 25 Dec 2026 (job 160133230009)
# had only its last 55 minutes, and took a later settling for the first.
$script:logAt = $logStart
$script:logTurned = $false
$script:logSeen = [System.Collections.Generic.HashSet[string]]::new()
$script:logLines = [System.Collections.Generic.List[string]]::new()
function Save-RunLog {
    $length = Get-LogLength
    if ($length -lt $script:logAt) { $script:logTurned = $true }
    $text = Read-LogSince $script:logAt
    # Not the line being written; it comes whole the next time, which
    # starts a little back for it.
    $end = $text.LastIndexOf("`n")
    if ($end -ge 0) {
        foreach ($line in ($text.Substring(0, $end) -split "`r?`n")) {
            if ($line -match '^\d{4}-\S+\s.*(memory|bench): ' -and $script:logSeen.Add($line)) { $script:logLines.Add($line) }
        }
    }
    # Never back into what an earlier start wrote.
    $script:logAt = [math]::Max($(if ($script:logTurned) { 0 } else { $logStart }), $length - 4096)
}
$samples = [System.Collections.Generic.List[object]]::new()
$inUse = [System.Collections.Generic.List[object]]::new()
# In use: the pointer on the dock and the Control Center open, read 2 s on.
function Read-InUse([int]$Minute) {
    if ($null -eq $script:points) { return }
    try {
        Click-At $script:points.Network
        Wait-Until -TimeoutMs 5000 -What 'the Control Center' -Condition { Test-PanelShown } | Out-Null
        Start-Sleep -Seconds 2
        $inUse.Add((Get-MemorySample "$Mode, $Minute min, in use" $run.Process.Id $clock.Elapsed.TotalSeconds))
        Click-At $script:points.Network
        Wait-Until -TimeoutMs 3000 -What 'the Control Center closes' -Condition { -not (Test-PanelShown) } | Out-Null
    } catch { Write-Host "  in-use reading at minute $Minute missed: $($_.Exception.Message)" }
    # And with Start search open, its list of apps read and in memory.
    if ($null -ne $script:points.Search) {
        try {
            Click-At $script:points.Search
            Wait-Until -TimeoutMs 5000 -What 'search' -Condition { Test-PanelShown ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock search')) } | Out-Null
            Start-Sleep -Seconds 2
            $inUse.Add((Get-MemorySample "$Mode, $Minute min, search open" $run.Process.Id $clock.Elapsed.TotalSeconds))
            Click-At $script:points.Search
            Wait-Until -TimeoutMs 3000 -What 'search closes' -Condition { -not (Test-PanelShown ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock search'))) } | Out-Null
        } catch { Write-Host "  search reading at minute $Minute missed: $($_.Exception.Message)" }
    }
    Move-Pointer 0 0
}
try {
    if ($Mode -ne 'idle' -and $Mode -notlike 'probe-uia*') {
        Wait-Until -TimeoutMs 15000 -What 'the dock drawn' -Condition { $null -ne (Find-Control '^Notepad, \d+ windows') } | Out-Null
        Find-Points
    }
    Start-Sleep -Seconds ([int][math]::Max(1, 30 - $clock.Elapsed.TotalSeconds))
    $samples.Add((Get-MemorySample "$Mode, 0 min" $run.Process.Id $clock.Elapsed.TotalSeconds))
    Read-InUse 0
    for ($minute = $EveryMinutes; $minute -le $Minutes; $minute += $EveryMinutes) {
        $readAt = $minute * 60 + 30
        # Use until 15 s before the reading, then leave it alone.
        # With a rate, the rounds due by this reading, spread over the time.
        $due = if ($RoundsPerMinute -and $Mode -ne 'idle') { [math]::Floor($RoundsPerMinute * $minute + 0.001) } else { 0 }
        while ($due -gt $script:done -and $clock.Elapsed.TotalSeconds -lt $readAt - 35) {
            $began = $clock.Elapsed.TotalSeconds
            $each = ($readAt - 35 - $began) / ($due - $script:done)
            Use-Dock
            Save-RunLog
            $wait = [math]::Min($began + $each, $readAt - 15) - $clock.Elapsed.TotalSeconds
            if ($wait -gt 0) { Start-Sleep -Milliseconds ([int]($wait * 1000)) }
        }
        while (-not $due -and $clock.Elapsed.TotalSeconds -lt $readAt - 35) {
            if ($Mode -ne 'idle') { Use-Dock; Save-RunLog }
            # A probe repeats its one action back to back.
            $pause = if ($Mode -eq 'active') { 20 } else { 1 }
            $wait = [math]::Min($pause, $readAt - 15 - $clock.Elapsed.TotalSeconds)
            if ($wait -gt 0) { Start-Sleep -Seconds ([int][math]::Ceiling($wait)) }
        }
        $left = $readAt - $clock.Elapsed.TotalSeconds
        if ($left -gt 0) { Start-Sleep -Seconds ([int][math]::Ceiling($left)) }
        Save-RunLog
        if ($run.Process.HasExited) { throw "the dock ended during the soak (exit code $($run.Process.ExitCode))" }
        $samples.Add((Get-MemorySample "$Mode, $minute min" $run.Process.Id $clock.Elapsed.TotalSeconds))
        if ($minute -eq 10 -or $minute + $EveryMinutes -gt $Minutes) { Read-InUse $minute }
    }
} finally {
    if (-not $run.Process.HasExited) { Stop-Dock $dock $run.Process }
    $opened | Stop-Process -Force -ErrorAction SilentlyContinue
}
Save-RunLog

# The table, minute by minute, with each role's private working set.
$roles = @($samples | ForEach-Object { $_.Breakdown } | ForEach-Object { $_.Role } | Sort-Object -Unique)
function Get-RoleMB($Sample, [string]$Role, [string]$Field) {
    [math]::Round((@($Sample.Breakdown | Where-Object Role -eq $Role) | Measure-Object $Field -Sum).Sum, 1)
}
$header = "| Minute | Private WS MB | Commit MB | $(($roles | ForEach-Object { "$_ WS" }) -join ' | ') |"
$rule = "|---|---|---|$(($roles | ForEach-Object { '---' }) -join '|')|"
$rows = foreach ($s in $samples) {
    $minute = [math]::Round(($s.AtSeconds - 30) / 60)
    "| $minute | $($s.PrivateWsMB) | $($s.CommitMB) | $(($roles | ForEach-Object { Get-RoleMB $s $_ 'PrivateWsMB' }) -join ' | ') |"
}
# Committed memory by process too: it can rise while the working set
# is trimmed flat.
$commitHeader = "| Minute | $(($roles | ForEach-Object { "$_ commit" }) -join ' | ') |"
$commitRule = "|---|$(($roles | ForEach-Object { '---' }) -join '|')|"
$commitRows = foreach ($s in $samples) {
    $minute = [math]::Round(($s.AtSeconds - 30) / 60)
    "| $minute | $(($roles | ForEach-Object { Get-RoleMB $s $_ 'CommitMB' }) -join ' | ') |"
}

# The judgement: the readings in the last $JudgeMinutes minutes.
$last = @($samples | Where-Object { ($_.AtSeconds - 30) / 60 -ge $Minutes - $JudgeMinutes - 0.5 })
$x = [double[]]@($last | ForEach-Object { ($_.AtSeconds - 30) / 60 })
$wsSlope = Get-Slope $x ([double[]]@($last | ForEach-Object { $_.PrivateWsMB }))
$commitSlope = Get-Slope $x ([double[]]@($last | ForEach-Object { $_.CommitMB }))
$growth = foreach ($role in $roles) {
    [pscustomobject]@{
        Role = $role
        WsSlope = Get-Slope $x ([double[]]@($last | ForEach-Object { Get-RoleMB $_ $role 'PrivateWsMB' }))
        CommitSlope = Get-Slope $x ([double[]]@($last | ForEach-Object { Get-RoleMB $_ $role 'CommitMB' }))
    }
}
$most = $growth | Sort-Object { [math]::Max($_.WsSlope, $_.CommitSlope) } -Descending | Select-Object -First 1
# How each process's committed memory grew over the same readings: in one
# step (a buffer it took once) or over several (a climb, that goes on).
$grew = foreach ($role in $roles) {
    $values = @($last | ForEach-Object { Get-RoleMB $_ $role 'CommitMB' })
    if ($values.Count -lt 3 -or $values[-1] - $values[0] -lt 0.5) { continue }
    $rises = 0.0; $largest = 0.0; $at = 0
    for ($i = 1; $i -lt $values.Count; $i++) {
        $rise = $values[$i] - $values[$i - 1]
        if ($rise -gt 0) { $rises += $rise }
        if ($rise -gt $largest) { $largest = $rise; $at = $i }
    }
    $from = [math]::Round($x[$at - 1]); $to = [math]::Round($x[$at])
    $slope = Get-Slope $x ([double[]]$values)
    $how = if ($largest -ge 0.8 * $rises) { "one step, minute $from to $to" } else { "over several readings, the largest rise $('{0:0.0}' -f $largest) MB, minute $from to $to" }
    "$role $('{0:+0.0}' -f ($values[-1] - $values[0])) MB ($('{0:+0.000;-0.000;0}' -f $slope) a minute): $how"
}
$grewLine = if (@($grew).Count) { "Committed memory, how it grew: $($grew -join '; ')." } else { 'Committed memory: no process grew by 0.5 MB or more.' }
$verdict = if ($wsSlope -gt $MaxSlopeMBPerMinute -or $commitSlope -gt $MaxSlopeMBPerMinute) { 'still rising' } else { 'levelled off' }

# The storms: what the page keeps, by its floors (see the top).
$stormLine = ''
$stormRises = @()
$stormUnjudged = @()
if ($storm) {
    $lines = foreach ($measure in @(@{ Name = 'private memory'; Field = 'CommitMB' }, @{ Name = 'private working set'; Field = 'PrivateWsMB' })) {
        $floors = Get-Floors $x ([double[]]@($last | ForEach-Object { $_.($measure.Field) })) $FloorMinutes
        $fit = Get-SlopeFit ([double[]]@($floors | ForEach-Object { $_.Minute })) ([double[]]@($floors | ForEach-Object { $_.MB }))
        $line = "$($measure.Name), the floors of every $FloorMinutes minutes ($(($floors | ForEach-Object { '{0:0.0}' -f $_.MB }) -join ', ') MB): $('{0:+0.000;-0.000;0}' -f $fit.Slope) MB a minute, give or take $('{0:0.000}' -f (2 * $fit.Error)); limit +$MaxSlopeMBPerMinute"
        if ($floors.Count -lt $MinFloors) {
            $stormUnjudged += "$($measure.Name) has $($floors.Count) floors of the $MinFloors it takes"
            $line += ': **NOT JUDGED**'
        } elseif ($fit.Slope - 2 * $fit.Error -gt $MaxSlopeMBPerMinute) {
            $stormRises += $line
            $line += ': **rising**'
        } elseif ($fit.Slope + 2 * $fit.Error -le $MaxSlopeMBPerMinute) {
            $line += ': held'
        } else {
            $stormUnjudged += "$($measure.Name)'s floors can't be told from the limit"
            $line += ': **NOT JUDGED**'
        }
        "- $line"
    }
    # Whether it blew: the page's own count, from page-stats in the log.
    $counts = @(foreach ($line in $script:logLines) {
            if ($line -match '^(\S+)\s.*bench: page stats.*page="?dock"?.*?storm\\?":(\d+)') {
                [pscustomobject]@{ At = [DateTimeOffset]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture); Count = [long]$Matches[2] }
            }
        })
    $rate = 0.0
    if ($counts.Count -ge 2) {
        $seconds = ($counts[-1].At - $counts[0].At).TotalSeconds
        if ($seconds -gt 0) { $rate = ($counts[-1].Count - $counts[0].Count) / $seconds }
    }
    $blew = if ($counts.Count -lt 2) { "The page wrote down no count of the storm." } else { "The page took $('{0:0.0}' -f $rate) a second, of the 50 asked." }
    if ($rate -lt 40) { $stormUnjudged += "the storm didn't reach the page as asked ($blew)" }
    $stormLine = "The storm. $blew What the page keeps, last $JudgeMinutes minutes:`n`n$($lines -join "`n")`n"
}

# The long runs: against days. The rate that would take the tree from its
# last reading to the budget in $DaysAhead days; the slope less twice its
# error must stay under it.
$longLine = ''
$longFailed = @()
if ($LongRun) {
    $lastReading = $last[$last.Count - 1]
    $daysMinutes = $DaysAhead * 24 * 60
    # Only Task Manager's Memory has a budget to run into; private bytes
    # have none (decisions.md, memory budget), so their pace is reported.
    foreach ($measure in @(@{ Name = 'private memory'; Field = 'CommitMB'; Judged = $false }, @{ Name = 'private working set'; Field = 'PrivateWsMB'; Judged = $true })) {
        $fit = Get-SlopeFit $x ([double[]]@($last | ForEach-Object { $_.($measure.Field) }))
        $allowed = [math]::Max(0, $BudgetMB - $lastReading.($measure.Field)) / $daysMinutes
        $low = $fit.Slope - 2 * $fit.Error
        $perDay = $fit.Slope * 24 * 60
        $line = "$($measure.Name): $('{0:+0.0000;-0.0000;0}' -f $fit.Slope) MB a minute ($('{0:+0.0;-0.0;0}' -f $perDay) MB a day at this pace), error $('{0:0.0000}' -f $fit.Error); allowed $('{0:0.0000}' -f $allowed) (from $($lastReading.($measure.Field)) MB to $BudgetMB MB in $DaysAhead days)"
        if (-not $measure.Judged) { $line += ' (reported, no budget)' }
        elseif ($low -gt $allowed) { $longFailed += $line; $line += ': **rising**' } else { $line += ': held' }
        $longLine += "- $line`n"
    }
    $longLine = "Last third ($JudgeMinutes minutes, $($last.Count) readings), against $DaysAhead days:`n`n$longLine"
}

# The recycle runs (bench recycle-at-threshold): every recycle and settled
# value from the log, judged as the header says.
$recycleRun = $BenchDir -and ($Bench -split ',' | Where-Object { $_ -match '^recycle-at-threshold(=\d+)?$' })
$recycleLine = ''
$recycleFailed = @()
if ($recycleRun) {
    $thresholdMB = 20
    foreach ($part in $Bench -split ',') { if ($part -match '^recycle-at-threshold=(\d+)$') { $thresholdMB = [double]$Matches[1] } }
    $renderer = 'webview2 renderer'
    # A log line's time as the run's minute, on the readings' scale.
    function Get-LogMinute([string]$Line) {
        $at = Get-LogTime $Line
        if ($null -eq $at) { return -1 }
        return [math]::Round((($at - $clockUtc).TotalSeconds - 30) / 60, 1)
    }
    $events = foreach ($line in $script:logLines) {
        if ($line -match 'memory: page process settled at ([\d.]+) MB') {
            [pscustomobject]@{ Kind = 'settled'; Minute = Get-LogMinute $line; MB = [double]$Matches[1]; After = '' }
        } elseif ($line -match 'memory: recycled page process before=([\d.]+) MB after=([\d.]+|unread) MB ms=(\d+)') {
            [pscustomobject]@{ Kind = 'recycled'; Minute = Get-LogMinute $line; MB = [double]$Matches[1]; After = $Matches[2]; Ms = [int]$Matches[3] }
        } elseif ($line -match 'memory: recycle skipped \((the old page process stayed[^)]*|the page process can.t be watched)\)') {
            [pscustomobject]@{ Kind = 'failed'; Minute = Get-LogMinute $line; MB = 0; After = $Matches[1] }
        }
    }
    $events = @($events)
    $firstSettled = @($events | Where-Object Kind -eq 'settled' | Select-Object -First 1)
    $recycles = [Collections.Generic.List[object]]::new()
    for ($i = 0; $i -lt $events.Count; $i++) {
        if ($events[$i].Kind -ne 'recycled') { continue }
        $next = @($events[($i + 1)..($events.Count)] | Where-Object { $_ -and $_.Kind -in @('settled', 'recycled') } | Select-Object -First 1)
        $again = if ($next.Count -and $next[0].Kind -eq 'settled') { $next[0].MB } else { $null }
        $result = if ($null -eq $again) { 'not judged: the run ended before it settled again' }
            elseif ($firstSettled.Count -and $again - $firstSettled[0].MB -le $BackWithinMB) { 'ok' }
            else { "settled again at $again MB, more than $BackWithinMB MB over the first" }
        $recycles.Add([pscustomobject]@{ Minute = $events[$i].Minute; Before = $events[$i].MB; After = $events[$i].After; Ms = $events[$i].Ms; Again = $again; Result = $result })
    }
    $failedRecycles = @($events | Where-Object Kind -eq 'failed')
    $judgedRecycles = @($recycles | Where-Object { $null -ne $_.Again })
    if ($firstSettled.Count -eq 0) { $recycleFailed += 'the page process never settled (no settled line in the log)' }
    if ($recycles.Count -eq 0) { $recycleFailed += "no recycle in $Minutes minutes at $thresholdMB MB over settled" }
    elseif ($judgedRecycles.Count -eq 0) { $recycleFailed += 'no recycle settled again before the end' }
    $recycleFailed += @($recycles | Where-Object { $_.Result -notin @('ok', 'not judged: the run ended before it settled again') } | ForEach-Object { "recycle at minute $($_.Minute): $($_.Result)" })
    $recycleFailed += @($failedRecycles | ForEach-Object { "recycle at minute $($_.Minute) skipped once begun: $($_.After)" })

    # The last third, sawtooth and all: the tree less its page process
    # against the long runs' 7-day rule, the page process against its
    # ceiling.
    $lastReading = $last[$last.Count - 1]
    $daysMinutes = $DaysAhead * 24 * 60
    $trendLines = @()
    foreach ($measure in @(@{ Name = 'private memory'; Field = 'CommitMB' }, @{ Name = 'private working set'; Field = 'PrivateWsMB' })) {
        $rest = [double[]]@($last | ForEach-Object { $_.($measure.Field) - (Get-RoleMB $_ $renderer $measure.Field) })
        $fit = Get-SlopeFit $x $rest
        $allowed = [math]::Max(0, $BudgetMB - $lastReading.($measure.Field)) / $daysMinutes
        $line = "the tree less its page process, $($measure.Name): $('{0:+0.0000;-0.0000;0}' -f $fit.Slope) MB a minute, error $('{0:0.0000}' -f $fit.Error); allowed $('{0:0.0000}' -f $allowed)"
        if ($fit.Slope - 2 * $fit.Error -gt $allowed) { $recycleFailed += $line; $line += ': **rising**' } else { $line += ': held' }
        $trendLines += "- $line"
    }
    if ($firstSettled.Count) {
        $ceiling = $firstSettled[0].MB + $thresholdMB + 5
        $afterSettle = @($samples | Where-Object { ($_.AtSeconds - 30) / 60 -ge $firstSettled[0].Minute })
        $peaks = @($afterSettle | ForEach-Object { [pscustomobject]@{ Minute = [math]::Round(($_.AtSeconds - 30) / 60); MB = Get-RoleMB $_ $renderer 'CommitMB' } })
        $high = $peaks | Sort-Object MB -Descending | Select-Object -First 1
        $overCeiling = @($peaks | Where-Object MB -gt $ceiling)
        $line = "the page process: highest reading $($high.MB) MB at minute $($high.Minute), ceiling $ceiling MB (first settled $($firstSettled[0].MB) + $thresholdMB + 5)"
        if ($overCeiling.Count) {
            $recycleFailed += "$line; over it at minute $(($overCeiling | ForEach-Object { $_.Minute }) -join ', ')"
            $line += ': **over**'
        } else { $line += ': held' }
        $trendLines += "- $line"
    }
    $recycleRows = $recycles | ForEach-Object { "| $($_.Minute) | $($_.Before) | $($_.After) | $($_.Ms) | $(if ($null -ne $_.Again) { $_.Again } else { '' }) | $($_.Result) |" }
    $firstText = if ($firstSettled.Count) { "$($firstSettled[0].MB) MB at minute $($firstSettled[0].Minute)" } else { 'never' }
    $recycleLine = @"
Recycles at $thresholdMB MB over settled (bench). The page process first settled at $firstText. Each recycle's page process before, 3 s after, and where it settled again 10 minutes on (within $BackWithinMB MB of the first):

| Minute | Before MB | After MB | Took ms | Settled again MB | Result |
|---|---|---|---|---|---|
$($recycleRows -join "`n")

Last third, the sawtooth taken into account:

$($trendLines -join "`n")

"@
}

# What each process holds: handles, threads, GDI and USER objects, at the
# first reading, at 10 minutes and at the end.
$objectMarks = @($samples | Where-Object { (([math]::Round(($_.AtSeconds - 30) / 60)) -in @(0, 10)) }) + @($samples[$samples.Count - 1])
$objectRows = foreach ($s in $objectMarks) {
    $minute = [math]::Round(($s.AtSeconds - 30) / 60)
    foreach ($row in $s.Breakdown) {
        "| $minute | $($row.Role) | $($row.Handles) | $($row.Threads) | $($row.GdiObjects) | $($row.UserObjects) |"
    }
}
$objectTable = "| Minute | Process | Handles | Threads | GDI objects | USER objects |`n|---|---|---|---|---|---|`n$($objectRows -join "`n")"

# The pages, from the bench's page-stats lines in the dock's log.
$pageTable = ''
$pageRows = foreach ($line in ($script:logLines | Where-Object { $_ -match 'bench: page stats' })) {
    if ($line -match '^(\S+)\s.*page="?(\w+)"?.*stats=(\{.*\})') {
        try {
            # The log writes the quotes inside a text as \".
            $stats = $Matches[3].Replace('\"', '"') | ConvertFrom-Json
            "| $($Matches[1].Substring(11, 8)) | $($Matches[2]) | $($stats.heapKB) | $($stats.heapTotalKB) | $($stats.elements) | $($stats.windowKeys) | $($stats.tauriListeners) | $($stats.tauriCallbacks) | $($stats.storm) |"
        } catch { }
    }
}
if (@($pageRows).Count) {
    $pageTable = "Each page, from the bench's page-stats (time UTC):`n`n| Time | Page | JS heap KB | JS heap total KB | Elements | Window properties | Tauri listeners | Tauri callbacks | Storm |`n|---|---|---|---|---|---|---|---|---|`n$($pageRows -join "`n")"
}
# From minute 5 on: before that the start itself still settles.
function Get-FirstSettled { $samples | Where-Object { [math]::Round(($_.AtSeconds - 30) / 60) -ge 5 } | Select-Object -First 1 }
$first = Get-FirstSettled
$end = $samples[$samples.Count - 1]
$per100 = if ($script:done -gt 0) { ($end.CommitMB - $first.CommitMB) * 100 / $script:done } else { 0 }
$use = if ($Mode -eq 'idle') { 'Left alone.' } else {
    "Rounds of use: $script:done. Missed: $(($script:missed.GetEnumerator() | ForEach-Object { "$($_.Key) $($_.Value)" }) -join ', '). Committed memory from minute $([math]::Round(($first.AtSeconds - 30) / 60)) on: $('{0:+0.0;-0.0;0}' -f $per100) MB per 100 rounds."
}
if ($script:misses.Count) {
    $use += "`n`nWhat was missed:`n`n$((Get-MissLines $script:misses @(Get-RecycleStarts $script:logLines) $clockUtc) -join "`n")"
    foreach ($miss in ($script:misses | Where-Object { $_.Log.Count })) {
        Write-Host "== the dock's log in the round that missed the $($miss.What) at $($miss.AtUtc.ToString('HH:mm:ss')) UTC"
        $miss.Log | ForEach-Object { Write-Host "  $_" }
    }
}
# The whole tree against the budget: at start, at 10 minutes and at the
# end, idle and in use.
function Get-Minute($Sample) { [math]::Round(($Sample.AtSeconds - 30) / 60) }
$marks = @($samples | Where-Object { (Get-Minute $_) -in @(0, 10, (Get-Minute $samples[$samples.Count - 1])) })
$treeRows = foreach ($s in (@($marks) + @($inUse) | Sort-Object AtSeconds)) {
    $how = if ($s.When -match ', (in use|search open)$') { $Matches[1] } else { 'idle' }
    "| $(Get-Minute $s) | $how | $($s.Processes) | $($s.CommitMB) | $($s.PrivateWsMB) | $($s.SharedSplitMB) | $($s.WorkingSetMB) |"
}
$readings = @($samples) + @($inUse)
# The budget is Task Manager's Memory (private working set) over the whole
# tree. Private bytes have no cap; at idle they are a leak signal: at most
# $MaxIdleCommitGrowthMB MB more at the 60 minute reading than at the first
# from 5 minutes on. A reading at minute 5 itself isn't there to compare
# with when it is read every 2.
$over = @($readings | Where-Object { $_.PrivateWsMB -ge $BudgetMB })
$commitGrowthLine = ''
$commitGrown = $false
# Not a storm: two single readings of its saw can be 9 MB apart with nothing kept.
if ($Mode -eq 'idle' -and -not $storm) {
    $atFive = Get-FirstSettled
    $atEnd = $samples[$samples.Count - 1]
    if ($atFive -and (Get-Minute $atEnd) -ge 60) {
        $commitGrowth = [math]::Round($atEnd.CommitMB - $atFive.CommitMB, 1)
        $commitGrown = $commitGrowth -gt $MaxIdleCommitGrowthMB
        $commitGrowthLine = "Private bytes at idle, minute $(Get-Minute $atFive) to minute $(Get-Minute $atEnd): $($atFive.CommitMB) to $($atEnd.CommitMB) MB, $('{0:+0.0;-0.0;0}' -f $commitGrowth) MB (limit +$MaxIdleCommitGrowthMB): $(if ($commitGrown) { '**grew**' } else { 'held' })."
    }
}
$peak = [pscustomobject]@{
    CommitMB = ($readings | Measure-Object CommitMB -Maximum).Maximum
    PrivateWsMB = ($readings | Measure-Object PrivateWsMB -Maximum).Maximum
    SharedSplitMB = ($readings | Measure-Object SharedSplitMB -Maximum).Maximum
}
$budgetLine = if ($over.Count) { "**Over $BudgetMB MB** of Task Manager's Memory at: $(($over | ForEach-Object { $_.When }) -join '; ')." } else { "Every reading under $BudgetMB MB of Task Manager's Memory (private working set; private memory is reported, with no cap). Highest: private memory $($peak.CommitMB) MB, private working set $($peak.PrivateWsMB) MB; working set with shared pages split (reported, not judged) $($peak.SharedSplitMB) MB." }

$summary = @"
### Memory over $Minutes minutes ($name)

$use

The whole process tree (the app, the watchdog, every WebView2 process), MB. Private memory: committed, Task Manager's Commit size. Private WS: Task Manager's Memory column. Working set: everything in RAM; "shared split" divides each shared page between the processes that share it, "summed" counts it once per process.

| Minute | Dock | Processes | Private memory | Private WS | Working set, shared split | Working set, summed |
|---|---|---|---|---|---|---|
$($treeRows -join "`n")

$budgetLine

$commitGrowthLine

$header
$rule
$($rows -join "`n")

$commitHeader
$commitRule
$($commitRows -join "`n")

Last $JudgeMinutes minutes: private working set $('{0:+0.000;-0.000;0}' -f $wsSlope) MB a minute, committed $('{0:+0.000;-0.000;0}' -f $commitSlope) MB a minute (limit +$MaxSlopeMBPerMinute): **$(if ($storm) { 'judged by its floors, below' } else { $verdict })**. Most growth: $($most.Role) ($('{0:+0.000;-0.000;0}' -f $most.WsSlope) WS, $('{0:+0.000;-0.000;0}' -f $most.CommitSlope) commit MB a minute).

$grewLine

$stormLine
$longLine
$recycleLine
$objectTable

$pageTable
"@
Write-Host $summary
if ($env:GITHUB_STEP_SUMMARY) { $summary | Out-File -Append $env:GITHUB_STEP_SUMMARY }
[pscustomobject]@{
    Mode = $Mode
    Bench = $Bench
    Samples = $samples
    InUse = $inUse
    WsSlope = $wsSlope
    CommitSlope = $commitSlope
    Growth = $growth
    Rounds = $script:done
    Missed = $script:missed
} | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $OutDir "memory-soak-$fileName.json")

if ($Mode -eq 'active' -and $script:done -gt 0) {
    $missedAll = ($script:missed.Values | Measure-Object -Sum).Sum
    $dueInAll = [math]::Floor($RoundsPerMinute * $Minutes + 0.001)
    if ($script:done -lt $dueInAll * 0.9) { throw "the dock was used $($script:done) times of $dueInAll; fewer rounds grow less, so this run can't be judged" }
    if ($missedAll -gt $script:done * 3 / 10) { throw "the dock missed $missedAll of $($script:done * 3) panel, preview and menu opens; the soak didn't exercise it" }
}
# A probe whose action didn't happen would grow nothing and pass.
if ($Mode -like 'probe-*') {
    $missedAll = ($script:missed.Values | Measure-Object -Sum).Sum
    if ($script:done -eq 0 -or $missedAll -gt $script:done * 3 / 10) { throw "the probe's action happened $($script:done - $missedAll) times of $($script:done); this run can't be judged" }
}
if ($recycleRun) {
    if ($over.Count) {
        throw "the dock's process tree went over $BudgetMB MB: $(($over | ForEach-Object { "$($_.When): private $($_.CommitMB), private WS $($_.PrivateWsMB)" }) -join '; ')"
    }
    if ($recycleFailed.Count) { throw "the recycle run failed: $($recycleFailed -join '; ')" }
    return
}
if ($over.Count) {
    throw "the dock's process tree went over $BudgetMB MB: $(($over | ForEach-Object { "$($_.When): private $($_.CommitMB), private WS $($_.PrivateWsMB)" }) -join '; ')"
}
if ($commitGrown) { throw $commitGrowthLine }
if ($longFailed.Count) {
    throw "memory still rises over the last third, faster than the $BudgetMB MB budget allows for $DaysAhead days: $($longFailed -join '; ')"
}
# A storm's one slope through the whole saw says nothing: its floors do.
if ($storm) {
    if ($stormRises.Count) { throw "memory rises under the storm: $($stormRises -join '; ')" }
    if ($stormUnjudged.Count) { throw "NOT JUDGED: whether memory rises under the storm. $($stormUnjudged -join '; ')." }
    Write-Host 'The storm: held, 0 judged nothing.'
    return
}
if ($verdict -ne 'levelled off') {
    throw "memory still rises over the last $JudgeMinutes minutes ($('{0:+0.000;-0.000;0}' -f $wsSlope) MB/min working set, $('{0:+0.000;-0.000;0}' -f $commitSlope) MB/min committed); most growth in $($most.Role). $grewLine"
}
