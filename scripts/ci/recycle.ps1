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
#   5. opens the dock's menu with a right-click and closes it with a click
#      elsewhere: the first menu after the pages loaded again must do both.
#      `lock` then recycles five more times and opens it 0 to 2 s after the
#      reloaded page drew.
# -Runs in a row (10), one dock start. Any miss fails. Every run must also
# show the recycle's ending of the old process never counted as a crash
# (no "page process ended on its own" or "keeps ending" line, the dock still
# running, the taskbar still hidden: ten in a row must never fall back to
# the taskbar), and the reloaded dock page drawn while the dock was still
# out of sight (`memory: the reloaded dock page drew ... drawn_unseen=true`).
#
# -Cue real-lock locks the session for real (LockWorkStation) on the bench's
# `recycle-on-lock` (a real lock recycles once it has lasted 5 s, whatever
# the memory), waits for the recycled line, unlocks by reconnecting the
# session to the console (tscon, the runner is an administrator), and grabs
# from the first grab that shows the desktop again: the dock must be drawn
# in every one. If the runner can't be unlocked that way, the run fails and
# says so.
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
    [int]$Runs = 10,
    [ValidateSet('lock', 'hidden', 'real-lock')] [string]$Cue = 'lock'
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

# A saved state without license.json and its copy: the license watcher saves the latest
# time it has seen each time it wakes (clock-rollback check), which is
# neither a setting nor the app order. A change to it is still printed.
function Get-UserState([string]$State) {
    return (($State -split "`n") | Where-Object { $_ -notmatch '^\\?license(\.copy)?\.json ' }) -join "`n"
}

# Which saved files differ between two states: each file's name, and for a
# JSON file the names of the top-level keys whose values differ (names
# only, never the values).
function Compare-SavedState([string]$Before, [string]$After) {
    $parse = { param($state) $map = @{}; foreach ($line in ($state -split "`n")) { if ($line) { $at = $line.LastIndexOf(' '); $map[$line.Substring(0, $at)] = $line.Substring($at + 1) } }; $map }
    $old = & $parse $Before
    $new = & $parse $After
    $names = @($old.Keys) + @($new.Keys) | Sort-Object -Unique
    $out = foreach ($name in $names) {
        if (-not $old.ContainsKey($name)) { "$name (new)"; continue }
        if (-not $new.ContainsKey($name)) { "$name (gone)"; continue }
        if ($old[$name] -eq $new[$name]) { continue }
        $keys = ''
        if ($name -like '*.json' -and $script:SavedJson.ContainsKey($name)) {
            try {
                $was = $script:SavedJson[$name] | ConvertFrom-Json -AsHashtable
                $is = Get-Content (Join-Path $script:DataDir $name) -Raw | ConvertFrom-Json -AsHashtable
                $differ = @(@($was.Keys) + @($is.Keys) | Sort-Object -Unique | Where-Object { ($was[$_] | ConvertTo-Json -Depth 20 -Compress) -ne ($is[$_] | ConvertTo-Json -Depth 20 -Compress) })
                $keys = " keys: $($differ -join ', ')"
            } catch { $keys = ' (not read as JSON)' }
        }
        "$name (changed$keys)"
    }
    return ($out -join '; ')
}

# The saved JSON files' text at the start, to name the keys that change.
function Save-JsonTexts {
    $script:SavedJson = @{}
    Get-ChildItem $script:DataDir -File -Recurse -Filter *.json -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -notmatch '\\(logs|WebView2|EBWebView)\\' } |
        ForEach-Object { $script:SavedJson[$_.FullName.Substring($script:DataDir.Length)] = Get-Content $_.FullName -Raw }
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
    # Its own console window stays hidden: shown, it sat under the cover,
    # and as the cover was ended it closed too, animating behind the dock
    # for a few grabs (#0C0C0C behind the glass, runs 5 and 6 of the hidden
    # job on d76db1b), which read as the dock not drawn.
    $cover = Start-Process -FilePath (Get-Process -Id $PID).Path -ArgumentList '-NoProfile', '-EncodedCommand', $encoded -WindowStyle Hidden -PassThru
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

Add-Type -Namespace KaleoCi -Name Session -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool LockWorkStation();
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
'@

# Locks the session for real.
function Lock-Session {
    if (-not [KaleoCi.Session]::LockWorkStation()) { throw 'LockWorkStation failed' }
}

