# Fails the job if the dock's UI thread stopped answering for over 1 s at
# any point in it, and prints every stall the dock logged, with its stacks.
#
# The dock's hang detector adds each stall (over 250 ms) to ui-stalls.log in
# its logs folder, which kaleo.log's rotation never drops. Run it last in a
# job, with `if: always()`.
param(
    [int]$FailMs = 1000,
    [string]$LogsDir = (Join-Path $env:LOCALAPPDATA 'KaleoDock\logs')
)

$ErrorActionPreference = 'Stop'

$files = @('ui-stalls.old.log', 'ui-stalls.log') |
    ForEach-Object { Join-Path $LogsDir $_ } |
    Where-Object { Test-Path $_ }

$stalls = [System.Collections.Generic.List[object]]::new()
$current = $null
foreach ($file in $files) {
    foreach ($line in Get-Content $file) {
        if ($line -match '^\[\d+\] ui stall: .*? for (\d+) ms') {
            $current = [pscustomobject]@{
                Ms = [int]$Matches[1]
                StillStuck = $line -match 'still stuck'
                Lines = [System.Collections.Generic.List[string]]::new()
            }
            $stalls.Add($current)
        }
        if ($current) { $current.Lines.Add($line) }
    }
}

$over = @($stalls | Where-Object { $_.Ms -gt $FailMs })
$longest = if ($stalls.Count) { ($stalls | Measure-Object Ms -Maximum).Maximum } else { 0 }
"UI stalls over 250 ms: $($stalls.Count); over $FailMs ms: $($over.Count); longest: $longest ms"
foreach ($stall in $stalls) {
    ''
    $stall.Lines -join "`n"
}

if ($env:GITHUB_STEP_SUMMARY) {
    $summary = "### UI stalls`n`nOver 250 ms: $($stalls.Count). Over $FailMs ms: $($over.Count). Longest: $longest ms.`n"
    foreach ($stall in $over) {
        $summary += "`n``````text`n$($stall.Lines -join "`n")`n```````n"
    }
    $summary | Out-File -Append $env:GITHUB_STEP_SUMMARY
}

if ($over.Count) {
    throw "The dock's UI thread didn't answer for over $FailMs ms $($over.Count) time(s); the stacks are above"
}
