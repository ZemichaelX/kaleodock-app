# Memory with widgets that wait for room, on next (the performance job).
#
# A waiting widget isn't drawn, but one that rings or reminds stays loaded
# in the page, hidden (src/widgets/Desktop.tsx). So a full desktop is read
# twice, from the same saved layout: alone, and with an Alarm, a Focus timer
# and Keep awake that found no room on it. Each time the dock is left alone
# and the whole process tree is read (the app, the watchdog, every WebView2
# process; docs/architecture.md, how to read the memory columns).
#
# Two starts of the same layout differ by up to about 7 MB of private bytes,
# more than the limit below, so one start of each says little. Each layout
# is started Starts times, in turn, and the averages are compared.
#
# It fails when Task Manager's Memory reaches the budget in any reading, or
# when the three that wait add more than AddedMB of private bytes on
# average. Private bytes in all have no cap (docs/decisions.md, "Memory
# budget") and are only printed.
param(
    [Parameter(Mandatory)] [string]$Installer,
    # Seconds after the start at which memory is read. The dock goes to
    # WebView2's Low memory target after 10 s idle, so both are after that.
    [int[]]$ReadAt = @(45, 120),
    [double]$BudgetMB = 150,
    # Starts of each layout.
    [ValidateRange(1, 10)] [int]$Starts = 3,
    # Private bytes the waiting widgets may add, on average, at the same second.
    [double]$AddedMB = 5
)
. "$PSScriptRoot\Kaleo.ps1"
# Idle and memory are measured with the Island as everybody has it, on
# Automatic, not as the other checks hold it (Kaleo.ps1, KD-419).
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
. "$PSScriptRoot\Glass.ps1"
Use-Glass

function New-Placed([int]$Id, [string]$Kind, [string]$Size, [int]$X, [int]$Y) {
    [pscustomobject]@{ id = $Id; kind = $Kind; size = $Size; x = $X; y = $Y }
}

# On 1024 x 768 less the dock's band these leave no room for an M: 256 to
# the right of the second column, and less than 164 under the last row.
$full = @(
    New-Placed 1 'date' 'L' 24 24
    New-Placed 2 'memory' 'L' 384 24
    New-Placed 3 'analogClock' 'S' 744 24
    New-Placed 4 'weekNumber' 'S' 744 204
    New-Placed 5 'date' 'M' 24 384
    New-Placed 6 'cpu' 'M' 384 384
    New-Placed 7 'stopwatch' 'S' 744 384
)
$three = @(
    New-Placed 8 'alarm' 'M' 24 24
    New-Placed 9 'focus' 'M' 24 24
    New-Placed 10 'keepAwake' 'M' 24 24
)
$cases = @(
    [pscustomobject]@{ Name = 'Full desktop, none waiting'; Items = $full; Waiting = @() }
    [pscustomobject]@{ Name = 'Full desktop, 3 waiting (Alarm, Focus timer, Keep awake)'; Items = $full + $three; Waiting = @(8, 9, 10) }
)

function Get-SavedWaiting {
    $widgets = (Get-Content $script:settingsFile -Raw | ConvertFrom-Json).widgets
    # Left out of the file while none waits.
    if (-not $widgets.PSObject.Properties['waiting']) { return '' }
    return @($widgets.waiting) -join ','
}

