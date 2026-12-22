# Fails the job if the dock's UI thread stopped answering for over 1 s at
# any point in it, and prints every stall the dock logged, with its stacks.
#
# The dock's hang detector adds each stall (over 250 ms) to ui-stalls.log in
# its logs folder, which kaleo.log's rotation never drops. Run it last in a
# job, with `if: always()`.
#
# -Asked: a file of stalls the job's own test asked for (the Island pointer
# job puts the app's own thread to sleep on purpose, five seconds at a
# time). Each line is a window by the clock, "from to" in unix seconds,
# then why. A stall logged inside one is listed as asked for, with that
# reason, and does not fail the job; every other stall is judged as always.
param(
    [int]$FailMs = 1000,
    [string]$LogsDir = (Join-Path $env:LOCALAPPDATA 'KaleoDock\logs'),
    [string]$Asked = ''
)

$ErrorActionPreference = 'Stop'

$files = @('ui-stalls.old.log', 'ui-stalls.log') |
    ForEach-Object { Join-Path $LogsDir $_ } |
    Where-Object { Test-Path $_ }

$windows = @()
if ($Asked -and (Test-Path $Asked)) {
    $windows = @(Get-Content $Asked | Where-Object { $_ -match '^(\d+) (\d+)( .*)?$' } | ForEach-Object {
            $null = $_ -match '^(\d+) (\d+)( .*)?$'
            [pscustomobject]@{ From = [long]$Matches[1]; To = [long]$Matches[2]; Why = "$($Matches[3])".Trim() }
        })
}

$stalls = [System.Collections.Generic.List[object]]::new()
$current = $null
foreach ($file in $files) {
    foreach ($line in Get-Content $file) {
        if ($line -match '^\[(\d+)\] ui stall: .*? for (\d+) ms') {
            $at = [long]$Matches[1]
            $current = [pscustomobject]@{
                Ms = [int]$Matches[2]
                Asked = @($windows | Where-Object { $at -ge $_.From -and $at -le $_.To }).Count -gt 0
                Why = "$(@($windows | Where-Object { $at -ge $_.From -and $at -le $_.To } | Select-Object -First 1).Why)"
                StillStuck = $line -match 'still stuck'
                Lines = [System.Collections.Generic.List[string]]::new()
            }
            $stalls.Add($current)
        }
        if ($current) { $current.Lines.Add($line) }
    }
}

$wanted = @($stalls | Where-Object { $_.Asked })
$stalls = @($stalls | Where-Object { -not $_.Asked })
$over = @($stalls | Where-Object { $_.Ms -gt $FailMs })
$longest = if ($stalls.Count) { ($stalls | Measure-Object Ms -Maximum).Maximum } else { 0 }
"UI stalls over 250 ms: $($stalls.Count); over $FailMs ms: $($over.Count); longest: $longest ms"
if ($windows.Count) {
    "Asked for by the job's own test ($($windows.Count) window(s)), not judged: $($wanted.Count) report(s)$(if ($wanted.Count) { ", the longest $(($wanted | Measure-Object Ms -Maximum).Maximum) ms" })"
    $wanted | Group-Object Why | ForEach-Object { "  $($_.Count) report(s), the longest $(($_.Group | Measure-Object Ms -Maximum).Maximum) ms: $(if ($_.Name) { $_.Name } else { 'no reason given' })" }
}
foreach ($stall in $stalls) {
    ''
    $stall.Lines -join "`n"
}

if ($env:GITHUB_STEP_SUMMARY) {
    $summary = "### UI stalls`n`nOver 250 ms: $($stalls.Count). Over $FailMs ms: $($over.Count). Longest: $longest ms.`n"
    if ($windows.Count) { $summary += "`nAsked for by the job's own test, not judged: $($wanted.Count) report(s).`n" }
    foreach ($stall in $over) {
        $summary += "`n``````text`n$($stall.Lines -join "`n")`n```````n"
    }
    $summary | Out-File -Append $env:GITHUB_STEP_SUMMARY
}

if ($over.Count) {
    throw "The dock's UI thread didn't answer for over $FailMs ms $($over.Count) time(s); the stacks are above"
}
