# What WebView2's own suspend gives back, beside the page process recycle
# (docs/architecture.md, Memory). Reported, not judged.
#
# The bench build (renderer-limit, recycle-now, suspend-cue) is used for
# -UseMinutes (15): the pointer sweeps the dock and UI Automation reads it
# about every 10 s, so the page process grows as in use. Then, with the
# pointer away, Task Manager's Memory (private working set) and private
# bytes (commit) of the whole tree and of the page process are read:
#   A. idle 90 s: the Low memory target, as shipped;
#   B. every web view hidden and suspended (TrySuspend), 30 s on;
#   C. shown and resumed again, idle 60 s;
#   D. after a recycle (the old page process ended, pages loaded again in
#      a new one), idle 90 s.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'suspend-compare'),
    [int]$UseMinutes = 15
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
# Idle and memory are measured with the Island as everybody has it, on
# Automatic, not as the other checks hold it (Kaleo.ps1, KD-419).
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]

function Send-Bench([string]$Name) {
    $handle = [Threading.EventWaitHandle]::OpenExisting("Local\$Name")
    try { [void]$handle.Set() } finally { $handle.Dispose() }
}

function Use-Dock {
    $win = Get-DockWindowRect
    $y = $win.Bottom - [int](($win.Bottom - $win.Top) / 4)
    for ($x = $win.Left + 40; $x -lt $win.Right - 20; $x += 48) {
        Move-Pointer $x $y
        Start-Sleep -Milliseconds 120
    }
    Move-Pointer 0 0
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    $null = @($Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $any))
}

function Read-State([string]$When, [int]$RootId) {
    $sample = Get-MemorySample $When $RootId 0
    $page = @($sample.Breakdown | Where-Object Role -eq 'webview2 renderer')
    return [pscustomobject]@{
        When = $When
        MemoryMB = $sample.PrivateWsMB
        CommitMB = $sample.CommitMB
        PageMemoryMB = [math]::Round(($page | Measure-Object PrivateWsMB -Sum).Sum, 1)
        PageCommitMB = [math]::Round(($page | Measure-Object CommitMB -Sum).Sum, 1)
    }
}

$dock = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$process = $null
$rows = [Collections.Generic.List[object]]::new()
$notes = [Collections.Generic.List[string]]::new()
try {
    $null = Install-Dock $Installer
    $installed = Find-InstalledDock
    Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | ForEach-Object { Start-Process -FilePath $installed -ArgumentList '--quit' -Wait }
    Start-Process notepad
    $started = Start-Dock $dock 'renderer-limit,recycle-now,suspend-cue'
    $process = $started.Process
    $root = $process.Id
    Start-Sleep -Seconds 10
    $rows.Add((Read-State 'Start, idle 10 s' $root))

    $until = [Diagnostics.Stopwatch]::StartNew()
    while ($until.Elapsed.TotalMinutes -lt $UseMinutes) {
        Use-Dock
        Start-Sleep -Seconds 8
    }
    Move-Pointer 0 0
    Start-Sleep -Seconds 90
    $rows.Add((Read-State "A. After $UseMinutes min of use, idle 90 s (Low target, shipped)" $root))

    $offset = Get-LogLength
    Send-Bench 'KaleoBenchSuspend'
    Start-Sleep -Seconds 30
    $log = Read-LogSince $offset
    $suspended = ([regex]::Matches($log, 'bench: web view suspended .*suspended=true')).Count
    $refused = ([regex]::Matches($log, 'bench: web view suspended .*suspended=false|TrySuspend refused|suspend or resume not possible')).Count
    $notes.Add("TrySuspend: $suspended web views suspended, $refused refused or not suspended.")
    $rows.Add((Read-State 'B. Hidden and suspended (TrySuspend), 30 s on' $root))

    Send-Bench 'KaleoBenchResume'
    Start-Sleep -Seconds 60
    $rows.Add((Read-State 'C. Shown and resumed, idle 60 s' $root))

    $offset = Get-LogLength
    Send-Bench 'KaleoBenchRecycle'
    Wait-Until -TimeoutMs 40000 -What 'the recycle' -Condition { (Read-LogSince $offset) -match 'memory: (recycled page process|recycle skipped)' } | Out-Null
    Send-Bench 'KaleoBenchUnlock'
    $log = Read-LogSince $offset
    if ($log -match 'memory: recycle skipped \(([^)]*)\)') { $notes.Add("The recycle was skipped: $($Matches[1]).") }
    if ($log -match 'reloaded dock page drew drawn_ms=(\d+)') { $notes.Add("After the recycle the dock page drew $($Matches[1]) ms after the reload.") }
    Start-Sleep -Seconds 90
    $rows.Add((Read-State 'D. After a recycle, idle 90 s (Low target)' $root))
} finally {
    if ($null -ne $process -and -not $process.HasExited) { Stop-Dock $dock $process }
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
}

$rows | Format-Table -AutoSize | Out-String | Write-Host
$notes | ForEach-Object { Write-Host $_ }
$table = @('| Reading | Task Manager Memory, whole tree | Private bytes, whole tree | Page process Memory | Page process private bytes |', '|---|---|---|---|---|')
$table += $rows | ForEach-Object { "| $($_.When) | $($_.MemoryMB) MB | $($_.CommitMB) MB | $($_.PageMemoryMB) MB | $($_.PageCommitMB) MB |" }
if ($env:GITHUB_STEP_SUMMARY) {
    @('### WebView2 suspend beside the recycle', '', ($table -join "`n"), '', ($notes -join "`n`n"), '') | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
$rows | ConvertTo-Json | Set-Content (Join-Path $OutDir 'suspend-compare.json')
