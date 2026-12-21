# First start: the Windows taskbar is hidden only once the dock is on screen
# and drawn, never before. The bottom of the screen is grabbed as fast as
# the runner can (FirstStart.cs) from before the dock starts until well
# after it has taken over. Each grab is compared with the bare desktop
# there, taken first with the taskbar out of the way: a grab that matches
# it means nothing is visible where the taskbar was, no taskbar and no
# dock. One such grab fails the run.
#
# Each build starts the dock:
#   fresh  as after a first install: no settings and no WebView2 profile,
#          then the installer (which warms the profile);
#   cold   with no WebView2 profile at all, so the web view takes seconds
#          to load its page (the owner's first start took 3.6 s);
#   warm   an ordinary start.
#
# -Expect caught: fail unless some run shows a bare grab (the build before
# the fix). -Expect clean: fail on any. Bare grabs are saved as PNGs and
# printed into the log (PNG64 lines).
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$Name,
    [Parameter(Mandatory)] [string]$OutDir,
    [Parameter(Mandatory)] [ValidateSet('clean', 'caught')] [string]$Expect,
    [int]$Fresh = 1,
    [int]$Cold = 3,
    [int]$Warm = 3
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs'), (Join-Path $PSScriptRoot 'FirstStart.cs')

$OutDir = Join-Path $OutDir ($Name -replace '\W+', '-')
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$summary = [Collections.Generic.List[string]]::new()
function Note([string]$Line) { Write-Host $Line; $summary.Add($Line) }

# The strip watched: the screen's full width, from the bottom edge up past
# where the dock's glass sits.
$screenW = [KaleoCi.Native]::GetSystemMetrics(0)
$screenH = [KaleoCi.Native]::GetSystemMetrics(1)
$stripH = [int][math]::Min([math]::Round(160 * (Get-DisplayScale)), $screenH / 3)
$stripY = $screenH - $stripH
# Fewer pixels than this off the bare desktop is bare: 0.5% of the strip,
# where the taskbar fills a third of it and the dock's glass about a tenth.
$minDrawn = [int]($screenW * $stripH * 0.005)

function Write-Strip([byte[]]$Grab, [string]$File) {
    $format = [Drawing.Imaging.PixelFormat]::Format32bppRgb
    $bitmap = New-Object Drawing.Bitmap $screenW, $stripH, $format
    $data = $bitmap.LockBits((New-Object Drawing.Rectangle 0, 0, $screenW, $stripH), [Drawing.Imaging.ImageLockMode]::WriteOnly, $format)
    for ($row = 0; $row -lt $stripH; $row++) {
        [Runtime.InteropServices.Marshal]::Copy($Grab, $row * $screenW * 4, [IntPtr]($data.Scan0.ToInt64() + $row * $data.Stride), $screenW * 4)
    }
    $bitmap.UnlockBits($data)
    $path = Join-Path $OutDir "$File.png"
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $text = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
    $parts = [math]::Ceiling($text.Length / 3000)
    for ($i = 0; $i -lt $parts; $i++) {
        Write-Host "PNG64 $(($Name -replace '\W+', '-'))-$File $($i + 1)/$parts $($text.Substring($i * 3000, [math]::Min(3000, $text.Length - $i * 3000)))"
    }
}

function Wait-TaskbarUp([string]$What) {
    Wait-Until -TimeoutMs 15000 -What $What -Condition { (Test-TaskbarVisible) -and -not (Get-TaskbarAutoHide) } | Out-Null
}

# The bare desktop under the strip: the taskbar on auto-hide for a moment,
# the pointer away from it, every window minimised.
function Get-BareDesktop {
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Move-Pointer ([int]($screenW / 2)) ([int]($screenH / 3))
    Set-TaskbarAutoHide $true
    try {
        Start-Sleep -Seconds 2
        $grabber = [KaleoCi.Frames+Grabber]::new(0, $stripY, $screenW, $stripH)
        try {
            $first = $grabber.Grab()
            Start-Sleep -Milliseconds 500
            $second = $grabber.Grab()
        } finally { $grabber.Dispose() }
        # The desktop must hold still: nothing animating in the strip.
        $moved = [KaleoCi.FirstStart]::Drawn($second, $first, $screenW, $stripH)
        if ($moved -ge $minDrawn) { throw "the desktop under the taskbar keeps changing ($moved pixels in 0.5 s)" }
        return $second
    } finally {
        Set-TaskbarAutoHide $false
        Wait-TaskbarUp 'the taskbar back after the bare grab'
        Start-Sleep -Milliseconds 800
    }
}

function Format-Ms([double]$Ms) { if ($Ms -lt 0) { 'never' } else { "$([math]::Round($Ms)) ms" } }

# The timeline's changes only: taskbar up or down, dock shown, strip bare.
function Format-Timeline($Result, [double]$Launch) {
    $out = [Collections.Generic.List[string]]::new()
    $last = ''
    foreach ($g in $Result.Timeline) {
        $state = "taskbar $(if ($g.TaskbarUp) { 'up' } else { 'down' }), dock $(if ($g.DockShown) { 'shown' } else { 'hidden' }), $(if ($g.Drawn -lt $minDrawn) { 'BARE' } else { 'drawn' })"
        if ($state -ne $last) {
            $out.Add("$([math]::Round($g.At - $Launch)) ms: $state")
            $last = $state
        }
    }
    return $out -join '; '
}

