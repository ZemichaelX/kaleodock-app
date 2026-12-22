# Memory over an hour: does it level off? Starts the installed dock and
# reads its memory (every process: the app, the watchdog, each WebView2
# process) every 5 minutes for 60 minutes.
#
#   -Mode idle    the dock is left alone, with two Notepad windows open.
#   -Mode active  about every 30 s: the Control Center opens and closes,
#                 Notepad's previews open and close, the dock's menu opens
#                 and closes, and the pointer sweeps the icons. UI
#                 Automation finds where once, at the start.
#
# Each reading is taken after 15 s without input, so the dock is in the
# same idle state each time. Fails if, over the last 20 minutes, the
# memory still rises: a least-squares slope above 0.1 MB a minute (2 MB in
# 20 minutes), in the private working set or in committed memory. Names
# the process that grew most either way.
#
#   -Mode probe-*  one action back to back (the Control Center, the previews,
#                  the menu, the memory level going Low and back, or a UI
#                  Automation client reading the whole dock, with or without
#                  letting go of what it read), to find which one makes
#                  memory grow. Reported, not judged.
#
# The budget, 150 MB, is for the whole process tree: the app, the watchdog
# and every WebView2 process (browser, renderers, GPU, utility, crash
# handler). In the hour-long runs every reading must stay under it in
# private memory (committed, Task Manager's Commit size, summed) and in the
# private working set (Task Manager's Memory column, summed): the memory
# that is the dock's alone. The working set with shared pages split between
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
# (bench.rs), to measure what each saves. Reported, not judged. With the
# bench's page-stats, each page's JavaScript heap, elements and Tauri
# listeners are tabled from the dock's log, to tell growth in our pages
# from growth inside WebView2.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [ValidateSet('idle', 'active', 'probe-control-center', 'probe-previews', 'probe-menu', 'probe-memory-level', 'probe-uia', 'probe-uia-collected')] [string]$Mode,
    [int]$Minutes = 60,
    [int]$EveryMinutes = 5,
    [int]$JudgeMinutes = 20,
    [double]$MaxSlopeMBPerMinute = 0.1,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'memory-soak'),
    [double]$BudgetMB = 150,
    [string]$BenchDir = '',
    [string]$Bench = '',
    [switch]$LongRun,
    [int]$DaysAhead = 7
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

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
    } catch { $script:missed['Control Center']++ }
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
    } catch {
        $script:missed['previews']++
        if ($script:missed['previews'] -le 3) { Write-Host "  previews missed: $($_.Exception.Message)" }
    }
}
function Use-Menu {
    try {
        Send-Click $script:points.Empty.X $script:points.Empty.Y $true
        Wait-Until -TimeoutMs 5000 -What 'the menu' -Condition { Test-MenuShown } | Out-Null
        Start-Sleep -Milliseconds 500
        Send-Click 2 2
        Wait-Until -TimeoutMs 3000 -What 'the menu closes' -Condition { -not (Test-MenuShown) } | Out-Null
    } catch { $script:missed['menu']++ }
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

Write-Host "Installing $Installer"
Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
Get-Process kaleo-dock -ErrorAction SilentlyContinue | ForEach-Object {
    Start-Process -FilePath $dock -ArgumentList '--quit' -Wait
}
$judged = $Mode -in @('idle', 'active') -and -not $BenchDir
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
$run = Start-Dock $dock $Bench
$clock = [Diagnostics.Stopwatch]::StartNew()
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
        while ($clock.Elapsed.TotalSeconds -lt $readAt - 35) {
            if ($Mode -ne 'idle') { Use-Dock }
            # A probe repeats its one action back to back.
            $pause = if ($Mode -eq 'active') { 20 } else { 1 }
            $wait = [math]::Min($pause, $readAt - 15 - $clock.Elapsed.TotalSeconds)
            if ($wait -gt 0) { Start-Sleep -Seconds ([int][math]::Ceiling($wait)) }
        }
        $left = $readAt - $clock.Elapsed.TotalSeconds
        if ($left -gt 0) { Start-Sleep -Seconds ([int][math]::Ceiling($left)) }
        if ($run.Process.HasExited) { throw "the dock ended during the soak (exit code $($run.Process.ExitCode))" }
        $samples.Add((Get-MemorySample "$Mode, $minute min" $run.Process.Id $clock.Elapsed.TotalSeconds))
        if ($minute -eq 10 -or $minute + $EveryMinutes -gt $Minutes) { Read-InUse $minute }
    }
} finally {
    if (-not $run.Process.HasExited) { Stop-Dock $dock $run.Process }
    $opened | Stop-Process -Force -ErrorAction SilentlyContinue
}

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
$verdict = if ($wsSlope -gt $MaxSlopeMBPerMinute -or $commitSlope -gt $MaxSlopeMBPerMinute) { 'still rising' } else { 'levelled off' }

