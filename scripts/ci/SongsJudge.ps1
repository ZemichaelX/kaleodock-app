# What songs.ps1 makes of what it saw. Apart from it, so that it can be
# tried without Windows. Dot-source this.
#
# $Events: what the player did, oldest first: At (ms since 1970) and Song,
# the song's number from then on, 0 for none.
# $Samples: one surface as it was read, oldest first: From and To (the read
# took that long) and Song, the number it showed, 0 for none, -1 where it
# could not be read.
#
# At every look the surface may show the song that was on $LimitMs before,
# or any that has come since. An older one is a fault, and so is going back
# to one it had left already. And it must have been looked at to be judged:
# no gap between two looks over $GapMs, and looks until $LimitMs after the
# last thing the player did.
function Test-Songs([object[]]$Events, [object[]]$Samples, [int]$LimitMs, [int]$GapMs = 1500) {
    $say = { param([string]$Verdict, [string]$Why) [pscustomobject]@{ Verdict = $Verdict; Why = $Why } }
    if (-not $Events.Count) { return & $say 'NOT JUDGED' 'the player did nothing' }
    $read = @($Samples | Where-Object { $_.Song -ge 0 })
    if (-not $read.Count) { return & $say 'NOT JUDGED' 'the surface was never read' }
    $first = [long]$Events[0].At
    $end = [long]$Events[-1].At + $LimitMs
    if ([long]$read[-1].From -le $end) { return & $say 'NOT JUDGED' "the last look was $($end - [long]$read[-1].From) ms too early to judge the last song" }
    $last = $first
    foreach ($sample in $read) {
        if ([long]$sample.From - $last -gt $GapMs -and [long]$sample.From -gt $first) { return & $say 'NOT JUDGED' "no look at it for $([long]$sample.From - $last) ms" }
        $last = [Math]::Max($last, [long]$sample.To)
    }
    $seen = [Collections.Generic.List[int]]::new()
    foreach ($sample in $read) {
        if ([long]$sample.To -lt $first) { continue }
        $due = [long]$sample.From - $LimitMs
        $before = @($Events | Where-Object { [long]$_.At -le $due })
        $since = @($Events | Where-Object { [long]$_.At -gt $due -and [long]$_.At -le [long]$sample.To })
        $allowed = @($since | ForEach-Object { [int]$_.Song })
        # Until the first song's time is up anything from before it may stand.
        if ($before.Count) { $allowed += [int]$before[-1].Song }
        elseif ($sample.Song -notin $allowed) { continue }
        if ([int]$sample.Song -notin $allowed) {
            $shown = if ($sample.Song) { "song $($sample.Song)" } else { 'no song' }
            $on = @($Events | Where-Object { [long]$_.At -le [long]$sample.To })[-1]
            return & $say 'FAIL' "$shown stood there while song $($on.Song) had been on for $([long]$sample.From - [long]$on.At) ms"
        }
        if ($sample.Song -eq 0 -or ($seen.Count -and $seen[-1] -eq $sample.Song)) { continue }
        if ($seen.Contains([int]$sample.Song)) { return & $say 'FAIL' "it went back to song $($sample.Song) after song $($seen[-1])" }
        $seen.Add([int]$sample.Song)
    }
    $on = $Events[-1]
    $came = @($read | Where-Object { [long]$_.To -ge [long]$on.At -and $_.Song -eq $on.Song })
    return & $say 'PASS' "song $($on.Song) stood there $([Math]::Max(0, [long]$came[0].To - [long]$on.At)) ms after it was on (limit $LimitMs), $($read.Count) looks"
}

# Whether the song's cover came. $CameAt: when the player gave it. $Looks:
# the surface looked at for the cover's colour, oldest first: From, To and
# Has. Only looks after that moment count, and the colour must not have
# stood there before it: the last song's cover, or anything else of that
# colour, would be taken for this one's.
function Test-Cover([long]$CameAt, [object[]]$Looks, [int]$LimitMs, [string]$And = '') {
    $say = { param([string]$Verdict, [string]$Why) [pscustomobject]@{ Verdict = $Verdict; Why = $Why } }
    $before = @($Looks | Where-Object { [long]$_.To -lt $CameAt })
    $after = @($Looks | Where-Object { [long]$_.From -ge $CameAt })
    if (-not $before.Count) { return & $say 'NOT JUDGED' 'nobody looked for its colour before the cover was given' }
    if ($before[-1].Has) { return & $say 'NOT JUDGED' "the cover's colour stood there before it was given" }
    $has = @($after | Where-Object { $_.Has })
    if (-not $has.Count) {
        if (-not $after.Count -or [long]$after[-1].From -lt $CameAt + $LimitMs) { return & $say 'NOT JUDGED' 'not looked at for long enough after the cover was given' }
        return & $say 'FAIL' "the song's cover never came"
    }
    $took = [long]$has[0].To - $CameAt
    if ($took -gt $LimitMs) { return & $say 'FAIL' "the song's cover came after $took ms" }
    if (-not $after[-1].Has) { return & $say 'FAIL' "the song's cover came after $took ms and went again" }
    return & $say 'PASS' "$And, its cover after $took ms"
}

