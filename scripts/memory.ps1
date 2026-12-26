# Kaleo Dock memory, as Task Manager shows it.
#
# Run on the PC that uses Kaleo Dock, in the PowerShell that comes with
# Windows (no setup, no admin):
#
#   powershell -ExecutionPolicy Bypass -File .\memory.ps1
#
# It restarts Kaleo Dock (a normal quit: the taskbar comes back for a
# moment), reads memory 45 seconds after the start and again 10 minutes
# after it, then prints one line to paste back. Use the PC as usual while
# it waits. It only reads memory figures on this PC and sends nothing.
#
# With -Steps it reads memory step by step instead: it says what to click,
# reads every process after it, and again once the dock was left alone for
# a minute, and once more after the pointer has been on the dock and away
# (Kaleo Dock gives memory back 10 s after that), twice over. About 6
# minutes. It ends with one line, too.
#
#   powershell -ExecutionPolicy Bypass -File .\memory.ps1 -Steps
#
# "Memory" is Task Manager's Memory column (private working set), summed
# over every Kaleo process: the dock, the watchdog and every WebView2
# process the dock started. "Commit" is the memory those processes have
# reserved, for reference.

param(
    [int]$StartAfter = 45,
    [int]$EndAfter = 600,
    # Read step by step, and say what to click.
    [switch]$Steps,
    # Seconds the dock is left alone before its reading, with -Steps.
    [int]$AloneFor = 60,
    # Seconds after the pointer has left the dock, with -Steps.
    [int]$SweptFor = 20,
    # The dock to measure. By default the installed one.
    [string]$Exe = ''
)

$ErrorActionPreference = 'Stop'

function Find-Dock {
    $running = Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($running -and $running.Path) { return $running.Path }
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Kaleo Dock\kaleo-dock.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Kaleo Dock\kaleo-dock.exe')
    )
    foreach ($path in $candidates) { if (Test-Path $path) { return $path } }
    throw 'Kaleo Dock is not installed for this user (kaleo-dock.exe not found).'
}

# The dock, every process it started, and the watchdog (started detached).
function Get-KaleoProcesses([int]$RootId) {
    $all = @(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine)
    $ids = New-Object 'System.Collections.Generic.HashSet[int]'
    [void]$ids.Add($RootId)
    do {
        $count = $ids.Count
        foreach ($p in $all) {
            if ($ids.Contains([int]$p.ParentProcessId)) { [void]$ids.Add([int]$p.ProcessId) }
        }
    } while ($ids.Count -ne $count)
    foreach ($p in $all) { if ($p.Name -eq 'kaleo-watchdog.exe') { [void]$ids.Add([int]$p.ProcessId) } }
    return @($all | Where-Object { $ids.Contains([int]$_.ProcessId) })
}

function Get-Role($p) {
    if ($p.Name -ne 'msedgewebview2.exe') { return ($p.Name -replace '\.exe$', '') }
    if ($p.CommandLine -match '--type=([\w-]+)') { return $Matches[1] }
    return 'browser'
}

function Get-Sample([string]$When, [int]$RootId) {
    $private = @{}
    foreach ($row in Get-CimInstance Win32_PerfFormattedData_PerfProc_Process) {
        $private[[int]$row.IDProcess] = [double]$row.WorkingSetPrivate
    }
    $rows = foreach ($p in Get-KaleoProcesses $RootId) {
        $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
        if (-not $proc) { continue }
        [pscustomobject]@{
            Role = Get-Role $p
            MemoryMB = [math]::Round($private[[int]$p.ProcessId] / 1MB, 1)
            CommitMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
        }
    }
    $rows = @($rows)
    return [pscustomobject]@{
        When = $When
        Rows = $rows
        MemoryMB = [math]::Round(($rows | Measure-Object MemoryMB -Sum).Sum, 1)
        CommitMB = [math]::Round(($rows | Measure-Object CommitMB -Sum).Sum, 1)
    }
}

# Memory by role, largest first: "gpu-process 41.2, renderer 30.1 (x3)".
function Format-Roles($Sample, [string]$Field = 'MemoryMB') {
    $parts = foreach ($group in $Sample.Rows | Group-Object Role) {
        $sum = [math]::Round(($group.Group | Measure-Object $Field -Sum).Sum, 1)
        $label = if ($group.Count -gt 1) { "$($group.Name) $sum (x$($group.Count))" } else { "$($group.Name) $sum" }
        [pscustomobject]@{ Sum = $sum; Label = $label }
    }
    return (($parts | Sort-Object Sum -Descending | ForEach-Object { $_.Label }) -join ', ')
}

function Wait-For([datetime]$At, [string]$For, [string]$Meanwhile = 'Use the PC as usual.') {
    while ((Get-Date) -lt $At) {
        $left = [int]($At - (Get-Date)).TotalSeconds
        Write-Progress -Activity 'Kaleo Dock memory' -Status "$For in $left s. $Meanwhile" -SecondsRemaining $left
        Start-Sleep -Seconds ([math]::Min(5, [math]::Max(1, $left)))
    }
    Write-Progress -Activity 'Kaleo Dock memory' -Completed
}

# Every screen's size in pixels, and how much Windows enlarges things.
function Get-Screens {
    $sizes = @(Get-CimInstance Win32_VideoController | Where-Object { $_.CurrentHorizontalResolution } |
            ForEach-Object { "$($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution)" }) -join ' + '
    $dpi = (Get-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -Name AppliedDPI -ErrorAction SilentlyContinue).AppliedDPI
    if ($dpi) { return "$sizes at $([math]::Round($dpi / 96 * 100))%" }
    return $sizes
}

