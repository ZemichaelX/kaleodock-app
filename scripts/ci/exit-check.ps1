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
Select-String -Path $files -Pattern "exit: the event loop (is held|hasn't started)" -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host "::warning::$($_.Line.Trim())" }
$stalled = @(Select-String -Path $files -Pattern 'exit: stalled' -ErrorAction SilentlyContinue)
if ($stalled.Count -gt 0) {
    $stalled | ForEach-Object { Write-Host "::error::$($_.Line.Trim())" }
    exit 1
}
