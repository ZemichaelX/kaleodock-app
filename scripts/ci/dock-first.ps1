# The dock comes first (KD-513): at a start no other web view of ours is
# made before the dock is on screen, also when the work area changes right
# after the start. A web view made then holds the UI thread while the page
# process makes it, and the dock can't show meanwhile: on 27 Dec 2026 a
# work-area change made the Island's in the middle of a start, 738 ms with
# nothing answering, the dock on screen after 2133 ms (run 52053112392).
#
# Each start puts a bar of the CI's own on the top edge a moment after the
# dock's process begins (TestAppBar.cs), at a different moment each time, so
# Windows changes the work area while the dock is being made. Each start is
# judged from its own log and the stall file:
#   - every web view built before the dock's "dock_visible_ms" line is the
#     dock's own (a "popup" left from an earlier start can't be: each start
#     reads from its own offset);
#   - no stall over 250 ms before the dock's first show (ui-stalls.log);
#   - the Island's window is made within 8 s after the dock shows, so it
#     still comes (KALEO_ISLAND=always, Kaleo.ps1).
# A start where Windows didn't change the work area is NOT JUDGED, and a
# not-judged start counts as red.
#
# Each start also says when the widgets' and the Island's windows were made,
# in ms after the start, to hold against the build before: they come after
# the dock now, but not later than they did.
#
# With -BenchDir, one more start of the measurement build where the dock's
# first show is never passed on (`dock-shown-unsaid`): the windows that wait
# must come by the way out all the same, the Island's among them.
#
# -Expect caught: fail unless some judged start is WRONG (the build before
# the mend). -Expect clean: fail on any WRONG or NOT JUDGED.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$Name,
    [Parameter(Mandatory)] [string]$OutDir,
    [Parameter(Mandatory)] [ValidateSet('clean', 'caught')] [string]$Expect,
    # When the bar comes after the process starts, one per start, in ms.
    [int[]]$BarAfterMs = @(0, 150, 300, 450, 600, 800),
    # The measurement build, for the way out.
    [string]$BenchDir = ''
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -Path (Join-Path $PSScriptRoot 'TestAppBar.cs')

$OutDir = Join-Path $OutDir ($Name -replace '\W+', '-')
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$summary = [Collections.Generic.List[string]]::new()
function Note([string]$Line) { Write-Host $Line; $summary.Add($Line) }

$stallFile = Join-Path $script:DataDir 'logs\ui-stalls.log'
function Get-StallLength { $f = [IO.FileInfo]$stallFile; if ($f.Exists) { $f.Length } else { 0 } }

# When a log line was written, from its own time stamp.
function Get-LineTime([string]$Log, [string]$Pattern) {
    $line = [regex]::Match($Log, "(?m)^(\S+Z)\s+\w+\s+$Pattern")
    if (-not $line.Success) { return $null }
    return [datetime]::Parse($line.Groups[1].Value, $null, [Globalization.DateTimeStyles]::RoundtripKind)
}

# A window's making in ms after the start: the dock's own count up to its
# "dock_visible_ms" line, and the log's clock from there.
function Get-MadeMs([string]$Log, [int]$VisibleMs, [string]$Pattern) {
    $shown = Get-LineTime $Log 'startup dock_visible_ms='
    $made = Get-LineTime $Log $Pattern
    if ($null -eq $shown -or $null -eq $made) { return $null }
    return [int]($VisibleMs + ($made - $shown).TotalMilliseconds)
}

function Wait-TaskbarUp([string]$What) {
    Wait-Until -TimeoutMs 15000 -What $What -Condition { (Test-TaskbarVisible) -and -not (Get-TaskbarAutoHide) } | Out-Null
}

