# The Island's pointer (kaleo_core::island, src-tauri/src/island.rs,
# crates/core/src/win/sensor.rs). The Island's window is larger than the
# Island and shows nothing around it. It may take the pointer only while
# the pointer is on the Island's surface: whatever the mouse does beside
# the surface, in that window, must reach the window behind as the user
# did it, with nothing lost, nothing doubled and nothing made up. The core
# has to see to that on its own, because the page can hang, and a recycle
# reloads it.
#
# A window behind the Island logs everything the mouse does on it, in
# order (backdrop.ps1, -EventLog). Do Not Disturb, switched on by the bench
# build's `quiet-auto` cue, is the live state: it lasts, and the exit puts
# it back. The core logs where the surface is on screen (`island: surface
# spans=[(l, r)] top=t bottom=b`), and the points are 3 px outside it: off
# each end, above, below, and off each of the four curves.
#
# One check, at one point, of one thing the mouse does:
#   1. the pointer comes onto the surface with real input and rests there.
#      The log must say `island: takes the pointer` (so the check is not
#      passed by a hover that never started);
#   2. the pointer moves to the point (real input), and does one of:
#        left    a click:        down L 1, up L
#        double  a double-click: down L 1, up L, down L 2, double L, up L
#        right   a right click:  down R 1, up R
#        middle  a middle click: down M 1, up M
#        drag    press, five moves away, let go:
#                                down L 1, drag L (three or more), up L
#   3. the backdrop's log must hold exactly those lines, in that order, the
#      first press at the point, and for `left` within 250 ms. The app's
#      log must say `island: lets the pointer through` and must not say the
#      guard window caught the pointer (the mouse hook has to be first).
#      The hook is only in while the window holds the pointer: the log
#      must say `island: hook installed` and, by the time the check is
#      judged (under a second after the window let go), `island: hook
#      removed`. At the end as many were removed as were installed.
#      The backdrop holds a text box that has the keyboard: it must not
#      lose it in any check (the hover level never takes focus).
# No count is ever loosened: an extra press, a missing release or a second
# double-click fails.
#
# The cases, at each display scale (100%, 125%, 150% and 175%):
#   - at rest: no hover at all, a click beside the surface lands;
#   - page alive: every point, all five;
#   - page hung: the bench's `island-hang` cue (Local\KaleoBenchIslandHang)
#     makes the Island's page run a loop for half a minute. Two points (an
#     end and a curve), all five;
#   - page gone: during a recycle (bench `recycle-now`), a click where the
#     surface was lands on the backdrop;
#   - after the recycle: one point, all five, on the reloaded page.
#
# -Gap: the same in the gap of a split. A calendar with an event every half
# hour (scripts/ci/half-hourly.ics) gives a second live state, so the
# Island shows two capsules, 6 DIP apart. The gap is not the Island's. The
# pointer comes onto the left capsule and, as soon as the window has taken
# it, moves into the middle of the gap (resting on a capsule would open
# the panel over the gap). All five, page alive and page hung.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir,
    [int[]]$Scales = @(100, 125, 150, 175),
    [switch]$Gap
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$summary = [Collections.Generic.List[string]]::new()
function Note([string]$Line) { Write-Host $Line; $summary.Add($Line) }

# A left click must be at the window behind within this long.
$withinMs = 250
# How far outside the surface the points are, in physical pixels.
$outside = 3
$actions = @('left', 'double', 'right', 'middle', 'drag')
$eventLog = Join-Path $OutDir 'events.txt'

function Send-Bench([string]$Name) {
    $script:cue = $null
    Wait-Until -TimeoutMs 5000 -What "the bench cue $Name" -Condition {
        try { $script:cue = [Threading.EventWaitHandle]::OpenExisting("Local\$Name"); $true } catch { $false }
    } | Out-Null
    try { [void]$script:cue.Set() } finally { $script:cue.Dispose() }
}

