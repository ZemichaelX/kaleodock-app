# The page process recycle (recycle.rs, docs/architecture.md Memory): while
# the screen is locked, every page goes blank, the old WebView2 renderer
# exits and the pages load again in a new one. Nobody may see the blank:
# from the moment the session unlocks, the dock must be drawn.
#
# The bench build's `recycle-now` stands in for the lock: setting the named
# event Local\KaleoBenchRecycle acts as if the session locked and recycles
# 2 s later, whatever the memory; Local\KaleoBenchUnlock acts as if it
# unlocked. Each run:
#   1. grabs the dock (the reference), the pointer away from it;
#   2. "locks" and waits for the log line `memory: recycled page process`
#      (a `recycle skipped` line fails the run);
#   3. "unlocks" and grabs the bottom of the screen as fast as the runner
#      can for 3 s (Frames.cs): every grab must show at least half of the
#      reference dock (FirstStart's measure, the same as first-start.ps1);
#   4. checks the renderer's process id changed (the old one is gone) and
#      that the saved settings and app order are byte for byte the same.
# -Runs in a row (5), one dock start. Any miss fails.
#
# -Cue hidden proves the other way a recycle starts: the dock hidden by
# the app (auto-hide's input) and nobody touching the PC for the 30 minutes
# the rule asks (kaleo_core::recycle::QUIET_FOR), for PCs that never lock.
# Each run covers the bottom half of the screen with a real window of
# another process (topmost, no fade), checks the dock no longer shows, sets
# Local\KaleoBenchHiddenIdle (the bench takes the 30 minutes as passed and
# recycles 2 s later, whatever the memory), waits for the recycled line,
# which must say the dock was covered, then sets Local\KaleoBenchShow and
# closes the cover, and grabs from that moment as after the unlock.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir,
    [int]$Runs = 5,
    [ValidateSet('lock', 'hidden')] [string]$Cue = 'lock'
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs'), (Join-Path $PSScriptRoot 'FirstStart.cs')

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$summary = [Collections.Generic.List[string]]::new()
function Note([string]$Line) { Write-Host $Line; $summary.Add($Line) }

$screenW = [KaleoCi.Native]::GetSystemMetrics(0)
$screenH = [KaleoCi.Native]::GetSystemMetrics(1)
$stripH = [int][math]::Min([math]::Round(160 * (Get-DisplayScale)), $screenH / 3)
$stripY = $screenH - $stripH
$stillPixels = [int]($screenW * $stripH * 0.005)
$watchMs = 3000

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
        Write-Host "PNG64 recycle-$File $($i + 1)/$parts $($text.Substring($i * 3000, [math]::Min(3000, $text.Length - $i * 3000)))"
    }
}

function Wait-TaskbarUp([string]$What) {
    Wait-Until -TimeoutMs 15000 -What $What -Condition { (Test-TaskbarVisible) -and -not (Get-TaskbarAutoHide) } | Out-Null
}

# The bare desktop under the strip, as first-start.ps1 grabs it: the
# taskbar on auto-hide for a moment, the pointer away, every window
# minimised.
function Get-BareDesktop {
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Move-Pointer ([int]($screenW / 2)) ([int]($screenH / 3))
    Set-TaskbarAutoHide $true
    try {
        Start-Sleep -Seconds 2
        $grabber = [KaleoCi.Frames+Grabber]::new(0, $stripY, $screenW, $stripH)
        try { return $grabber.Grab() } finally { $grabber.Dispose() }
    } finally {
        Set-TaskbarAutoHide $false
        Wait-TaskbarUp 'the taskbar back after the bare grab'
        Start-Sleep -Milliseconds 800
    }
}

# The saved settings and app order: every file the dock keeps beside its
# logs and its WebView2 profile, hashed.
function Get-SavedState {
    $files = Get-ChildItem $script:DataDir -File -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -notmatch '\\(logs|WebView2|EBWebView)\\' } | Sort-Object FullName
    return ($files | ForEach-Object { "$($_.FullName.Substring($script:DataDir.Length)) $((Get-FileHash $_.FullName).Hash)" }) -join "`n"
}

