# KD-419 (docs/island-and-music.md): the Island steps aside for windows.
# Until now it lay on top of every window for as long as anything was
# live, and took the clicks where it was: a title bar, a browser's tabs.
#
# With "Island" on Automatic (the default) and a window under it, it stays
# away and comes only when something calls it, for a few seconds, or when
# the user brings it. This check uses the test build's own timer cues, one
# for a timer of a minute and one for a long one:
#
# 1. A window in full size in front, a timer starts: the Island is there
#    within 200 ms of the ask and away again after 4 s.
# 2. Then a double-click on the title bar where the Island was reaches the
#    window: it leaves full size.
# 3. The pointer crosses the top edge without resting: nothing comes.
#    b. It goes there and presses at once, twice: the window has the
#    double-click (it leaves full size), and no Island comes for as long as
#    the pointer stays.
# 4. It rests there 250 ms: the Island comes, and goes 300 ms after the
#    pointer has left.
# 5. The window goes away: the Island is back at once, and stays.
# 6. The window is back: the Island steps aside again.
# 7. From 10 s before the timer's end it is there again.
# 8. A window moved under it and away ten times, filmed (Watch.cs, the
#    glitch watcher's recorder, every frame Windows composes): the Island
#    goes or comes once each time, and nothing flickers after.
#    b. A window dragged under it by its title bar and held there: the
#    Island stays until the window is let go.
#    c. The window goes away again while the Island is on its way out: it
#    comes back whole, not cut off by the screen's edge.
#    d. Win+D lifts the desktop over the window (KD-461): nothing is under
#    the Island then, so it is back and stays; with the second Win+D the
#    window is back and it steps aside.
# 9. On Always it stays over the window; on Off it never shows; a restart
#    keeps the choice.
#    b. It comes under a pointer that already rests there: it goes after
#    4 s all the same, and does not open.
# 10. Songs, from the test player (song-player.exe, KD-420), with a window
#    in full size in front: a song starts, and the Island is there within
#    200 ms and away after 4 s; its cover comes 1.5 s later and starts no
#    new 4 s; paused and played again, it comes; ten songs in 5 s, filmed:
#    it is there in every frame until 4 s after the last.
#    b. A song and a timer, so two capsules side by side, and a window under
#    the outer end of that only: one change at most, no coming and going.
#
# On a build without the change (a6c0bf9f) 1 and 2 fail: the Island stays
# over the window while the timer runs and takes the double-click.
#
# Every other check runs with KALEO_ISLAND=always (Kaleo.ps1): they judge
# the Island where it stays. This one takes that away.
#
# A case that can't be judged here says NOT JUDGED, never ok; the last line
# counts them.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'island-aside')
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs'), (Join-Path $PSScriptRoot 'Probe.cs'), (Join-Path $PSScriptRoot 'Watch.cs')
Add-Type -Namespace KaleoCi -Name Aside -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool IsZoomed(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern bool MoveWindow(System.IntPtr hwnd, int x, int y, int w, int h, bool paint);
'@

$script:passed = 0
$script:failures = [System.Collections.Generic.List[string]]::new()
$script:notJudged = [System.Collections.Generic.List[string]]::new()
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What"; $script:passed++ } else { Write-Host "  FAIL $What"; $script:failures.Add($What) }
}
function Write-NotJudged([string]$What) {
    Write-Host "  NOT JUDGED: $What"
    $script:notJudged.Add($What)
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
function Save-Top([string]$Name) {
    # The top of the screen, where the Island is.
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $bitmap = Get-ScreenBitmap 0 0 $width 130
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
}
function Write-Shots {
    Get-ChildItem $OutDir -Filter '*.png' | Sort-Object Name | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName))
        $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) {
            Write-Host "KALEO_SHOT island-aside-$($_.BaseName) $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))"
        }
    }
}

function Send-Cue([string]$Name) {
    $script:cue = $null
    Wait-Until -TimeoutMs 5000 -What "the bench cue $Name" -Condition {
        try { $script:cue = [Threading.EventWaitHandle]::OpenExisting("Local\$Name"); $true } catch { $false }
    } | Out-Null
    try { [void]$script:cue.Set() } finally { $script:cue.Dispose() }
}

# The log's lines since $Offset that match $Pattern, each with its time.
function Get-Lines([long]$Offset, [string]$Pattern) {
    @((Read-LogSince $Offset) -split "`n" | Where-Object { $_ -match $Pattern } | ForEach-Object {
            $when = [DateTimeOffset]::MinValue
            if ($_ -match '^(\d{4}-\d\d-\d\dT[\d:.]+Z)' -and [DateTimeOffset]::TryParse($Matches[1], [ref]$when)) {
                [pscustomobject]@{ At = $when; Line = $_.Trim() }
            }
        })
}
# Waits for a line since $Offset that matches; gives it, or $null.
function Wait-Line([long]$Offset, [string]$Pattern, [int]$TimeoutMs) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.ElapsedMilliseconds -lt $TimeoutMs) {
        $found = Get-Lines $Offset $Pattern
        if ($found.Count) { return $found[0] }
        Start-Sleep -Milliseconds 25
    }
    return $null
}
function Get-Ms($From, $To) { [int][math]::Round(($To.At - $From.At).TotalMilliseconds) }