function Get-Island { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island') }
function Test-IslandShown {
    $hwnd = Get-Island
    return $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
}

# The log since `$Offset` matching `$Pattern`, looked for every few ms.
function Wait-Log([long]$Offset, [string]$Pattern, [int]$TimeoutMs) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        if ((Read-LogSince $Offset) -match $Pattern) { return $true }
        Start-Sleep -Milliseconds 5
    }
    return $false
}

# What the backdrop has logged, oldest first. It is written by another
# process: a read that meets a write is tried again.
function Get-Events {
    for ($try = 0; $try -lt 50; $try++) {
        if (-not (Test-Path $eventLog)) { return @() }
        try { return @(Get-Content $eventLog -ErrorAction Stop) } catch { Start-Sleep -Milliseconds 5 }
    }
    throw 'the backdrop log could not be read'
}

# The surface on screen, from the core's last `island: surface` line since
# `$Offset`: its spans across (one per capsule), its top and its bottom.
function Get-Surface([long]$Offset) {
    $lines = @((Read-LogSince $Offset) -split "`n" | Where-Object { $_ -match 'island: surface spans=' })
    if (-not $lines.Count) { return $null }
    $line = $lines[-1]
    if ($line -notmatch 'top=(-?\d+) bottom=(-?\d+)') { return $null }
    $top = [int]$Matches[1]; $bottom = [int]$Matches[2]
    $spans = @([regex]::Matches($line, '\((-?\d+), (-?\d+)\)') | ForEach-Object {
            [pscustomobject]@{ Left = [int]$_.Groups[1].Value; Right = [int]$_.Groups[2].Value }
        })
    if (-not $spans.Count -or $bottom -le $top) { return $null }
    return [pscustomobject]@{ Spans = $spans; Top = $top; Bottom = $bottom }
}

# The points 3 px outside a one-capsule surface whose ends are half
# circles (every hover level and the compact level are): where to hover,
# and each point with the way a drag from it leads (away from the surface).
function Get-Points($Surface) {
    $left = $Surface.Spans[0].Left; $right = $Surface.Spans[-1].Right
    $top = $Surface.Top; $bottom = $Surface.Bottom
    $cx = ($left + $right) / 2.0; $cy = ($top + $bottom) / 2.0
    # The curve's radius: half the height, or less on a taller surface
    # (Music's is 28 DIP); half the height is never too small to be outside.
    $radius = ($bottom - $top) / 2.0
    $reach = ($radius + $outside) / [math]::Sqrt(2)
    $point = {
        param([string]$Name, [double]$X, [double]$Y, [double]$Dx, [double]$Dy)
        [pscustomobject]@{ Name = $Name; X = [int][math]::Round($X); Y = [int][math]::Round($Y); Dx = $Dx; Dy = $Dy }
    }
    return [pscustomobject]@{
        HoverX = [int][math]::Round($cx)
        HoverY = [int][math]::Round($cy)
        AwayX = [int][math]::Round($cx)
        AwayY = $bottom + [int][math]::Round(260 * (Get-DisplayScale))
        Points = @(
            (& $point 'left end' ($left - $outside) $cy -1 0)
            (& $point 'right end' ($right + $outside) $cy 1 0)
            (& $point 'above' $cx ($top - $outside) 0 -1)
            (& $point 'below' $cx ($bottom + $outside) 0 1)
            (& $point 'top left curve' ($left + $radius - $reach) ($cy - $reach) -0.7 -0.7)
            (& $point 'top right curve' ($right - $radius + $reach) ($cy - $reach) 0.7 -0.7)
            (& $point 'bottom left curve' ($left + $radius - $reach) ($cy + $reach) -0.7 0.7)
            (& $point 'bottom right curve' ($right - $radius + $reach) ($cy + $reach) 0.7 0.7)
        )
    }
}

