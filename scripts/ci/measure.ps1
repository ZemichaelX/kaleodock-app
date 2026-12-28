# Measures Kaleo Dock on the Windows runner: startup time, idle CPU and RAM
# for every process (app, watchdog, all WebView2 processes), and how fast the
# first hover after idle reaches its first frame. Runs the installed build
# three times, then each window-architecture scenario with the bench build.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [int]$SettleSeconds = 15,
    [int]$SampleSeconds = 30,
    # An earlier build, measured in turn with this one on the same runner.
    [string]$BaselineInstaller = '',
    [string]$BaselineName = 'earlier build',
    # For a landing: leave out what only compares bench settings that don't
    # ship and nothing judges (the bench runs, the widget split, the
    # start-up rounds, the idle comparison with an earlier build), and the
    # hover cases of settings that don't ship. A dispatched run measures
    # and judges them all; run one on the build that is to ship.
    [switch]$Landing
)
. "$PSScriptRoot\Kaleo.ps1"
# Idle and memory are measured with the Island as everybody has it, on
# Automatic, not as the other checks hold it (Kaleo.ps1, KD-419).
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
Add-Type -Path (Join-Path $PSScriptRoot 'Wakes.cs')

function Measure-Run([string]$Label, [string]$Exe, [string]$Bench = '', [int]$OpenWindows = 0, [switch]$Maximised) {
    # Apps running while measuring: the dock follows their windows.
    $style = if ($Maximised) { 'Maximized' } else { 'Normal' }
    $opened = @(for ($i = 0; $i -lt $OpenWindows; $i++) { Start-Process notepad -PassThru -WindowStyle $style })
    $logStart = Get-LogLength
    $run = Start-Dock $Exe $Bench
    Start-Sleep -Seconds $SettleSeconds
    $tree = Get-DockProcessTree $run.Process.Id
    $cpu0 = @{}
    foreach ($p in $tree) {
        $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
        if ($proc) { $cpu0[[int]$p.ProcessId] = $proc.TotalProcessorTime.TotalMilliseconds }
    }
    $pids = [int[]]@($tree | ForEach-Object { [int]$_.ProcessId })
    $threads0 = [KaleoCi.Wakes]::Take($pids)
    $cycles0 = [KaleoCi.Cpu]::Take($pids)
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $SampleSeconds
    $elapsed = $sw.Elapsed.TotalMilliseconds
    $cpuPercent = [KaleoCi.Cpu]::Since($cycles0, $elapsed)
    $threads = [KaleoCi.Wakes]::Since($threads0, $pids)
    $perf = @{}
    Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | ForEach-Object { $perf[[int]$_.IDProcess] = $_ }
    $rows = foreach ($p in $tree) {
        $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
        if (-not $proc) { continue }
        $cpuMs = $proc.TotalProcessorTime.TotalMilliseconds - ($cpu0[[int]$p.ProcessId] ?? 0)
        [pscustomobject]@{
            Role = Get-Role $p
            Pid = $p.ProcessId
            PrivateWsMB = [math]::Round(($perf[[int]$p.ProcessId].WorkingSetPrivate ?? 0) / 1MB, 1)
            WorkingSetMB = [math]::Round($proc.WorkingSet64 / 1MB, 1)
            CommitMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
            CpuMs = [math]::Round($cpuMs, 1)
            WakesPerSecond = [math]::Round((($threads | Where-Object Pid -eq $p.ProcessId | Measure-Object Wakes -Sum).Sum ?? 0) / ($elapsed / 1000), 1)
            MegaCycles = [math]::Round((($threads | Where-Object Pid -eq $p.ProcessId | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
        }
    }
    # What woke: the threads that woke most, named as their code names
    # them, with the process they belong to.
    $roleOf = @{}
    foreach ($p in $tree) { $roleOf[[int]$p.ProcessId] = (Get-Role $p) -replace '^webview2 ', '' }
    $busiest = @($threads | Where-Object Wakes -gt 0 | Select-Object -First 8 | ForEach-Object {
        $name = if ($_.Name) { $_.Name } else { "thread $($_.Tid)" }
        "$($roleOf[$_.Pid]) $name $([math]::Round($_.Wakes / ($elapsed / 1000), 1))/s $([math]::Round($_.MegaCycles, 1))M"
    })
    Write-Host "  $Label | woke most: $($busiest -join '; ')"
    # The compositor holds layered-window surfaces (the shadow), so its
    # memory is shown too.
    $dwm = Get-Process dwm -ErrorAction SilentlyContinue | Select-Object -First 1
    $dwmMB = if ($dwm) { [math]::Round(($perf[[int]$dwm.Id].WorkingSetPrivate ?? 0) / 1MB, 1) } else { $null }
    $log = Read-LogSince $logStart
    # Where the start-up time went: every step logs "startup mark step=..
    # at_ms=..", in ms since the process was created.
    $log -split "`n" | Where-Object { $_ -match 'starting version|startup mark|waited for the previous|dock_visible_ms|apps: ready|window previews ready' } |
        ForEach-Object { Write-Host "  $Label | $($_.Trim())" }
    $steps = [ordered]@{}
    foreach ($m in [regex]::Matches($log, 'startup mark step="?(\w+)"? at_ms=(\d+)')) {
        if (-not $steps.Contains($m.Groups[1].Value)) { $steps[$m.Groups[1].Value] = [int]$m.Groups[2].Value }
    }
    $shadowUs = if ($log -match 'shadow_render_us=(\d+) shadow_bytes=(\d+)') { [int]$Matches[1] } else { $null }
    $shadowKB = if ($shadowUs) { [math]::Round([int]$Matches[2] / 1KB) } else { $null }
    $cores = [Environment]::ProcessorCount
    $cpuTotal = ($rows | Measure-Object CpuMs -Sum).Sum
    $result = [pscustomobject]@{
        Label = $Label
        Bench = $Bench
        StartupAppMs = $run.AppMs
        StartupWallMs = $run.WallMs
        Processes = @($rows).Count
        PrivateWsMB = [math]::Round(($rows | Measure-Object PrivateWsMB -Sum).Sum, 1)
        WorkingSetMB = [math]::Round(($rows | Measure-Object WorkingSetMB -Sum).Sum, 1)
        CommitMB = [math]::Round(($rows | Measure-Object CommitMB -Sum).Sum, 1)
        CpuPercent = [math]::Round($cpuPercent, 3)
        # By Windows' ticks: printed, not judged.
        TickPercent = [math]::Round(100 * $cpuTotal / ($elapsed * $cores), 3)
        WakesPerSecond = [math]::Round(($rows | Measure-Object WakesPerSecond -Sum).Sum, 1)
        MegaCycles = [math]::Round(($rows | Measure-Object MegaCycles -Sum).Sum, 1)
        Busiest = $busiest
        DwmPrivateMB = $dwmMB
        ShadowRenderMs = if ($shadowUs) { [math]::Round($shadowUs / 1000, 1) } else { $null }
        ShadowBitmapKB = $shadowKB
        Steps = $steps
        # The app told the widgets' page that nobody can see it.
        WidgetsRested = $log -match 'widgets: page why="a window covers them" resting=true'
        Breakdown = $rows
    }
    Stop-Dock $Exe $run.Process
    $opened | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2
    Write-Host "KALEO_MEASURE $($result | ConvertTo-Json -Compress -Depth 4)"
    return $result
}

# Before Kaleo is judged by it: 1.5 % has to read as over the budget of 1 %,
# and 0.5 % as under it. If not, idle CPU is NOT JUDGED, which is red.
$cpuProof = $null
try { $cpuProof = [KaleoCi.Cpu]::Proof(1); Write-Host "CPU by cycles: $cpuProof" } catch { Write-Host "NOT JUDGED idle CPU: $_" }
$notJudged = @(if (-not $cpuProof) { 'idle CPU: a known load over and under the budget did not read as such' })
$installTimer = [Diagnostics.Stopwatch]::StartNew()
$null = Install-Dock $Installer
$installMs = $installTimer.ElapsedMilliseconds
Write-Host ('KALEO_INSTALL {"SilentInstallMs":' + $installMs + '}')
$dock = Find-InstalledDock
if (Test-Path $script:LogFile) {
    Get-Content $script:LogFile | Where-Object { $_ -match 'warm' } | ForEach-Object { Write-Host "  install | $_" }
}
# The installer warms the WebView2 profile (kaleo-dock --warm-up), so the
# first start below is the one a user gets right after installing, and here
# the first WebView2 ever runs for on a fresh machine. An installer that
# runs elevated, as every one does on this runner, has the warm-up run as
# the user. Should it have skipped it (install.log), the first start as
# that install leaves it is measured first and only reported, then the
# profile is removed and warmed by the same warm-up run by hand.
$warmUpSkipped = Test-WarmUpSkipped $dock
$warmedBy = 'the installer'

# Memory as a user sees it: Task Manager's Memory column (the private
# working set) summed over every Kaleo process, WebView2's included, with
# commit (private bytes) beside it. Read at idle after start-up, then the
# dock is used (the pointer rests on each app, so tooltips and previews
# show, and a menu opens and closes) and left alone until 10 minutes after
# it started, and read again. The budget is 150 MB.
$MemoryBudgetMB = 150
# $Prefix names the run in the table; $EndSeconds is when the second
# reading is taken (after start). With $RowUntil every process is also read
# each 5 s from the first reading until then, into $script:memoryRow.
function Measure-Memory([string]$Exe, [string]$Bench = '', [string]$Prefix = '', [int]$EndSeconds = 600, [int]$RowUntil = 0) {
    $opened = @(1..2 | ForEach-Object { Start-Process notepad -PassThru })
    $offset = Get-LogLength
    $run = Start-Dock $Exe $Bench
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $row = $null
    try {
        Start-Sleep -Seconds 45
        $samples = @(Get-MemorySample "$($Prefix)Idle after start-up" $run.Process.Id $clock.Elapsed.TotalSeconds)
        if ($RowUntil) { $row = Start-MemoryRow $samples[0].Breakdown $clock $RowUntil }
        # Used: the pointer rests on each slot along the dock, then a menu.
        $win = Get-DockWindowRect
        $y = $win.Bottom - [int](($win.Bottom - $win.Top) / 4)
        for ($x = $win.Left + 40; $x -lt $win.Right - 20; $x += 48) {
            Move-Pointer $x $y
            Start-Sleep -Milliseconds 1200
        }
        $mid = [int](($win.Left + $win.Right) / 2)
        Send-Click $mid $y $true
        Start-Sleep -Seconds 1
        Send-Click $mid $y $true
        [void][KaleoCi.Native]::SetCursorPos(0, 0)
        $left = $EndSeconds - $clock.Elapsed.TotalSeconds
        if ($left -gt 0) { Start-Sleep -Seconds ([int][math]::Ceiling($left)) }
        $after = if ($EndSeconds % 60) { "$EndSeconds s" } else { "$($EndSeconds / 60) minutes" }
        $samples += Get-MemorySample "$($Prefix)$after after start, used then idle" $run.Process.Id $clock.Elapsed.TotalSeconds
        if ($Bench -match 'memory-parts') {
            # What our own process's part is made of, read at 130 s, after the
            # sample above. Reported, not judged.
            $parts = ''
            for ($i = 0; -not $parts -and $i -lt 25; $i++) {
                Start-Sleep -Seconds 1
                $parts = [regex]::Match((Read-LogSince $offset), 'bench: memory parts.*').Value
            }
            Write-Host "KALEO_MEMORY_PARTS $($Prefix)$parts"
        }
        if ($row) {
            $script:memoryRow = @(Receive-MemoryRow $Prefix.TrimEnd(' ') $row)
            $row = $null
        }
        return $samples
    } finally {
        if ($row) { Remove-Job $row -Force }
        Stop-Dock $Exe $run.Process
        $opened | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 2
    }
}

# A picture of the dock's window as it is on screen, for the artifact and in
# the log as KALEO_SHOT: was the tile there to see? Says so if it can't.
function Save-DockPicture([IntPtr]$Hwnd) {
    try {
        $taken = @(Get-ChildItem $env:RUNNER_TEMP -Filter 'no-network-tile*.png').Count
        $name = if ($taken) { "no-network-tile-$($taken + 1)" } else { 'no-network-tile' }
        $r = Get-WindowRect $Hwnd
        $file = Join-Path $env:RUNNER_TEMP "$name.png"
        $bitmap = Get-ScreenBitmap $r.Left $r.Top ($r.Right - $r.Left) ($r.Bottom - $r.Top)
        try { $bitmap.Save($file, [Drawing.Imaging.ImageFormat]::Png) } finally { $bitmap.Dispose() }
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($file))
        $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) {
            Write-Host "KALEO_SHOT $name $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))"
        }
    } catch { Write-Host "  no picture of the dock: $_" }
}

# The dock's network tile. This is the script's first question to a page
# through UI Automation, and the page's own parts can still be missing from
# the answer (run 51821602055: the tile wasn't in it, and the log didn't say
# what was). So the first answer is written down when the tile isn't in it.
# With other buttons of the dock and no tile, the tile is missing: red at
# once. With no button at all the page hasn't answered yet: asked again for
# up to 8 s, as corners.ps1 and quiet.ps1 do, and it is said how long it
# took (KD-374). Either way a picture shows the dock at the first answer.
function Find-NetworkTile([IntPtr]$Hwnd, [string]$Label) {
    $any = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::IsControlElementProperty, $true)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    for ($look = 1; ; $look++) {
        $parts = @([Windows.Automation.AutomationElement]::FromHandle($Hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $any) | ForEach-Object { $_ })
        $tile = $parts | Where-Object { $_.Current.Name -match '^(Ethernet|Wi-Fi)' } | Select-Object -First 1
        $ms = $clock.ElapsedMilliseconds
        if ($null -ne $tile) {
            if ($look -gt 1) { Write-Host "  $Label | the network tile was in answer $look, $ms ms after the first question" }
            return $tile
        }
        $buttons = @($parts | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::Button -and $_.Current.Name })
        # Counts only: a button can carry the name of an app or a network.
        $saw = "$($parts.Count) parts, $($buttons.Count) named buttons, after $ms ms"
        if ($look -eq 1) {
            Write-Host "  $Label | no network tile in the first answer: $saw"
            Save-DockPicture $Hwnd
        }
        if ($buttons.Count) { throw "$Label`: the dock has no network tile to open the Control Center from ($saw)" }
        if ($ms -ge 8000) { throw "$Label`: the dock's page gave UI Automation no button at all ($saw)" }
        Start-Sleep -Milliseconds 100
    }
}

