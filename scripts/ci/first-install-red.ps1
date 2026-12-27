# Run-only, never to be landed: the KD-584 cases of license-uninstall.ps1 have
# to come out red where the thing they look for is missing or wrong. Twice,
# one machine, nothing built:
#
#   without  a build from before KD-584: nothing starts with Windows by
#            itself, and a start after the trial shows its window every time.
#   again    the build with KD-584, and before each start that has to leave it
#            off the PC is made to look like a first install again.
#
# Green is this script when each case named below was red, and no other.
param(
    [Parameter(Mandatory)] [string]$Without,
    [Parameter(Mandatory)] [string]$With,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'first-install-red')
)
$ErrorActionPreference = 'Stop'
$expected = @{
    without = @(
        'ended before its dock was there, the first start made no entry and left it to the next'
        "the next start's dock is there, and Windows starts it from now on"
        'installed again without its settings, it is a first install'
        'the first time: the license window says so'
        'the next time: it ends by itself'
        'the next time: no window'
        'the next time: the log says why'
    )
    again = @(
        'turned off in Settings: off after a restart'
        'turned off in Settings: off after an update'
        'turned off in Settings: off after a reinstall that kept the settings'
        'turned off in Windows: off after a restart'
        'turned off in Windows: off after an update'
        'turned off in Windows: off after a reinstall that kept the settings'
        "an update from an older version's settings makes no entry"
    )
}
$wrong = 0
foreach ($pass in 'without', 'again') {
    $folder = if ($pass -eq 'without') { $Without } else { $With }
    $installer = (Get-ChildItem (Join-Path $folder 'installer') -Filter *.exe | Select-Object -First 1).FullName
    $arguments = @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'license-uninstall.ps1'), '-Installer', $installer,
        '-BenchDir', (Resolve-Path (Join-Path $folder 'bench')).Path, '-OutDir', (Join-Path $OutDir $pass), '-FirstInstallOnly')
    if ($pass -eq 'again') { $arguments += '-TellAgain' }
    Write-Host "==== $pass, $(Split-Path $folder -Leaf)"
    $out = @(& pwsh @arguments 2>&1 | ForEach-Object { "$_" })
    $out | ForEach-Object { Write-Host "$pass | $_" }
    $red = @($out | Where-Object { $_ -match '^\s+FAIL ' } | ForEach-Object { ($_ -replace '^\s+FAIL\s+', '').Trim() })
    $said = @($out | Where-Object { $_ -match '^\s+(ok|FAIL) ' })
    foreach ($case in $expected[$pass]) {
        $its = @($red | Where-Object { $_.StartsWith($case) })
        if ($its) { Write-Host "KALEO_RED $pass | red, as it has to be: $case" }
        else {
            $wrong++
            $there = @($said | Where-Object { $_.Contains($case) }).Count
            Write-Host "KALEO_RED $pass | $(if ($there) { 'STAYED GREEN' } else { 'NOT JUDGED, never reached' }): $case"
        }
    }
    foreach ($one in $red | Where-Object { $line = $_; -not ($expected[$pass] | Where-Object { $line.StartsWith($_) }) }) {
        $wrong++
        Write-Host "KALEO_RED $pass | RED TOO, not expected: $one"
    }
    if ($out -match 'NOT JUDGED') { $wrong++; Write-Host "KALEO_RED $pass | a case was NOT JUDGED" }
    # It ends with its own count of failures; anything else stopped it.
    if (-not ($out -match "$($red.Count) check\(s\) failed")) { $wrong++; Write-Host "KALEO_RED $pass | the script did not run to its end" }
}
if ($wrong) { throw "$wrong line(s) above are not as they have to be" }
Write-Host 'Every case was red where it has to be, and no other.'