# Unlocks it: reconnects this session to the console, which skips the lock
# screen (needs an administrator, as the runner is).
function Unlock-Session {
    $session = (Get-Process -Id $PID).SessionId
    $out = & tscon.exe $session /dest:console 2>&1
    if ($LASTEXITCODE -ne 0) { throw "the runner can't be unlocked here (tscon $session /dest:console: $out); real-lock can't run" }
}

# Before anything is locked: whether this runner lets tscon reconnect the
# session to the console, the only way the job can unlock it. Windows'
# error 7045 (the session access is denied) means it can't, so the job
# judges nothing and says so; any other failure fails, and so does
# anything after a successful unlock, as before.
function Test-CanUnlock {
    $session = (Get-Process -Id $PID).SessionId
    $out = (& tscon.exe $session /dest:console 2>&1) -join ' '
    $code = $LASTEXITCODE
    if ($code -eq 0) { return $true }
    $windowsCode = if ($out -match 'Error code (\d+)') { [int]$Matches[1] } else { $null }
    Write-Host "tscon $session /dest:console ended with $code, Windows error $(if ($null -ne $windowsCode) { $windowsCode } else { 'not given' }): $out"
    if ($windowsCode -ne 7045) { throw "tscon failed with a different error ($out); real-lock fails" }
    return $false
}

# Whether a grab of the strip shows the desktop again (not the lock
# screen): its top-left corner, away from the dock, matches the bare
# desktop's.
function Test-DesktopBack([byte[]]$Grab) {
    foreach ($at in @((2 * $screenW + 2) * 4, (6 * $screenW + 40) * 4)) {
        for ($c = 0; $c -lt 3; $c++) { if ([math]::Abs($Grab[$at + $c] - $bare[$at + $c]) -gt 6) { return $false } }
    }
    return $true
}

# Opens the dock's menu with a right-click on its empty glass and closes it
# with a click elsewhere. Returns what didn't happen ('' if all did), and
# prints what the dock's log says about it.
function Use-FirstMenu($At) {
    $from = Get-LogLength
    try {
        Send-Click $At.X $At.Y $true
        Wait-Until -TimeoutMs 5000 -What 'the first menu after the recycle opens' -Condition { Test-MenuShown } | Out-Null
        Start-Sleep -Milliseconds 500
        Send-Click 2 2
        Wait-Until -TimeoutMs 3000 -What 'the first menu after the recycle closes at a click elsewhere' -Condition { -not (Test-MenuShown) } | Out-Null
        return ''
    } catch {
        foreach ($line in @((Read-LogSince $from) -split "`n" | Where-Object { $_ -match '\s(menus|popups|handoff|memory): |dock pointer|page process' } | Select-Object -Last 20)) {
            Write-Host "  dock log: $("$line".Trim())"
        }
        return $_.Exception.Message
    }
}

function Get-Pids([string]$Text) { @($Text -split '[,\s]+' | Where-Object { $_ -match '^\d+$' } | ForEach-Object { [int]$_ }) }

$back = switch ($Cue) { 'hidden' { 'cover went' } 'real-lock' { 'desktop showed again' } default { 'unlock' } }
$cover = $null
# Not $runs: PowerShell names ignore case, so that is the [int] -Runs
# parameter and a list assigned to it fails to convert.
$results = [Collections.Generic.List[object]]::new()
$failures = [Collections.Generic.List[string]]::new()
$dock = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$process = $null
if ($Cue -eq 'real-lock' -and -not (Test-CanUnlock)) {
    $verdict = 'NOT JUDGED: a real lock and unlock. This runner refuses to reconnect the session (tscon, Windows error 7045: the session access is denied), so the job could not unlock it, ran no recycle and says nothing about one behind a real lock. Not a pass: it is on the owner''s PC test list (lock with Windows+L, wait, unlock).'
    Note $verdict
    if ($env:GITHUB_STEP_SUMMARY) { @("### Page process recycle ($Cue)", '', $verdict, '') | Out-File -Append $env:GITHUB_STEP_SUMMARY }
    Write-Host "::warning::$verdict"
    exit 0
}