function Send-Bench([string]$Name) {
    $handle = [Threading.EventWaitHandle]::OpenExisting("Local\$Name")
    try { [void]$handle.Set() } finally { $handle.Dispose() }
}

# A window of its own process over the bottom half of the primary screen
# (the strip is at most a third): topmost and raised again every 200 ms, so
# the dock (topmost too) stays under it, and no open or close animation, so
# the dock shows the moment the process ends. Half the screen, so Windows
# doesn't take it for a full-screen app. Returns the process once the
# window shows.
function Start-Cover {
    $script = @'
Add-Type -Namespace KaleoCi -Name Cover -MemberDefinition @"
[DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(System.IntPtr hwnd, int attr, ref int value, int size);
[DllImport("user32.dll")] public static extern bool SetWindowPos(System.IntPtr hwnd, System.IntPtr after, int x, int y, int cx, int cy, uint flags);
"@
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$form = New-Object Windows.Forms.Form
$form.Text = 'Kaleo CI cover'
$form.FormBorderStyle = 'None'
$form.ShowInTaskbar = $false
$form.TopMost = $true
$form.StartPosition = 'Manual'
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$form.Bounds = New-Object Drawing.Rectangle $screen.Left, ($screen.Top + [int]($screen.Height / 2)), $screen.Width, ([int]($screen.Height / 2))
$form.BackColor = [Drawing.Color]::FromArgb(52, 61, 70)
$off = 1
[void][KaleoCi.Cover]::DwmSetWindowAttribute($form.Handle, 3, [ref]$off, 4)
$timer = New-Object Windows.Forms.Timer
$timer.Interval = 200
$timer.Add_Tick({ [void][KaleoCi.Cover]::SetWindowPos($form.Handle, [IntPtr]::new(-1), 0, 0, 0, 0, 0x13) })
$timer.Start()
[Windows.Forms.Application]::Run($form)
'@
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script))
    $cover = Start-Process -FilePath (Get-Process -Id $PID).Path -ArgumentList '-NoProfile', '-EncodedCommand', $encoded -PassThru
    Wait-Until -TimeoutMs 15000 -What 'the cover window' -Condition {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI cover')
        $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
    } | Out-Null
    Start-Sleep -Milliseconds 600
    return $cover
}

# Whether a grab of the strip still shows the cover (its colour, 52 61 70,
# in the strip's top-left corner, away from the dock): the screen hadn't
# caught up with the cover's end yet. Grabs are 32-bit BGRX rows.
function Test-CoverShown([byte[]]$Grab) {
    $at = (2 * $screenW + 2) * 4
    return [math]::Abs($Grab[$at] - 70) -le 3 -and [math]::Abs($Grab[$at + 1] - 61) -le 3 -and [math]::Abs($Grab[$at + 2] - 52) -le 3
}

function Get-Pids([string]$Text) { @($Text -split '[,\s]+' | Where-Object { $_ -match '^\d+$' } | ForEach-Object { [int]$_ }) }

