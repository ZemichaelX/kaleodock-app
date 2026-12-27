# The Island, the dock's tile and the desktop widget show the song that
# plays (KD-420: the owner pressed Next twice, heard the music change, and
# the Island stood on a song that wasn't on, with the player's logo as its
# cover).
#
# A player of our own (crates/core/examples/song_player.rs) publishes songs
# to Windows' media session and writes down when. It plays no sound. What
# the three show is read through UI Automation all the while, and judged by
# SongsJudge.ps1: within 1 s of the moment the player published it, and
# never back to an older one. Where Windows' word is late or missing it has
# 5 s. The covers are judged by their colour on screen.
#
# Windows sends its word by itself whenever a player publishes, so a player
# can't leave it out. The bench build's `song-word-missing` drops it, and
# the dock's log must say that it did, or the case judged nothing.
#
# The songs are made up ("Kaleo song 7"), so their names may stand in this
# log. It never prints what another player has on.
#
# A case that couldn't be played or watched is NOT JUDGED, and that is red.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
. $PSScriptRoot/SongsJudge.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Test-Judge

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$surfaces = 'Island', 'tile', 'widget'
$titles = @{ Island = 'Kaleo Dock Island'; tile = 'Kaleo Dock'; widget = 'Kaleo Dock widgets' }
$soon = 1000
$late = 5000
# How long the Island says that an app was launched (LAUNCHED_MS).
$launchSaidMs = 2500
$verdicts = New-Verdicts
function Get-Now { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }

# The song a surface shows: its number, 0 for none, -1 where the surface
# can't be read. The Island's window is there and hidden while nothing
# plays: that is no song.
$script:launchedAt = @{}
$named = [Windows.Automation.CacheRequest]::new()
$named.Add($Uia::NameProperty)
$named.TreeFilter = [Windows.Automation.Automation]::RawViewCondition
function Read-Song([string]$Surface) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $titles[$Surface])
    if ($hwnd -eq [IntPtr]::Zero) { return -1 }
    if (-not [KaleoCi.Native]::IsWindowVisible($hwnd)) { return $(if ($Surface -eq 'Island') { 0 } else { -1 }) }
    try {
        $scope = $named.Activate()
        try { $all = $Uia::FromHandle($hwnd).FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) } finally { $scope.Dispose() }
        if ($all.Count -lt 2) { return -1 }
        # The tile's own name is "title, artist"; the words in it follow.
        $numbers = @($all | ForEach-Object { if ($_.Cached.Name -match '^Kaleo song (\d+)$') { [int]$Matches[1] } } | Select-Object -Unique)
        if (-not $numbers.Count) {
            if ($all | Where-Object { $_.Cached.Name -match ' launched$' }) { $script:launchedAt[$Surface] = Get-Now }
            return 0
        }
        # Two at once is a surface between two songs: the older one counts,
        # so a surface that stays between them is never called right.
        return ($numbers | Measure-Object -Minimum).Minimum
    } catch { return -1 }
}

# How many of the points looked at in a surface's place have a colour near
# this one: every fourth pixel each way.
function Measure-Colour([string]$Surface, [int[]]$Colour) {
    $rect = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, $titles[$Surface]))
    $scale = Get-DisplayScale
    $place = switch ($Surface) {
        'widget' { @($rect.Left, $rect.Top, [int](400 * $scale), [int](220 * $scale)) }
        'Island' { $middle = [int](($rect.Left + $rect.Right) / 2); @(($middle - [int](220 * $scale)), $rect.Top, [int](440 * $scale), [int](90 * $scale)) }
        'tile' { $glass = Get-DockGlassRect; @($glass.Left, $glass.Top, ($glass.Right - $glass.Left), ($glass.Bottom - $glass.Top)) }
    }
    $bitmap = Get-ScreenBitmap $place[0] $place[1] $place[2] $place[3]
    try {
        $count = 0
        for ($y = 0; $y -lt $bitmap.Height; $y += 4) {
            for ($x = 0; $x -lt $bitmap.Width; $x += 4) {
                $at = $bitmap.GetPixel($x, $y)
                if ([Math]::Abs($at.R - $Colour[0]) -lt 40 -and [Math]::Abs($at.G - $Colour[1]) -lt 40 -and [Math]::Abs($at.B - $Colour[2]) -lt 40) { $count++ }
            }
        }
        return $count
    } finally { $bitmap.Dispose() }
}
# As the player paints them: an odd song's cover and an even one's.
function Get-CoverColour([int]$Song) { if ($Song % 2) { return @(230, 0, 200) } else { return @(0, 210, 60) } }