# One reading in words, for the line to paste.
function Format-Sample($Sample) {
    return "$($Sample.When) $($Sample.MemoryMB) MB [$(Format-Roles $Sample)] commit $($Sample.CommitMB) MB [$(Format-Roles $Sample 'CommitMB')]"
}

if (-not $Exe) { $Exe = Find-Dock }
$version = (Get-Item $Exe).VersionInfo.ProductVersion
$built = (Get-Item $Exe).LastWriteTime.ToString('yyyy-MM-dd HH:mm')

if (Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue) {
    Write-Host 'Quitting Kaleo Dock to start it fresh...'
    Start-Process -FilePath $Exe -ArgumentList '--quit' -Wait
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue) -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 250
    }
    if (Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue) { throw 'Kaleo Dock did not quit. Quit it from its menu and run this again.' }
    Start-Sleep -Seconds 2
}

Write-Host "Starting Kaleo Dock $version ($Exe)"
$dock = Start-Process -FilePath $Exe -PassThru
$started = Get-Date

if ($Steps) {
    $readings = @()
    function Read-Step([string]$When) {
        if ($dock.HasExited) { throw 'Kaleo Dock stopped while being measured.' }
        $sample = Get-Sample $When $dock.Id
        Write-Host "${When}: $($sample.MemoryMB) MB (commit $($sample.CommitMB) MB)"
        $sample.Rows | Sort-Object MemoryMB -Descending | Format-Table Role, MemoryMB, CommitMB -AutoSize | Out-Host
        return $sample
    }
    Write-Host ''
    Write-Host 'Open two windows of the same app now, such as two folders. Then leave the dock alone.'
    Wait-For $started.AddSeconds($StartAfter) 'First reading' 'Leave the dock alone.'
    $readings += Read-Step 'start'
    foreach ($round in 1, 2) {
        Write-Host "Round $round of 2. Do this, then come back here:"
        Write-Host '  1. Right-click an empty spot on the dock. Press Esc.'
        Write-Host '  2. Click Search on the dock, type note, press Esc.'
        Write-Host '  3. Rest the pointer on the app with two windows until its pictures show. Move away.'
        Write-Host '  4. Press Alt+4, Alt+6, Alt+2, Alt+0, with about 3 seconds after each.'
        Write-Host '     Alt+0 turns the Scene off, and your own wallpaper comes back.'
        Write-Host '     Keep the pointer off the dock from here on.'
        [void](Read-Host 'Done? Press Enter')
        $readings += Read-Step "used $round"
        Wait-For (Get-Date).AddSeconds($AloneFor) 'Next reading' 'Leave the dock alone, the pointer too.'
        $readings += Read-Step "alone $round"
        Write-Host 'Move the pointer over the dock once and take it away. Then come back here, without crossing the dock:'
        [void](Read-Host 'Done? Press Enter')
        Wait-For (Get-Date).AddSeconds($SweptFor) 'Next reading' 'Keep the pointer off the dock.'
        $readings += Read-Step "swept $round"
    }
    $gpu = (@(Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name }) -join ' + ')
    $ram = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
    $windows = (Get-CimInstance Win32_OperatingSystem).Version
    $line = "KALEO-MEMORY-STEPS v1 | build $version $built | $(($readings | ForEach-Object { Format-Sample $_ }) -join ' | ') | Windows $windows | $gpu | screens $(Get-Screens) | $ram GB RAM"
    Write-Host 'Paste this line back:'
    Write-Host ''
    Write-Host $line
    return
}

Wait-For $started.AddSeconds($StartAfter) 'First reading'
if ($dock.HasExited) { throw 'Kaleo Dock stopped while being measured.' }
$first = Get-Sample "$StartAfter s after start" $dock.Id
Write-Host ''
Write-Host "$($first.When): $($first.MemoryMB) MB (commit $($first.CommitMB) MB)"
$first.Rows | Sort-Object MemoryMB -Descending | Format-Table Role, MemoryMB, CommitMB -AutoSize | Out-Host

Wait-For $started.AddSeconds($EndAfter) 'Second reading'
if ($dock.HasExited) { throw 'Kaleo Dock stopped while being measured.' }
$last = Get-Sample "$([math]::Round($EndAfter / 60, 1)) min after start" $dock.Id
Write-Host "$($last.When): $($last.MemoryMB) MB (commit $($last.CommitMB) MB)"
$last.Rows | Sort-Object MemoryMB -Descending | Format-Table Role, MemoryMB, CommitMB -AutoSize | Out-Host

$os = (Get-CimInstance Win32_OperatingSystem)
$gpu = (@(Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name }) -join ' + ')
$verdict = if ([math]::Max($first.MemoryMB, $last.MemoryMB) -lt 150) { 'under 150 MB' } else { 'OVER 150 MB' }
$line = "KALEO-MEMORY v1 | build $version $built | start $($first.MemoryMB) MB | $($last.When) $($last.MemoryMB) MB | $verdict | commit $($last.CommitMB) MB | $($last.Rows.Count) processes | by process: $(Format-Roles $last) | Windows $($os.Version) | $gpu"
Write-Host 'Paste this line back:'
Write-Host ''
Write-Host $line
