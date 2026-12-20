# The dock's memory, every process it runs (the app, the watchdog, every
# WebView2 process), for measure.ps1 and memory-soak.ps1.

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

function Get-MemoryRows([int]$RootId) {
    $perf = @{}
    Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | ForEach-Object { $perf[[int]$_.IDProcess] = $_ }
    foreach ($p in Get-DockProcessTree $RootId) {
        $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
        if (-not $proc) { continue }
        [pscustomobject]@{
            Role = Get-Role $p
            Pid = $p.ProcessId
            PrivateWsMB = [math]::Round(($perf[[int]$p.ProcessId].WorkingSetPrivate ?? 0) / 1MB, 1)
            CommitMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
        }
    }
}
function Get-MemorySample([string]$When, [int]$RootId, [double]$AtSeconds) {
    $rows = @(Get-MemoryRows $RootId)
    $sample = [pscustomobject]@{
        When = $When
        AtSeconds = [math]::Round($AtSeconds)
        Processes = $rows.Count
        PrivateWsMB = [math]::Round(($rows | Measure-Object PrivateWsMB -Sum).Sum, 1)
        CommitMB = [math]::Round(($rows | Measure-Object CommitMB -Sum).Sum, 1)
        Breakdown = $rows
    }
    Write-Host "KALEO_MEMORY $($sample | ConvertTo-Json -Compress -Depth 3)"
    return $sample
}