$script:players = @()
function Start-Player([string]$Name) {
    $exe = Join-Path $OutDir "$Name.exe"
    if (-not (Test-Path $exe)) { Copy-Item (Join-Path $BenchDir 'song-player.exe') $exe }
    $log = Join-Path $OutDir "$Name-$(Get-Now).txt"
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.ArgumentList.Add($log)
    $start.RedirectStandardInput = $true
    $start.UseShellExecute = $false
    $player = [pscustomobject]@{ Name = $Name; Process = [Diagnostics.Process]::Start($start); Log = $log }
    $script:players += $player
    Wait-Until -TimeoutMs 10000 -What "the player $Name" -Condition { (Test-Path $log) -and (Read-FileFrom $log 0) -match '(?m) ready\s*$' } | Out-Null
    return $player
}
function Send-Player($Player, [string[]]$Lines) {
    foreach ($line in $Lines) { $Player.Process.StandardInput.WriteLine($line) }
    $Player.Process.StandardInput.Flush()
}
function Stop-Players {
    foreach ($player in $script:players) {
        if ($player.Process.HasExited) { continue }
        try { Send-Player $player 'quit' } catch { }
        if (-not $player.Process.WaitForExit(3000)) { $player.Process.Kill() }
    }
}
# What the players did, oldest first: ms since 1970, then the words.
function Read-Players([long]$Since) {
    $lines = foreach ($player in $script:players) {
        foreach ($line in ((Read-FileFrom $player.Log 0) -split "`r?`n")) {
            if ($line -match '^(\d+) (.+)$' -and [long]$Matches[1] -ge $Since) { [pscustomobject]@{ At = [long]$Matches[1]; Words = $Matches[2]; Player = $player.Name } }
        }
    }
    return @($lines | Sort-Object At)
}

# Presses Next in Kaleo: in the desktop widget, or on the Island.
function Invoke-Next([string]$On = 'widget') {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $titles[$On])
    $button = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, [Windows.Automation.AndCondition]::new(
            [Windows.Automation.PropertyCondition]::new($Uia::NameProperty, 'Next'),
            [Windows.Automation.PropertyCondition]::new($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
    if (-not $button) { throw "the $On has no Next button" }
    $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}

# The same on the Island, where the owner pressed: the pointer goes there,
# its buttons come, Next is pressed, and the pointer leaves again.
function Send-PointerToIsland {
    $rect = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, $titles.Island))
    Send-PointerTo ([int](($rect.Left + $rect.Right) / 2)) ([int]($rect.Top + 20 * (Get-DisplayScale)))
}
function Send-PointerAway { Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2)) }