# The middle of the gap between two capsules, and the middle of the left
# capsule to come in by.
function Get-GapPoints($Surface) {
    if ($Surface.Spans.Count -ne 2) { return $null }
    $cy = ($Surface.Top + $Surface.Bottom) / 2.0
    $gapX = ($Surface.Spans[0].Right + $Surface.Spans[1].Left) / 2.0
    return [pscustomobject]@{
        HoverX = [int][math]::Round(($Surface.Spans[0].Left + $Surface.Spans[0].Right) / 2.0)
        HoverY = [int][math]::Round($cy)
        AwayX = [int][math]::Round($gapX)
        AwayY = $Surface.Bottom + [int][math]::Round(260 * (Get-DisplayScale))
        GapPx = $Surface.Spans[1].Left - $Surface.Spans[0].Right
        Points = @([pscustomobject]@{ Name = 'gap'; X = [int][math]::Round($gapX); Y = [int][math]::Round($cy); Dx = 0.0; Dy = 1.0 })
    }
}

$buttons = @{
    L = @{ Down = 0x0002; Up = 0x0004 }
    R = @{ Down = 0x0008; Up = 0x0010 }
    M = @{ Down = 0x0020; Up = 0x0040 }
}
function Send-Button([string]$Button, [string]$Way) {
    [KaleoCi.Native]::mouse_event($buttons[$Button][$Way], 0, 0, 0, [UIntPtr]::Zero)
}

# Does `$Action` where the pointer is. Returns when the first press was
# sent, for the timing of `left`.
function Invoke-Action([string]$Action, $Point) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    switch ($Action) {
        'left' { Send-Button L Down; Send-Button L Up }
        'double' {
            Send-Button L Down; Send-Button L Up
            Start-Sleep -Milliseconds 60
            Send-Button L Down; Send-Button L Up
        }
        'right' { Send-Button R Down; Send-Button R Up }
        'middle' { Send-Button M Down; Send-Button M Up }
        'drag' {
            Send-Button L Down
            $step = 8 * (Get-DisplayScale)
            foreach ($n in 1..5) {
                Start-Sleep -Milliseconds 40
                Send-PointerTo ([int][math]::Round($Point.X + $Point.Dx * $step * $n)) ([int][math]::Round($Point.Y + $Point.Dy * $step * $n))
            }
            Start-Sleep -Milliseconds 40
            Send-Button L Up
        }
    }
    return $clock
}

# What the backdrop must have logged for `$Action`, without the places.
# `drag` allows any number of moves, three or more.
function Get-Problems([string]$Action, [string[]]$Lines, $Point) {
    $problems = @()
    $what = @($Lines | ForEach-Object { ($_ -replace ' -?\d+,-?\d+$', '') })
    $wanted = switch ($Action) {
        'left' { , @('down L 1', 'up L') }
        'double' { , @('down L 1', 'up L', 'down L 2', 'double L', 'up L') }
        'right' { , @('down R 1', 'up R') }
        'middle' { , @('down M 1', 'up M') }
        'drag' { , @('down L 1', 'up L') }
    }
    $got = $what
    if ($Action -eq 'drag') {
        $moves = @($what | Where-Object { $_ -eq 'drag L' }).Count
        if ($moves -lt 3) { $problems += "only $moves moves with the button held" }
        if ($what.Count -ge 2) {
            $inside = @($what[1..($what.Count - 2)] | Where-Object { $_ -ne 'drag L' })
            if ($what.Count -gt 2 -and $inside.Count) { $problems += "between the press and the release: $($inside -join ', ')" }
        }
        $got = @($what | Where-Object { $_ -ne 'drag L' })
    }
    if (($got -join ' | ') -ne ($wanted -join ' | ')) {
        $problems += "the window behind got [$($what -join ', ')], not [$($wanted -join ', ')]"
    }
    if ($Lines.Count -and $Lines[0] -notmatch " $($Point.X),$($Point.Y)$") {
        $problems += "the first press landed at $(($Lines[0] -split ' ')[-1]), not $($Point.X),$($Point.Y)"
    }
    return $problems
}

$checks = [Collections.Generic.List[object]]::new()
$failures = [Collections.Generic.List[string]]::new()