try {
    $null = Install-Dock $Installer
    $installed = Find-InstalledDock
    Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | ForEach-Object { Start-Process -FilePath $installed -ArgumentList '--quit' -Wait }
    Wait-TaskbarUp 'the taskbar before the runs'
    $bare = Get-BareDesktop
    $started = Start-Dock $dock $(if ($Cue -eq 'real-lock') { 'renderer-limit,recycle-on-lock' } else { 'renderer-limit,recycle-now' })
    $process = $started.Process
    Start-Sleep -Seconds 8
    $empty = Get-DockEmptyPoint
    $stateBefore = Get-SavedState
    Save-JsonTexts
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
            } elseif ($Cue -eq 'real-lock') {
                Lock-Session
            } else {
                Send-Bench 'KaleoBenchRecycle'
            }
            try {
                Wait-Until -TimeoutMs 30000 -What "run ${n}: the recycle's log line" -Condition {
                    (Read-LogSince $offset) -match 'memory: (recycled page process|recycle skipped)'
                } | Out-Null
                $log = Read-LogSince $offset
            } finally {
                switch ($Cue) {
                    'hidden' { Send-Bench 'KaleoBenchShow' }
                    'real-lock' { Unlock-Session }
                    default { Send-Bench 'KaleoBenchUnlock' }
                }
                $clock = [Diagnostics.Stopwatch]::StartNew()
                if ($null -ne $cover) { Stop-Process -Id $cover.Id -Force -ErrorAction SilentlyContinue; $cover = $null }
            }
            $frames = [Collections.Generic.List[byte[]]]::new()
            if ($Cue -eq 'real-lock') {
                # Grabs fail or show the lock screen until the desktop is
                # back; the watch starts at the first that shows it.
                $first = $null
                $waited = [Diagnostics.Stopwatch]::StartNew()
                while ($null -eq $first -and $waited.ElapsedMilliseconds -lt 15000) {
                    try { $grab = $grabber.Grab() } catch { continue }
                    if (Test-DesktopBack $grab) { $first = $grab }
                }
                if ($null -eq $first) { throw "run ${n}: the desktop didn't show again within 15 s of the unlock" }
                $frames.Add($first)
                $clock = [Diagnostics.Stopwatch]::StartNew()
            }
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
        $stateNow = Get-SavedState
        $sameState = (Get-UserState $stateNow) -eq (Get-UserState $stateBefore)
        if ($stateNow -ne $stateBefore) { Write-Host "  run ${n}: saved files changed: $(Compare-SavedState $stateBefore $stateNow)" }

        $problems = @()
        if (-not $recycled) {
            $why = if ($log -match 'recycle skipped \(([^)]*)\)') { $Matches[1] } else { 'no recycled line' }
            $problems += "not recycled ($why)"
        }
        if ($frames.Count -eq 0) { $problems += "no grabs after the $back" }
        # Windows can drop the keyboard hook over the lock screen without a
        # word: the dock installs it again on the unlock, and says so.
        if ($Cue -eq 'real-lock') {
            try {
                Wait-Until -TimeoutMs 5000 -What "run ${n}: the key hook reinstalled on the unlock" -Condition {
                    (Read-LogSince $offset) -match 'shortcuts: the keyboard hook is reinstalled, in front why="?unlock'
                } | Out-Null
            } catch { $problems += 'the keyboard hook was not reinstalled on the unlock' }
        }
        if ($gaps -gt 0) { $problems += "$gaps of $($frames.Count) grabs after the $back without the dock drawn" }
        if ($Cue -eq 'hidden') {
            if ($coveredShare -ge [KaleoCi.FirstStart]::MinShown) { $problems += "the cover left $([math]::Round($coveredShare * 100))% of the dock showing" }
            if ($recycled -and $log -notmatch 'sight="the dock is covered"') { $problems += 'the recycle did not start as the covered rule' }
        }
        if ($Cue -eq 'real-lock' -and $recycled -and $log -notmatch 'sight="the screen is dark"') { $problems += 'the recycle did not start as the dark-screen rule' }
        if ($log -match 'page process ended on its own|page process keeps ending|browser process ended') { $problems += 'the recycle was taken for a crash' }
        # Every page is blank when the recycle ends its process; a page that
        # wasn't loads again by itself, a second load the recycle missed.
        if ($log -match 'page process ended beside a recycle') { $problems += 'a page the recycle had not blanked lost its process' }
        $drawnMs = ''
        if ($log -match 'reloaded dock page drew drawn_ms=(\d+) drawn_unseen=(true|false)') {
            $drawnMs = $Matches[1]
            if ($Matches[2] -ne 'true') { $problems += "the reloaded dock page drew only after it was back in sight ($drawnMs ms)" }
        } elseif ($recycled) {
            $problems += 'no line saying the reloaded dock page drew'
        }
        if (Test-TaskbarVisible) { $problems += 'the taskbar showed' }
        if (-not $changed) { $problems += "the renderer did not change (old $($old -join ' '), new $($new -join ' '), still running $($stillAlive -join ' '))" }
        if (-not $sameState) { $problems += 'the saved settings or app order changed' }
        if ($process.HasExited) { $problems += 'the dock exited' } else {
            $menu = Use-FirstMenu $empty
            if ($menu) { $problems += $menu }
        }

        $run = [pscustomobject]@{
            Run = $n
            BeforeMB = $before
            AfterMB = $after
            Ms = $ms
            DrawnMs = $drawnMs
            OldRenderer = $old -join ' '
            NewRenderer = $new -join ' '
            Grabs = $frames.Count
            Gaps = $gaps
            LeastShown = if ($frames.Count) { [math]::Round($least * 100) } else { -1 }
            Result = if ($problems.Count) { $problems -join '; ' } else { 'ok' }
        }
        $results.Add($run)
        Note "Run ${n}: $($run.Result). Page process $before -> $after MB in $ms ms, the dock page drawn $drawnMs ms after the reload, renderer $($run.OldRenderer) -> $($run.NewRenderer); $($frames.Count) grabs after the $back$(if ($stale) { " ($stale earlier still showed the cover)" }), least of the dock shown $($run.LeastShown)%."
        if ($problems.Count) {
            $failures.Add("run ${n}: $($run.Result)")
            Write-Strip $reference "run$n-reference"
            $worst = if ($frames.Count) { $frames[[array]::IndexOf($shares, $least)] } else { $null }
            if ($null -ne $worst) { Write-Strip $worst "run$n-worst" }
        }
        if ($process.HasExited) { break }
    }

    # Whoever unlocks while the pages are only just back: five more recycles,
    # the menu opened this long after the reloaded page drew (the runs above
    # open it after the 3 s they watch). A round of the memory soak missed
    # its menu a second or two after a recycle (KD-390).
    if ($Cue -eq 'lock' -and -not $process.HasExited) {
        foreach ($after in 0, 300, 600, 1000, 2000) {
            Move-Pointer ([int]($screenW / 2)) ([int]($screenH / 3))
            Start-Sleep -Seconds 1
            $offset = Get-LogLength
            Send-Bench 'KaleoBenchRecycle'
            $problems = @()
            try {
                try {
                    Wait-Until -TimeoutMs 30000 -What 'the reloaded page' -Condition { (Read-LogSince $offset) -match "memory: (the reloaded dock page (drew|hasn't drawn)|recycle skipped)" } | Out-Null
                } finally { Send-Bench 'KaleoBenchUnlock' }
                Start-Sleep -Milliseconds $after
                $menu = Use-FirstMenu $empty
                if ($menu) { $problems += $menu }
                Wait-Until -TimeoutMs 15000 -What 'the recycled line' -Condition { (Read-LogSince $offset) -match 'memory: (recycled page process|recycle skipped)' } | Out-Null
            } catch { $problems += $_.Exception.Message }
            # Without a recycle the menu proved nothing.
            if ((Read-LogSince $offset) -notmatch 'memory: recycled page process') { $problems += 'not recycled' }
            $verdictLine = if ($problems.Count) { $problems -join '; ' } else { 'ok' }
            Note "Menu $after ms after the reloaded page drew: $verdictLine."
            if ($problems.Count) { $failures.Add("menu $after ms after the reloaded page drew: $verdictLine") }
            if ($process.HasExited) { break }
        }
    }

    # A crash soon after a recycle must still count: recycle once more,
    # then kill the new page process within seconds. Only the processes the
    # recycle ended are its own (page_crash.rs), so this one is a crash:
    # logged as one, the pages load again in another process, the dock
    # keeps running with the taskbar hidden.
    if ($Cue -eq 'lock' -and -not $process.HasExited) {
        $offset = Get-LogLength
        Send-Bench 'KaleoBenchRecycle'
        try {
            Wait-Until -TimeoutMs 30000 -What 'the last recycle' -Condition { (Read-LogSince $offset) -match 'memory: (recycled page process|recycle skipped)' } | Out-Null
        } finally { Send-Bench 'KaleoBenchUnlock' }
        $log = Read-LogSince $offset
        $problems = @()
        $fresh = @()
        if ($log -match 'new=\[([^\]]*)\]') { $fresh = Get-Pids $Matches[1] }
        if ($fresh.Count -eq 0) {
            $problems += 'no new page process after the last recycle'
        } else {
            $crashAt = Get-LogLength
            $fresh | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
            try {
                Wait-Until -TimeoutMs 15000 -What 'the crash counted' -Condition { (Read-LogSince $crashAt) -match 'page process ended on its own; the page loads again' } | Out-Null
            } catch {
                $problems += 'a crash of the new page process soon after a recycle was not counted as a crash'
                # What the dock said instead, for whoever reads a red run:
                # the recycle and every page process line since.
                foreach ($line in @((Read-LogSince $offset) -split "`n" | Where-Object { $_ -match 'page process|memory: |page_crash' } | Select-Object -Last 15)) {
                    Write-Host "  dock log: $(("$line" -replace '^\S+\s+', '').Trim())"
                }
            }
            Start-Sleep -Seconds 3
            if ($process.HasExited) { $problems += 'the dock exited after one crash' }
            if (Test-TaskbarVisible) { $problems += 'the taskbar showed after one crash' }
        }
        $verdictLine = if ($problems.Count) { $problems -join '; ' } else { 'ok' }
        Note "Crash $(if ($fresh.Count) { "of page process $($fresh -join ' ') " })within seconds of a recycle: $verdictLine."
        if ($problems.Count) { $failures.Add("crash after a recycle: $verdictLine") }
    }

    # A recycle waits while the dock has the keyboard: whoever is moving
    # through it with the arrows would lose their place. The dock's shortcut
    # brings it there. (The window library no longer knows, KD-334: the app
    # asks Windows.)
    if ($Cue -eq 'lock' -and -not $process.HasExited) {
        $offset = Get-LogLength
        $keys = [byte[]](0x11, 0x5B, 0x12, 0x44) # Ctrl+Win+Alt+D
        foreach ($key in $keys) { [KaleoCi.Session]::keybd_event($key, 0, $(if ($key -eq 0x5B) { 1 } else { 0 }), [UIntPtr]::Zero) }
        [array]::Reverse($keys)
        foreach ($key in $keys) { [KaleoCi.Session]::keybd_event($key, 0, $(if ($key -eq 0x5B) { 3 } else { 2 }), [UIntPtr]::Zero) }
        $line = 'ok'
        try {
            Wait-Until -TimeoutMs 5000 -What 'the dock with the keyboard' -Condition { (Read-LogSince $offset) -match 'shortcut: dock focused' } | Out-Null
            $offset = Get-LogLength
            Send-Bench 'KaleoBenchRecycle'
            try {
                Wait-Until -TimeoutMs 15000 -What 'a word on the recycle' -Condition { (Read-LogSince $offset) -match 'memory: (recycled page process|recycle skipped)' } | Out-Null
            } finally { Send-Bench 'KaleoBenchUnlock' }
            if ((Read-LogSince $offset) -notmatch 'recycle skipped \(the dock has the keyboard\)') { $line = 'it did not wait for the keyboard' }
        } catch { $line = $_.Exception.Message }
        Note "A recycle while the dock has the keyboard: $line."
        if ($line -ne 'ok') { $failures.Add("the keyboard in the dock: $line") }
    }
} finally {
    if ($null -ne $cover) { Stop-Process -Id $cover.Id -Force -ErrorAction SilentlyContinue }
    if ($null -ne $process -and -not $process.HasExited) { Stop-Dock $dock $process }
    Stop-LeftDocks
    Set-TaskbarAutoHide $false
}

$results | Format-Table -AutoSize | Out-String | Write-Host
$verdict = if ($failures.Count -eq 0 -and $results.Count -eq $Runs) {
    "PASS: $Runs recycles in a row ($Cue), each a new renderer, the dock drawn in every grab after the $back, the menu opened and closed after each, settings and app order unchanged"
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