# One case. $Does: what is done, each at its time in ms from the start.
# $Song: the song that has to be on at the end. $Counts: which of the
# player's lines put a song on.
function Test-Case {
    param(
        [string]$Name, [object[]]$Does, [int]$Song, [int]$LimitMs = $soon, [string]$Counts = '^(song|logo|quit)( |$)',
        [switch]$WordDropped, [string]$LogSays = '', [string]$Beside = '', [switch]$Cover, [switch]$WindowOnly, [switch]$MayLaunch
    )
    Write-Host "::group::$Name"
    $watchMs = $LimitMs + $(if ($MayLaunch) { $launchSaidMs } else { 0 })
    try {
        $logAt = Get-LogLength
        $from = Get-Now
        $samples = @{}
        $colours = @{}
        foreach ($surface in $surfaces) {
            $samples[$surface] = [Collections.Generic.List[object]]::new()
            $colours[$surface] = [Collections.Generic.List[object]]::new()
        }
        $todo = [Collections.Generic.Queue[object]]::new()
        $Does | Sort-Object { $_.At } | ForEach-Object { $todo.Enqueue($_) }
        $length = [int]($Does | Measure-Object -Property At -Maximum).Maximum
        while ($true) {
            $now = (Get-Now) - $from
            while ($todo.Count -and $todo.Peek().At -le $now) { & $todo.Dequeue().Do }
            foreach ($surface in $surfaces) {
                $began = Get-Now
                $shown = Read-Song $surface
                $samples[$surface].Add([pscustomobject]@{ From = $began; To = Get-Now; Song = $shown })
            }
            if ($Cover) {
                foreach ($surface in $surfaces) {
                    $began = Get-Now
                    $points = Measure-Colour $surface (Get-CoverColour $Song)
                    $colours[$surface].Add([pscustomobject]@{ From = $began; To = Get-Now; Has = $points -ge 8 })
                }
            }
            if ($now -gt 60000) { break }
            if ($todo.Count) { continue }
            # Until the limit after the last thing the player did, and a
            # little more, so that a song that leaves again is seen.
            $did = @(Read-Players $from | Where-Object { $_.Words -match $Counts -or $_.Words -match '^cover' })
            if ($did.Count -and $did[-1].Words -match "^(song|logo|title) $Song$|^cover" -or $now -gt $length + 15000) {
                $end = if ($did.Count) { $did[-1].At } else { $from }
                if ((Get-Now) -gt $end + $watchMs + 1500) { break }
            }
        }
        $asked = Get-Now
        foreach ($player in $script:players) { if (-not $player.Process.HasExited) { Send-Player $player 'windows' } }
        Start-Sleep -Milliseconds 500
        $lines = Read-Players $from
        $lines | ForEach-Object { Write-Host "  $($_.At - $from) ms $($_.Player): $($_.Words)" }
        $log = Read-LogSince $logAt
        @($log -split "`n" | Where-Object { $_ -match 'now playing|bench: Windows' }) | ForEach-Object { Write-Host "    $($_.Trim())" }
        $later = @{}
        foreach ($surface in $surfaces) {
            $was = $null
            $seen = foreach ($sample in $samples[$surface]) { if ($sample.Song -ne $was) { $was = $sample.Song; "$($sample.To - $from) ms: $was" } }
            Write-Host "  $surface showed $($seen -join ', ')"
            if ($script:launchedAt[$surface] -ge $from) {
                Write-Host "  $surface said that an app was launched, last seen after $($script:launchedAt[$surface] - $from) ms"
                if ($MayLaunch) { $later[$surface] = $launchSaidMs }
            }
        }
        Get-ScreenBitmap 0 0 ([KaleoCi.Native]::GetSystemMetrics(0)) ([KaleoCi.Native]::GetSystemMetrics(1)) | ForEach-Object {
            $_.Save((Join-Path $OutDir "$($Name -replace '[^\w]+', '-').png")); $_.Dispose()
        }

        if ($MayLaunch -and -not $later.Count) { Write-Host '  No surface said that an app was launched' }
        $says = @($lines | Where-Object { $_.At -ge $asked -and $_.Words -match '^windows says' } | ForEach-Object Words)
        Add-CaseVerdicts -Verdicts $verdicts -Name $Name -Lines $lines -Log $log -Says $says -Surfaces $surfaces -Samples $samples -Colours $colours `
            -Song $Song -LimitMs $LimitMs -Counts $Counts -WordDropped:$WordDropped -LogSays $LogSays -Beside $Beside -Cover:$Cover -WindowOnly:$WindowOnly -Later $later
    } catch {
        # As far as it came: a surface that has its verdict keeps it.
        $fault = "$_ (line $($_.InvocationInfo.ScriptLineNumber))"
        Write-Host "::error::NOT JUDGED $Name`: $fault"
        foreach ($surface in $surfaces) {
            if (-not ($verdicts.Values | ForEach-Object { $_ } | Where-Object { $_ -eq "$Name, $surface" -or $_.StartsWith("$Name, $surface`: ") })) { $verdicts['NOT JUDGED'].Add("$Name, $surface`: $fault") }
        }
    } finally { Write-Host '::endgroup::' }
}
# What a step of a case does, at its time.
function At([int]$Ms, [scriptblock]$Do) { [pscustomobject]@{ At = $Ms; Do = $Do } }