# The long runs: against days. The rate that would take the tree from its
# last reading to the budget in $DaysAhead days; the slope less twice its
# error must stay under it.
$longLine = ''
$longFailed = @()
if ($LongRun) {
    $lastReading = $last[$last.Count - 1]
    $daysMinutes = $DaysAhead * 24 * 60
    foreach ($measure in @(@{ Name = 'private memory'; Field = 'CommitMB' }, @{ Name = 'private working set'; Field = 'PrivateWsMB' })) {
        $fit = Get-SlopeFit $x ([double[]]@($last | ForEach-Object { $_.($measure.Field) }))
        $allowed = [math]::Max(0, $BudgetMB - $lastReading.($measure.Field)) / $daysMinutes
        $low = $fit.Slope - 2 * $fit.Error
        $perDay = $fit.Slope * 24 * 60
        $line = "$($measure.Name): $('{0:+0.0000;-0.0000;0}' -f $fit.Slope) MB a minute ($('{0:+0.0;-0.0;0}' -f $perDay) MB a day at this pace), error $('{0:0.0000}' -f $fit.Error); allowed $('{0:0.0000}' -f $allowed) (from $($lastReading.($measure.Field)) MB to $BudgetMB MB in $DaysAhead days)"
        if ($low -gt $allowed) { $longFailed += $line; $line += ': **rising**' } else { $line += ': held' }
        $longLine += "- $line`n"
    }
    $longLine = "Last third ($JudgeMinutes minutes, $($last.Count) readings), against $DaysAhead days:`n`n$longLine"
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
$pageLog = Read-LogSince $logStart
$pageRows = foreach ($line in ($pageLog -split "`n" | Where-Object { $_ -match 'bench: page stats' })) {
    if ($line -match '^(\S+)\s.*page="?(\w+)"?.*stats=(\{.*\})') {
        try {
            $stats = $Matches[3] | ConvertFrom-Json
            "| $($Matches[1].Substring(11, 8)) | $($Matches[2]) | $($stats.heapKB) | $($stats.heapTotalKB) | $($stats.elements) | $($stats.windowKeys) | $($stats.tauriListeners) | $($stats.tauriCallbacks) |"
        } catch { }
    }
}
if (@($pageRows).Count) {
    $pageTable = "Each page, from the bench's page-stats (time UTC):`n`n| Time | Page | JS heap KB | JS heap total KB | Elements | Window properties | Tauri listeners | Tauri callbacks |`n|---|---|---|---|---|---|---|---|`n$($pageRows -join "`n")"
}
$first = $samples[1]
$end = $samples[$samples.Count - 1]
$per100 = if ($script:done -gt 0) { ($end.CommitMB - $first.CommitMB) * 100 / $script:done } else { 0 }
$use = if ($Mode -eq 'idle') { 'Left alone.' } else {
    "Rounds of use: $script:done. Missed: $(($script:missed.GetEnumerator() | ForEach-Object { "$($_.Key) $($_.Value)" }) -join ', '). Committed memory from minute $EveryMinutes on: $('{0:+0.0;-0.0;0}' -f $per100) MB per 100 rounds."
}
# The whole tree against the budget: at start, at 10 minutes and at the
# end, idle and in use.
function Get-Minute($Sample) { [math]::Round(($Sample.AtSeconds - 30) / 60) }
$marks = @($samples | Where-Object { (Get-Minute $_) -in @(0, 10, (Get-Minute $samples[$samples.Count - 1])) })
$treeRows = foreach ($s in (@($marks) + @($inUse) | Sort-Object AtSeconds)) {
    $how = if ($s.When -like '*in use') { 'in use' } else { 'idle' }
    "| $(Get-Minute $s) | $how | $($s.Processes) | $($s.CommitMB) | $($s.PrivateWsMB) | $($s.SharedSplitMB) | $($s.WorkingSetMB) |"
}
$readings = @($samples) + @($inUse)
$over = @($readings | Where-Object { $_.CommitMB -ge $BudgetMB -or $_.PrivateWsMB -ge $BudgetMB })
$peak = [pscustomobject]@{
    CommitMB = ($readings | Measure-Object CommitMB -Maximum).Maximum
    PrivateWsMB = ($readings | Measure-Object PrivateWsMB -Maximum).Maximum
    SharedSplitMB = ($readings | Measure-Object SharedSplitMB -Maximum).Maximum
}
$budgetLine = if ($over.Count) { "**Over $BudgetMB MB** at: $(($over | ForEach-Object { $_.When }) -join '; ')." } else { "Every reading under $BudgetMB MB in private memory and private working set. Highest: private memory $($peak.CommitMB) MB, private working set $($peak.PrivateWsMB) MB; working set with shared pages split (reported, not judged) $($peak.SharedSplitMB) MB." }

$summary = @"
### Memory over $Minutes minutes ($name)

$use

The whole process tree (the app, the watchdog, every WebView2 process), MB. Private memory: committed, Task Manager's Commit size. Private WS: Task Manager's Memory column. Working set: everything in RAM; "shared split" divides each shared page between the processes that share it, "summed" counts it once per process.

| Minute | Dock | Processes | Private memory | Private WS | Working set, shared split | Working set, summed |
|---|---|---|---|---|---|---|
$($treeRows -join "`n")

$budgetLine

$header
$rule
$($rows -join "`n")

$commitHeader
$commitRule
$($commitRows -join "`n")

Last $JudgeMinutes minutes: private working set $('{0:+0.000;-0.000;0}' -f $wsSlope) MB a minute, committed $('{0:+0.000;-0.000;0}' -f $commitSlope) MB a minute (limit +$MaxSlopeMBPerMinute): **$verdict**. Most growth: $($most.Role) ($('{0:+0.000;-0.000;0}' -f $most.WsSlope) WS, $('{0:+0.000;-0.000;0}' -f $most.CommitSlope) commit MB a minute).

$longLine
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
    if ($missedAll -gt $script:done * 3 / 10) { throw "the dock missed $missedAll of $($script:done * 3) panel, preview and menu opens; the soak didn't exercise it" }
}
# A probe finds what grows and a bench run what an option saves; only the
# hour-long runs of the shipped build are judged.
if (-not $judged) { return }
if ($over.Count) {
    throw "the dock's process tree went over $BudgetMB MB: $(($over | ForEach-Object { "$($_.When): private $($_.CommitMB), private WS $($_.PrivateWsMB)" }) -join '; ')"
}
if ($longFailed.Count) {
    throw "memory still rises over the last third, faster than the $BudgetMB MB budget allows for $DaysAhead days: $($longFailed -join '; ')"
}
if ($verdict -ne 'levelled off') {
    throw "memory still rises over the last $JudgeMinutes minutes ($('{0:+0.000}' -f $wsSlope) MB/min working set, $('{0:+0.000}' -f $commitSlope) MB/min committed); most growth in $($most.Role)"
}
