# Widgets nobody can see rest, on every PR (the smoke job): a maximised
# window over the desktop stops their page, and it goes on the moment the
# window makes room, is minimised or closes. Only real Windows can show
# this: the events, the window over the desktop and WebView2's own idea of
# hidden are all its.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$SampleSeconds = 15
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
Add-Type -Path (Join-Path $PSScriptRoot 'Wakes.cs')

$SW_MAXIMIZE = 3; $SW_MINIMIZE = 6; $SW_RESTORE = 9

# The CPU cycles the pages' processes and the app spend in $SampleSeconds.
function Measure-Cycles([int]$RootId, [string]$When) {
    $tree = Get-DockProcessTree $RootId
    $pids = [int[]]@($tree | ForEach-Object { [int]$_.ProcessId })
    $before = [KaleoCi.Wakes]::Take($pids)
    Start-Sleep -Seconds $SampleSeconds
    $threads = [KaleoCi.Wakes]::Since($before, $pids)
    $renderers = @($tree | Where-Object { (Get-Role $_) -eq 'webview2 renderer' } | ForEach-Object { [int]$_.ProcessId })
    $row = [pscustomobject]@{
        When = $When
        RendererMegaCycles = [math]::Round((($threads | Where-Object Pid -in $renderers | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
        AllMegaCycles = [math]::Round((($threads | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
    }
    Write-Host "KALEO_COVERED $($row | ConvertTo-Json -Compress)"
    return $row
}

# Does $Do, then waits for the app to say the page rests or goes on.
# Returns how long that took.
function Wait-Page([string]$What, [bool]$Resting, [scriptblock]$Do) {
    $offset = Get-LogLength
    $clock = [Diagnostics.Stopwatch]::StartNew()
    & $Do
    $line = "widgets: page why=.* resting=$($Resting.ToString().ToLower())"
    Wait-Until -TimeoutMs 10000 -What "${What}: '$line' in the log" -Condition { (Read-LogSince $offset) -match $line } | Out-Null
    Write-Host "  $What | $($clock.ElapsedMilliseconds) ms"
    return $clock.ElapsedMilliseconds
}

Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
$settingsFile = Join-Path $script:DataDir 'settings.json'
if (-not (Test-Path $settingsFile)) { throw 'no settings.json: run this after a step that starts the dock' }
$settingsWere = Get-Content $settingsFile -Raw
$app = $null
$run = $null
try {
    $settings = $settingsWere | ConvertFrom-Json
    $layout = [pscustomobject]@{ items = @(
        [pscustomobject]@{ id = 1; kind = 'analogClock'; size = 'L'; x = 24; y = 24 }
        [pscustomobject]@{ id = 2; kind = 'memory'; size = 'M'; x = 384; y = 24 }
        [pscustomobject]@{ id = 3; kind = 'cpu'; size = 'M'; x = 384; y = 204 }
    ) }
    $settings | Add-Member -NotePropertyName widgets -NotePropertyValue $layout -Force
    Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    [void][KaleoCi.Native]::SetCursorPos(0, 0)
    $run = Start-Dock $dock
    Wait-Until -What 'the widgets window' -Condition {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
        $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
    } | Out-Null

    # Open but not maximised: the desktop still shows.
    $offset = Get-LogLength
    $app = Start-Process notepad -PassThru
    Wait-Until -What 'the app window' -Condition { $app.Refresh(); $app.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    $window = $app.MainWindowHandle
    # Past the 10 s after which every page goes to Low memory.
    Start-Sleep -Seconds 15
    $inView = Measure-Cycles $run.Process.Id 'in view, an app open beside them'
    if ((Read-LogSince $offset) -match 'widgets: page why=.* resting=true') { throw 'the page rests under a window that leaves the desktop in view' }

    [void](Wait-Page 'maximised' $true { [void][KaleoCi.Native]::ShowWindow($window, $SW_MAXIMIZE) })
    Start-Sleep -Seconds 3
    $covered = Measure-Cycles $run.Process.Id 'under a maximised window'

    $back = @()
    $back += Wait-Page 'restored' $false { [void][KaleoCi.Native]::ShowWindow($window, $SW_RESTORE) }
    [void](Wait-Page 'maximised again' $true { [void][KaleoCi.Native]::ShowWindow($window, $SW_MAXIMIZE) })
    $back += Wait-Page 'minimised' $false { [void][KaleoCi.Native]::ShowWindow($window, $SW_MINIMIZE) }
    [void](Wait-Page 'back from the taskbar, maximised' $true { [void][KaleoCi.Native]::ShowWindow($window, $SW_MAXIMIZE) })
    $back += Wait-Page 'closed' $false { $app | Stop-Process -Force }
    $again = Measure-Cycles $run.Process.Id 'in view again'
} finally {
    if ($app -and -not $app.HasExited) { $app | Stop-Process -Force -ErrorAction SilentlyContinue }
    if ($run) { Stop-Dock $dock $run.Process }
    Set-Content -Path $settingsFile -Value $settingsWere -Encoding utf8NoBOM -NoNewline
}

@"
### Widgets nobody can see (clock, Memory and CPU, $SampleSeconds s each)

| When | Renderer, million cycles | All Kaleo processes, million cycles |
|---|---|---|
$(($inView, $covered, $again | ForEach-Object { "| $($_.When) | $($_.RendererMegaCycles) | $($_.AllMegaCycles) |" }) -join "`n")

Back in view after: $($back -join ', ') ms (restored, minimised, closed).

"@ | Tee-Object -Variable summary | Out-File -Append $env:GITHUB_STEP_SUMMARY
Write-Host $summary

if ($covered.RendererMegaCycles -ge $inView.RendererMegaCycles / 2) { throw "the page goes on under a maximised window: $($covered.RendererMegaCycles)M cycles, $($inView.RendererMegaCycles)M in view" }
if ($again.RendererMegaCycles -le $covered.RendererMegaCycles) { throw "the page did not go on once in view: $($again.RendererMegaCycles)M cycles, $($covered.RendererMegaCycles)M covered" }
$slow = @($back | Where-Object { $_ -gt 1000 })
if ($slow.Count) { throw "the widgets took over 1 s to come back: $($back -join ', ') ms" }