$SW_MINIMIZE = 6; $SW_MAXIMIZE = 3
function Open-Window([string]$Box = '', [string]$Color = '#18181C', [string]$Ink = '#ECECF0') {
    $arguments = @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'ColourWindow.ps1'), '-Color', $Color)
    if ($Ink) { $arguments += '-Ink', $Ink }
    if ($Box) { $arguments += '-Box', $Box }
    $window = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList $arguments
    Wait-Until -TimeoutMs 20000 -What 'the window' -Condition {
        $there = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI window')
        $there -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($there)
    } | Out-Null
    return $window
}
# The Island says which app was opened, for 2.5 s, over a window too: what a
# case waits for comes after that, or it is on the screen already.
$LAUNCH_MS = 4500
function Get-Window { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI window') }
function Close-Window($Window) {
    if ($Window -and -not $Window.HasExited) { $Window | Stop-Process -Force -ErrorAction SilentlyContinue }
    Wait-Until -TimeoutMs 8000 -What 'the window gone' -Condition { (Get-Window) -eq [IntPtr]::Zero } | Out-Null
}

function Set-Island([string]$Choice) {
    $file = Join-Path $script:DataDir 'settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    $settings.dock | Add-Member -NotePropertyName island -NotePropertyValue $Choice -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
}

# --- The film ---------------------------------------------------------------

function Get-Island { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island') }
# Films the middle of the Island's pill, 160 by 32 DIP, and says in each
# frame whether its window shows.
function New-Film([int]$Top, [int]$Max = 1500) {
    $scale = Get-DisplayScale
    $w = [int](160 * $scale); $h = [int](32 * $scale)
    $film = New-Object KaleoCi.Watch+Recorder ($middle - [int]($w / 2)), ($Top + [int](6 * $scale)), $w, $h, ([IntPtr[]]@(Get-Island)), $Max
    $film.Start()
    return $film
}
# How far two frames are apart: the mean difference of their blocks of 8 px,
# 0 to 255.
function Get-Apart($Film, $One, $Other) {
    $a = [KaleoCi.Watch]::Blocks($One.Pixels, $Film.Width, 0, 0, $Film.Width, $Film.Height, 8)
    $b = [KaleoCi.Watch]::Blocks($Other.Pixels, $Film.Width, 0, 0, $Film.Width, $Film.Height, 8)
    $sum = 0.0
    for ($i = 0; $i -lt $a.Length; $i++) { $sum += [math]::Abs($a[$i] - $b[$i]) }
    return $sum / [math]::Max(1, $a.Length)
}
function Save-Frame($Film, $Shot, [string]$Name) {
    $bitmap = New-Object Drawing.Bitmap $Film.Width, $Film.Height, ([Drawing.Imaging.PixelFormat]::Format32bppRgb)
    $box = New-Object Drawing.Rectangle 0, 0, $Film.Width, $Film.Height
    $data = $bitmap.LockBits($box, [Drawing.Imaging.ImageLockMode]::WriteOnly, $bitmap.PixelFormat)
    [Runtime.InteropServices.Marshal]::Copy($Shot.Pixels, 0, $data.Scan0, [math]::Min($Shot.Pixels.Length, $data.Stride * $Film.Height))
    $bitmap.UnlockBits($data)
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
}
# The least frames a second a film must have to say anything.
$LEAST_FPS = 15

# --- The test player (KD-420) ------------------------------------------------

function Start-Player {
    $log = Join-Path $OutDir 'player.txt'
    Remove-Item $log -ErrorAction SilentlyContinue
    $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $BenchDir 'song-player.exe'))
    $start.ArgumentList.Add($log)
    $start.RedirectStandardInput = $true
    $start.UseShellExecute = $false
    $process = [Diagnostics.Process]::Start($start)
    Wait-Until -TimeoutMs 10000 -What 'the test player' -Condition { (Test-Path $log) -and (Read-FileFrom $log 0) -match '(?m) ready\s*$' } | Out-Null
    return [pscustomobject]@{ Process = $process; Log = $log }
}
function Send-Player($Player, [string[]]$Lines) {
    foreach ($line in $Lines) { $Player.Process.StandardInput.WriteLine($line) }
    $Player.Process.StandardInput.Flush()
}
function Stop-Player($Player) {
    try { Send-Player $Player 'quit' } catch { }
    if (-not $Player.Process.WaitForExit(3000)) { $Player.Process.Kill() }
}
# When the player last did $Words, or $null.
function Get-Played($Player, [string]$Words) {
    $found = $null
    foreach ($line in ((Read-FileFrom $Player.Log 0) -split "`r?`n")) {
        if ($line -match "^(\d+) $Words\s*$") { $found = [pscustomobject]@{ At = [DateTimeOffset]::FromUnixTimeMilliseconds([long]$Matches[1]) } }
    }
    return $found
}