# Where the verdicts go, by their name. Taken by index: a list that comes out
# of a switch or an if is unrolled on the way, an empty one to nothing.
function New-Verdicts {
    return @{
        'PASS'       = [Collections.Generic.List[string]]::new()
        'FAIL'       = [Collections.Generic.List[string]]::new()
        'NOT JUDGED' = [Collections.Generic.List[string]]::new()
    }
}
function Add-Verdict([hashtable]$Verdicts, [string]$What, $Verdict) {
    $Verdicts[$Verdict.Verdict].Add($(if ($Verdict.Verdict -eq 'PASS') { $What } else { "$What`: $($Verdict.Why)" }))
    Write-Host "$(if ($Verdict.Verdict -eq 'FAIL') { '::error::' })$($Verdict.Verdict) $What`: $($Verdict.Why)"
}

# One case of songs.ps1, from what was written down of it: the players'
# lines (At, Words, Player), the dock's log, and for each surface its looks
# and, with $Cover, the looks for the cover's colour. $Says: what Windows
# itself said of the players at the end. $Later: how much more time a
# surface has, in ms.
function Add-CaseVerdicts {
    param(
        [hashtable]$Verdicts, [string]$Name, [object[]]$Lines, [string]$Log, [string[]]$Says, [string[]]$Surfaces,
        [hashtable]$Samples, [hashtable]$Colours, [int]$Song, [int]$LimitMs, [string]$Counts,
        [switch]$WordDropped, [string]$LogSays = '', [string]$Beside = '', [switch]$Cover, [switch]$WindowOnly, [hashtable]$Later = @{}
    )
    # What the case rests on. Without it nothing was tried.
    $why = ''
    $events = @($Lines | Where-Object { $_.Words -match $Counts } | ForEach-Object {
            [pscustomobject]@{ At = $_.At; Song = $(if ($_.Words -match ' (\d+)$') { [int]$Matches[1] } else { 0 }) }
        })
    if ($Lines | Where-Object { $_.Words -match '^(failed|unknown)' }) { $why = 'the player could not do what it was told' }
    elseif (-not $events.Count -or $events[-1].Song -ne $Song) { $why = "the player never came to song $Song" }
    elseif (-not $WindowOnly -and -not ($Says -match "\[Kaleo song $Song\] of \S+ plays")) { $why = "Windows itself did not have song $Song playing" }
    elseif ($Beside -and -not ($Says -match [regex]::Escape($Beside))) { $why = "Windows itself did not have $Beside" }
    elseif ($Beside -and -not ($Says -match "\[Kaleo song $Song\] of \S+ plays, current")) { $why = "song $Song is not of the player Windows calls current" }
    elseif ($WordDropped -and $Log -notmatch "bench: Windows' word about the song is dropped") { $why = 'no word of Windows was dropped, so none was missing' }
    foreach ($surface in $Surfaces) {
        $verdict = [pscustomobject]@{ Verdict = 'NOT JUDGED'; Why = $why }
        if (-not $why) { $verdict = Test-Songs $events $Samples[$surface].ToArray() ($LimitMs + [int]$Later[$surface]) }
        if ($verdict.Verdict -eq 'PASS' -and $Cover) {
            $came = @($Lines | Where-Object { $_.Words -match '^cover' })
            $verdict = if ($came.Count) { Test-Cover $came[-1].At $Colours[$surface].ToArray() ($LimitMs + 500) $verdict.Why }
            else { [pscustomobject]@{ Verdict = 'NOT JUDGED'; Why = 'the cover was never given' } }
        }
        if ($verdict.Verdict -eq 'PASS' -and $LogSays -and $Log -notmatch $LogSays) {
            $verdict = [pscustomobject]@{ Verdict = 'FAIL'; Why = "the dock's log has no line '$LogSays'" }
        }
        Add-Verdict $Verdicts "$Name, $surface" $verdict
    }
}