$back = if ($Cue -eq 'hidden') { 'cover went' } else { 'unlock' }
$cover = $null
# Not $runs: PowerShell names ignore case, so that is the [int] -Runs
# parameter and a list assigned to it fails to convert.
$results = [Collections.Generic.List[object]]::new()
$failures = [Collections.Generic.List[string]]::new()
$dock = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$process = $null
try {
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $installed = Find-InstalledDock
    Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | ForEach-Object { Start-Process -FilePath $installed -ArgumentList '--quit' -Wait }
    Wait-TaskbarUp 'the taskbar before the runs'
    $bare = Get-BareDesktop
    $started = Start-Dock $dock 'renderer-limit,recycle-now'
    $process = $started.Process
    Start-Sleep -Seconds 8
    $stateBefore = Get-SavedState
    Note "Strip watched: the bottom $stripH px of a $screenW x $screenH screen, $watchMs ms from each $back. A grab showing less than $([KaleoCi.FirstStart]::MinShown * 100)% of the dock before the recycle is a gap."

    for ($n = 1; $n -le $Runs; $n++) {
        Move-Pointer ([int]($screenW / 2)) ([int]($screenH / 3))
        Start-Sleep -Seconds 1
        $grabber = [KaleoCi.Frames+Grabber]::new(0, $stripY, $screenW, $stripH)
        try {
            $reference = $grabber.Grab()
            $dockPixels = [KaleoCi.FirstStart]::Drawn($reference, $bare, $screenW, $stripH)
            if ($dockPixels -lt $stillPixels) { throw "run ${n}: the dock shows only $dockPixels px off the bare desktop before the recycle" }

            $offset = Get-LogLength
            $coveredShare = -1
            if ($Cue -eq 'hidden') {
                $cover = Start-Cover
                $coveredShare = [KaleoCi.FirstStart]::Shown($grabber.Grab(), $reference, $bare, $screenW, $stripH)
                Send-Bench 'KaleoBenchHiddenIdle'
            } else {
                Send-Bench 'KaleoBenchRecycle'
            }
            try {
                Wait-Until -TimeoutMs 30000 -What "run ${n}: the recycle's log line" -Condition {
                    (Read-LogSince $offset) -match 'memory: (recycled page process|recycle skipped)'
                } | Out-Null
                $log = Read-LogSince $offset
            } finally {
                if ($Cue -eq 'hidden') { Send-Bench 'KaleoBenchShow' } else { Send-Bench 'KaleoBenchUnlock' }
                $clock = [Diagnostics.Stopwatch]::StartNew()
                if ($null -ne $cover) { Stop-Process -Id $cover.Id -Force -ErrorAction SilentlyContinue; $cover = $null }
            }
            $frames = [Collections.Generic.List[byte[]]]::new()
            while ($clock.ElapsedMilliseconds -lt $watchMs) { $frames.Add($grabber.Grab()) }
        } finally { $grabber.Dispose() }
        # The grabs before the screen showed the cover gone don't count:
        # the dock must be drawn from the first one without it.
        $stale = 0
        if ($Cue -eq 'hidden') {
            while ($stale -lt $frames.Count -and (Test-CoverShown $frames[$stale])) { $stale++ }
            $kept = [Collections.Generic.List[byte[]]]::new()
            for ($i = $stale; $i -lt $frames.Count; $i++) { $kept.Add($frames[$i]) }
            $frames = $kept
        }

        $shares = @($frames | ForEach-Object { [KaleoCi.FirstStart]::Shown($_, $reference, $bare, $screenW, $stripH) })
        $least = ($shares | Measure-Object -Minimum).Minimum
        $gaps = @($shares | Where-Object { $_ -lt [KaleoCi.FirstStart]::MinShown }).Count
        $recycled = $log -match 'memory: recycled page process before=([\d.]+) MB after=([\d.]+|unread) MB ms=(\d+)'
        $before = if ($recycled) { $Matches[1] } else { '' }
        $after = if ($recycled) { $Matches[2] } else { '' }
        $ms = if ($recycled) { $Matches[3] } else { '' }
        $old = @(); $new = @()
        if ($log -match 'old=\[([^\]]*)\]') { $old = Get-Pids $Matches[1] }
        if ($log -match 'new=\[([^\]]*)\]') { $new = Get-Pids $Matches[1] }
        $stillAlive = @($old | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })
        $changed = $new.Count -gt 0 -and $old.Count -gt 0 -and @($new | Where-Object { $old -contains $_ }).Count -eq 0 -and $stillAlive.Count -eq 0
        $sameState = (Get-SavedState) -eq $stateBefore

        $problems = @()
        if (-not $recycled) {
            $why = if ($log -match 'recycle skipped \(([^)]*)\)') { $Matches[1] } else { 'no recycled line' }
            $problems += "not recycled ($why)"
        }
        if ($frames.Count -eq 0) { $problems += "no grabs after the $back" }
        if ($gaps -gt 0) { $problems += "$gaps of $($frames.Count) grabs after the $back without the dock drawn" }
        if ($Cue -eq 'hidden') {
            if ($coveredShare -ge [KaleoCi.FirstStart]::MinShown) { $problems += "the cover left $([math]::Round($coveredShare * 100))% of the dock showing" }
            if ($recycled -and $log -notmatch 'sight="the dock is covered"') { $problems += 'the recycle did not start as the covered rule' }
        }
        if (-not $changed) { $problems += "the renderer did not change (old $($old -join ' '), new $($new -join ' '), still running $($stillAlive -join ' '))" }
        if (-not $sameState) { $problems += 'the saved settings or app order changed' }
        if ($process.HasExited) { $problems += 'the dock exited' }

        $run = [pscustomobject]@{
            Run = $n
            BeforeMB = $before
            AfterMB = $after
            Ms = $ms
            OldRenderer = $old -join ' '
            NewRenderer = $new -join ' '
            Grabs = $frames.Count
            Gaps = $gaps
            LeastShown = if ($frames.Count) { [math]::Round($least * 100) } else { -1 }
            Result = if ($problems.Count) { $problems -join '; ' } else { 'ok' }
        }
        $results.Add($run)
        Note "Run ${n}: $($run.Result). Page process $before -> $after MB in $ms ms, renderer $($run.OldRenderer) -> $($run.NewRenderer); $($frames.Count) grabs after the $back$(if ($stale) { " ($stale earlier still showed the cover)" }), least of the dock shown $($run.LeastShown)%."
        if ($problems.Count) {
            $failures.Add("run ${n}: $($run.Result)")
            Write-Strip $reference "run$n-reference"
            $worst = if ($frames.Count) { $frames[[array]::IndexOf($shares, $least)] } else { $null }
            if ($null -ne $worst) { Write-Strip $worst "run$n-worst" }
        }
        if ($process.HasExited) { break }
    }
} finally {
    if ($null -ne $cover) { Stop-Process -Id $cover.Id -Force -ErrorAction SilentlyContinue }
    if ($null -ne $process -and -not $process.HasExited) { Stop-Dock $dock $process }
    Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | ForEach-Object { Start-Process -FilePath $_.Path -ArgumentList '--quit' -Wait }
    Set-TaskbarAutoHide $false
}

$results | Format-Table -AutoSize | Out-String | Write-Host
$verdict = if ($failures.Count -eq 0 -and $results.Count -eq $Runs) {
    "PASS: $Runs recycles in a row ($Cue), each a new renderer, the dock drawn in every grab after the $back, settings and app order unchanged"
} else {
    "FAIL: $(if ($failures.Count) { $failures -join ' | ' } else { "only $($results.Count) of $Runs runs" })"
}
Note $verdict

$table = @('| Run | Page process before | After | Took | Renderer | Grabs after the $back | Least of the dock shown | Result |', '|---|---|---|---|---|---|---|---|')
$table += $results | ForEach-Object { "| $($_.Run) | $($_.BeforeMB) MB | $($_.AfterMB) MB | $($_.Ms) ms | $($_.OldRenderer) to $($_.NewRenderer) | $($_.Grabs) | $($_.LeastShown)% | $($_.Result) |" }
if ($env:GITHUB_STEP_SUMMARY) {
    @("### Page process recycle ($Cue)", '', ($table -join "`n"), '', $verdict, '') | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
$results | ConvertTo-Json | Set-Content (Join-Path $OutDir "recycle-$Cue.json")
if ($verdict.StartsWith('FAIL')) { exit 1 }