# Names no other variable has in any case: PowerShell takes `$SHOWN` and
# `$shown` for one, and the first run of this check (job 160662463750)
# looked for its own last answer instead of these words from then on.
$CAME_LINE = 'INFO island: shown'
$WENT_LINE = 'INFO island: hidden'
$dock = try { Find-InstalledDock } catch { Install-Dock $Installer }
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$settingsFile = Join-Path $script:DataDir 'settings.json'
$wasSettings = if (Test-Path $settingsFile) { Get-Content $settingsFile -Raw } else { $null }
$wasForced = $env:KALEO_ISLAND
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
$width = [KaleoCi.Native]::GetSystemMetrics(0)
$middle = [int]($width / 2)
$run = $null
$window = $null
$player = $null
$began = Get-LogLength
try {
    if ($null -eq $wasSettings) {
        # A first start writes the settings.
        $run = Start-Dock $dock
        Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
        Stop-Dock $dock $run.Process
        $run = $null
        $wasSettings = Get-Content $settingsFile -Raw
    }
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Send-PointerTo 100 300
    $run = Start-Dock $bench 'renderer-limit,island-timer-cue'
    Start-Sleep -Seconds 3

    Write-Host '== 1. A window in full size in front, a timer starts'
    $window = Open-Window
    Start-Sleep -Milliseconds $LAUNCH_MS
    $at = Get-LogLength
    # A build from before this check has only the long timer's cue: it is
    # judged with that one, and its end is never seen.
    $short = $true
    try { [Threading.EventWaitHandle]::OpenExisting('Local\KaleoBench.IslandShortTimer').Dispose() } catch { $short = $false }
    Send-Cue $(if ($short) { 'KaleoBench.IslandShortTimer' } else { 'KaleoBench.IslandTimer' })
    $asked = Wait-Line $at "bench: the Island's timer is asked for" 5000
    $shown = Wait-Line $at $CAME_LINE 5000
    if ($null -eq $asked -or $null -eq $shown) {
        Assert $false "the Island comes for a timer that starts under a window (asked: $($null -ne $asked), shown: $($null -ne $shown))"
    } else {
        $ms = Get-Ms $asked $shown
        Assert ($ms -le 200) "the Island is there $ms ms after the timer was asked for (200 at most)"
        Start-Sleep -Milliseconds 600
        Save-Top '1-a-called-by-a-timer'
        $surface = Get-Lines $at 'island: surface spans='
        $pillTop = if ($surface.Count -and $surface[-1].Line -match 'top=(\d+)') { [int]$Matches[1] } else { $null }
        $hidden = Wait-Line $at $WENT_LINE 9000
        if ($null -eq $hidden) {
            Assert $false 'the Island steps aside again 4 s after it came (it is still there after 9 s)'
        } else {
            $stayed = Get-Ms $shown $hidden
            Assert ($stayed -ge 3800 -and $stayed -le 4700) "the Island was there for $stayed ms (4 s, and 200 ms to fade)"
        }
        Start-Sleep -Milliseconds 300
        Save-Top '1-b-stepped-aside'
        $watching = Get-Lines $at 'island: (watching for a window under it covered=true|a window under it covered=true)'
        Assert ($watching.Count -ge 1) 'the log says a window is under the Island'

        Write-Host '== 2. A double-click on the title bar where the Island was'
        # A window in full size has its frame off the screen: its title bar
        # is the caption's height from the screen's top. The Island's pill
        # begins a little above its lower edge.
        $titleBar = [KaleoCi.Native]::GetSystemMetrics(4)
        $y = if ($null -ne $pillTop) { $pillTop + 3 } else { 19 }
        if ($null -eq $pillTop -or $y -ge $titleBar) {
            Write-NotJudged "KD-419, lane 4, the next run of this job: a click on the title bar under the Island: the Island's top is '$pillTop' and the title bar ends at $titleBar, so no point is in both"
        } else {
            $hwnd = Get-Window
            Assert ([KaleoCi.Aside]::IsZoomed($hwnd)) 'the window is in full size before the double-click'
            Send-PointerTo $middle $y
            Start-Sleep -Milliseconds 120
            Send-Click $middle $y
            Start-Sleep -Milliseconds 70
            Send-Click $middle $y
            $left = $false
            try { $left = Wait-Until -TimeoutMs 3000 -What 'the window out of full size' -Condition { -not [KaleoCi.Aside]::IsZoomed($hwnd) } } catch { }
            Assert $left "a double-click at $middle,$y, on the title bar where the Island was, reached the window: it left full size"
            Save-Top '2-after-the-double-click'
            [void][KaleoCi.Native]::ShowWindow($hwnd, $SW_MAXIMIZE)
            Send-PointerTo 100 300
            Start-Sleep -Milliseconds 1200
        }

        Write-Host '== 3. The pointer crosses the top edge without resting'
        $at3 = Get-LogLength
        Send-PointerTo $middle 60
        Start-Sleep -Milliseconds 40
        Send-PointerTo $middle 0
        Start-Sleep -Milliseconds 60
        Send-PointerTo $middle 80
        Start-Sleep -Milliseconds 40
        Send-PointerTo 100 300
        Start-Sleep -Milliseconds 900
        Assert ((Get-Lines $at3 $CAME_LINE).Count -eq 0) 'the Island did not come for a pointer that only crossed the top edge'

        Write-Host '== 3b. The pointer goes to the top edge and presses at once'
        $hwnd = Get-Window
        if (-not [KaleoCi.Aside]::IsZoomed($hwnd)) { [void][KaleoCi.Native]::ShowWindow($hwnd, $SW_MAXIMIZE); Start-Sleep -Milliseconds 1200 }
        $at3b = Get-LogLength
        Send-PointerTo $middle 60
        Start-Sleep -Milliseconds 40
        Send-PointerTo $middle 0
        Start-Sleep -Milliseconds 40
        Send-Click $middle 0
        Start-Sleep -Milliseconds 70
        Send-Click $middle 0
        $left = $false
        try { $left = Wait-Until -TimeoutMs 3000 -What 'the window out of full size' -Condition { -not [KaleoCi.Aside]::IsZoomed($hwnd) } } catch { }
        Assert $left 'a double-click at the very top of the screen, 40 ms after the pointer came there, reached the window: it left full size'
        # Out of full size the window may no longer be under the Island,
        # which then comes, and rightly. So "no Island comes" is judged by
        # one press, which leaves the window as it is.
        [void][KaleoCi.Native]::ShowWindow($hwnd, $SW_MAXIMIZE)
        Send-PointerTo 100 300
        Start-Sleep -Milliseconds 1800
        $at3c = Get-LogLength
        Send-PointerTo $middle 60
        Start-Sleep -Milliseconds 40
        Send-PointerTo $middle 0
        Start-Sleep -Milliseconds 40
        Send-Click $middle 0
        Start-Sleep -Milliseconds 2000
        Assert ((Get-Lines $at3c $CAME_LINE).Count -eq 0) 'after a press at the top edge no Island comes for as long as the pointer stays there (2 s)'
        Save-Top '3b-pressed-at-the-top-edge'
        Send-PointerTo 100 300
        # Looked at once a second after a press: then the strip is back.
        Start-Sleep -Milliseconds 1500

        Write-Host '== 4. The pointer rests at the top edge'
        $at4 = Get-LogLength
        $rested = [DateTimeOffset]::UtcNow
        Send-PointerTo $middle 0
        $came = Wait-Line $at4 $CAME_LINE 3000
        if ($null -eq $came) {
            Assert $false 'the Island comes when the pointer rests at the top edge'
        } else {
            $ms = [int]($came.At - $rested).TotalMilliseconds
            Assert ($ms -ge 230 -and $ms -le 700) "the Island came $ms ms after the pointer came to rest at the top edge (250, then its look)"
            Start-Sleep -Milliseconds 500
            Save-Top '4-brought-by-the-top-edge'
            $at4b = Get-LogLength
            $leftAt = [DateTimeOffset]::UtcNow
            Send-PointerTo 100 300
            $went = Wait-Line $at4b $WENT_LINE 4000
            if ($null -eq $went) {
                Assert $false 'the Island goes when the pointer has left the top edge'
            } else {
                $ms = [int]($went.At - $leftAt).TotalMilliseconds
                Assert ($ms -ge 280 -and $ms -le 1000) "the Island went $ms ms after the pointer left (300, and 200 to fade)"
            }
        }

        Write-Host '== 5. The window goes away'
        $at5 = Get-LogLength
        $gone = [DateTimeOffset]::UtcNow
        [void][KaleoCi.Native]::ShowWindow((Get-Window), $SW_MINIMIZE)
        $back = Wait-Line $at5 $CAME_LINE 4000
        if ($null -eq $back) {
            Assert $false 'the Island is back when the window has gone'
        } else {
            $ms = [int]($back.At - $gone).TotalMilliseconds
            Assert ($ms -le 1200) "the Island was back $ms ms after the window was minimised"
            Start-Sleep -Seconds 5
            Assert ((Get-Lines $at5 $WENT_LINE).Count -eq 0) 'with nothing under it the Island stays, as it always did'
            Save-Top '5-nothing-under-it'
        }

        Write-Host '== 6. The window is back'
        $at6 = Get-LogLength
        [void][KaleoCi.Native]::ShowWindow((Get-Window), $SW_MAXIMIZE)
        $aside = Wait-Line $at6 $WENT_LINE 4000
        Assert ($null -ne $aside) 'the Island steps aside when the window is back'

        Write-Host "== 7. The timer's last 10 s"
        # The timer runs a minute from when it was asked for.
        $at7 = Get-LogLength
        $spent = [int]([DateTimeOffset]::UtcNow - $asked.At).TotalSeconds
        $last = if ($short -and $spent -lt 48) { Wait-Line $at7 $CAME_LINE 60000 } else { $null }
        if ($short -and $spent -ge 48) {
            Write-NotJudged "KD-419, lane 4, the next run of this job: the timer's last 10 s: the cases before it took $spent s, and it was already due"
        } elseif (-not $short) {
            Write-NotJudged "KD-419, lane 4, the next run of this job: the timer's last 10 s: this build has no cue for a timer of a minute"
        } elseif ($null -eq $last) {
            Assert $false "the Island comes back for the timer's last 10 s"
        } else {
            $s = [math]::Round(($last.At - $asked.At).TotalSeconds, 1)
            Assert ($s -ge 49 -and $s -le 52.5) "the Island came back $s s after the minute's timer was asked for (50, and what a hidden page's clock adds)"
            Save-Top '7-the-last-ten-seconds'
        }
        # The timer ends, "Timer done" passes, and nothing is live.
        if ($short) { Start-Sleep -Seconds 14 }
    }

    Write-Host '== 8. A window moved under it and away, ten times, filmed'
    Close-Window $window
    $window = $null
    # A timer that runs is left alone, so the long one starts only once the
    # minute's is over and its "Timer done" has passed.
    if ($short -and $null -ne $asked) {
        $left = 74 - ([DateTimeOffset]::UtcNow - $asked.At).TotalSeconds
        if ($left -gt 0) { Start-Sleep -Milliseconds ([int]($left * 1000)) }
    }
    Send-Cue 'KaleoBench.IslandTimer'
    Start-Sleep -Seconds 6
    # One flat colour, so that anything of the Island over it is seen.
    $window = Open-Window '20,360,520,320' '#7A8896' ''
    Start-Sleep -Milliseconds $LAUNCH_MS
    Save-Top '8-a-before-the-moves'
    $hwnd = Get-Window
    $rows = Get-Lines 0 'island: surface spans='
    $pillTop = if ($rows.Count -and $rows[-1].Line -match 'top=(\d+)') { [int]$Matches[1] } else { 16 }
    $slow = 0; $wrong = 0; $flickers = 0
    foreach ($n in 1..10) {
        foreach ($way in 'under', 'away') {
            $from = Get-LogLength
            $film = New-Film $pillTop 400
            Start-Sleep -Milliseconds 120
            if ($way -eq 'under') { [void][KaleoCi.Aside]::MoveWindow($hwnd, $middle - 260, 0, 520, 320, $true) }
            else { [void][KaleoCi.Aside]::MoveWindow($hwnd, 20, 360, 520, 320, $true) }
            $word = Wait-Line $from $(if ($way -eq 'under') { $WENT_LINE } else { $CAME_LINE }) 3000
            Start-Sleep -Milliseconds 900
            $frames = $film.Finish()
            $rate = $film.Rate()
            if ($rate -lt $LEAST_FPS) { $slow++ }
            if ($null -eq $word) { $wrong++; Write-Host "  move ${n}, ${way}: no word of it in 3 s" }
            # Its window goes, or comes, once.
            $turns = 0
            for ($i = 1; $i -lt $frames.Count; $i++) { if ($frames[$i].Shown[0] -ne $frames[$i - 1].Shown[0]) { $turns++ } }
            $end = $frames[$frames.Count - 1]
            $right = $end.Shown[0] -eq ($way -eq 'away')
            # And in the film's last 400 ms every frame is as the last one:
            # exactly, over the bare window; but for the timer's own digits,
            # which change once a second, with the Island there.
            $still = if ($way -eq 'under') { 3 } else { 12 }
            $restless = 0.0
            foreach ($shot in $frames) { if ($shot.At -ge $end.At - 400) { $restless = [math]::Max($restless, (Get-Apart $film $shot $end)) } }
            if ($turns -ne 1 -or -not $right -or $restless -gt $still) {
                $flickers++
                Write-Host "  move ${n}, ${way}: its window turned $turns time(s), it ends $(if ($end.Shown[0]) { 'shown' } else { 'hidden' }), the last 400 ms differ by $([math]::Round($restless, 1))"
                if ($flickers -le 2) { Save-Frame $film $end "8-flicker-$n-$way" }
            }
            $film.Dispose()
        }
    }
    Assert ($wrong -eq 0) "ten times under it and away: the Island stepped aside and came back each time ($wrong missed)"
    if ($slow -gt 4) {
        Write-NotJudged "KD-419, lane 4, the next run of this job: no flicker: $slow of the 20 films have fewer than $LEAST_FPS frames a second"
    } else {
        Assert ($flickers -eq 0) "filmed: in each of the 20 moves its window went or came once, and nothing changed after ($flickers did otherwise)"
    }

    Write-Host '== 8c. Called back while it is on its way out'
    $mid = 0; $cut = 0; $faint = 0
    foreach ($wait in 40, 70, 100, 130, 100) {
        $from = Get-LogLength
        $film = New-Film $pillTop 600
        Start-Sleep -Milliseconds 150
        [void][KaleoCi.Aside]::MoveWindow($hwnd, $middle - 260, 0, 520, 320, $true)
        $word = Wait-Line $from 'island: a window under it covered=true' 3000
        if ($null -eq $word) { $film.Dispose(); Write-Host "  after ${wait} ms: no word of the window in 3 s"; continue }
        $left = $wait - [int]([DateTimeOffset]::UtcNow - $word.At).TotalMilliseconds
        if ($left -gt 0) { Start-Sleep -Milliseconds $left }
        [void][KaleoCi.Aside]::MoveWindow($hwnd, 20, 360, 520, 320, $true)
        Start-Sleep -Milliseconds 1800
        $frames = $film.Finish()
        # On its way all the time: its window was never hidden.
        $gone = (Get-Lines $from $WENT_LINE).Count -gt 0
        $most = 0.0
        foreach ($shot in $frames) { $most = [math]::Max($most, (Get-Apart $film $shot $frames[0])) }
        $end = Get-Apart $film $frames[$frames.Count - 1] $frames[0]
        Write-Host "  after ${wait} ms: $(if ($gone) { 'it was away already' } else { 'it was on its way' }); it differs by $([math]::Round($end, 1)) at the end, by $([math]::Round($most, 1)) at most"
        if (-not $gone) {
            if ($most -lt 15) { $faint++ }
            else {
                $mid++
                if ($end -gt 0.35 * $most) { $cut++; Save-Frame $film $frames[$frames.Count - 1] "8c-cut-off-$wait"; Save-Top "8c-cut-off-$wait-top" }
            }
        }
        $film.Dispose()
    }
    Save-Top '8c-called-back'
    if ($mid -eq 0) {
        Write-NotJudged "KD-419, lane 4, the next run of this job: called back while on its way out: in none of 5 tries was it caught there and seen ($faint too faint to tell)"
    } else {
        Assert ($cut -eq 0) "called back while on its way out, it stands whole again at rest ($mid tries caught it there, $cut left it otherwise)"
        $rows = Get-Lines 0 'island: surface spans='
        $top = if ($rows[-1].Line -match 'top=(\d+)') { [int]$Matches[1] } else { -1 }
        Assert ($top -eq $pillTop) "and takes the pointer where it did ($top px from the top, $pillTop before)"
    }

    Write-Host '== 8b. A window dragged under it and held there'
    $at8 = Get-LogLength
    # The runner drags an outline and moves the window only as it is let go
    # (run 51976023189). A PC as Windows sets it up moves the window itself:
    # so for this one drag, saved nowhere, and put back.
    $whole = 0
    [void][KaleoCi.Native]::SpiInt(0x26, 0, [ref]$whole, 0) # SPI_GETDRAGFULLWINDOWS
    [void][KaleoCi.Native]::SpiSet(0x25, 1, [IntPtr]::Zero, 0) # SPI_SETDRAGFULLWINDOWS
    # By its title bar, with the mouse, as a user does.
    Send-PointerTo 280 372
    Start-Sleep -Milliseconds 200
    [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    try {
        foreach ($step in 1..20) {
            Send-PointerTo ([int](280 + ($middle - 280) * $step / 20)) ([int](372 - 360 * $step / 20))
            Start-Sleep -Milliseconds 25
        }
        Start-Sleep -Milliseconds 1200
        $rect = Get-WindowRect $hwnd
        $under = $rect.Top -lt ($pillTop + 40) -and $rect.Left -lt $middle -and $rect.Right -gt $middle
        $early = Get-Lines $at8 $WENT_LINE
        Save-Top '8b-held-under-it'
    } finally {
        [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        [void][KaleoCi.Native]::SpiSet(0x25, [uint32]$whole, [IntPtr]::Zero, 0)
    }
    if (-not $under) {
        Write-NotJudged "KD-419, lane 4, the next run of this job: a window held under the Island: the drag did not bring the window there (it is at $($rect.Left),$($rect.Top)-$($rect.Right),$($rect.Bottom))"
    } else {
        Assert ($early.Count -eq 0) 'while the window is held under it the Island stays'
        Assert ($null -ne (Wait-Line $at8 $WENT_LINE 2500)) 'let go, the Island steps aside'
    }
    Close-Window $window
    $window = $null

    Write-Host '== 8d. Win+D: the desktop comes over the window, and goes again'
    function Send-WinD {
        foreach ($key in @(0x5B, 1), @(0x44, 0)) { [KaleoCi.Aside]::keybd_event($key[0], 0, $key[1], [UIntPtr]::Zero) }
        Start-Sleep -Milliseconds 30
        foreach ($key in @(0x44, 2), @(0x5B, 3)) { [KaleoCi.Aside]::keybd_event($key[0], 0, $key[1], [UIntPtr]::Zero) }
    }
    Send-PointerTo 100 300
    Start-Sleep -Seconds 2
    $at8d = Get-LogLength
    $window = Open-Window
    if ($null -eq (Wait-Line $at8d $WENT_LINE 6000)) {
        Assert $false 'Win+D: the Island steps aside for the window first'
    } else {
        Start-Sleep -Seconds 1
        $at8d = Get-LogLength
        Send-WinD
        $back = Wait-Line $at8d $CAME_LINE 3000
        Start-Sleep -Seconds 6
        Save-Top '8d-a-the-desktop-shown'
        if ([KaleoCi.Native]::IsIconic((Get-Window))) {
            Write-NotJudged 'KD-461, lane 2, real PC list: Win+D over a window that keeps its place under the desktop: here Win+D minimised it, so this says nothing of that one'
        }
        Assert ($null -ne $back -and (Get-Lines $at8d $WENT_LINE).Count -eq 0) 'Win+D: with the desktop over the window the Island is back, and stays'
        $at8d = Get-LogLength
        Send-WinD
        Assert ($null -ne (Wait-Line $at8d $WENT_LINE 4000)) 'Win+D again: with the window back the Island steps aside'
        Save-Top '8d-b-the-window-back'
    }
    Close-Window $window
    $window = $null
    Stop-Dock $bench $run.Process
    $run = $null

    Write-Host '== 9. Always, Off, and a restart'
    Set-Island 'always'
    $at9 = Get-LogLength
    $run = Start-Dock $bench 'renderer-limit,island-timer-cue'
    Start-Sleep -Seconds 3
    $window = Open-Window
    Start-Sleep -Milliseconds $LAUNCH_MS
    Send-Cue 'KaleoBench.IslandTimer'
    $shown = Wait-Line $at9 $CAME_LINE 5000
    Start-Sleep -Seconds 7
    Assert ($null -ne $shown -and (Get-Lines $at9 $WENT_LINE).Count -eq 0) 'on Always the Island stays over the window'
    Save-Top '9-a-always'
    Stop-Dock $bench $run.Process
    $run = $null
    Set-Island 'off'
    foreach ($start in 1, 2) {
        $at9 = Get-LogLength
        $run = Start-Dock $bench 'renderer-limit,island-timer-cue'
        Start-Sleep -Seconds 3
        Send-Cue 'KaleoBench.IslandTimer'
        Start-Sleep -Seconds 5
        Assert ((Get-Lines $at9 $CAME_LINE).Count -eq 0) "on Off the Island never shows (start $start)"
        Stop-Dock $bench $run.Process
        $run = $null
        $kept = (Get-Content $settingsFile -Raw | ConvertFrom-Json).dock.island
        Assert ($kept -eq 'off') "the choice is still Off in the settings after start $start (it says '$kept')"
    }
    Save-Top '9-b-off'

    Write-Host '== 9b. It comes under a pointer that rests there'
    # Called by a song: the three hours' timer of the case before still runs
    # (the page keeps it over a restart), and it starts only once.
    $player9 = Join-Path $BenchDir 'song-player.exe'
    if (-not (Test-Path $player9)) {
        Write-NotJudged 'KD-419, lane 4, the first run on a branch that also has KD-420: the Island comes under a pointer that rests there: this build has no song-player.exe'
    } else {
        Set-Island 'automatic'
        $run = Start-Dock $bench 'renderer-limit,island-timer-cue'
        Start-Sleep -Seconds 4
        $player = Start-Player
        Send-Player $player @('open', 'at 0 200000')
        # The player's own "opened just now" is over before the song comes.
        Start-Sleep -Milliseconds $LAUNCH_MS
        Send-PointerTo $middle ($pillTop + 22)
        Start-Sleep -Milliseconds 2000
        $at9b = Get-LogLength
        Send-Player $player @('logo 1')
        $shown = Wait-Line $at9b $CAME_LINE 5000
        if ($null -eq $shown) {
            Assert $false 'the Island comes for a song with the pointer where it comes'
            Save-Top '9b-under-the-pointer'
        } else {
            Start-Sleep -Milliseconds 2500
            Save-Top '9b-under-the-pointer'
            $hidden = Wait-Line $at9b $WENT_LINE 9000
            $stayed = if ($null -ne $hidden) { Get-Ms $shown $hidden } else { -1 }
            Assert ($stayed -ge 3800 -and $stayed -le 4700) "a pointer that rests where it comes does not hold it: there for $stayed ms (-1: it never went)"
            $low = @(Get-Lines $at9b 'island: surface spans=' | ForEach-Object { if ($_.Line -match 'bottom=(\d+)') { [int]$Matches[1] } })
            $most = ($low | Measure-Object -Maximum).Maximum
            $scale = Get-DisplayScale
            Assert ($low.Count -gt 0 -and $most -le $pillTop + 46 * $scale) "nor does it open (its lower edge at $most, 44 high from $pillTop)"
        }
        Stop-Player $player
        $player = $null
        Send-PointerTo 100 300
        Stop-Dock $bench $run.Process
        $run = $null
    }
    Close-Window $window
    $window = $null

    Write-Host '== 10. Songs, from the test player'
    if (-not (Test-Path (Join-Path $BenchDir 'song-player.exe'))) {
        Write-NotJudged 'KD-419, lane 4, the first run on a branch that also has KD-420: a song that starts, a late cover, a pause, and ten songs in 5 s: this build has no song-player.exe. The rule and the page are tested (aside.test.ts, asideIsland.test.tsx)'
    } else {
        Set-Island 'automatic'
        $run = Start-Dock $bench 'renderer-limit,island-timer-cue'
        Start-Sleep -Seconds 4
        $window = Open-Window '' '#7A8896' ''
        Start-Sleep -Milliseconds $LAUNCH_MS
        $player = Start-Player
        # A song that starts under the player's own "opened just now" waits
        # for its 2.5 s, and then stands its own 4 s (KD Tester's ruling).
        $at10a = Get-LogLength
        Send-Player $player @('open', 'at 0 200000')
        $said = Wait-Line $at10a $CAME_LINE 5000
        if ($null -eq $said) {
            Write-NotJudged 'KD-419, lane 4, the next run of this job: a song that starts under "opened just now": the player opened and the Island said nothing of it'
            Save-Top '10-0-a-song-under-a-message'
        } else {
            Start-Sleep -Milliseconds 1000
            Send-Player $player @('song 12')
            Start-Sleep -Milliseconds 2600
            Save-Top '10-0-a-song-under-a-message'
            $song = Get-Played $player 'song 12'
            $hidden = Wait-Line $at10a $WENT_LINE 9000
            $early = if ($null -ne $song) { Get-Ms $said $song } else { -1 }
            if ($early -lt 0 -or $early -gt 2200) {
                Write-NotJudged "KD-419, lane 4, the next run of this job: a song that starts under ""opened just now"": it came $early ms after it, not under it"
            } else {
                $stood = if ($null -ne $hidden) { (Get-Ms $said $hidden) - 2500 } else { -1 }
                Assert ($stood -ge 3700 -and $stood -le 4700) "a song that starts $early ms into ""opened just now"" stands $stood ms after its 2.5 s (4 s; -1: it never went)"
            }
        }
        # The player's message is over: a song that comes into it is no new
        # "shown".
        Start-Sleep -Milliseconds $LAUNCH_MS
        # A song with the player's logo for a cover, its own 1.5 s later.
        $at10 = Get-LogLength
        Send-Player $player @('logo 1', 'in 1500 cover')
        $shown = Wait-Line $at10 $CAME_LINE 6000
        $song = Get-Played $player 'logo 1'
        if ($null -eq $shown -or $null -eq $song) {
            Assert $false "the Island comes for a song that starts (published: $($null -ne $song), shown: $($null -ne $shown))"
            Save-Top '10-a-a-song-starts'
        } else {
            $ms = Get-Ms $song $shown
            Assert ($ms -le 200) "the Island is there $ms ms after the player published the song (200 at most)"
            Start-Sleep -Milliseconds 700
            Save-Top '10-a-a-song-starts'
            $hidden = Wait-Line $at10 $WENT_LINE 12000
            $stayed = if ($null -ne $hidden) { Get-Ms $shown $hidden } else { -1 }
            Assert ($null -ne (Get-Played $player 'cover')) 'the cover came 1.5 s after the song'
            Assert ($stayed -ge 3800 -and $stayed -le 4700) "the Island was there for $stayed ms: 4 s, and the cover that came later started no new 4 s"
        }
        # Paused, then on again.
        $at10b = Get-LogLength
        Send-Player $player @('pause')
        Start-Sleep -Milliseconds 2500
        Assert ((Get-Lines $at10b $CAME_LINE).Count -eq 0) 'the Island does not come for a pause'
        Send-Player $player @('play')
        Assert ($null -ne (Wait-Line $at10b $CAME_LINE 3000)) 'the Island comes when the song goes on'
        $null = Wait-Line $at10b $WENT_LINE 9000
        Start-Sleep -Milliseconds 600
        # Ten songs in 5 s, filmed from before the first until all is over.
        $rows = Get-Lines 0 'island: surface spans='
        $pillTop = if ($rows.Count -and $rows[-1].Line -match 'top=(\d+)') { [int]$Matches[1] } else { 16 }
        $at10c = Get-LogLength
        $film = New-Film $pillTop 2500
        Start-Sleep -Milliseconds 200
        # The film's clock at the first song: its newest frame's.
        $filmed = $film.Shots[$film.Shots.Count - 1].At
        Send-Player $player @(0..9 | ForEach-Object { "in $($_ * 500) song $(2 + $_)" })
        $gone = $null
        $watch = [Diagnostics.Stopwatch]::StartNew()
        while ($watch.ElapsedMilliseconds -lt 15000 -and $null -eq $gone) {
            if ($watch.ElapsedMilliseconds -gt 5500) { $gone = Wait-Line $at10c $WENT_LINE 500 } else { Start-Sleep -Milliseconds 100 }
        }
        Start-Sleep -Milliseconds 400
        $frames = $film.Finish()
        $rate = [math]::Round($film.Rate())
        $first = Get-Played $player 'song 2'
        $last = Get-Played $player 'song 11'
        $came = Get-Lines $at10c $CAME_LINE
        $went = Get-Lines $at10c $WENT_LINE
        if ($null -eq $first -or $null -eq $last -or $came.Count -eq 0) {
            Assert $false "ten songs in 5 s: the Island came (first published: $($null -ne $first), last: $($null -ne $last), shown $($came.Count) time(s))"
        } else {
            Assert ($came.Count -eq 1 -and $went.Count -eq 1) "ten songs in 5 s: it came once and went once (came $($came.Count), went $($went.Count))"
            if ($went.Count) {
                $after = Get-Ms $last $went[-1]
                Assert ($after -ge 3800 -and $after -le 5000) "it went $after ms after the last song (4 s, the song's own way here, and 200 ms to fade)"
            }
            # The frames from when it has come to rest until 3.5 s after the
            # last song: its window shows, and it is drawn, in every one.
            $from = $filmed + (Get-Ms $first $came[0]) + 900
            $to = $filmed + (Get-Ms $first $last) + 3500
            $empty = $frames[0]
            $mid = @($frames | Where-Object { $_.At -ge $from -and $_.At -le $to })
            if ($rate -lt $LEAST_FPS -or $mid.Count -lt 60) {
                Write-NotJudged "KD-419, lane 4, the next run of this job: it never blinks through ten songs: the film has $rate frames a second and $($mid.Count) to judge"
            } else {
                $marks = @($mid | ForEach-Object { Get-Apart $film $_ $empty })
                $usual = @($marks | Sort-Object)[[int]($marks.Count / 2)]
                if ($usual -lt 4) {
                    Write-NotJudged "KD-419, lane 4, the next run of this job: it never blinks through ten songs: the Island differs from the window under it by $([math]::Round($usual, 1)) only, too little to tell"
                } else {
                    $blinks = 0
                    for ($i = 0; $i -lt $mid.Count; $i++) {
                        if (-not $mid[$i].Shown[0] -or $marks[$i] -lt 0.35 * $usual) {
                            $blinks++
                            if ($blinks -le 2) { Save-Frame $film $mid[$i] "10-blink-$blinks" }
                        }
                    }
                    Assert ($blinks -eq 0) "filmed: it is there in each of $($mid.Count) frames through ten songs in 5 s ($rate a second; $blinks without it)"
                }
            }
        }
        $film.Dispose()
        Close-Window $window
        $window = $null

        Write-Host '== 10b. A window under the outer end of two capsules only'
        function Get-Right([long]$Offset) {
            $rows = Get-Lines $Offset 'island: surface spans='
            if (-not $rows.Count -or $rows[-1].Line -notmatch 'spans=\[(.*?)\] top=') { return $null }
            return ([regex]::Matches($Matches[1], '\d+') | ForEach-Object { [int]$_.Value } | Measure-Object -Maximum).Maximum
        }
        # The player goes: the timer that still runs stands alone. Then a
        # song beside it, past the 4 s of its call.
        $at10d = Get-LogLength
        Send-Player $player @('close')
        Start-Sleep -Seconds 4
        $alone = Get-Right $at10d
        $at10d = Get-LogLength
        Send-Player $player @('open', 'at 0 200000', 'logo 1')
        Start-Sleep -Seconds 7
        $both = Get-Right $at10d
        if ($null -eq $alone -or $null -eq $both -or $both - $alone -lt 16) {
            Write-NotJudged "KD-419, lane 4, the next run of this job: a window under the outer end of two capsules: they reach to '$both', the one to '$alone'"
        } else {
            $edge = [int](($alone + $both) / 2)
            # Opened to one side, and moved there once its launch message is over.
            $window = Open-Window '20,360,520,320' '#7A8896' ''
            Start-Sleep -Milliseconds $LAUNCH_MS
            $at10e = Get-LogLength
            [void][KaleoCi.Aside]::MoveWindow((Get-Window), $edge, 0, ($width - $edge), 360, $true)
            Start-Sleep -Seconds 5
            $turns = (Get-Lines $at10e "$CAME_LINE|$WENT_LINE").Count
            Save-Top '10b-under-the-outer-end'
            Assert ($turns -le 1) "a window from $edge on, under the two capsules (to $both) and not under one (to $alone): it came or went $turns time(s) in 5 s (once at most)"
            Close-Window $window
            $window = $null
        }
        Stop-Dock $bench $run.Process
        $run = $null
    }

    Write-NotJudged 'KD-419, lane 4, real PC list: a song that starts in a real player (Spotify), there at once and away after 4 s'
    Write-NotJudged 'KD-419, lane 4, real PC list: two screens; the dock on the top edge (the Island comes with the dock); 125%; reduced motion; both looks; F6'
    Write-NotJudged 'KD-419, lane 4, real PC list: how it moves to the eye (up by its own height and fading, 200 ms)'
} catch {
    Assert $false "the check itself: $($_.Exception.Message)"
} finally {
    # All the app said of the Island from the first case on, each line with
    # its time: a red case is read against it.
    $said = @((Read-LogSince $began) -split "`n" | Where-Object { $_ -match 'island|bench|song|dock_visible' -and $_ -notmatch 'surface (at rest|on its way)' })
    if ($said.Count -gt 600) { Write-Host "  log | ($($said.Count - 600) earlier lines left out)" }
    $said | Select-Object -Last 600 | ForEach-Object { $text = $_.Trim(); Write-Host "  log | $($text.Substring(0, [math]::Min(220, $text.Length)))" }
    if ($player -and -not $player.Process.HasExited) { Stop-Player $player }
    if ($window) { Close-Window $window }
    if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $bench $run.Process } catch { Write-Host "  the dock did not quit: $($_.Exception.Message)" } }
    if ($null -ne $wasSettings) { Set-Content -Path $settingsFile -Value $wasSettings -Encoding utf8NoBOM -NoNewline }
    if ($wasForced) { $env:KALEO_ISLAND = $wasForced }
    Write-Shots
}

$line = "The Island steps aside: $($script:passed) check(s) passed, $($script:failures.Count) failed, $($script:notJudged.Count) judged nothing"
Write-Host $line
if ($script:notJudged.Count) { $script:notJudged | ForEach-Object { Write-Host "  judged nothing: $_" } }
if ($env:GITHUB_STEP_SUMMARY) { "### $line" | Out-File -Append $env:GITHUB_STEP_SUMMARY }
if ($script:failures.Count) { throw "$($script:failures.Count) failed:`n$($script:failures -join "`n")" }
