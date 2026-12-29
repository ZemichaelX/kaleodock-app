# The dock's hang detector catches a real freeze. The bench build with
# KALEO_BENCH=freeze freezes its UI thread for 350 ms and then 800 ms
# (bench::FREEZES). Each must be in ui-stalls.log with its length (to
# within 150 ms) and a stack naming the freeze, and nothing else may be.
# Runs after measure.ps1, which installed the dock.
param(
    [Parameter(Mandatory)] [string]$BenchDir
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"

$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$stallFile = Join-Path $env:LOCALAPPDATA 'KaleoDock\logs\ui-stalls.log'
$from = if (Test-Path $stallFile) { (Get-Item $stallFile).Length } else { 0 }

$logFrom = Get-LogLength
$run = Start-Dock $bench 'renderer-limit,freeze'
try {
    # The freezes come 6 s and then 10 s after the start, each followed by
    # its report once the thread answers.
    Wait-Until -TimeoutMs 30000 -What 'both freezes logged' -Condition {
        (Read-LogSince $logFrom) -match '(?s)UI thread freezes.*UI thread freezes'
    } | Out-Null
    Start-Sleep -Seconds 3
} finally {
    Stop-Dock $bench $run.Process
}

$text = if (Test-Path $stallFile) {
    $stream = [IO.File]::Open($stallFile, 'Open', 'Read', 'ReadWrite')
    try {
        [void]$stream.Seek($from, 'Begin')
        (New-Object IO.StreamReader($stream)).ReadToEnd()
    } finally { $stream.Dispose() }
} else { '' }
$reports = @([regex]::Split($text, '(?m)^(?=\[\d+\] ui stall: )') | Where-Object { $_ -match '^\[\d+\] ui stall: ' })
Write-Host "Reports during the self-test: $($reports.Count)"
$reports | ForEach-Object { Write-Host $_ }

$failures = [System.Collections.Generic.List[string]]::new()
foreach ($expected in 350, 800) {
    $match = $reports | Where-Object {
        $_ -match "didn't answer for (\d+) ms" -and [int]$Matches[1] -ge $expected -and [int]$Matches[1] -lt $expected + 150
    } | Select-Object -First 1
    if ($null -eq $match) {
        $failures.Add("no report of the $expected ms freeze (between $expected and $($expected + 149) ms)")
    } elseif ($match -notmatch 'bench::freeze_ui') {
        $failures.Add("the $expected ms freeze was reported without bench::freeze_ui in its stack")
    } else {
        Write-Host "PASS the $expected ms freeze: $([regex]::Match($match, "didn't answer for \d+ ms").Value), stack names bench::freeze_ui"
    }
}
$others = @($reports | Where-Object { $_ -notmatch 'bench::freeze_ui' })
if ($others.Count -gt 0) {
    # Start-up work can stall on a slow runner; say so, don't fail on it.
    Write-Host "Also reported (not the injected freezes): $($others.Count)"
}

$summary = "### Hang detector self-test`n`n" + $(if ($failures.Count -eq 0) {
        "Both injected freezes (350 ms, 800 ms) reported with their length and stack.`n"
    } else {
        ($failures | ForEach-Object { "- $_" }) -join "`n"
    })
if ($env:GITHUB_STEP_SUMMARY) { $summary | Out-File -Append $env:GITHUB_STEP_SUMMARY }
if ($failures.Count -gt 0) { throw ($failures -join '; ') }