$runs = [Collections.Generic.List[object]]::new()
try {
    Note "## $Name"
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $dock = Find-InstalledDock
    Wait-TaskbarUp 'the taskbar before the runs'
    $bare = Get-BareDesktop
    Note "Strip watched: the bottom $stripH px of a $screenW x $screenH screen. A grab with fewer than $minDrawn pixels off the bare desktop is bare."

    $plan = @()
    $plan += @(1..$Fresh | Where-Object { $_ -gt 0 } | ForEach-Object { 'fresh' })
    $plan += @(1..$Cold | Where-Object { $_ -gt 0 } | ForEach-Object { 'cold' })
    $plan += @(1..$Warm | Where-Object { $_ -gt 0 } | ForEach-Object { 'warm' })
    $n = 0
    foreach ($kind in $plan) {
        $n++
        if ($kind -eq 'fresh') {
            Get-ChildItem $script:DataDir -ErrorAction SilentlyContinue | Where-Object Name -ne 'logs' | Remove-Item -Recurse -Force
            Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
        }
        if ($kind -eq 'cold') { Remove-Item -Recurse -Force (Join-Path $script:DataDir 'WebView2') -ErrorAction SilentlyContinue }
        Wait-TaskbarUp "the taskbar before run $n"
        Move-Pointer ([int]($screenW / 2)) ([int]($screenH / 3))
        $offset = Get-LogLength
        $watcher = [KaleoCi.FirstStart+Watcher]::new(0, $stripY, $screenW, $stripH, $bare, $minDrawn)
        $watcher.Start()
        Start-Sleep -Milliseconds 300
        $launch = $watcher.Now
        $process = Start-Process -FilePath $dock -PassThru
        try {
            Wait-Until -TimeoutMs 30000 -What 'dock visible log line' -Condition { (Read-LogSince $offset) -match 'dock_visible_ms=' } | Out-Null
            # Explorer hides the taskbar after that line: watch it finish.
            Start-Sleep -Milliseconds 2500
        } finally { $result = $watcher.Stop(); $watcher.Dispose() }
        $log = Read-LogSince $offset
        $marks = (([regex]::Matches($log, 'startup mark step="(\w+)" at_ms=(\d+)') | ForEach-Object { "$($_.Groups[1].Value) $($_.Groups[2].Value)" }) -join ', ')
        $run = [pscustomobject]@{
            Run = $n
            Kind = $kind
            Grabs = $result.Grabs
            GrabsPerSecond = [math]::Round($result.Grabs / ([math]::Max(1, $result.Milliseconds) / 1000), 1)
            Bare = $result.Bare
            FirstBareMs = if ($result.FirstBareAt -ge 0) { [math]::Round($result.FirstBareAt - $launch) } else { -1 }
            LongestBareMs = [math]::Round($result.LongestBareMs)
            DockShownMs = if ($result.DockShownAt -ge 0) { [math]::Round($result.DockShownAt - $launch) } else { -1 }
            TaskbarDownMs = if ($result.TaskbarDownAt -ge 0) { [math]::Round($result.TaskbarDownAt - $launch) } else { -1 }
        }
        $runs.Add($run)
        Note ("Run $n ($kind): taskbar down at $(Format-Ms $run.TaskbarDownMs), dock shown at $(Format-Ms $run.DockShownMs); " +
            "$($run.Bare) bare of $($run.Grabs) grabs ($($run.GrabsPerSecond) a second), longest bare $($run.LongestBareMs) ms")
        Write-Host "  timeline: $(Format-Timeline $result $launch)"
        Write-Host "  start-up marks (ms): $marks"
        if ($null -ne $result.BareFrame) { Write-Strip $result.BareFrame "run$n-$kind-bare" }

        Stop-Dock $dock $process
        Wait-TaskbarUp "the taskbar back after run $n"
        Start-Sleep -Milliseconds 800
    }
} finally {
    Get-Process kaleo-dock -ErrorAction SilentlyContinue | ForEach-Object { Start-Process -FilePath $_.Path -ArgumentList '--quit' -Wait }
    Set-TaskbarAutoHide $false
}

$runs | Format-Table -AutoSize | Out-String | Write-Host
$bareRuns = @($runs | Where-Object Bare -gt 0)
$verdict = if ($Expect -eq 'clean') {
    if ($bareRuns.Count -eq 0) { "PASS: never a frame with nothing where the taskbar was ($($runs.Count) starts)" } else { "FAIL: $($bareRuns.Count) of $($runs.Count) starts showed nothing where the taskbar was, for up to $(($bareRuns | Measure-Object LongestBareMs -Maximum).Maximum) ms" }
} else {
    if ($bareRuns.Count -gt 0) { "PASS: the check sees the gap ($($bareRuns.Count) of $($runs.Count) starts, up to $(($bareRuns | Measure-Object LongestBareMs -Maximum).Maximum) ms bare)" } else { "FAIL: the check saw no gap on a build that has one" }
}
Note $verdict

$table = @('| Run | Start | Taskbar down | Dock shown | Bare grabs | Longest bare |', '|---|---|---|---|---|---|')
$table += $runs | ForEach-Object { "| $($_.Run) | $($_.Kind) | $(Format-Ms $_.TaskbarDownMs) | $(Format-Ms $_.DockShownMs) | $($_.Bare) of $($_.Grabs) | $($_.LongestBareMs) ms |" }
if ($env:GITHUB_STEP_SUMMARY) {
    @("### First start: $Name", '', ($table -join "`n"), '', $verdict, '') | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
$runs | ConvertTo-Json | Set-Content (Join-Path $OutDir 'first-start.json')
if ($verdict.StartsWith('FAIL')) { exit 1 }