# The judge itself, tried on made-up looks before it judges real ones: a
# judge that calls everything right would make every run green.
function Test-Judge {
    $looks = { param([hashtable]$Songs) foreach ($at in ($Songs.Keys | Sort-Object)) { [pscustomobject]@{ From = $at; To = $at + 100; Song = $Songs[$at] } } }
    $two = @([pscustomobject]@{ At = 0; Song = 1 }, [pscustomobject]@{ At = 3000; Song = 2 })
    $cases = @(
        @{ What = 'the right song all along'; Want = 'PASS'; Events = $two; Looks = & $looks @{ 0 = 1; 1000 = 1; 2000 = 1; 3000 = 1; 3500 = 2; 4500 = 2 } }
        @{ What = 'the old song still there after the limit'; Want = 'FAIL'; Events = $two; Looks = & $looks @{ 0 = 1; 1000 = 1; 2000 = 1; 3000 = 1; 4100 = 1; 5000 = 2 } }
        @{ What = 'back to the old song'; Want = 'FAIL'; Events = $two; Looks = & $looks @{ 0 = 1; 1000 = 1; 2000 = 1; 3000 = 1; 3200 = 2; 3400 = 1; 3600 = 2; 4500 = 2 } }
        @{ What = 'nothing shown'; Want = 'FAIL'; Events = $two; Looks = & $looks @{ 0 = 0; 1200 = 0; 2400 = 0; 3600 = 0; 4500 = 0 } }
        @{ What = 'a player that is gone and still shown'; Want = 'FAIL'; Events = @($two) + [pscustomobject]@{ At = 4000; Song = 0 }; Looks = & $looks @{ 0 = 1; 1200 = 1; 2400 = 1; 3600 = 2; 4500 = 2; 5200 = 2 } }
        @{ What = 'never read'; Want = 'NOT JUDGED'; Events = $two; Looks = & $looks @{ 0 = -1; 5000 = -1 } }
        @{ What = 'not looked at long enough'; Want = 'NOT JUDGED'; Events = $two; Looks = & $looks @{ 0 = 1; 1000 = 1; 2000 = 1; 3000 = 1; 3500 = 2 } }
        @{ What = 'a gap in the looks'; Want = 'NOT JUDGED'; Events = $two; Looks = & $looks @{ 0 = 1; 2000 = 1; 3000 = 1; 3500 = 2; 4500 = 2 } }
    )
    foreach ($case in $cases) {
        $got = Test-Songs $case.Events $case.Looks 1000
        if ($got.Verdict -ne $case.Want) { throw "the judge is wrong about '$($case.What)': $($got.Verdict) ($($got.Why)), not $($case.Want)" }
    }
    $colours = { param([hashtable]$Has) foreach ($at in ($Has.Keys | Sort-Object)) { [pscustomobject]@{ From = $at; To = $at + 100; Has = $Has[$at] } } }
    $covers = @(
        @{ What = 'the cover soon after it was given'; Want = 'PASS'; Looks = & $colours @{ 0 = $false; 800 = $false; 1600 = $true; 2600 = $true } }
        @{ What = "the last song's cover of the same colour, still there"; Want = 'NOT JUDGED'; Looks = & $colours @{ 0 = $true; 800 = $true; 1600 = $true; 2600 = $true } }
        @{ What = 'the logo all along'; Want = 'FAIL'; Looks = & $colours @{ 0 = $false; 800 = $false; 1600 = $false; 2600 = $false } }
        @{ What = 'the cover too late'; Want = 'FAIL'; Looks = & $colours @{ 0 = $false; 1600 = $false; 2600 = $true } }
        @{ What = 'the cover and then the logo again'; Want = 'FAIL'; Looks = & $colours @{ 0 = $false; 1600 = $true; 2600 = $false } }
        @{ What = 'nobody looked before'; Want = 'NOT JUDGED'; Looks = & $colours @{ 1600 = $true; 2600 = $true } }
    )
    foreach ($case in $covers) {
        $got = Test-Cover 1000 $case.Looks 1500 'song 2'
        if ($got.Verdict -ne $case.Want) { throw "the judge is wrong about '$($case.What)': $($got.Verdict) ($($got.Why)), not $($case.Want)" }
    }
    # A whole case, twice over, down to the lists the run's result is made of:
    # the first of each kind goes into an empty list, the second doesn't.
    $listed = @{}
    foreach ($at in 'right', 'old', 'unread') { $listed[$at] = [Collections.Generic.List[object]]::new() }
    foreach ($look in & $looks @{ 0 = 1; 1000 = 1; 2000 = 1; 3000 = 1; 3500 = 2; 4500 = 2 }) { $listed.right.Add($look) }
    foreach ($look in & $looks @{ 0 = 1; 1000 = 1; 2000 = 1; 3000 = 1; 4100 = 1; 5000 = 1 }) { $listed.old.Add($look) }
    $listed.unread.Add([pscustomobject]@{ From = 0; To = 100; Song = -1 })
    $did = @([pscustomobject]@{ At = 0; Words = 'song 1'; Player = 'made-up' }, [pscustomobject]@{ At = 3000; Words = 'song 2'; Player = 'made-up' })
    $verdicts = New-Verdicts
    foreach ($time in 1, 2) {
        Add-CaseVerdicts -Verdicts $verdicts -Name "made up, time $time" -Lines $did -Log '' -Says '[Kaleo song 2] of made-up.exe plays, current' `
            -Surfaces 'right', 'old', 'unread' -Samples $listed -Colours @{} -Song 2 -LimitMs 1000 -Counts '^song' 6>$null
    }
    $counted = "$($verdicts['PASS'].Count) $($verdicts['FAIL'].Count) $($verdicts['NOT JUDGED'].Count)"
    if ($counted -ne '2 2 2') { throw "the made-up case came to $counted (passed, failed, not judged), not 2 2 2" }
    Write-Host "The judge is right about $($cases.Count + $covers.Count) made-up runs and a whole made-up case."
}