# Task Manager's Memory while in use (decisions.md, memory budget): the
# dock started, 45 s on, the Control Center opened from the network tile,
# read 2 s later with the widgets on the desktop still updating. With
# $PartsAt the bench build then says what our own process's part is made of,
# that many seconds after the start, the Control Center still open.
function Measure-InUseMemory([string]$Exe, [string]$Label, [int]$PartsAt = 0) {
    $offset = Get-LogLength
    $run = Start-Dock $Exe $(if ($PartsAt) { "renderer-limit,memory-parts=$PartsAt" } else { '' })
    try {
        Start-Sleep -Seconds 45
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
        $tile = Find-NetworkTile $hwnd $Label
        $r = $tile.Current.BoundingRectangle
        $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
        Move-Pointer $x $y
        Start-Sleep -Milliseconds 200
        Send-Click $x $y
        Wait-Until -TimeoutMs 5000 -What 'the Control Center' -Condition { Test-PanelShown } | Out-Null
        Start-Sleep -Seconds 2
        $sample = Get-MemorySample $Label $run.Process.Id 47
        if ($PartsAt) {
            $parts = ''
            for ($i = 0; -not $parts -and $i -lt 30; $i++) {
                Start-Sleep -Seconds 1
                $parts = [regex]::Match((Read-LogSince $offset), 'bench: memory parts.*').Value
            }
            Write-Host "KALEO_MEMORY_PARTS ${Label}: $(if ($parts) { $parts } else { 'NOT JUDGED, nothing in the log' })"
        }
        Send-Click $x $y
        return $sample
    } finally {
        [void][KaleoCi.Native]::SetCursorPos(0, 0)
        Stop-Dock $Exe $run.Process
        Start-Sleep -Seconds 2
    }
}

