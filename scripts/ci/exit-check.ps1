# Every quit ends through the app's own exit steps (src-tauri/src/lib.rs,
# `quit`). "exit: stalled" means nothing ended it in time and the app ended
# itself, leaving the taskbar to the watchdog: a failure in any job.
# "exit: the event loop is held" means the steps ran from the dock's window
# because the event loop was held (a web view being made): shown as a
# warning, so a run says so.
$logs = Join-Path $env:LOCALAPPDATA 'KaleoDock/logs'
if (-not (Test-Path $logs)) { exit 0 }
$files = @(Get-ChildItem $logs -File -ErrorAction SilentlyContinue | ForEach-Object FullName)
if ($files.Count -eq 0) { exit 0 }
# Printed, never judged (KD-357): how often the dock's look at the wallpaper
# was slow in this job, of how many starts. The jobs print only the end of
# each log, and a slow first look stands near its start: without this a run
# shows it only where a log is short (one in run 51843048295, which says
# nothing of how often it happens).
try {
    $starts = @(Select-String -Path $files -Pattern 'startup dock_visible_ms=' -ErrorAction SilentlyContinue).Count
    $slow = @(Select-String -Path $files -Pattern 'tone: slow to read the wallpaper' -ErrorAction SilentlyContinue)
    $kept = @(Select-String -Path $files -Pattern 'tone: the dock starts in the ink it picked last time' -ErrorAction SilentlyContinue).Count
    $corrected = @(Select-String -Path $files -Pattern 'tone: kept ink corrected' -ErrorAction SilentlyContinue)
    Write-Host "wallpaper looks: $($slow.Count) slow, in logs with $starts dock start(s); $kept start(s) in a kept ink, $($corrected.Count) corrected"
    $slow | Select-Object -Last 12 | ForEach-Object { Write-Host "  slow | $($_.Line.Trim())" }
    $corrected | Select-Object -Last 6 | ForEach-Object { Write-Host "  corrected | $($_.Line.Trim())" }
    # What a buyer sees is the ink coming after the dock is drawn, also
    # where the look was under the second that "slow" starts at (KD Tester,
    # run 51843048295: 4 of 22 starts, 398 to 888 ms after). A start is a
    # "drawn_on_screen" mark; its at_ms says when its process began, and
    # its ink is the first kept or picked one from then on.
    # A line that doesn't begin with its time is left out.
    $at = {
        param($line)
        $seen = [datetimeoffset]::MinValue
        if ([datetimeoffset]::TryParse(($line -split '\s+')[0], [cultureinfo]::InvariantCulture, [Globalization.DateTimeStyles]::None, [ref]$seen)) { $seen }
    }
    $drawn = @(Select-String -Path $files -Pattern 'startup mark step="drawn_on_screen" at_ms=(\d+)' -ErrorAction SilentlyContinue |
        ForEach-Object { $seen = & $at $_.Line; if ($null -ne $seen) { [pscustomobject]@{ Drawn = $seen; Began = $seen.AddMilliseconds(-[int]$_.Matches[0].Groups[1].Value) } } } | Sort-Object Began)
    $inks = @(Select-String -Path $files -Pattern 'tone: picked tone=|tone: the dock starts in the ink it picked last time' -ErrorAction SilentlyContinue |
        ForEach-Object { & $at $_.Line } | Sort-Object)
    $late = [System.Collections.Generic.List[double]]::new()
    $none = 0
    for ($i = 0; $i -lt $drawn.Count; $i++) {
        $from = $drawn[$i].Began
        $to = if ($i + 1 -lt $drawn.Count) { $drawn[$i + 1].Began } else { [datetimeoffset]::MaxValue }
        $ink = $inks | Where-Object { $_ -ge $from -and $_ -lt $to } | Select-Object -First 1
        if ($null -eq $ink) { $none++; continue }
        $after = ($ink - $drawn[$i].Drawn).TotalMilliseconds
        if ($after -gt 0) { $late.Add($after) }
    }
    $worst = if ($late.Count) { ", the latest $([int]($late | Measure-Object -Maximum).Maximum) ms after ($((($late | Sort-Object | ForEach-Object { [int]$_ }) -join ', ')))" } else { '' }
    Write-Host "ink at start: $($drawn.Count) start(s) drawn, $($late.Count) got their ink after the dock was drawn$worst; $none with no ink in the log"
} catch {
    Write-Host "wallpaper looks: not counted ($($_.Exception.Message))"
}
Select-String -Path $files -Pattern "exit: the event loop (is held|hasn't started)" -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host "::warning::$($_.Line.Trim())" }
$bad = $false
$stalled = @(Select-String -Path $files -Pattern 'exit: stalled' -ErrorAction SilentlyContinue)
if ($stalled.Count -gt 0) {
    $stalled | ForEach-Object { Write-Host "::error::$($_.Line.Trim())" }
    $bad = $true
}
# An app that ended with an exception (KD-648). Only the watchdog's log has
# it: during the end of a process Windows already answers with the code the
# app asked for, so a script that quits the dock reads 0. The codes a script
# gives an app it ends are small, and a panic a script asks for ends with
# 0xc0000409 (Rust's abort), which its own case judges.
$ends = @(Select-String -Path $files -Pattern 'app ended \(exit code 0x([0-9a-fA-F]+)\)' -ErrorAction SilentlyContinue)
$thrown = @($ends | Where-Object { $_.Matches[0].Groups[1].Value -match '^[cCeE][0-9a-fA-F]{7}$' -and $_.Matches[0].Groups[1].Value -ne 'c0000409' })
Write-Host "ends of the app: $($ends.Count) in the watchdog's log, $($thrown.Count) with an exception"
if ($thrown.Count -gt 0) {
    $thrown | ForEach-Object { Write-Host "::error::the app ended with an exception: $($_.Line.Trim())" }
    $bad = $true
}
if ($bad) { exit 1 }