$barHeight = [int][math]::Round(40 * (Get-DisplayScale))
$results = [Collections.Generic.List[object]]::new()
try {
    Note "## $Name"
    $null = Install-Dock $Installer
    $dock = Find-InstalledDock
    Note "After the install the WebView2 profile is warmed by $(Invoke-WarmUpIfSkipped $dock)."
    $whole = [KaleoCi.TestAppBar]::WorkArea()
    Note "Work area without the bar: top $($whole.Top), bottom $($whole.Bottom). The bar is $barHeight px on the top edge."
    $n = 0
    foreach ($after in $BarAfterMs) {
        $n++
        Wait-TaskbarUp "the taskbar before start $n"
        $offset = Get-LogLength
        $stallOffset = Get-StallLength
        $process = Start-Process -FilePath $dock -PassThru
        $clock = [Diagnostics.Stopwatch]::StartNew()
        if ($after -gt 0) { Start-Sleep -Milliseconds $after }
        $barAtMs = $clock.ElapsedMilliseconds
        $bar = [KaleoCi.TestAppBar]::new($barHeight)
        $changed = $false
        $result = [ordered]@{ Start = $n; BarAtMs = $barAtMs; Verdict = ''; Why = '' }
        try {
            if (-not $bar.Registered) {
                $result.Verdict = 'NOT JUDGED'
                $result.Why = "the bar wasn't made: $($bar.Error)"
            } else {
                $changed = $true
                try {
                    Wait-Until -TimeoutMs 3000 -What 'the work area to change' -Condition { [KaleoCi.TestAppBar]::WorkArea().Top -ge $whole.Top + $barHeight } | Out-Null
                } catch { $changed = $false }
            }
            Wait-Until -TimeoutMs 30000 -What 'dock visible log line' -Condition { (Read-LogSince $offset) -match 'dock_visible_ms=' } | Out-Null
            # The windows that waited for the dock, the Island's among them.
            try {
                Wait-Until -TimeoutMs 8000 -What "the Island's window" -Condition { (Read-LogSince $offset) -match 'island: window made' } | Out-Null
            } catch { Write-Host "  start $($n): no Island window 8 s after the dock showed" }
        } finally { $bar.Dispose() }
        $log = Read-LogSince $offset
        $stalls = Read-FileFrom $stallFile $stallOffset
        $visible = [regex]::Match($log, 'dock_visible_ms=(\d+)')
        $result.DockVisibleMs = [int]$visible.Groups[1].Value
        $before = $log.Substring(0, $visible.Index)
        $earlyViews = @([regex]::Matches($before, 'surfaces: web view built label="([\w-]+)" ms=(\d+)') |
                ForEach-Object { [pscustomobject]@{ Label = $_.Groups[1].Value; Ms = [int]$_.Groups[2].Value } })
        $notDock = @($earlyViews | Where-Object Label -ne 'dock')
        $result.BeforeShow = (($earlyViews | ForEach-Object { "$($_.Label) $($_.Ms) ms" }) -join ', ')
        $earlyStalls = @([regex]::Matches($stalls, "didn't answer for (\d+) ms \(before the dock's first show\)") | ForEach-Object { [int]$_.Groups[1].Value })
        $result.StallsBeforeShow = ($earlyStalls -join ', ')
        $islandAfter = $log -match 'island: window made'
        $result.IslandMs = Get-MadeMs $log $result.DockVisibleMs 'island: window made'
        $result.WidgetsMs = Get-MadeMs $log $result.DockVisibleMs 'surfaces: web view built label="widgets"'
        if (-not $result.Verdict) {
            $wrong = @()
            if ($notDock.Count -gt 0) { $wrong += "made before the dock's first show: $(($notDock | ForEach-Object { "$($_.Label) ($($_.Ms) ms)" }) -join ', ')" }
            if ($earlyStalls.Count -gt 0) { $wrong += "the UI thread stood still before the dock's first show: $($earlyStalls -join ', ') ms" }
            if (-not $islandAfter) { $wrong += "the Island's window never came" }
            if ($wrong.Count -gt 0) {
                $result.Verdict = 'WRONG'
                $result.Why = $wrong -join '; '
            } elseif (-not $changed) {
                $result.Verdict = 'NOT JUDGED'
                $result.Why = "Windows didn't change the work area for the bar within 3 s"
            } else {
                $result.Verdict = 'ok'
                $result.Why = "only the dock's web view before its first show"
            }
        }
        $results.Add([pscustomobject]$result)
        Note ("  $($result.Verdict) start $n (bar at $barAtMs ms): $($result.Why); dock visible at $($result.DockVisibleMs) ms; " +
            "Island made at $(if ($null -ne $result.IslandMs) { "$($result.IslandMs) ms" } else { 'never' }), widgets at $(if ($null -ne $result.WidgetsMs) { "$($result.WidgetsMs) ms" } else { 'never' }); " +
            "built before the show: $(if ($result.BeforeShow) { $result.BeforeShow } else { 'none' })")
        Stop-Dock $dock $process
        Wait-TaskbarUp "the taskbar back after start $n"
        Start-Sleep -Milliseconds 800
    }

    if ($BenchDir) {
        # The way out: the dock shows, but the windows waiting for it aren't
        # told, so only the way out lets them come.
        $bench = (Resolve-Path (Join-Path $BenchDir 'kaleo-dock-bench.exe')).Path
        Wait-TaskbarUp 'the taskbar before the way-out start'
        $offset = Get-LogLength
        $env:KALEO_BENCH = 'dock-shown-unsaid'
        $process = Start-Process -FilePath $bench -PassThru
        Remove-Item Env:\KALEO_BENCH -ErrorAction SilentlyContinue
        $wayOut = [ordered]@{ Start = 'way out'; BarAtMs = $null; Verdict = ''; Why = '' }
        try {
            Wait-Until -TimeoutMs 30000 -What 'dock visible log line' -Condition { (Read-LogSince $offset) -match 'dock_visible_ms=' } | Out-Null
            $came = $true
            try {
                Wait-Until -TimeoutMs 15000 -What "the Island's window by the way out" -Condition { (Read-LogSince $offset) -match 'island: window made' } | Out-Null
            } catch { $came = $false }
            $log = Read-LogSince $offset
            $wayOut.DockVisibleMs = [int][regex]::Match($log, 'dock_visible_ms=(\d+)').Groups[1].Value
            $wayOut.IslandMs = Get-MadeMs $log $wayOut.DockVisibleMs 'island: window made'
            $said = $log -match 'the windows that waited for it come anyway'
            if (-not ($log -match 'not said to the windows that wait \(bench\)')) {
                $wayOut.Verdict = 'NOT JUDGED'
                $wayOut.Why = "the measurement build didn't take dock-shown-unsaid"
            } elseif ($came -and $said) {
                $wayOut.Verdict = 'ok'
                $wayOut.Why = 'the windows that waited came by the way out'
            } else {
                $wayOut.Verdict = 'WRONG'
                $wayOut.Why = "with the dock's show unsaid: way-out line $(if ($said) { 'there' } else { 'missing' }), Island $(if ($came) { 'made' } else { 'never made in 15 s' })"
            }
        } finally {
            Start-Process -FilePath $bench -ArgumentList '--quit' -Wait -NoNewWindow
            Wait-Until -TimeoutMs 15000 -What 'the measurement build to end' -Condition { $process.HasExited } | Out-Null
        }
        $results.Add([pscustomobject]$wayOut)
        Note "  $($wayOut.Verdict) way out: $($wayOut.Why); dock visible at $($wayOut.DockVisibleMs) ms, Island made at $(if ($null -ne $wayOut.IslandMs) { "$($wayOut.IslandMs) ms" } else { 'never' })"
        Wait-TaskbarUp 'the taskbar back after the way-out start'
    }
} finally {
    Stop-LeftDocks @('kaleo-dock')
}