function Add-Check([string]$Case, [string]$Point, [string]$Action, [string[]]$Problems, [string[]]$Lines, [int]$Ms) {
    $Problems = @($Problems | Where-Object { $_ })
    $result = if ($Problems.Count) { $Problems -join '; ' } else { 'ok' }
    $checks.Add([pscustomobject]@{
            Scale = $script:percent; Case = $Case; Point = $Point; Action = $Action
            Got = (@($Lines | ForEach-Object { ($_ -replace ' -?\d+,-?\d+$', '') }) -join ', ')
            Ms = $Ms; Result = $result
        })
    if ($Problems.Count) {
        $failures.Add("$($script:percent)% ${Case}, $Point, ${Action}: $result")
        Write-Host "  FAIL $($script:percent)% ${Case}, $Point, ${Action}: $result"
    }
}

# One check: hover (unless `$Hover` is off), move to the point, do the
# thing, judge what the window behind got. `$RestMs`: how long the pointer
# rests on the surface first, long enough for the hover level to open.
function Test-Point([string]$Case, $Set, $Point, [string]$Action, [bool]$Hover = $true, [int]$RestMs = 500) {
    Move-Pointer $Set.AwayX $Set.AwayY
    Start-Sleep -Milliseconds 350
    $offset = Get-LogLength
    $took = $true
    if ($Hover) {
        # Onto the surface as a mouse comes: a few real moves, then at rest.
        Send-PointerTo ($Set.HoverX - 8) $Set.HoverY
        Start-Sleep -Milliseconds 50
        Send-PointerTo ($Set.HoverX - 3) $Set.HoverY
        Start-Sleep -Milliseconds 50
        Send-PointerTo $Set.HoverX $Set.HoverY
        $took = Wait-Log $offset 'island: takes the pointer' 3000
        if ($RestMs -gt 0) { Start-Sleep -Milliseconds $RestMs }
    }
    $before = (Get-Events).Count
    Send-PointerTo $Point.X $Point.Y
    Start-Sleep -Milliseconds 30
    $clock = Invoke-Action $Action $Point
    # The first line, timed; then everything, once it has stopped coming.
    $ms = -1
    while ($clock.ElapsedMilliseconds -lt 1000) {
        if ((Get-Events).Count -gt $before) { $ms = [int]$clock.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 5
    }
    Start-Sleep -Milliseconds 400
    $all = Get-Events
    $new = if ($all.Count -gt $before) { @($all[$before..($all.Count - 1)]) } else { @() }
    # The text box's lines apart from the mouse's.
    $keyboard = @($new | Where-Object { $_ -match '^(focus|blur|inactive) ' })
    $lines = @($new | Where-Object { $_ -notmatch '^(focus|blur|inactive) ' })
    $log = Read-LogSince $offset

    $problems = @()
    if ($Hover -and -not $took) { $problems += 'the window never took the pointer on its surface (the hover did not start)' }
    $problems += @(Get-Problems $Action $lines $Point)
    if ($Action -eq 'left' -and $ms -gt $withinMs) { $problems += "the press reached the window behind after $ms ms (limit $withinMs)" }
    if ($Hover -and $took -and $log -notmatch 'island: lets the pointer through') { $problems += 'the log has no "lets the pointer through"' }
    if ($Hover -and $took -and $log -notmatch 'island: hook installed') { $problems += 'the log has no "hook installed"' }
    if ($Hover -and $took -and $log -notmatch 'island: hook removed') { $problems += 'the mouse hook was still in after the window let go' }
    if ($log -match 'the guard window caught the pointer') { $problems += 'the guard window caught the pointer: the mouse hook was not first' }
    if ($keyboard.Count) { $problems += "the text box behind lost the keyboard ($(@($keyboard | ForEach-Object { ($_ -split ' ')[0] }) -join ', '))" }
    Add-Check $Case $Point.Name $Action $problems $lines $ms
}

function Test-Points([string]$Case, $Set, $Points, [bool]$Hover = $true, [int]$RestMs = 500) {
    foreach ($point in $Points) {
        foreach ($action in $actions) { Test-Point $Case $Set $point $action $Hover $RestMs }
    }
}

# The points of the surface as it is while hovered: the hover level's, if
# the page opens it, read after a hover of its own.
function Get-HoveredPoints([long]$LogStart) {
    $compact = Get-Points (Get-Surface $LogStart)
    Move-Pointer $compact.AwayX $compact.AwayY
    Start-Sleep -Milliseconds 350
    Send-PointerTo ($compact.HoverX - 4) $compact.HoverY
    Start-Sleep -Milliseconds 50
    Send-PointerTo $compact.HoverX $compact.HoverY
    Start-Sleep -Milliseconds 1200
    $set = Get-Points (Get-Surface $LogStart)
    Move-Pointer $set.AwayX $set.AwayY
    Start-Sleep -Milliseconds 800
    return $set
}

$dock = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$calendar = Join-Path $script:DataDir 'calendar.json'
$unapplied = 0
try {
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $installed = Find-InstalledDock
    Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | ForEach-Object { Start-Process -FilePath $installed -ArgumentList '--quit' -Wait }
    if ($Gap) {
        # The calendar the dock reads at start: this branch's own file.
        $ref = if ($env:GITHUB_HEAD_REF) { $env:GITHUB_HEAD_REF } else { $env:GITHUB_REF_NAME }
        New-Item -ItemType Directory -Force -Path $script:DataDir | Out-Null
        @{ link = "https://raw.githubusercontent.com/$($env:GITHUB_REPOSITORY)/$ref/scripts/ci/half-hourly.ics" } | ConvertTo-Json -Compress | Set-Content $calendar
    }

    foreach ($percent in $Scales) {
        $script:percent = $percent
        Set-DisplayScale $percent
        Start-Sleep -Seconds 2
        Remove-Item $eventLog -ErrorAction SilentlyContinue
        $process = $null
        $backdrop = $null
        try {
            $backdrop = Start-Backdrop '#303A50' -EventLog $eventLog
            $logStart = Get-LogLength
            $started = Start-Dock $dock 'renderer-limit,quiet-auto,recycle-now,island-hang'
            $process = $started.Process
            Start-Sleep -Seconds 6
            Send-Bench 'KaleoBench.QuietAuto.On'
            Wait-Until -TimeoutMs 30000 -What 'the Island showing Do Not Disturb' -Condition { Test-IslandShown } | Out-Null
            # The scale the Island really has, which Windows may have
            # refused to change.
            $dpi = [KaleoCi.Native]::GetDpiForWindow((Get-Island))
            if ([math]::Round($dpi * 100 / 96) -ne $percent) {
                Note "$percent% not applied: the Island is at $([math]::Round($dpi * 100 / 96))%, so nothing at this scale is judged"
                $unapplied++
                continue
            }
            # The backdrop in front, its text box with the keyboard: one
            # click on it, well away from the Island and the box.
            Send-Click ([int]([KaleoCi.Native]::GetSystemMetrics(0) * 0.75)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) * 0.6))
            $typing = $true
            try {
                Wait-Until -TimeoutMs 5000 -What 'the text box with the keyboard' -Condition {
                    $focus = @(Get-Events | Where-Object { $_ -match '^(focus|blur|inactive) ' })
                    $focus.Count -gt 0 -and $focus[-1] -match '^focus '
                } | Out-Null
            } catch { $typing = $false }
            if (-not $typing) { $failures.Add("$percent%: the backdrop's text box never had the keyboard, so keeping it could not be judged") }
            Start-Sleep -Milliseconds 300
            if ($Gap) {
                Wait-Until -TimeoutMs 60000 -What 'two capsules (Do Not Disturb and the next event)' -Condition {
                    $surface = Get-Surface $logStart
                    $null -ne $surface -and $surface.Spans.Count -eq 2
                } | Out-Null
            } else {
                Wait-Until -TimeoutMs 30000 -What 'the surface in the log' -Condition { $null -ne (Get-Surface $logStart) } | Out-Null
            }
            Start-Sleep -Seconds 2

            if ($Gap) {
                $set = Get-GapPoints (Get-Surface $logStart)
                Note "$percent%: the gap is $($set.GapPx) px wide, its middle at $($set.Points[0].X),$($set.Points[0].Y)."
                Test-Point 'gap at rest' $set $set.Points[0] 'left' $false
                Test-Points 'gap, page alive' $set $set.Points $true 0
                Start-Sleep -Seconds 1
                $hang = [Diagnostics.Stopwatch]::StartNew()
                Send-Bench 'KaleoBenchIslandHang'
                Start-Sleep -Seconds 1
                Test-Points 'gap, page hung' $set $set.Points $true 0
                if ($hang.ElapsedMilliseconds -gt 28000) { $failures.Add("$percent% gap, page hung: the checks ran past the hang") }
                while ($hang.ElapsedMilliseconds -lt 32000) { Start-Sleep -Milliseconds 200 }
                if ($process.HasExited) { $failures.Add("$percent%: the dock exited") }
                continue
            }

            $compact = Get-Points (Get-Surface $logStart)
            Test-Point 'at rest' $compact $compact.Points[0] 'left' $false

            # Page alive: the hover level opens, and the points are its.
            $hovered = Get-HoveredPoints $logStart
            Note "$percent%: the hovered surface is $($hovered.Points[0].X + $outside) to $($hovered.Points[1].X - $outside) across; the points are $outside px outside it."
            Test-Points 'page alive' $hovered $hovered.Points

            # Page hung: its script runs a loop for half a minute. The
            # surface stays as it was drawn last, the compact one.
            Start-Sleep -Seconds 2
            $compact = Get-Points (Get-Surface $logStart)
            $hang = [Diagnostics.Stopwatch]::StartNew()
            Send-Bench 'KaleoBenchIslandHang'
            Start-Sleep -Seconds 1
            Test-Points 'page hung' $compact @($compact.Points[0], $compact.Points[7])
            if ($hang.ElapsedMilliseconds -gt 28000) { $failures.Add("$percent% page hung: the checks ran past the hang") }
            while ($hang.ElapsedMilliseconds -lt 32000) { Start-Sleep -Milliseconds 200 }
            Start-Sleep -Seconds 2

            # A recycle: the page goes blank and loads again. While it is
            # gone the Island draws nothing, so a click where its surface
            # was lands behind.
            $compact = Get-Points (Get-Surface $logStart)
            Move-Pointer $compact.AwayX $compact.AwayY
            $offset = Get-LogLength
            Send-Bench 'KaleoBenchRecycle'
            try {
                Wait-Until -TimeoutMs 30000 -What 'the Island hidden by the recycle' -Condition {
                    (Read-LogSince $offset) -match 'island: hidden'
                } | Out-Null
                $where = [pscustomobject]@{ Name = 'where the surface was'; X = $compact.HoverX; Y = $compact.HoverY; Dx = 0.0; Dy = 1.0 }
                Test-Point 'page gone' $compact $where 'left' $false
                Wait-Until -TimeoutMs 30000 -What "the recycle's log line" -Condition {
                    (Read-LogSince $offset) -match 'memory: (recycled page process|recycle skipped)'
                } | Out-Null
                if ((Read-LogSince $offset) -notmatch 'memory: recycled page process') { throw 'the recycle was skipped' }
            } finally {
                Send-Bench 'KaleoBenchUnlock'
            }
            Wait-Until -TimeoutMs 30000 -What 'the Island back after the recycle' -Condition {
                (Test-IslandShown) -and ((Read-LogSince $offset) -match 'island: shown')
            } | Out-Null
            Wait-Until -TimeoutMs 30000 -What 'the surface in the log again' -Condition { $null -ne (Get-Surface $offset) } | Out-Null
            Start-Sleep -Seconds 2
            $again = Get-Points (Get-Surface $offset)
            Test-Points 'after the recycle' $again @($again.Points[1])

            if ($process.HasExited) { $failures.Add("$percent%: the dock exited") }
        } finally {
            # The hook is never left in: as many out as in.
            Move-Pointer 5 ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2))
            Start-Sleep -Seconds 1
            $whole = Read-LogSince $logStart
            $in = ([regex]::Matches($whole, 'island: hook (installed|put back)')).Count
            $out = ([regex]::Matches($whole, 'island: hook removed')).Count
            # A hook put back replaces one that was in: it is not one more.
            $in -= ([regex]::Matches($whole, 'island: hook put back')).Count
            if ($in -ne $out) { $failures.Add("$percent%: the mouse hook was installed $in times and removed $out times") }
            Note "$percent%: the mouse hook was installed $in times and removed $out times."
            try { Send-Bench 'KaleoBench.QuietAuto.Off' } catch { Write-Host 'Do Not Disturb was not switched back by cue; the exit puts it back.' }
            Start-Sleep -Seconds 2
            if ($null -ne $process -and -not $process.HasExited) { Stop-Dock $dock $process }
            if ($null -ne $backdrop) { Stop-Process -Id $backdrop.Id -Force -ErrorAction SilentlyContinue }
        }
    }
} catch {
    $failures.Add("stopped: $($_.Exception.Message)")
    Note "Stopped: $($_.Exception.Message)"
} finally {
    Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | ForEach-Object { Start-Process -FilePath $_.Path -ArgumentList '--quit' -Wait }
    Set-DisplayScale 100
    if ($Gap) { Remove-Item $calendar -ErrorAction SilentlyContinue }
}