function Start-Watched([string]$Bench) {
    $script:run = Start-Dock $script:Dock $Bench
    foreach ($surface in 'tile', 'widget') {
        Wait-Until -TimeoutMs 30000 -What "the $surface to be read" -Condition { (Read-Song $surface) -ge 0 } | Out-Null
    }
    # The runner's terminal lies over the widgets otherwise.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2))
    Start-Sleep -Milliseconds 1500
}

# The installed dock starts once, so the settings file is there, then the
# bench build runs on it with the player's widget on the desktop and in
# the dock.
$installed = Install-Dock $Installer
$script:Dock = Join-Path (Resolve-Path $BenchDir) 'kaleo-dock-bench.exe'
$run = Start-Dock $installed
Stop-Dock $installed $run.Process
$file = Join-Path $script:DataDir 'settings.json'
$settings = Get-Content $file -Raw | ConvertFrom-Json
$settings | Add-Member -Force -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{
        items = @([pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'M'; x = 24; y = 24 })
        dock  = @(1)
    })
Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM

$long = 200000
$launched = 3500
try {
    # Every word of Windows comes.
    Start-Watched 'renderer-limit'
    $first = Start-Player 'song-player'
    # A player that opens is an app launched, and the Island says so for
    # 2.5 s before anything else. Its first song comes after that.
    Test-Case 'the first song' -Song 1 -Does @(
        At 0 { Send-Player $first 'open' }
        At $launched { Send-Player $first "at 0 $long", 'song 1' })
    # Nothing could be judged: the check itself doesn't work here, and the
    # other cases would only say so again.
    if (-not ($verdicts['PASS'].Count + $verdicts['FAIL'].Count)) { throw "Songs: stopped after the first case, nothing was judged: $($verdicts['NOT JUDGED'] -join ' | ')" }
    Test-Case 'ten songs in 5 s' -Song 11 -Does @(
        At 0 { Send-Player $first @(2..11 | ForEach-Object { "in $(($_ - 2) * 500) at 0 $long"; "in $(($_ - 2) * 500) song $_" }) })
    # Closed first and then opened, the app has no window for an instant.
    # Where the dock sees that, the app counts as launched and the Island
    # says so for 2.5 s before the song. In run 51987494719 the Island had no
    # song for as long, and nobody could tell whether it was that (KD-481):
    # "said that an app was launched" says it. Without that line it has the
    # same 1 s as the others.
    Test-Case 'the session closed and opened again 500 ms later' -Song 60 -MayLaunch -Does @(
        At 0 { Send-Player $first 'close' }
        At 500 { Send-Player $first 'open', "at 0 $long", 'song 60' })
    foreach ($time in 1..5) {
        $song = 60 + $time
        Test-Case "the session closed and opened again at once, time $time" -Song $song -MayLaunch -Does @(
            At 0 { Send-Player $first 'close', 'open', "at 0 $long", "song $song" })
    }
    # And with its new window there before the old one goes: no launch.
    Test-Case 'the session replaced by a new one of the same app' -Song 12 -Does @(
        At 0 { Send-Player $first 'anew', "at 0 $long", 'song 12' })
    Test-Case 'Next pressed on the Island' -Song 13 -Does @(
        At 0 { Send-Player $first 'next 300'; Send-PointerToIsland }
        At 1200 { Invoke-Next 'Island' }
        At 2600 { Send-PointerAway })
    Test-Case 'Next pressed twice in Kaleo' -Song 15 -Does @(
        At 0 { Send-Player $first 'next 300' }
        At 500 { Invoke-Next }
        At 1500 { Invoke-Next })
    # The player takes Next and nothing changes: what Kaleo holds may be
    # stale, so it asks Windows for its players anew, and must still hear
    # the song that comes after that.
    Test-Case 'a song after a Next that changed nothing' -Song 16 -LogSays 'now playing: asked Windows for its players anew' -Does @(
        At 0 { Send-Player $first 'next never' }
        At 300 { Invoke-Next }
        At 6500 { Send-Player $first "at 0 $long", 'song 16' })
    $second = Start-Player 'second-player'
    Test-Case 'a second player plays while the first is paused' -Song 17 -Does @(
        At 0 { Send-Player $first 'pause' }
        At 1500 { Send-Player $second 'open' }
        At (1500 + $launched) { Send-Player $second "at 0 $long", 'song 17' })
    Test-Case 'the first player plays again and the second is paused' -Song 18 -Does @(
        At 0 { Send-Player $second 'pause' }
        At 300 { Send-Player $first 'play', "at 0 $long", 'song 18' })
    # Both play and the first one is Windows' current one. It goes from song
    # to song while it plays. One that said "changing" in between was no
    # longer playing for Windows, which made the second its current one and
    # kept it (3 of 3 skips, run 51957783128): that is another case, KD-466.
    # Windows keeps its current player as long as that one plays: the first
    # plays already, the second only joins.
    Send-Player $second 'play'
    Start-Sleep -Milliseconds 1500
    $since = Get-Now
    Send-Player $second 'windows'
    Start-Sleep -Milliseconds 500
    Read-Players $since | ForEach-Object { Write-Host "Before the skips: $($_.Words)" }
    Test-Case 'skips while another player plays beside it' -Song 53 -Beside '[Kaleo song 17] of second-player.exe plays' -Does @(
        At 0 { Send-Player $first "at 0 $long", 'song 50' }
        # What Windows says after each skip.
        At 2500 { Send-Player $second @(0..2 | ForEach-Object { "in $($_ * 1500 + 400) windows" }) }
        At 2500 { Send-Player $first @(51..53 | ForEach-Object { $on = ($_ - 51) * 1500; "in $on at 0 $long"; "in $on song $_" }) })
    Test-Case 'the players closed and one opened again' -Song 19 -Does @(
        At 0 { Send-Player $second 'quit'; Send-Player $first 'quit' }
        At 3000 { $script:again = Start-Player 'song-player'; Send-Player $script:again 'open' }
        At (3000 + $launched) { Send-Player $script:again "at 0 $long", 'song 19' })
    Send-Player $script:again 'quit'
    # Named so that Kaleo takes it for Spotify: its logo and its window.
    # Song 20 is an even one after an odd one: its cover's colour must not
    # stand there from the song before.
    $spotify = Start-Player 'spotify-stand-in'
    Test-Case "Spotify's logo first, the cover 1 s later" -Song 20 -Cover -Does @(
        At 0 { Send-Player $spotify 'open' }
        At $launched { Send-Player $spotify "at 0 $long", 'title 20', 'logo 20', 'in 1000 cover' })
    # The window has the new song, Windows still the old one for 8 s.
    Test-Case "Spotify's window is ahead of what Windows says" -Song 21 -LimitMs $late -Counts '^(song|title|quit)( |$)' -WindowOnly -Does @(
        At 0 { Send-Player $spotify 'title 21' })
    Test-Case 'and Windows has it too, later' -Song 21 -LimitMs $late -Does @(
        At 0 { Send-Player $spotify "at 0 $long", 'song 21' })
    # The other way round, and a title that isn't "Artist - Title", as
    # while an advert plays: what Windows says is shown.
    Test-Case "Windows is ahead of Spotify's window" -Song 22 -Does @(
        At 0 { Send-Player $spotify "at 0 $long", 'song 22', 'in 1500 title 22' })
    Test-Case "Spotify's window names no song" -Song 23 -Does @(
        At 0 { Send-Player $spotify 'title -', "at 0 $long", 'song 23' })
    Stop-Players
    Stop-Dock $script:Dock $script:run.Process

    # Windows' word about the song never comes.
    Start-Watched 'renderer-limit,song-word-missing'
    # The song comes 1.5 s after its player, so that Kaleo hears the player
    # by then and there is a word to miss.
    $first = Start-Player 'song-player'
    Test-Case 'the first song, its word missing' -Song 30 -LimitMs $late -WordDropped -Does @(
        At 0 { Send-Player $first 'open', "at 0 $long" }
        At 1500 { Send-Player $first 'song 30' })
    $song = 30
    foreach ($behind in 100, 500, 2000) {
        $song++
        # Another word comes first, as from a real player, and the song
        # only then.
        Test-Case "the song given $behind ms after the word" -Song $song -LimitMs $late -WordDropped -Does @(
            At 0 { Send-Player $first "at 60000 $long", "in 2000 at 0 $long", "in $(2000 + $behind) song $song" })
    }
    # Together with the 300 ms the player takes: the owner's own case.
    Test-Case 'the word missing after Next pressed twice in Kaleo' -Song 35 -LimitMs $late -WordDropped -Does @(
        At 0 { Send-Player $first 'next 300' }
        At 500 { Invoke-Next }
        At 1300 { Invoke-Next })
    Test-Case "the word missing at the song's own end" -Song 36 -LimitMs $late -WordDropped -Does @(
        At 0 { Send-Player $first 'at 0 6000', 'in 6000 song 36' })
    Send-Player $first 'quit'
    $spotify = Start-Player 'spotify-stand-in'
    Test-Case "Spotify's first song, its word missing" -Song 40 -LimitMs $late -WordDropped -Does @(
        At 0 { Send-Player $spotify 'open', "at 0 $long" }
        At 1500 { Send-Player $spotify 'title 40', 'song 40' })
    Test-Case "the word missing, Spotify's window has the song" -Song 41 -LimitMs $late -WordDropped -Does @(
        At 5000 { Send-Player $spotify 'title 41', 'song 41' })
    Stop-Players
    Stop-Dock $script:Dock $script:run.Process
} finally {
    Stop-Players
    if ($script:run -and -not $script:run.Process.HasExited) { try { Stop-Dock $script:Dock $script:run.Process } catch { Write-Host "$_" } }
}

Start-Process -FilePath (Join-Path (Split-Path $installed) 'uninstall.exe') -ArgumentList '/S' -Wait
foreach ($line in $verdicts['FAIL']) { Write-Host "  FAIL $line" }
foreach ($line in $verdicts['NOT JUDGED']) { Write-Host "  NOT JUDGED $line" }
$summary = "Songs: $($verdicts['PASS'].Count) passed, $($verdicts['FAIL'].Count) failed, $($verdicts['NOT JUDGED'].Count) NOT JUDGED"
Write-Host $summary
$bad = @($verdicts['FAIL']) + @($verdicts['NOT JUDGED'])
if ($bad.Count) { throw "$summary`: $($bad -join ' | ')" }
if ($verdicts['PASS'].Count -ne 69) { throw "$summary`: 69 were to be judged, so some never ran" }
