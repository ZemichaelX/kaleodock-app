# The desktop the memory checks read with widgets out: Date, Analog clock,
# Memory and CPU at S, M and L, and Week number at S and M (its L costs
# nothing more and leaves room for CPU L), Battery at M (the runner has
# none, so it reads and says so), Keep awake, Recycle Bin, Now playing,
# Focus timer and Weather at M (Weather reads MET Norway for the city the
# PC's time zone is named after; the runner's own, UTC, names none and would
# ask nobody) and Stopwatch at S, 21 in all, with Focus timer, Now playing,
# Weather and CPU pinned to the dock too. Laid out for a screen 1920 wide:
# on a smaller one some move and some wait for room, undrawn.
function Get-Widgets21 {
    [pscustomobject]@{
        items = @(
            [pscustomobject]@{ id = 1; kind = 'date'; size = 'S'; x = 24; y = 24 }
            [pscustomobject]@{ id = 2; kind = 'date'; size = 'M'; x = 204; y = 24 }
            [pscustomobject]@{ id = 3; kind = 'date'; size = 'L'; x = 564; y = 24 }
            [pscustomobject]@{ id = 4; kind = 'analogClock'; size = 'S'; x = 24; y = 384 }
            [pscustomobject]@{ id = 5; kind = 'analogClock'; size = 'M'; x = 204; y = 384 }
            [pscustomobject]@{ id = 6; kind = 'analogClock'; size = 'L'; x = 924; y = 24 }
            [pscustomobject]@{ id = 7; kind = 'weekNumber'; size = 'S'; x = 564; y = 384 }
            [pscustomobject]@{ id = 8; kind = 'weekNumber'; size = 'M'; x = 744; y = 384 }
            [pscustomobject]@{ id = 9; kind = 'cpu'; size = 'L'; x = 1104; y = 384 }
            [pscustomobject]@{ id = 10; kind = 'memory'; size = 'S'; x = 1284; y = 24 }
            [pscustomobject]@{ id = 11; kind = 'memory'; size = 'M'; x = 1464; y = 24 }
            [pscustomobject]@{ id = 12; kind = 'memory'; size = 'L'; x = 1464; y = 384 }
            [pscustomobject]@{ id = 13; kind = 'cpu'; size = 'S'; x = 1284; y = 204 }
            [pscustomobject]@{ id = 14; kind = 'cpu'; size = 'M'; x = 24; y = 744 }
            [pscustomobject]@{ id = 15; kind = 'battery'; size = 'M'; x = 384; y = 744 }
            [pscustomobject]@{ id = 16; kind = 'keepAwake'; size = 'M'; x = 744; y = 744 }
            [pscustomobject]@{ id = 17; kind = 'recycleBin'; size = 'M'; x = 1104; y = 744 }
            [pscustomobject]@{ id = 18; kind = 'nowPlaying'; size = 'M'; x = 24; y = 564 }
            [pscustomobject]@{ id = 19; kind = 'focus'; size = 'M'; x = 384; y = 564 }
            [pscustomobject]@{ id = 20; kind = 'stopwatch'; size = 'S'; x = 744; y = 564 }
            [pscustomobject]@{ id = 21; kind = 'weather'; size = 'M'; x = 1464; y = 744 }
        )
        # Four of them pinned to the dock as well: their tiles read on
        # their own, also while a maximised window hides the desktop.
        dock = @(19, 18, 21, 14)
    }
}

# How many widgets the saved settings have waiting for room, undrawn.
function Get-WaitingWidgets {
    $widgets = (Get-Content (Join-Path $script:DataDir 'settings.json') -Raw | ConvertFrom-Json).widgets
    # Left out of the file while none waits.
    if (-not $widgets.PSObject.Properties['waiting']) { return 0 }
    return @($widgets.waiting).Count
}