# How many checks each case and thing passed, per scale.
$rows = @($checks | Group-Object Scale, Case, Action | ForEach-Object {
        $ok = @($_.Group | Where-Object { $_.Result -eq 'ok' }).Count
        [pscustomobject]@{
            Scale = "$($_.Group[0].Scale)%"; Case = $_.Group[0].Case; Action = $_.Group[0].Action
            Passed = "$ok of $($_.Count)"; Got = $_.Group[0].Got
        }
    })
$rows | Format-Table -AutoSize -Wrap | Out-String | Write-Host

$judged = $Scales.Count - $unapplied
# Per scale: at rest 1, page alive 8 x 5, page hung 2 x 5, page gone 1,
# after the recycle 1 x 5. In the gap: at rest 1, alive 5, hung 5.
$each = if ($Gap) { 11 } else { 57 }
$verdict = if ($failures.Count) {
    "FAIL: $($failures.Count) of $($checks.Count) checks: $(@($failures | Select-Object -First 12) -join ' | ')"
} elseif ($judged -eq 0) {
    'FAIL: no display scale could be set, so nothing was judged'
} elseif ($checks.Count -ne $each * $judged) {
    "FAIL: $($checks.Count) checks ran, not $($each * $judged)"
} else {
    "PASS: $($checks.Count) checks at $judged display scale(s): whatever the mouse did $outside px beside the Island's surface reached the window behind as it was done, with the page alive, hung, gone and reloaded"
}
Note $verdict

$table = @('| Scale | Case | Thing | Passed | The window behind got |', '|---|---|---|---|---|')
$table += $rows | ForEach-Object { "| $($_.Scale) | $($_.Case) | $($_.Action) | $($_.Passed) | $($_.Got) |" }
if ($env:GITHUB_STEP_SUMMARY) {
    @("### The Island's pointer$(if ($Gap) { ', the gap of a split' })", '', ($table -join "`n"), '', $verdict, '') | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
$checks | ConvertTo-Json | Set-Content (Join-Path $OutDir 'island-pointer.json')
$summary | Set-Content (Join-Path $OutDir 'island-pointer.txt')
if ($verdict.StartsWith('FAIL')) { exit 1 }