$null = Install-Dock $Installer
$dock = Find-InstalledDock
$script:settingsFile = Join-Path $script:DataDir 'settings.json'
if (-not (Test-Path $script:settingsFile)) { throw 'no settings.json: run this after a step that starts the dock' }
$settingsWere = Get-Content $script:settingsFile -Raw
$screenWas = Get-DisplayResolution
$readings = @()
try {
    [void](Set-DisplayResolution 1024 768)
    $screen = Get-DisplayResolution
    if ($screen.Width -ne 1024 -or $screen.Height -ne 768) { throw "the screen is $($screen.Width) x $($screen.Height), not 1024 x 768" }
    foreach ($start in 1..$Starts) {
        # The other one first every second time, so that whatever builds up
        # on the machine counts against both.
        $order = if ($start % 2) { $cases } else { $cases[1], $cases[0] }
        foreach ($case in $order) {
            $settings = $settingsWere | ConvertFrom-Json
            $layout = [pscustomobject]@{ items = @($case.Items) }
            if ($case.Waiting.Count) { $layout | Add-Member -NotePropertyName waiting -NotePropertyValue @($case.Waiting) }
            $settings | Add-Member -NotePropertyName widgets -NotePropertyValue $layout -Force
            Set-Content -Path $script:settingsFile -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
            [void][KaleoCi.Native]::SetCursorPos(0, 0)
            $offset = Get-LogLength
            $run = Start-GlassDock $dock
            $clock = [Diagnostics.Stopwatch]::StartNew()
            try {
                Wait-Until -What 'the widgets window' -Condition {
                    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
                    $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
                } | Out-Null
                # A layout the dock can't read would be set aside, and an empty
                # desktop measured.
                if ((Read-LogSince $offset) -notmatch "widgets: loaded.*\bwidgets=$($case.Items.Count)\b") { throw "$($case.Name): the dock didn't load $($case.Items.Count) widgets" }
                foreach ($at in $ReadAt) {
                    $left = $at - $clock.Elapsed.TotalSeconds
                    if ($left -gt 0) { Start-Sleep -Milliseconds ([int]($left * 1000)) }
                    $sample = Get-MemorySample "$($case.Name), start $start, $at s" $run.Process.Id $clock.Elapsed.TotalSeconds
                    $sample | Add-Member -NotePropertyName Waits -NotePropertyValue ([bool]$case.Waiting.Count)
                    $sample | Add-Member -NotePropertyName At -NotePropertyValue $at
                    $readings += $sample
                }
                # The dock saves when one finds room, so the file says who waits.
                $waiting = Get-SavedWaiting
                if ($waiting -ne ($case.Waiting -join ',')) { throw "$($case.Name): waiting are '$waiting', expected '$($case.Waiting -join ',')'" }
            } finally {
                Stop-Dock $dock $run.Process
                Start-Sleep -Seconds 2
            }
        }
    }
} finally {
    Set-Content -Path $script:settingsFile -Value $settingsWere -Encoding utf8NoBOM -NoNewline
    [void](Set-DisplayResolution $screenWas.Width $screenWas.Height)
}

$rows = $readings | ForEach-Object {
    $roles = ($_.Breakdown | Group-Object Role | ForEach-Object { "$($_.Name -replace '^webview2 ', '') $([math]::Round(($_.Group | Measure-Object CommitMB -Sum).Sum, 1))" }) -join ', '
    "| $($_.When) | $($_.CommitMB) | $($_.PrivateWsMB) | $($_.SharedSplitMB) | $($_.Processes) | $roles |"
}
$added = @(foreach ($at in $ReadAt) {
    $alone = @($readings | Where-Object { $_.At -eq $at -and -not $_.Waits })
    $with = @($readings | Where-Object { $_.At -eq $at -and $_.Waits })
    if ($alone.Count -ne $Starts -or $with.Count -ne $Starts) { throw "$($alone.Count) and $($with.Count) readings at $at s, not $Starts of each" }
    $mean = { param($Samples) ($Samples | Measure-Object CommitMB -Average).Average }
    [pscustomobject]@{ At = $at; MB = [math]::Round((& $mean $with) - (& $mean $alone), 1) }
})
@"
### Memory with widgets waiting for room

| Reading | Private bytes MB | Task Manager's Memory MB | Working set, shared pages split MB | Processes | Private bytes by process |
|---|---|---|---|---|---|
$($rows -join "`n")

Private bytes the waiting widgets add, on average over $Starts starts of each: $(($added | ForEach-Object { "$($_.MB) MB at $($_.At) s" }) -join ', ') (at most $AddedMB MB). Task Manager's Memory has to stay under $BudgetMB MB. The other columns are printed, not checked.

"@ | Tee-Object -Variable summary | Out-File -Append $env:GITHUB_STEP_SUMMARY
Write-Host $summary

$wrong = @($readings | Where-Object { $_.PrivateWsMB -ge $BudgetMB } | ForEach-Object { "$($_.When): Memory $($_.PrivateWsMB) MB, the budget is $BudgetMB" })
$wrong += @($added | Where-Object { $_.MB -gt $AddedMB } | ForEach-Object { "the waiting widgets add $($_.MB) MB of private bytes on average at $($_.At) s, more than $AddedMB" })
if ($wrong.Count) { throw ($wrong -join '; ') }
