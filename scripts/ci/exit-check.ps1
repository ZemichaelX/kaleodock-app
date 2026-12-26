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
} catch {
    Write-Host "wallpaper looks: not counted ($($_.Exception.Message))"
}
Select-String -Path $files -Pattern "exit: the event loop (is held|hasn't started)" -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host "::warning::$($_.Line.Trim())" }
$stalled = @(Select-String -Path $files -Pattern 'exit: stalled' -ErrorAction SilentlyContinue)
if ($stalled.Count -gt 0) {
    $stalled | ForEach-Object { Write-Host "::error::$($_.Line.Trim())" }
    exit 1
}
