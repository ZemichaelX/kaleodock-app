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
# 4. It rests there 250 ms: the Island comes, and goes 300 ms after the
#    pointer has left.
# 5. The window goes away: the Island is back at once, and stays.
# 6. The window is back: the Island steps aside again.
# 7. From 10 s before the timer's end it is there again.
# 8. A window moved under it and away ten times: one word each way, each
#    time.
# 9. On Always it stays over the window; on Off it never shows; a restart
#    keeps the choice.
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
Add-Type -Namespace KaleoCi -Name Aside -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool IsZoomed(System.IntPtr hwnd);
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
function Open-Window([string]$Box = '') {
    $arguments = @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'ColourWindow.ps1'), '-Color', '#18181C', '-Ink', '#ECECF0')
    if ($Box) { $arguments += '-Box', $Box }
    $window = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList $arguments
    Wait-Until -TimeoutMs 20000 -What 'the window' -Condition {
        [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI window') -ne [IntPtr]::Zero
    } | Out-Null
    return $window
}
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

$SHOWN = 'INFO island: shown'
$HIDDEN = 'INFO island: hidden'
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
    Start-Sleep -Milliseconds 1500
    $at = Get-LogLength
    # A build from before this check has only the long timer's cue: it is
    # judged with that one, and its end is never seen.
    $short = $true
    try { [Threading.EventWaitHandle]::OpenExisting('Local\KaleoBench.IslandShortTimer').Dispose() } catch { $short = $false }
    Send-Cue $(if ($short) { 'KaleoBench.IslandShortTimer' } else { 'KaleoBench.IslandTimer' })
    $asked = Wait-Line $at "bench: the Island's timer is asked for" 5000
    $shown = Wait-Line $at $SHOWN 5000
    if ($null -eq $asked -or $null -eq $shown) {
        Assert $false "the Island comes for a timer that starts under a window (asked: $($null -ne $asked), shown: $($null -ne $shown))"
    } else {
        $ms = Get-Ms $asked $shown
        Assert ($ms -le 200) "the Island is there $ms ms after the timer was asked for (200 at most)"
        Start-Sleep -Milliseconds 600
        Save-Top '1-a-called-by-a-timer'
        $surface = Get-Lines $at 'island: surface spans='
        $pillTop = if ($surface.Count -and $surface[-1].Line -match 'top=(\d+)') { [int]$Matches[1] } else { $null }
        $hidden = Wait-Line $at $HIDDEN 9000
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
        Assert ((Get-Lines $at3 $SHOWN).Count -eq 0) 'the Island did not come for a pointer that only crossed the top edge'

        Write-Host '== 4. The pointer rests at the top edge'
        $at4 = Get-LogLength
        $rested = [DateTimeOffset]::UtcNow
        Send-PointerTo $middle 0
        $came = Wait-Line $at4 $SHOWN 3000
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
            $went = Wait-Line $at4b $HIDDEN 4000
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
        $back = Wait-Line $at5 $SHOWN 4000
        if ($null -eq $back) {
            Assert $false 'the Island is back when the window has gone'
        } else {
            $ms = [int]($back.At - $gone).TotalMilliseconds
            Assert ($ms -le 1200) "the Island was back $ms ms after the window was minimised"
            Start-Sleep -Seconds 5
            Assert ((Get-Lines $at5 $HIDDEN).Count -eq 0) 'with nothing under it the Island stays, as it always did'
            Save-Top '5-nothing-under-it'
        }

        Write-Host '== 6. The window is back'
        $at6 = Get-LogLength
        [void][KaleoCi.Native]::ShowWindow((Get-Window), $SW_MAXIMIZE)
        $aside = Wait-Line $at6 $HIDDEN 4000
        Assert ($null -ne $aside) 'the Island steps aside when the window is back'

        Write-Host "== 7. The timer's last 10 s"
        # The timer runs a minute from when it was asked for.
        $at7 = Get-LogLength
        $last = if ($short) { Wait-Line $at7 $SHOWN 60000 } else { $null }
        if (-not $short) {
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

    Write-Host '== 8. A window moved under it and away, ten times'
    Close-Window $window
    $window = $null
    Send-Cue 'KaleoBench.IslandTimer'
    Start-Sleep -Seconds 6
    $window = Open-Window "20,360,520,320"
    Start-Sleep -Seconds 2
    $hwnd = Get-Window
    $at8 = Get-LogLength
    $wrong = 0
    foreach ($n in 1..10) {
        [void][KaleoCi.Aside]::MoveWindow($hwnd, $middle - 260, 0, 520, 320, $true)
        if ($null -eq (Wait-Line $at8 "$HIDDEN" 3000)) { $wrong++ }
        $now = Get-LogLength
        Start-Sleep -Milliseconds 700
        [void][KaleoCi.Aside]::MoveWindow($hwnd, 20, 360, 520, 320, $true)
        if ($null -eq (Wait-Line $now $SHOWN 3000)) { $wrong++ }
        $at8 = Get-LogLength
        Start-Sleep -Milliseconds 700
    }
    Assert ($wrong -eq 0) "ten times under it and away: the Island stepped aside and came back each time ($wrong missed)"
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
    Start-Sleep -Milliseconds 1500
    Send-Cue 'KaleoBench.IslandTimer'
    $shown = Wait-Line $at9 $SHOWN 5000
    Start-Sleep -Seconds 7
    Assert ($null -ne $shown -and (Get-Lines $at9 $HIDDEN).Count -eq 0) 'on Always the Island stays over the window'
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
        Assert ((Get-Lines $at9 $SHOWN).Count -eq 0) "on Off the Island never shows (start $start)"
        Stop-Dock $bench $run.Process
        $run = $null
        $kept = (Get-Content $settingsFile -Raw | ConvertFrom-Json).dock.island
        Assert ($kept -eq 'off') "the choice is still Off in the settings after start $start (it says '$kept')"
    }
    Save-Top '9-b-off'
    Close-Window $window
    $window = $null

    Write-NotJudged 'KD-419, lane 4, with lane 5''s test player (KD-420): ten songs skipped in 5 s under a window, the Island never blinks. The rule and the page are tested (aside.test.ts, asideIsland.test.tsx); no player publishes a song on this machine yet'
    Write-NotJudged 'KD-419, lane 4, real PC list: a song that starts in a real player, there within 200 ms and away after 4 s'
    Write-NotJudged 'KD-419, lane 4, real PC list: two screens; the dock on the top edge (the Island comes with the dock); 125%; reduced motion; both looks; F6'
    Write-NotJudged 'KD-419, lane 4, real PC list: how it moves (up by its own height and fading, 200 ms): pictures here, no film'
} catch {
    Assert $false "the check itself: $($_.Exception.Message)"
} finally {
    Get-Content $script:LogFile -Tail 60 -ErrorAction SilentlyContinue | Where-Object { $_ -match 'island|bench' } | ForEach-Object { Write-Host "  log | $_" }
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