$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$all = @(
    if ($warmUpSkipped) {
        # Reported, not judged: what an install run as administrator costs.
        Measure-Run 'Installed elevated, first start (no warm-up)' $dock
        Remove-Item -Recurse -Force (Join-Path $script:DataDir 'WebView2') -ErrorAction SilentlyContinue
        $warmedBy = Invoke-WarmUpIfSkipped $dock
    }
    Measure-Run 'Installed, first start (profile warmed)' $dock
    Measure-Run 'Installed, second start' $dock
    Measure-Run 'Installed, third start' $dock
    Measure-Run 'Installed, 3 Notepad windows open' $dock '' 3
    # For comparison: what the first start costs without the warm-up.
    Remove-Item -Recurse -Force (Join-Path $script:DataDir 'WebView2') -ErrorAction SilentlyContinue
    Measure-Run 'Installed, cold WebView2 profile (no warm-up)' $dock
    if (-not $Landing) {
    Measure-Run 'Bench: dock, shipped settings' $bench 'renderer-limit'
    Measure-Run 'Bench: dock, renderer limit alone (as before step 6)' $bench 'renderer-limit,limit-only'
    Measure-Run 'Bench: dock without the shadow window' $bench 'renderer-limit,no-shadow'
    Measure-Run 'Bench: dock without the apps service' $bench 'renderer-limit,no-apps'
    Measure-Run 'Bench: dock without mirrored tray icons' $bench 'renderer-limit,no-tray-icons'
    Measure-Run 'Bench: dock, memory kept Normal (no idle trim)' $bench 'memory-normal,renderer-limit'
    Measure-Run 'Bench: dock + 1 web view, own renderers, Normal' $bench 'webviews=1,memory-normal'
    Measure-Run 'Bench: dock + 3 web views, own renderers, Normal' $bench 'webviews=3,memory-normal'
    Measure-Run 'Bench: dock + 1 web view, shared renderer, Normal' $bench 'webviews=1,memory-normal,renderer-limit'
    Measure-Run 'Bench: dock + 3 web views, shared renderer, Normal' $bench 'webviews=3,memory-normal,renderer-limit'
    Measure-Run 'Bench: dock + 1 web view, shipped settings' $bench 'webviews=1,renderer-limit'
    Measure-Run 'Bench: dock + 3 web views, shipped settings' $bench 'webviews=3,renderer-limit'
    Measure-Run 'Bench: dock + native layered window, Normal' $bench 'native,memory-normal,renderer-limit'
    }
)

