# One part of the run on Windows 10's kind of shell (the windows-2022
# runner: Server 2022, with Windows 10's taskbar, tray, Action Center and
# Focus assist). Each part is a job of a landing's run, with the same
# scripts and arguments, against an installer from a finished run.
#
# Every script of a part runs, whatever the one before it did: a red on
# this Windows is something to read and sort (the check expects Windows
# 11, the app must do it another way here, or it can't be had here), not a
# reason to stop looking. The part fails if any of its scripts did.
param(
    [Parameter(Mandatory)]
    [ValidateSet('smoke', 'safety', 'safety-translucenttb', 'first-start', 'apps', 'tray', 'corners', 'island-pointer', 'quiet', 'design', 'room', 'room-on-11', 'room-ways')]
    [string]$Part,
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $OutDir | Out-Null

# On this runner the app goes solid by its own rule (only Microsoft's basic
# graphics adapters) although this Windows draws the blur, so the design
# shots run on the test build asked for glass anyway, once design.ps1 can
# (an installer older than that switch has no such word, and then the app
# is solid and says so).
$glass = @()
if ((Get-Command (Join-Path $PSScriptRoot 'design.ps1')).Parameters.ContainsKey('GlassAnyway')) { $glass = @('-GlassAnyway') }

# What a landing's job of that name runs (.github/workflows/ci.yml), in its
# order. A script's own -OutDir lies under this part's.
$steps = switch ($Part) {
    'smoke' {
        @{ Name = 'Install, start, quit, End task, uninstall'; Script = 'taskbar-safety.ps1'; With = @('-Installer', $Installer, '-BenchDir', $BenchDir, '-Smoke') }
        @{ Name = "The dock's menu stays on the screen"; Script = 'dock-menu.ps1'; With = @('-Installer', $Installer) }
        @{ Name = 'Widgets under a maximised window rest'; Script = 'covered.ps1'; With = @('-Installer', $Installer) }
        @{ Name = "Settings opens from the dock's menu"; Script = 'settings-opens.ps1'; With = @('-Installer', $Installer) }
    }
    'safety' {
        @{ Name = 'The taskbar safety tests'; Script = 'taskbar-safety.ps1'; With = @('-Installer', $Installer, '-BenchDir', $BenchDir) }
    }
    'safety-translucenttb' {
        @{ Name = 'The taskbar safety tests, alongside TranslucentTB'; Script = 'taskbar-safety.ps1'; With = @('-Installer', $Installer, '-BenchDir', $BenchDir, '-Alongside', 'TranslucentTB') }
    }
    'first-start' {
        @{ Name = 'This build never leaves the bottom of the screen empty'; Script = 'first-start.ps1'; With = @('-Installer', $Installer, '-Name', 'this build', '-OutDir', $OutDir, '-Expect', 'clean') }
    }
    'apps' {
        @{ Name = 'Open, click, preview, pin and close apps'; Script = 'apps.ps1'; With = @('-Installer', $Installer, '-OutDir', $OutDir) }
    }
    'tray' {
        @{ Name = "Other apps' tray icons, mirrored and hidden"; Script = 'tray-icons.ps1'; With = @('-Installer', $Installer, '-OutDir', (Join-Path $OutDir 'tray-icons')) }
        # The net under the mirror: no tile from the installed dock, the
        # tile by itself where the test build finds no tray, and the
        # pointer on it bringing this shell's taskbar up.
        @{ Name = 'The Windows taskbar tile, where no tray can be mirrored'; Script = 'windows-tray.ps1'; With = @('-Installer', $Installer, '-BenchDir', $BenchDir) }
    }
    'corners' {
        @{ Name = 'Which window setting lets the blur fill the corners (probe)'; Script = 'corner-probe.ps1'; With = @() }
        @{ Name = 'This build shows no square corners'; Script = 'corners.ps1'; With = @('-Installer', $Installer, '-Name', 'this build', '-OutDir', $OutDir, '-Expect', 'clean') }
    }
    'island-pointer' {
        @{ Name = 'Hover the Island, then use the mouse just beside it'; Script = 'island-pointer.ps1'; With = @('-Installer', $Installer, '-BenchDir', $BenchDir, '-OutDir', $OutDir) }
        @{ Name = 'The same in the gap between two capsules'; Script = 'island-pointer.ps1'; With = @('-Installer', $Installer, '-BenchDir', $BenchDir, '-OutDir', (Join-Path $OutDir 'gap'), '-Gap') }
        @{ Name = 'The same as a program not run as administrator'; Script = 'island-pointer.ps1'; With = @('-Installer', $Installer, '-BenchDir', $BenchDir, '-OutDir', (Join-Path $OutDir 'lowered'), '-Lowered', '-Scales', '100', '-AskedStalls', (Join-Path $OutDir 'asked-stalls.txt')) }
    }
    'quiet' {
        @{ Name = 'Do not disturb and Warm screen: switch them, then end the dock every way'; Script = 'quiet.ps1'; With = @('-Installer', $Installer, '-OutDir', $OutDir, '-BenchDir', $BenchDir) }
    }
    # The second one is the counter-check: the same script on windows-2025,
    # Windows 11's kind of shell.
    { $_ -in 'room', 'room-on-11' } {
        @{ Name = "The dock's room stays when the wallpaper changes"; Script = 'room-after-wallpaper.ps1'; With = @('-Installer', $Installer, '-OutDir', $OutDir, '-DesignWay', $BenchDir) }
    }
    'room-ways' {
        @{ Name = 'What wakes an Explorer that stopped working out the room (probe)'; Script = 'room-after-wallpaper.ps1'; With = @('-Installer', $Installer, '-OutDir', $OutDir, '-DesignWay', $BenchDir, '-Ways') }
    }
    'design' {
        @{ Name = 'Shoot every dock part at 100% and 150%'; Script = 'design.ps1'; With = @('-Installer', $Installer, '-OutDir', $OutDir, '-BenchDir', $BenchDir, '-Zoom', '150') + $glass }
    }
}

$rows = @()
foreach ($step in @($steps)) {
    Write-Host "::group::$($step.Name) ($($step.Script))"
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $with = $step.With
    & pwsh -NoProfile -File (Join-Path $PSScriptRoot $step.Script) @with
    $code = $LASTEXITCODE
    Write-Host '::endgroup::'
    $minutes = [math]::Round($timer.Elapsed.TotalMinutes, 1)
    Write-Host "$(if ($code -eq 0) { 'ok  ' } else { 'FAIL' }) $($step.Name): exit $code after $minutes min"
    $rows += [pscustomobject]@{ Name = $step.Name; Script = $step.Script; Code = $code; Minutes = $minutes }
}

if ($env:GITHUB_STEP_SUMMARY) {
    $lines = @("### Windows 10 kind of shell: $Part", '', '| Step | Script | Result | Minutes |', '|---|---|---|---|')
    $lines += $rows | ForEach-Object { "| $($_.Name) | $($_.Script) | $(if ($_.Code -eq 0) { 'passed' } else { "failed (exit $($_.Code))" }) | $($_.Minutes) |" }
    ($lines -join "`n") + "`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
$failed = @($rows | Where-Object { $_.Code -ne 0 })
if ($failed.Count -gt 0) {
    Write-Host "::error::$($failed.Count) of $($rows.Count) failed on this Windows: $(($failed | ForEach-Object { $_.Script }) -join ', ')"
    exit 1
}
