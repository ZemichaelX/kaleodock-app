# Measures Kaleo Dock on the Windows runner: startup time, idle CPU and RAM
# for every process (app, watchdog, all WebView2 processes). Runs the
# installed build three times, then each window-architecture scenario with
# the bench build.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [int]$SettleSeconds = 15,
    [int]$SampleSeconds = 30
)
. "$PSScriptRoot\Kaleo.ps1"

function Get-DockProcessTree([int]$RootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($RootId)
    do {
        $added = $false
        foreach ($p in $all) {
            if ($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $added = $true }
        }
    } while ($added)
    # The watchdog is detached on purpose, so it isn't in the tree.
    foreach ($p in $all | Where-Object Name -eq 'kaleo-watchdog.exe') { [void]$ids.Add([int]$p.ProcessId) }
    return $all | Where-Object { $ids.Contains([int]$_.ProcessId) }
}

function Get-Role($p) {
    if ($p.Name -ne 'msedgewebview2.exe') { return $p.Name -replace '\.exe$', '' }
    if ($p.CommandLine -match '--type=([\w-]+)') {
        $type = $Matches[1]
        if ($type -eq 'utility' -and $p.CommandLine -match '--utility-sub-type=([\w.]+)') { $type = "utility:$($Matches[1].Split('.')[-2])" }
        return "webview2 $type"
    }
    return 'webview2 browser'
}

function Measure-Run([string]$Label, [string]$Exe, [string]$Bench = '') {
    $run = Start-Dock $Exe $Bench
    Start-Sleep -Seconds $SettleSeconds
    $tree = Get-DockProcessTree $run.Process.Id
    $cpu0 = @{}
    foreach ($p in $tree) {
        $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
        if ($proc) { $cpu0[[int]$p.ProcessId] = $proc.TotalProcessorTime.TotalMilliseconds }
    }
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $SampleSeconds
    $elapsed = $sw.Elapsed.TotalMilliseconds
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
        }
    }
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
        CpuPercent = [math]::Round(100 * $cpuTotal / ($elapsed * $cores), 3)
        Breakdown = $rows
    }
    Stop-Dock $Exe $run.Process
    Start-Sleep -Seconds 2
    Write-Host "KALEO_MEASURE $($result | ConvertTo-Json -Compress -Depth 4)"
    return $result
}

Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
Remove-Item -Recurse -Force (Join-Path $script:DataDir 'WebView2') -ErrorAction SilentlyContinue

$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$all = @(
    Measure-Run 'Installed, first start (cold WebView2 profile)' $dock
    Measure-Run 'Installed, second start' $dock
    Measure-Run 'Installed, third start' $dock
    Measure-Run 'Bench: dock, memory kept Normal (no idle trim)' $bench 'memory-normal,renderer-limit'
    Measure-Run 'Bench: dock + 1 web view, own renderers, Normal' $bench 'webviews=1,memory-normal'
    Measure-Run 'Bench: dock + 3 web views, own renderers, Normal' $bench 'webviews=3,memory-normal'
    Measure-Run 'Bench: dock + 1 web view, shared renderer, Normal' $bench 'webviews=1,memory-normal,renderer-limit'
    Measure-Run 'Bench: dock + 3 web views, shared renderer, Normal' $bench 'webviews=3,memory-normal,renderer-limit'
    Measure-Run 'Bench: dock + 1 web view, shipped settings' $bench 'webviews=1,renderer-limit'
    Measure-Run 'Bench: dock + 3 web views, shipped settings' $bench 'webviews=3,renderer-limit'
    Measure-Run 'Bench: dock + native layered window, Normal' $bench 'native,memory-normal,renderer-limit'
)

$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
$lines = $all | ForEach-Object {
    "| $($_.Label) | $($_.StartupAppMs) | $($_.StartupWallMs) | $($_.Processes) | $($_.PrivateWsMB) | $($_.WorkingSetMB) | $($_.CommitMB) | $($_.CpuPercent) |"
}
$summary = @"
### Measurements ($cpu, $([Environment]::ProcessorCount) logical CPUs, no GPU, GitHub Actions VM)

Startup = process start to first painted dock frame (app clock) and launch to log line (wall clock).
RAM = private working set (what Task Manager shows) summed over every process, WebView2 included. Commit = private bytes the processes have reserved.
CPU = average over $SampleSeconds s of idle after $SettleSeconds s settling, as a share of all CPUs.

| Run | Startup app ms | Startup wall ms | Processes | RAM private MB | Working set MB | Commit MB | Idle CPU % |
|---|---|---|---|---|---|---|---|
$($lines -join "`n")
"@
$summary | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
$all | ConvertTo-Json -Depth 5 | Out-File (Join-Path $env:RUNNER_TEMP 'measurements.json')
Write-Host $summary