# Desktop widgets (step 7): Date, Analog clock, Memory and CPU at S, M and
# L, and Week number at S and M (its L costs nothing more and leaves room
# for CPU L), Battery at M (the runner has none, so it reads and says
# so), Keep awake, Recycle Bin, Now playing, Focus timer and Weather at M
# (Weather reads MET Norway for the city the PC's time zone is named after;
# the runner's own, UTC, names none and would ask nobody) and Stopwatch at S, 21 in all, from a saved
# layout, with Focus timer, Now playing, Weather and CPU pinned to the dock
# too. Once in view, where the clock
# ticks every second and Memory, CPU and Battery read every two, and once
# under a maximised window, where the page is hidden and nothing on the
# desktop should tick (the dock's CPU tile still reads, as it can still be
# seen). The whole tree stays under the budget and under 1%
# idle CPU either way.
$widgetsFile = Join-Path $script:DataDir 'settings.json'
$widgetsWere = Get-Content $widgetsFile -Raw
$zoneWas = "$(tzutil /g)".Trim()
try {
    tzutil /s 'Eastern Standard Time'
    if ($LASTEXITCODE) { throw 'tzutil could not set Eastern Standard Time' }
    $settings = $widgetsWere | ConvertFrom-Json
    $layout = [pscustomobject]@{
        items = @(
            [pscustomobject]@{ id = 1; kind = 'date'; size = 'S'; x = 24; y = 24 }
            [pscustomobject]@{ id = 2; kind = 'date'; size = 'M'; x = 204; y = 24 }
            [pscustomobject]@{ id = 3; kind = 'date'; size = 'L'; x = 564; y = 24 }
            [pscustomobject]@{ id = 4; kind = 'analogClock'; size = 'S'; x = 24; y = 384 }
            [pscustomobject]@{ id = 5; kind = 'analogClock'; size = 'M'; x = 204; y = 384 }
            [pscustomobject]@{ id = 6; kind = 'analogClock'; size = 'L'; x = 924; y = 24 }
            [pscustomobject]@{ id = 7; kind = 'weekNumber'; size = 'S'; x = 564; y = 384 }
            [pscustomobject]@{ id = 8; kind = 'weekNumber'; size = 'M'; x = 744; y = 384 }
            [pscustomobject]@{ id = 9; kind = 'cpu'; size = 'L'; x = 1104; y = 384 }
            [pscustomobject]@{ id = 10; kind = 'memory'; size = 'S'; x = 1284; y = 24 }
            [pscustomobject]@{ id = 11; kind = 'memory'; size = 'M'; x = 1464; y = 24 }
            [pscustomobject]@{ id = 12; kind = 'memory'; size = 'L'; x = 1464; y = 384 }
            [pscustomobject]@{ id = 13; kind = 'cpu'; size = 'S'; x = 1284; y = 204 }
            [pscustomobject]@{ id = 14; kind = 'cpu'; size = 'M'; x = 24; y = 744 }
            [pscustomobject]@{ id = 15; kind = 'battery'; size = 'M'; x = 384; y = 744 }
            [pscustomobject]@{ id = 16; kind = 'keepAwake'; size = 'M'; x = 744; y = 744 }
            [pscustomobject]@{ id = 17; kind = 'recycleBin'; size = 'M'; x = 1104; y = 744 }
            [pscustomobject]@{ id = 18; kind = 'nowPlaying'; size = 'M'; x = 24; y = 564 }
            [pscustomobject]@{ id = 19; kind = 'focus'; size = 'M'; x = 384; y = 564 }
            [pscustomobject]@{ id = 20; kind = 'stopwatch'; size = 'S'; x = 744; y = 564 }
            [pscustomobject]@{ id = 21; kind = 'weather'; size = 'M'; x = 1464; y = 744 }
        )
        # Four of them pinned to the dock as well: their tiles read on
        # their own, also while a maximised window hides the desktop.
        dock = @(19, 18, 21, 14)
    }
    $settings | Add-Member -NotePropertyName widgets -NotePropertyValue $layout -Force
    Set-Content -Path $widgetsFile -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    $widgetRows = @(
        Measure-Run 'Installed, 21 widgets on the desktop' $dock
        Measure-Run 'Installed, 21 widgets under a maximised window' $dock '' 1 -Maximised
    )
    # One that can't be read is red at the end, after everything else has been
    # measured: in run 51821602055 it took hover and the ten minutes with it.
    $inUseMemory = @()
    foreach ($case in @(
            @{ Exe = $dock; Label = '21 widgets on the desktop, in use (Control Center open)'; PartsAt = 0 }
            # The same again from the bench build, which says what it is made
            # of: our own process read 36 MB here on 24 Dec 2026, 22 to 26
            # before.
            @{ Exe = $bench; Label = 'Bench: 21 widgets, in use (Control Center open)'; PartsAt = 58 }
        )) {
        try {
            $inUseMemory += Measure-InUseMemory $case.Exe $case.Label $case.PartsAt
        } catch {
            $notJudged += "$_"
            Write-Host "NOT JUDGED $($case.Label): $_"
        }
    }
    # What the 21 cost while in view, split. Not held to the budget: these
    # say where the first row's CPU goes. Each time still widgets of the
    # same sizes stand in, so as much is drawn and as many are out.
    function Set-StandIns([string[]]$Kinds, [int[]]$Dock) {
        $changed = $settings | ConvertTo-Json -Depth 8 | ConvertFrom-Json
        foreach ($item in $changed.widgets.items) { if ($item.kind -in $Kinds) { $item.kind = 'date' } }
        $changed.widgets.dock = $Dock
        Set-Content -Path $widgetsFile -Value ($changed | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    }
    $splitRows = @()
    if (-not $Landing) {
    Set-StandIns @('analogClock') @(19, 18, 21, 14)
    $splitRows = @(Measure-Run '21 widgets, clocks off' $dock)
    # The CPU tile goes from the dock too, or its readings would go on.
    Set-StandIns @('memory', 'cpu', 'battery') @(19, 18, 21)
    $splitRows += Measure-Run '21 widgets, system readings off' $dock
    # Every page goes to the Low memory target 10 s after the start, also
    # this one, which repaints every second. The pair is the bench build.
    Set-StandIns @() @(19, 18, 21, 14)
    $splitRows += Measure-Run 'Bench: 21 widgets, shipped settings' $bench 'renderer-limit'
    $splitRows += Measure-Run 'Bench: 21 widgets, their page kept at Normal' $bench 'renderer-limit,widgets-normal'
    }
} finally {
    tzutil /s $zoneWas
    Set-Content -Path $widgetsFile -Value $widgetsWere -Encoding utf8NoBOM -NoNewline
}
$all += $widgetRows + $splitRows
# Start-up, one renderer against the renderer limit alone. Single starts
# put the shipped dock 10 and 55 ms behind in two runs, inside the spread
# of one start. So both start 8 times in turn, the order flipped each
# round, and the medians of where the time goes are compared: before the
# window shows (the renderer switches can't touch that), shown to the
# page loaded, and loaded to the second frame on screen.
$startCases = @(
    @{ Name = 'shipped'; Scenario = 'renderer-limit' }
    @{ Name = 'renderer limit alone'; Scenario = 'renderer-limit,limit-only' }
)
$startRows = @()
$startRounds = if ($Landing) { 0 } else { 8 }
for ($round = 1; $round -le $startRounds; $round++) {
    $order = if ($round % 2) { $startCases } else { $startCases[1, 0] }
    foreach ($case in $order) {
        $offset = Get-LogLength
        $run = Start-Dock $bench $case.Scenario
        Start-Sleep -Seconds 3
        $log = Read-LogSince $offset
        Stop-Dock $bench $run.Process
        Start-Sleep -Seconds 2
        $steps = @{}
        foreach ($m in [regex]::Matches($log, 'startup mark step="?(\w+)"? at_ms=(\d+)')) {
            if (-not $steps.ContainsKey($m.Groups[1].Value)) { $steps[$m.Groups[1].Value] = [int]$m.Groups[2].Value }
        }
        $row = [pscustomobject]@{
            Case = $case.Name
            Round = $round
            Shown = $steps['shown']
            PageLoaded = $steps['page_loaded']
            Drawn = $steps['drawn_on_screen']
            TaskbarHidden = $steps['taskbar_hidden']
        }
        Write-Host "KALEO_START $($row | ConvertTo-Json -Compress)"
        $startRows += $row
    }
}
function Get-Median([double[]]$Values) {
    $sorted = @($Values | Sort-Object)
    if (-not $sorted.Count) { return $null }
    $mid = [int][math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { return $sorted[$mid] }
    return ($sorted[$mid - 1] + $sorted[$mid]) / 2
}
foreach ($case in @(if ($startRows.Count) { $startCases })) {
    $rows = @($startRows | Where-Object { $_.Case -eq $case.Name -and $null -ne $_.Drawn -and $null -ne $_.Shown -and $null -ne $_.PageLoaded })
    $summary = [pscustomobject]@{
        Label = "Start, $($case.Name), 8 starts"
        Starts = $rows.Count
        DrawnMs = Get-Median ($rows | ForEach-Object Drawn)
        ShownMs = Get-Median ($rows | ForEach-Object Shown)
        ShownToLoadedMs = Get-Median ($rows | ForEach-Object { $_.PageLoaded - $_.Shown })
        LoadedToDrawnMs = Get-Median ($rows | ForEach-Object { $_.Drawn - $_.PageLoaded })
        DrawnRange = "$(($rows | Measure-Object Drawn -Minimum).Minimum)-$(($rows | Measure-Object Drawn -Maximum).Maximum)"
    }
    Write-Host "KALEO_START_POOLED $($summary | ConvertTo-Json -Compress)"
}

$memory = @(Measure-Memory $dock)
# The idle trim (Low after 10 s) holds on this VM but not always on a PC in
# use, where Windows hands the pages back. Kept at Normal, the readings
# track what the popups, pages and renderers cost, so two of them are held
# against the baseline (memory-baseline.json): the memory at 45 s, before
# Windows takes pages back, and the commit after use, the middle one of the
# readings from 75 to 105 s. Every process is read each 5 s until 200 s for
# it. In that stretch nothing moves (KD-323): commit 126.8 to 126.9 MB in run
# 51727127596, 127.5 to 127.7 in 51752052594.
# The memory at 120 s is written down and not judged: Windows takes pages
# back from about 105 s to 160 s (89 MB down to 60), so 120 s stands on that
# slope and a few seconds change it by many MB: 75.9 in the one run and 84.2
# in the other, for the same curve.
$memoryRow = @()
$normal = @(Measure-Memory $bench 'memory-normal,renderer-limit,memory-parts' 'Kept at Normal: ' 120 200)
$memory += $normal
$memory += $inUseMemory

# Hover: park the pointer off the dock, wait, move it onto the probe slot
# (SetCursorPos makes Windows send the mouse move), and read the first-frame
# time the dock logs. $IdleSeconds past the 10 s idle timer means the dock
# is at Low memory when the pointer arrives, unless memory-normal is set.
function Measure-Hover([string]$Label, [string]$Scenario, [int]$IdleSeconds, [int]$Count = 6) {
    $run = Start-Dock $bench $Scenario
    $win = Get-DockWindowRect
    $x = $win.Left + 40
    $y = $win.Top + [int](($win.Bottom - $win.Top) / 3)
    [void][KaleoCi.Native]::SetCursorPos(0, 0)
    $samples = [System.Collections.Generic.List[object]]::new()
    $missed = 0
    $stallLog = Join-Path $script:DataDir 'logs\ui-stalls.log'
    $stalls = [System.Collections.Generic.List[int]]::new()
    for ($i = 0; $i -lt $Count; $i++) {
        Start-Sleep -Seconds $IdleSeconds
        $offset = Get-LogLength
        $stallsFrom = if (Test-Path $stallLog) { (Get-Item $stallLog).Length } else { 0 }
        [void][KaleoCi.Native]::SetCursorPos($x, $y)
        $script:hoverLine = $null
        try {
            Wait-Until -TimeoutMs 10000 -What 'hover log line' -Condition {
                $text = Read-LogSince $offset
                if ($text -match 'hover_first_frame_ms=([\d.]+) from_low=(\w+)') {
                    $script:hoverLine = [pscustomobject]@{ Ms = [double]$Matches[1]; FromLow = $Matches[2] -eq 'true' }
                    if ($text -match 'memory_level_us=(\d+)') { $script:hoverLine | Add-Member -NotePropertyName LevelUs -NotePropertyValue ([int]$Matches[1]) }
                    return $true
                }
                return $false
            } | Out-Null
            $samples.Add($script:hoverLine)
        } catch {
            # No frame reported: say what the log shows (did the pointer arrive?)
            # and keep measuring, so one case can't hide the others.
            $missed++
            Write-Host "Hover $($i + 1) of '$Label': no frame within 10 s. Log since the move:"
            Write-Host (Read-LogSince $offset)
        }
        Start-Sleep -Milliseconds 500
        # Any UI stall the hang detector wrote (over 250 ms) since the move.
        if (Test-Path $stallLog) {
            $stream = [IO.File]::Open($stallLog, 'Open', 'Read', 'ReadWrite')
            try {
                if ($stream.Length -gt $stallsFrom) {
                    [void]$stream.Seek($stallsFrom, 'Begin')
                    $text = (New-Object IO.StreamReader($stream)).ReadToEnd()
                    foreach ($m in [regex]::Matches($text, 'ui stall: .*? for (\d+) ms')) { $stalls.Add([int]$m.Groups[1].Value) }
                }
            } finally { $stream.Dispose() }
        }
        [void][KaleoCi.Native]::SetCursorPos(0, 0)
    }
    Stop-Dock $bench $run.Process
    Start-Sleep -Seconds 2
    $ms = @($samples | ForEach-Object Ms | Sort-Object)
    $result = [pscustomobject]@{
        Label = $Label
        Bench = $Scenario
        Samples = $ms
        Missed = $missed
        # The middle sample, or the mean of the middle two.
        MedianMs = if ($ms.Count) { [math]::Round(($ms[[int][math]::Floor(($ms.Count - 1) / 2)] + $ms[[int][math]::Floor($ms.Count / 2)]) / 2, 2) } else { $null }
        MaxMs = if ($ms.Count) { $ms[-1] } else { $null }
        FromLow = @($samples | Where-Object FromLow).Count
        LevelSwitchUs = @($samples | Where-Object { $_.PSObject.Properties['LevelUs'] } | ForEach-Object LevelUs)
        StallsMs = @($stalls)
        IdleSeconds = $IdleSeconds
    }
    Write-Host "KALEO_HOVER $($result | ConvertTo-Json -Compress -Depth 3)"
    return $result
}

# The shipped case, the same without tooltips and the same with the window
# never clipped to its glass take 12 samples each, so their medians can be
# compared (neither the tooltip nor taking the clip off may add to the
# first hover). So do the shipped and the renderer limit alone, idle and
# warm: one renderer for both pages must not slow the hover.
$hover = @(
    Measure-Hover 'After 15 s idle, shipped (Low when idle)' 'hover-probe,renderer-limit' 15 12
    Measure-Hover 'After 3 min idle, shipped (Low when idle)' 'hover-probe,renderer-limit' 180 4
    if (-not $Landing) {
    Measure-Hover 'After 15 s idle, renderer limit alone (as before step 6)' 'hover-probe,renderer-limit,limit-only' 15 12
    Measure-Hover 'After 15 s idle, shipped, without tooltips' 'hover-probe,renderer-limit,no-flyout' 15 12
    Measure-Hover 'After 15 s idle, shipped, never clipped' 'hover-probe,renderer-limit,no-clip' 15 12
    Measure-Hover 'After 15 s idle, memory kept Normal' 'hover-probe,renderer-limit,memory-normal' 15
    Measure-Hover 'After 15 s idle, memory kept Normal, no shadow window' 'hover-probe,renderer-limit,memory-normal,no-shadow' 15
    }
)

# Warm hover, one renderer against the renderer limit alone. One pass of 12
# each put the shipped median 1.6 ms behind (7.0 against 5.4 ms), less than
# the 4 ms the same row moves between runs. So it runs in three rounds,
# the order flipped each round so neither setting always goes first on a
# warmer runner, and each setting also without tooltips: if the popup
# page sharing the dock's renderer is what costs, the gap goes with them.
$warmCases = @(
    @{ Name = 'shipped'; Scenario = 'hover-probe,renderer-limit' }
    @{ Name = 'renderer limit alone'; Scenario = 'hover-probe,renderer-limit,limit-only' }
    @{ Name = 'shipped, without tooltips'; Scenario = 'hover-probe,renderer-limit,no-flyout' }
    @{ Name = 'renderer limit alone, without tooltips'; Scenario = 'hover-probe,renderer-limit,limit-only,no-flyout' }
)
if ($Landing) { $warmCases = @($warmCases[0]) }
$warmRows = @()
for ($round = 1; $round -le 3; $round++) {
    $order = if ($round % 2) { $warmCases } else { $warmCases[($warmCases.Count - 1)..0] }
    foreach ($case in $order) {
        $row = Measure-Hover "Warm, $($case.Name), round $round" $case.Scenario 1 12
        $row | Add-Member -NotePropertyName Case -NotePropertyValue $case.Name
        $warmRows += $row
    }
}
$hover += $warmRows
foreach ($case in $warmCases) {
    $pooled = @($warmRows | Where-Object Case -EQ $case.Name | ForEach-Object Samples | Sort-Object)
    if ($pooled.Count) {
        $mid = [int][math]::Floor($pooled.Count / 2)
        $median = if ($pooled.Count % 2) { $pooled[$mid] } else { ($pooled[$mid - 1] + $pooled[$mid]) / 2 }
        $p90 = $pooled[[int][math]::Ceiling($pooled.Count * 0.9) - 1]
        Write-Host "KALEO_HOVER_POOLED $([pscustomobject]@{ Label = "Warm, $($case.Name), 3 rounds"; Samples = $pooled.Count; MedianMs = $median; P90Ms = $p90; MaxMs = $pooled[-1] } | ConvertTo-Json -Compress)"
    }
}

# Idle, this build against an earlier one on this same runner, in turn:
# each installed over the other, from no settings, then started once.
# Runners differ more than builds do, so only a comparison made here says
# whether a build costs more at idle.
$ab = @()
if ($BaselineInstaller -and -not $Landing) {
    $settingsFile = Join-Path $script:DataDir 'settings.json'
    for ($round = 1; $round -le 3; $round++) {
        foreach ($build in @(@{ Name = $BaselineName; Installer = $BaselineInstaller }, @{ Name = 'this build'; Installer = $Installer })) {
            Remove-Item $settingsFile -ErrorAction SilentlyContinue
            $null = Install-Dock $build.Installer
            $row = Measure-Run "$($build.Name), round $round" (Find-InstalledDock)
            $row | Add-Member -NotePropertyName Build -NotePropertyValue $build.Name
            $ab += $row
        }
    }
}

# Start-up steps side by side. For each step, the typical time is its
# median over every run; a run over 1 s is then explained by the step where
# its lateness grew the most against the step before it (steps in the order
# that run reached them, so work that runs in parallel is not blamed for a
# wait it did not cause).
$stepNames = @($all | ForEach-Object { $_.Steps.Keys } | Select-Object -Unique |
    Sort-Object { $n = $_; $at = @($all | ForEach-Object { $_.Steps[$n] } | Where-Object { $null -ne $_ } | Sort-Object); $at[[int][math]::Floor(($at.Count - 1) / 2)] })
$typical = @{}
foreach ($n in $stepNames) {
    $at = @($all | ForEach-Object { $_.Steps[$n] } | Where-Object { $null -ne $_ } | Sort-Object)
    $typical[$n] = ($at[[int][math]::Floor(($at.Count - 1) / 2)] + $at[[int][math]::Floor($at.Count / 2)]) / 2
}
$slowStarts = foreach ($r in $all | Where-Object { $_.StartupAppMs -gt 1000 }) {
    $order = @($r.Steps.GetEnumerator() | Sort-Object Value)
    $worst = $null
    $before = 0
    foreach ($s in $order) {
        $late = $s.Value - $typical[$s.Key]
        $grew = $late - $before
        if (-not $worst -or $grew -gt $worst.Grew) { $worst = [pscustomobject]@{ Step = $s.Key; At = $s.Value; Typical = $typical[$s.Key]; Grew = $grew } }
        $before = [math]::Max($before, $late)
    }
    if ($worst) {
        $line = "$($r.Label): $($r.StartupAppMs) ms. Slowest step: $($worst.Step) at $($worst.At) ms, typically $($worst.Typical) ms ($([math]::Round($worst.Grew)) ms later than the steps before it)."
        Write-Host "SLOW START $line"
        $line
    }
}

$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
$lines = $all | ForEach-Object {
    $roles = ($_.Breakdown | Group-Object Role | ForEach-Object { "$($_.Name -replace '^webview2 ', '') $([math]::Round(($_.Group | Measure-Object PrivateWsMB -Sum).Sum, 1))" }) -join ', '
    "| $($_.Label) | $($_.StartupAppMs) | $($_.StartupWallMs) | $($_.Processes) | $($_.PrivateWsMB) | $($_.WorkingSetMB) | $($_.CommitMB) | $($_.CpuPercent) | $($_.TickPercent) | $($_.WakesPerSecond) | $($_.MegaCycles) | $($_.DwmPrivateMB) | $($_.ShadowRenderMs) | $roles |"
}
$summary = @"
### Measurements ($cpu, $([Environment]::ProcessorCount) logical CPUs, no GPU, GitHub Actions VM)

Startup = process start to first painted dock frame (app clock) and launch to log line (wall clock).
RAM = private working set (what Task Manager shows) summed over every process, WebView2 included. Commit = private bytes the processes have reserved.
CPU = average over $SampleSeconds s of idle after $SettleSeconds s settling, as a share of all CPUs.
Wakes = context switches of every thread of every process over the same $SampleSeconds s, a second; cycles = the CPU cycles they used. Both are exact, and Idle CPU % is the cycles as a share of what this machine gives in that time ($($cpuProof ?? 'NOT JUDGED')). By ticks = the same in Windows' 15.6 ms ticks, which can read many times too much or too little; not judged.
DWM = the compositor's private working set, which holds the shadow window's surface (compare the two "shipped" and "without the shadow window" rows).
Mirrored tray icons: compare "shipped settings" with "without mirrored tray icons" for what the UI Automation client costs.

| Run | Startup app ms | Startup wall ms | Processes | RAM private MB | Working set MB | Commit MB | Idle CPU % | By ticks % | Wakes a second | CPU cycles (millions) | DWM private MB | Shadow drawn in ms | RAM private MB by process |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
$($lines -join "`n")

"Profile warmed": by $warmedBy.$(if ($warmUpSkipped) { ' "Installed elevated, first start (no warm-up)" is the first start after an install run as administrator, which does not warm the profile; it is reported, not judged.' })
"@
$wakeLines = $all | ForEach-Object { "| $($_.Label) | $($_.WakesPerSecond) | $($_.Busiest -join '; ') |" }
$summary += @"


### What woke at idle

The threads that woke most over the idle sample: process, thread name, wakes a second, and millions of CPU cycles. Thread names are the ones the code gives them (Kaleo's own, Chromium's in WebView2).

| Run | Wakes a second | Threads that woke most |
|---|---|---|
$($wakeLines -join "`n")
"@
$stepLines = $all | ForEach-Object {
    $r = $_
    "| $($r.Label) | $(($stepNames | ForEach-Object { $r.Steps[$_] }) -join ' | ') |"
}
$summary += @"


### Start-up steps: ms since the process was created

Each column is one step the app logs on its way to the first frame, in the order they usually come. Some run in parallel (the watchdog with the web view), so a later column can be smaller.

| Run | $($stepNames -join ' | ') |
|---|$(($stepNames | ForEach-Object { '---|' }) -join '')
$($stepLines -join "`n")
| Typical (median) | $(($stepNames | ForEach-Object { $typical[$_] }) -join ' | ') |
"@
if ($slowStarts) {
    $summary += "`n`nStarts over 1 s:`n`n$(($slowStarts | ForEach-Object { "- $_" }) -join "`n")`n"
}
$memoryLines = $memory | ForEach-Object {
    $roles = ($_.Breakdown | Group-Object Role | ForEach-Object { "$($_.Name) $([math]::Round(($_.Group | Measure-Object PrivateWsMB -Sum).Sum, 1))" }) -join ', '
    "| $($_.When) | $($_.AtSeconds) | $($_.Processes) | $($_.PrivateWsMB) | $($_.CommitMB) | $roles |"
}
$rowLines = $memoryRow | ForEach-Object {
    $reading = $_
    $by = ($reading.ByProcess.Keys | ForEach-Object { "$($_ -replace ' \d+$', '') $($reading.ByProcess[$_])" }) -join ', '
    "| $($reading.AtSeconds) | $($reading.PrivateWsMB) | $($reading.CommitMB) | $($reading.FreeRamMB) | $by |"
}
$summary += @"


### Memory as Task Manager shows it (budget $MemoryBudgetMB MB)

Memory = Task Manager's Memory column (private working set), summed over every Kaleo process: the app, the watchdog and every WebView2 process. Commit = private bytes those processes have reserved, which Windows can page out; shown beside it, not held to the budget. Two Notepad windows are open; between the two readings the pointer rests on each slot (tooltips, previews) and a menu opens and closes. "Kept at Normal" is the same with the idle trim off (bench build), read 2 minutes after start: on a PC in use the trim doesn't always hold, so here two readings are held against scripts/ci/memory-baseline.json to catch growth: the memory at 45 s and the commit after use, the middle reading from 75 to 105 s in the row below.

| When | s after start | Processes | Memory MB | Commit MB | Memory MB by process |
|---|---|---|---|---|---|
$($memoryLines -join "`n")

Kept at Normal, every 5 s (reported, not judged): where memory falls while commit stays, Windows is taking pages back.

| s after start | Memory MB | Commit MB | Free RAM MB | Memory MB by process |
|---|---|---|---|---|
$($rowLines -join "`n")
"@
$hoverLines = $hover | ForEach-Object {
    "| $($_.Label) | $($_.MedianMs) | $($_.MaxMs) | $($_.FromLow) of $($_.Samples.Count) | $($_.Missed) | $($_.Samples -join ', ') | $($_.LevelSwitchUs -join ', ') |"
}
$summary += @"


### First hover: pointer enter to the first magnified frame

Input event timestamp to two animation frames after the hover style applied. "From Low" counts hovers that found the dock at the Low memory target. Level switch = time spent in SetMemoryUsageTargetLevel(Normal) on the UI thread.

| Case | Median ms | Max ms | From Low | No frame in 10 s | All samples ms | Level switch us |
|---|---|---|---|---|---|---|
$($hoverLines -join "`n")
"@
if ($ab.Count) {
    $median = { param($values) $sorted = @($values | Sort-Object); $sorted[[int][math]::Floor(($sorted.Count - 1) / 2)] }
    $abLines = $ab | ForEach-Object { "| $($_.Label) | $($_.CpuPercent) | $($_.WakesPerSecond) | $($_.MegaCycles) | $(($_.Breakdown | Where-Object Role -like 'kaleo-dock*' | Select-Object -First 1).MegaCycles) | $($_.Busiest[0..2] -join '; ') |" }
    $medianLines = $ab | Group-Object Build | ForEach-Object {
        $rows = $_.Group
        "| Median, $($_.Name) | $(& $median ($rows.CpuPercent)) | $(& $median ($rows.WakesPerSecond)) | $(& $median ($rows.MegaCycles)) | $(& $median ($rows | ForEach-Object { ($_.Breakdown | Where-Object Role -like 'kaleo-dock*' | Select-Object -First 1).MegaCycles })) | |"
    }
    $summary += @"


### Idle: this build against $BaselineName, on this runner

Installed in turn over each other, from no settings, then started; idle sampled as above. Cycles are millions over the $SampleSeconds s, every process; "Kaleo's own" is the dock process alone, the rest is WebView2.

| Run | Idle CPU % | Wakes a second | CPU cycles (millions) | Kaleo's own cycles | Threads that woke most |
|---|---|---|---|---|---|
$($abLines -join "`n")
$($medianLines -join "`n")
"@
    Write-Host "KALEO_AB $($ab | Select-Object Label, Build, CpuPercent, WakesPerSecond, MegaCycles | ConvertTo-Json -Compress)"
}
$summary | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
$all | ConvertTo-Json -Depth 5 | Out-File (Join-Path $env:RUNNER_TEMP 'measurements.json')
$hover | ConvertTo-Json -Depth 4 | Out-File (Join-Path $env:RUNNER_TEMP 'hover.json')
$memory | ConvertTo-Json -Depth 4 | Out-File (Join-Path $env:RUNNER_TEMP 'memory.json')
Write-Host $summary

# Every verdict is given before the step ends, so one red hides no other.
$reds = @()

# Every hover must reach a frame; the numbers above are written first so a
# miss still leaves them to read.
# The first hover after a long idle (the dock at its Low memory target):
# within 100 ms, and no UI stall over 250 ms (decisions.md, memory budget).
$slowFromIdle = @($hover | Where-Object { $_.IdleSeconds -ge 15 -and $_.Bench -notmatch 'memory-normal' -and $_.Label -match 'shipped' } |
    Where-Object { $_.MaxMs -gt 100 -or $_.StallsMs.Count -gt 0 -or $_.Missed -gt 0 } |
    ForEach-Object { "$($_.Label): max $($_.MaxMs) ms, stalls $($_.StallsMs -join ', ') ms, no frame $($_.Missed)" })
if ($slowFromIdle.Count) { $reds += "the first hover after idle was slow or stalled: $($slowFromIdle -join '; ')" }
$missedCases = @($hover | Where-Object { $_.Missed -gt 0 } | ForEach-Object Label)
if ($missedCases.Count) { $reds += "Hovers with no frame within 10 s: $($missedCases -join '; ')" }
# What the widgets cost, with the machine's own measure beside it: the old
# build is the same file on every runner. On 25 Dec 2026, on an EPYC 7763,
# the widgets took 1,480.6 million cycles and it about 210, 7.0 times.
$oldCycles = @($ab | Where-Object Build -eq $BaselineName | ForEach-Object MegaCycles | Sort-Object)
$old = if ($oldCycles.Count) { $oldCycles[[int][math]::Floor(($oldCycles.Count - 1) / 2)] } else { $null }
foreach ($row in $widgetRows) {
    Write-Host "KALEO_IDLE $($row.Label) | $("$cpu".Trim()) | $(if ($cpuProof) { "$([math]::Round([KaleoCi.Cpu]::CyclesPerMs() / 1e6, 3)) GHz" } else { 'rate NOT JUDGED' }) | $($row.MegaCycles) million cycles over $SampleSeconds s, $($row.CpuPercent) % ($($row.TickPercent) % by ticks) | $(if ($old) { "$BaselineName $old million ($($oldCycles -join ', ')), $([math]::Round($row.MegaCycles / $old, 2)) times" } else { "no $BaselineName in this run" })"
}
# The widget rows, after the tables are written.
foreach ($row in $widgetRows) {
    if ($row.PrivateWsMB -ge $MemoryBudgetMB) { $reds += "$($row.Label): $($row.PrivateWsMB) MB, over the $MemoryBudgetMB MB budget" }
    if ($cpuProof -and $row.CpuPercent -ge 1) { $reds += "$($row.Label): $($row.CpuPercent)% idle CPU, over 1%" }
}
if (-not $widgetRows[1].WidgetsRested) { $reds += "$($widgetRows[1].Label): the page was never told that it can't be seen" }
$over = @($memory | Where-Object { $_.PrivateWsMB -ge $MemoryBudgetMB })
if ($over.Count) { $reds += "Memory over $MemoryBudgetMB MB: $(($over | ForEach-Object { "$($_.When) $($_.PrivateWsMB) MB" }) -join '; ')" }
# A regression: kept at Normal, more than the baseline allows at 45 s in
# memory or after use in commit, from 75 to 105 s.
$baseline = Get-Content (Join-Path $PSScriptRoot 'memory-baseline.json') -Raw | ConvertFrom-Json
Write-Host "Kept at Normal, used: $($normal[-1].PrivateWsMB) MB of memory (written down, not judged: Windows takes pages back at its own moment)"
$steady = @($memoryRow | Where-Object { $_.AtSeconds -ge 74 -and $_.AtSeconds -le 106 })
if ($steady.Count -lt 5) { $notJudged += "Kept at Normal, commit after use: $($steady.Count) readings from 75 to 105 s, so nothing to judge (KALEO_MEMORY_ROW says how far the row got)" }
$grew = @(foreach ($check in @(
            @{ What = 'memory at 45 s'; MB = $normal[0].PrivateWsMB; Usual = $baseline.normalStartMB }
            @{ What = 'commit after use'; MB = Get-Median ([double[]]@($steady | ForEach-Object { $_.CommitMB })); Usual = $baseline.normalUsedCommitMB }
        )) {
        if (-not $check.MB -or -not $check.Usual) { $notJudged += "Kept at Normal, $($check.What): no reading or no baseline, so nothing to judge"; continue }
        $most = $check.Usual + $baseline.toleranceMB
        Write-Host "Kept at Normal, $($check.What): $($check.MB) MB (baseline $($check.Usual) MB, allowed up to $most MB)"
        if ($check.MB -gt $most) { "$($check.What) $($check.MB) MB, over the baseline $($check.Usual) MB + $($baseline.toleranceMB) MB" }
    })
if ($grew.Count) {
    $reds += "Memory kept at Normal grew: $($grew -join '; ') (scripts/ci/memory-baseline.json). Find what grew in the table by process; raise the baseline only for a reason written in the PR."
}
foreach ($red in $reds) { Write-Host "::error::$red" }
foreach ($open in $notJudged) { Write-Host "::error::NOT JUDGED: $open" }
if ($reds.Count + $notJudged.Count) {
    throw "$($reds.Count) red$(if ($reds.Count) { ": $($reds -join '; ')" }), $($notJudged.Count) NOT JUDGED$(if ($notJudged.Count) { ": $($notJudged -join '; ')" })"
}
Write-Host 'Every verdict of this step is green: first hover, widgets, memory, idle CPU.'