$results | Format-Table -AutoSize | Out-String | Write-Host
$wrongs = @($results | Where-Object Verdict -eq 'WRONG')
$unjudged = @($results | Where-Object Verdict -eq 'NOT JUDGED')
$judged = $results.Count - $unjudged.Count
$times = @($results | Where-Object { $_.Start -is [int] } | ForEach-Object DockVisibleMs | Sort-Object)
$median = if ($times.Count) { $times[[int][math]::Floor(($times.Count - 1) / 2)] } else { 0 }
Note "Dock visible: median $median ms, $($times -join ', ') ms."
function Get-Median($Values) {
    $sorted = @($Values | Where-Object { $null -ne $_ } | Sort-Object)
    if ($sorted.Count -eq 0) { return 'none' }
    return "$($sorted[[int][math]::Floor(($sorted.Count - 1) / 2)]) ms"
}
$ordinary = @($results | Where-Object { $_.Start -is [int] })
Note "Island made: median $(Get-Median ($ordinary | ForEach-Object IslandMs)); widgets: median $(Get-Median ($ordinary | ForEach-Object WidgetsMs)) (ms after the start)."
$verdict = if ($Expect -eq 'clean') {
    if ($wrongs.Count -eq 0 -and $unjudged.Count -eq 0) { "PASS: the dock came first in $($results.Count) of $($results.Count) starts with the work area changing" }
    else { "FAIL: $($wrongs.Count) WRONG and $($unjudged.Count) NOT JUDGED of $($results.Count) starts" }
} else {
    if ($wrongs.Count -gt 0) { "PASS: the check sees it ($($wrongs.Count) of $judged judged starts WRONG)" }
    else { "FAIL: the check saw nothing on a build that makes other web views before the dock's first show ($judged judged)" }
}
Note $verdict
$summary | Set-Content (Join-Path $OutDir 'summary.txt')
if ($verdict -like 'FAIL*') { exit 1 }
