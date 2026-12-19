# Do Not Disturb and Warm screen on a real Windows desktop. Every way the
# dock can end must leave Windows' Do Not Disturb exactly as the user had
# it, and the warm tint must never outlive the dock.
#
# The tiles are clicked with the mouse in the real Control Center (not the
# bench build), and Windows' setting is read back through the same shell
# object Windows' own button uses. Exits non-zero on any failure.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    # One "Windows stalls" case, each on a fresh runner (see below); none
    # runs the exit cases and Warm screen.
    [ValidateSet('', 'start', 'quit', 'uninstall')] [string]$Stall = ''
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# Windows' quiet-hours setting, as a user's own toggle would change it.
Add-Type -Path (Join-Path $PSScriptRoot 'Quiet.cs')

$Off = 'Microsoft.QuietHoursProfile.Unrestricted'
$Priority = 'Microsoft.QuietHoursProfile.PriorityOnly'
$Alarms = 'Microsoft.QuietHoursProfile.AlarmsOnly'
$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]

$results = [System.Collections.Generic.List[object]]::new()
function Record([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    try {
        & $Body
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'pass'; Detail = '' })
        Write-Host "PASS $Name"
    } catch {
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'FAIL'; Detail = "$_" })
        Write-Host "::error::FAIL $Name : $_"
        if (Test-Path $script:LogFile) { Get-Content $script:LogFile -Tail 30 | ForEach-Object { Write-Host "  log: $_" } }
    } finally {
        Get-Process kaleo-dock -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 500
        if (Test-Path $script:Watchdog) { Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow }
        Write-Host '::endgroup::'
    }
}

function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }

# Read from the disk, not through the watchdog: the uninstall test removes
# the watchdog.
function Get-QuietJournal { if (Test-Path (Join-Path $script:DataDir 'quiet-journal.json')) { 'present' } else { 'missing' } }

function Get-Buttons([IntPtr]$Hwnd) {
    if ($Hwnd -eq [IntPtr]::Zero) { return @() }
    # Any control, not only buttons: the clock and some tiles are other
    # roles to UI Automation.
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    return @($Uia::FromHandle($Hwnd).FindAll($Tree::Descendants, $any) | Where-Object { $_.Current.Name -ne '' })
}

function Wait-Button([IntPtr]$Hwnd, [string]$Pattern) {
    $script:found = $null
    Wait-Until -TimeoutMs 8000 -What "button $Pattern" -Condition {
        $script:found = Get-Buttons $Hwnd | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
        $null -ne $script:found
    } | Out-Null
    return $script:found
}

function Click-Element($Element) {
    $r = $Element.Current.BoundingRectangle
    $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
    Move-Pointer $x $y
    Start-Sleep -Milliseconds 200
    Send-Click $x $y
    Start-Sleep -Milliseconds 150
}

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }

# Starts the dock and waits until Do Not Disturb is read and the panels can
# open.
function Start-QuietDock {
    # How long Windows' quiet-hours object takes to answer this script, to
    # tell a slow Windows from a slow dock.
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $profileNow = [KaleoCi.Quiet]::Get()
    Write-Host "  Windows answered this script in $($timer.ElapsedMilliseconds) ms ($profileNow)"
    $at = Get-LogLength
    $run = Start-Dock $dock
    Wait-Until -TimeoutMs 30000 -What 'quiet ready' -Condition { (Read-LogSince $at) -match 'quiet: ready' } | Out-Null
    Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
    $line = ((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'quiet: ready' } | Select-Object -First 1)
    Write-Host "  log | $("$line".Trim())"
    if ($line -notmatch 'windows=true') {
        # Windows' object didn't answer at start-up (its server can fail to
        # start here): the dock tries again when the Control Center opens.
        Open-ControlCenter
        Wait-Until -TimeoutMs 30000 -What 'quiet reached later' -Condition { (Read-LogSince $at) -match "quiet: Windows' Do Not Disturb reached" } | Out-Null
        Write-Host '  log | reached on the Control Center open'
        Close-Panel
    }
    return $run
}

function Open-ControlCenter {
    $tile = Wait-Button (Get-DockHwnd) '^(Ethernet|Wi-Fi)'
    $since = Get-LogLength
    Click-Element $tile
    Wait-Until -TimeoutMs 5000 -What 'the Control Center' -Condition { ((Read-LogSince $since) -match 'panels: opened') -and (Test-PanelShown) } | Out-Null
    Move-Pointer 0 0
    Start-Sleep -Milliseconds 300
}

function Close-Panel {
    $hwnd = Get-PanelHwnd
    if ($hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)) { return }
    $tile = Wait-Button (Get-DockHwnd) '^(Ethernet|Wi-Fi)'
    Click-Element $tile
    Wait-Until -TimeoutMs 3000 -What 'the panel closes' -Condition { -not [KaleoCi.Native]::IsWindowVisible((Get-PanelHwnd)) } | Out-Null
    Move-Pointer 0 0
}

function Save-Screen([string]$Name) {
    $screen = Get-MonitorRect (Get-DockHwnd)
    $bitmap = Get-ScreenBitmap $screen.Left $screen.Top ($screen.Right - $screen.Left) ($screen.Bottom - $screen.Top)
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
}

# The user's own setting, the click on the tile, the profile Kaleo should
# have set, then an ending; afterwards Windows must hold the user's setting
# again and the journal must be gone.
function Test-PutBack([string]$How, [string]$UserProfile, [string]$KaleoSets, [scriptblock]$End) {
    [KaleoCi.Quiet]::Set($UserProfile)
    Assert ([KaleoCi.Quiet]::Get() -eq $UserProfile) "the user's profile should read back as $UserProfile"
    $run = Start-QuietDock
    $clock = Wait-Button (Get-DockHwnd) '^\d{1,2}:\d{2}\b'
    $quietNow = $UserProfile -ne $Off
    Assert (($clock.Current.Name -match 'Do not disturb is on') -eq $quietNow) "the clock should say Do not disturb is $quietNow ($($clock.Current.Name))"
    Open-ControlCenter
    $tile = Wait-Button (Get-PanelHwnd) '^Do not disturb'
    Click-Element $tile
    Wait-Until -TimeoutMs 5000 -What "Windows' profile $KaleoSets" -Condition { [KaleoCi.Quiet]::Get() -eq $KaleoSets } | Out-Null
    Assert ((Get-QuietJournal) -eq 'present') "the user's setting should be in the journal before ${How}"
    Wait-Until -TimeoutMs 5000 -What 'the clock follows' -Condition {
        $name = (Wait-Button (Get-DockHwnd) '^\d{1,2}:\d{2}\b').Current.Name
        ($name -match 'Do not disturb is on') -ne $quietNow
    } | Out-Null
    Save-Screen "dnd-$($How -replace '\W+', '-')-switched"
    Close-Panel
    & $End $run
    try {
        Wait-Until -TimeoutMs 20000 -What "the user's $UserProfile back" -Condition {
            ([KaleoCi.Quiet]::Get() -eq $UserProfile) -and ((Get-QuietJournal) -eq 'missing')
        } | Out-Null
    } catch {
        $log = Join-Path $script:DataDir 'logs\watchdog.log'
        if (Test-Path $log) { Get-Content $log -Tail 3 | ForEach-Object { Write-Host "  watchdog: $_" } }
        throw "after ${How} Windows has $([KaleoCi.Quiet]::Get()), journal $(Get-QuietJournal); the user had $UserProfile"
    }
    $log = Join-Path $script:DataDir 'logs\watchdog.log'
    if (Test-Path $log) { Get-Content $log -Tail 3 | ForEach-Object { Write-Host "  watchdog: $_" } }
}

# Install, the way a user would (per-user, no admin prompt).
Write-Host "Installing $Installer"
Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
$installDir = Split-Path $dock
$script:Watchdog = Join-Path $installDir 'kaleo-watchdog.exe'
Assert (Test-Path $script:Watchdog) 'watchdog is installed next to the app'
$runnerProfile = [KaleoCi.Quiet]::Get()
Write-Host "The runner's own profile: $runnerProfile"

if (-not $Stall) {
    Record 'Do Not Disturb: Quit puts the user''s "off" back' {
        Test-PutBack 'Quit' $Off $Priority { param($run) Stop-Dock $dock $run.Process }
    }

    Record 'Do Not Disturb: a crash puts the user''s alarms-only back (watchdog)' {
        Test-PutBack 'a crash' $Alarms $Off { param($run) Stop-Process -Id $run.Process.Id -Force }
    }

    Record 'Do Not Disturb: End task puts the user''s "off" back (watchdog)' {
        Test-PutBack 'End task' $Off $Priority {
            param($run)
            & taskkill.exe /PID $run.Process.Id | Out-Null
            Start-Sleep -Seconds 1
            if (-not $run.Process.HasExited) { & taskkill.exe /F /PID $run.Process.Id | Out-Null }
        }
    }

    Record 'Do Not Disturb: the menu''s Quit puts the user''s priority-only back' {
        # On is the user's own: the tile turns it off, and the exit puts it on.
        Test-PutBack 'the menu Quit' $Priority $Off {
            param($run)
            Invoke-DockMenuQuit
            Wait-Until -What 'the dock quitting' -Condition { $run.Process.HasExited } | Out-Null
        }
    }

    Record 'Do Not Disturb: uninstall while running puts it back' {
        Test-PutBack 'uninstall' $Off $Priority {
            param($run)
            Start-Process -FilePath (Join-Path $installDir 'uninstall.exe') -ArgumentList '/S' -Wait
            Wait-Until -TimeoutMs 30000 -What 'app gone' -Condition { $run.Process.HasExited } | Out-Null
        }
        Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
        Assert ((Find-InstalledDock) -eq $dock) 'reinstalled in the same place'
    }

    Record 'Do Not Disturb: when the watchdog dies too, the next start puts it back' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock
        Open-ControlCenter
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Wait-Until -TimeoutMs 5000 -What 'priority-only' -Condition { [KaleoCi.Quiet]::Get() -eq $Priority } | Out-Null
        # Power loss: the watchdog first, then the dock, so nothing restores.
        Get-WatchdogProcesses | Stop-Process -Force
        Stop-Process -Id $run.Process.Id -Force
        Start-Sleep -Seconds 2
        Assert ([KaleoCi.Quiet]::Get() -eq $Priority) 'nothing should have restored yet'
        Assert ((Get-QuietJournal) -eq 'present') 'the journal should still hold the user''s setting'
        $at = Get-LogLength
        $run = Start-QuietDock
        Assert ([KaleoCi.Quiet]::Get() -eq $Off) "the next start should put the user's off back (has $([KaleoCi.Quiet]::Get()))"
        Assert ((Get-QuietJournal) -eq 'missing') 'the journal should be gone'
        Assert ((Read-LogSince $at) -match 'quiet: the user''s Do Not Disturb setting is back') 'the start should log the restore'
        Stop-Dock $dock $run.Process
    }

    Record 'Do Not Disturb: a change the user makes in Windows afterwards is kept' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock
        Open-ControlCenter
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Wait-Until -TimeoutMs 5000 -What 'priority-only' -Condition { [KaleoCi.Quiet]::Get() -eq $Priority } | Out-Null
        Close-Panel
        # The user picks alarms-only in Windows; the clock keeps up without a
        # click on the dock (the watcher on Windows' saved setting).
        [KaleoCi.Quiet]::Set($Alarms)
        [KaleoCi.Quiet]::Set($Off)
        Wait-Until -TimeoutMs 5000 -What 'the clock sees Windows'' own switch' -Condition {
            (Wait-Button (Get-DockHwnd) '^\d{1,2}:\d{2}\b').Current.Name -notmatch 'Do not disturb is on'
        } | Out-Null
        [KaleoCi.Quiet]::Set($Alarms)
        Wait-Until -TimeoutMs 5000 -What 'the clock sees it on again' -Condition {
            (Wait-Button (Get-DockHwnd) '^\d{1,2}:\d{2}\b').Current.Name -match 'Do not disturb is on'
        } | Out-Null
        Stop-Dock $dock $run.Process
        Start-Sleep -Seconds 2
        Assert ([KaleoCi.Quiet]::Get() -eq $Alarms) "the user's later alarms-only should stay (has $([KaleoCi.Quiet]::Get()))"
        Assert ((Get-QuietJournal) -eq 'missing') 'the journal should be gone'
    }
}

# Windows' service can take minutes to answer (seen on the CI runner). A
# fake helper delay makes that happen on cue: while the file named by
# KALEO_CI_QUIET_STALL holds a time still to come, every helper call that
# reaches Windows waits for it first. The dock, its watchdog, their helpers
# and the uninstaller all inherit the variable from here. Each case runs on
# a fresh runner: the runner's own stall (docs/research-system-features.md)
# must not get in the way of the setup before the fake one.
Add-Type -Namespace KaleoCi -Name Hang -MemberDefinition @'
[DllImport("user32.dll")] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.IntPtr w, System.IntPtr l, uint flags, uint timeout, out System.IntPtr result);
'@
$script:StallFile = Join-Path $env:RUNNER_TEMP 'kaleo-quiet-stall.txt'
function Get-UnixMs { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }
function Start-QuietStall([int]$Seconds) {
    $until = (Get-UnixMs) + $Seconds * 1000
    Set-Content -Path $script:StallFile -Value $until -NoNewline
    Write-Host "  Windows 'stalls' for $Seconds s from now"
    return $until
}
if ($Stall) {
    Set-Content -Path $script:StallFile -Value 0 -NoNewline
    $env:KALEO_CI_QUIET_STALL = $script:StallFile
}

# The dock's window answers within a second (not hung), and UI Automation
# reads the clock through the web view within 3 s.
$script:slowestWindow = 0
$script:slowestUia = 0
function Test-Responsive([string]$When) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $out = [IntPtr]::Zero
    # WM_NULL, SMTO_ABORTIFHUNG
    $ok = [KaleoCi.Hang]::SendMessageTimeoutW((Get-DockHwnd), 0, [IntPtr]::Zero, [IntPtr]::Zero, 2, 1000, [ref]$out)
    $ms = $timer.ElapsedMilliseconds
    Assert ($ok -ne [IntPtr]::Zero) "the dock's window didn't answer within 1 s ($When)"
    $script:slowestWindow = [Math]::Max($script:slowestWindow, $ms)
    $timer.Restart()
    $clock = Get-Buttons (Get-DockHwnd) | Where-Object { $_.Current.Name -match '^\d{1,2}:\d{2}\b' } | Select-Object -First 1
    $ms = $timer.ElapsedMilliseconds
    Assert ($null -ne $clock) "UI Automation found no clock ($When)"
    Assert ($ms -lt 3000) "UI Automation took $ms ms to read the dock ($When)"
    $script:slowestUia = [Math]::Max($script:slowestUia, $ms)
}

# The Do not disturb tile in the open Control Center: waiting, on or off.
function Get-QuietTileState {
    $tile = Get-Buttons (Get-PanelHwnd) | Where-Object { $_.Current.Name -match '^Do not disturb' } | Select-Object -First 1
    if ($null -eq $tile) { return 'missing' }
    $name = $tile.Current.Name
    if ($name -match 'Waiting for Windows') { return 'waiting' }
    if ($name -match '\bOn$') { return 'on' }
    if ($name -match '\bOff$') { return 'off' }
    return "unreadable ($name)"
}

# What Windows really has, as the tile should say once it isn't waiting.
function Get-WindowsQuiet { if ([KaleoCi.Quiet]::Get() -eq $Off) { 'off' } else { 'on' } }

# Opens the Control Center, reads the tile, checks it against Windows and
# closes it again. A tile that claims a state Windows doesn't have fails.
function Read-QuietTile([string]$When) {
    Open-ControlCenter
    $state = Get-QuietTileState
    $windows = Get-WindowsQuiet
    Close-Panel
    Write-Host "  $When`: tile $state, Windows $windows"
    Assert ($state -eq 'waiting' -or $state -eq $windows) "the tile said $state while Windows had $windows ($When)"
    return $state
}

# Until the stall ends and the tile has caught up: the window and UI
# Automation every second, the Control Center and its tile every 15 s.
function Watch-Stall([long]$Until, [string]$Expect) {
    $states = [System.Collections.Generic.List[string]]::new()
    $nextPanel = 0
    while ($true) {
        $now = Get-UnixMs
        $left = [int](($Until - $now) / 1000)
        Test-Responsive "$left s of the stall left"
        if ($now -ge $nextPanel) {
            $states.Add((Read-QuietTile "$left s left"))
            $nextPanel = (Get-UnixMs) + 15000
            if ($now -gt $Until -and $states[-1] -ne 'waiting') { break }
        }
        Assert ($now -lt $Until + 30000) "the tile still says $($states[-1]) 30 s after the stall ended"
        Start-Sleep -Milliseconds 1000
        if ((Get-UnixMs) -gt $Until -and $states[-1] -eq 'waiting') { $nextPanel = 0 }
    }
    Assert ($states[0] -eq 'waiting') "the tile should wait for Windows first (said $($states[0]))"
    Assert ($states[-1] -eq $Expect) "the tile should end on $Expect (said $($states[-1]))"
    Write-Host "  tile states: $($states -join ', '); slowest window answer $script:slowestWindow ms, slowest UI Automation read $script:slowestUia ms"
}

if ($Stall -eq 'start') {
    Record 'Do Not Disturb: a 120 s stall at start-up never blocks the dock' {
        [KaleoCi.Quiet]::Set($Priority)
        $until = Start-QuietStall 120
        $at = Get-LogLength
        $run = Start-Dock $dock
        Write-Host "  dock visible in $($run.WallMs) ms"
        Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
        Assert ((Read-LogSince $at) -notmatch 'quiet: ready') 'the start-up call should still be waiting on Windows'
        Open-ControlCenter
        Assert ((Get-QuietTileState) -eq 'waiting') "the tile should wait for Windows (says $(Get-QuietTileState))"
        Save-Screen 'dnd-waiting-for-windows'
        # A click while waiting does nothing.
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Start-Sleep -Milliseconds 500
        Close-Panel
        Assert ([KaleoCi.Quiet]::Get() -eq $Priority) 'a click while waiting must not switch Windows'
        # Warm screen works meanwhile: its own thread, nothing to do with Windows'
        # Do Not Disturb.
        Open-ControlCenter
        $warm = Wait-Button (Get-PanelHwnd) '^Warm screen'
        Click-Element $warm
        Wait-Until -TimeoutMs 3000 -What 'Warm screen on' -Condition { (Read-LogSince $at) -match 'warm screen: switched on=true done=true' } | Out-Null
        Click-Element (Wait-Button (Get-PanelHwnd) '^Warm screen')
        Wait-Until -TimeoutMs 3000 -What 'Warm screen off' -Condition { (Read-LogSince $at) -match 'warm screen: switched on=false done=true' } | Out-Null
        Close-Panel
        Watch-Stall $until 'on'
        $line = ((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'quiet: ready' } | Select-Object -First 1)
        Write-Host "  log | $("$line".Trim())"
        Assert ($line -match 'windows=true') 'Windows should be reached once the stall ends'
        Stop-Dock $dock $run.Process
    }
}

if ($Stall -eq 'quit') {
    Record 'Do Not Disturb: a switch during a 120 s stall, then quit, puts the user''s setting back' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock
        Open-ControlCenter
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Wait-Until -TimeoutMs 5000 -What 'priority-only' -Condition { [KaleoCi.Quiet]::Get() -eq $Priority } | Out-Null
        Wait-Until -TimeoutMs 5000 -What 'the tile on' -Condition { (Get-QuietTileState) -eq 'on' } | Out-Null
        $until = Start-QuietStall 120
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Wait-Until -TimeoutMs 3000 -What 'the tile waiting' -Condition { (Get-QuietTileState) -eq 'waiting' } | Out-Null
        Save-Screen 'dnd-switch-waiting-for-windows'
        # A second click while waiting does nothing.
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Start-Sleep -Seconds 2
        Assert ((Get-QuietTileState) -eq 'waiting') "the tile should still wait (says $(Get-QuietTileState))"
        Assert ([KaleoCi.Quiet]::Get() -eq $Priority) 'Windows has not answered, so nothing should have switched'
        Close-Panel
        Test-Responsive 'with a switch waiting'
        $timer = [Diagnostics.Stopwatch]::StartNew()
        Stop-Dock $dock $run.Process
        $quitMs = $timer.ElapsedMilliseconds
        Write-Host "  quit took $quitMs ms"
        Assert ($quitMs -lt 6000) "quit took $quitMs ms with Windows stalled"
        if ((Get-UnixMs) -lt $until - 5000) {
            Assert ([KaleoCi.Quiet]::Get() -eq $Priority) 'nothing reaches Windows during the stall'
            Assert ((Get-QuietJournal) -eq 'present') 'the journal should hold the user''s setting during the stall'
        }
        $timer.Restart()
        Wait-Until -TimeoutMs ([int]($until - (Get-UnixMs)) + 30000) -What "the user's off back after the stall" -Condition {
            ([KaleoCi.Quiet]::Get() -eq $Off) -and ((Get-QuietJournal) -eq 'missing')
        } | Out-Null
        Write-Host "  the user's off was back $([int]((Get-UnixMs) - $until)) ms after the stall ended"
        # Nothing switches it again later (the late switch was dropped).
        Start-Sleep -Seconds 5
        Assert ([KaleoCi.Quiet]::Get() -eq $Off) "the user's off should stay (has $([KaleoCi.Quiet]::Get()))"
        $log = Join-Path $script:DataDir 'logs\watchdog.log'
        if (Test-Path $log) { Get-Content $log -Tail 4 | ForEach-Object { Write-Host "  watchdog: $_" } }
    }
    # Started again straight after that Quit, Windows still stalled: the
    # dock starts at once (the put-back waiting on Windows used to keep the
    # instance lock, and a copy started within 5 s gave up as "already
    # running"), its tile waits, and the user's setting is still back once
    # Windows answers.
    Record 'Do Not Disturb: starting again right after a quit during a 120 s stall starts at once' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock
        Open-ControlCenter
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Wait-Until -TimeoutMs 5000 -What 'priority-only' -Condition { [KaleoCi.Quiet]::Get() -eq $Priority } | Out-Null
        Wait-Until -TimeoutMs 5000 -What 'the tile on' -Condition { (Get-QuietTileState) -eq 'on' } | Out-Null
        Close-Panel
        $until = Start-QuietStall 120
        Stop-Dock $dock $run.Process
        $at = Get-LogLength
        $run = Start-Dock $dock
        Write-Host "  started again: dock visible in $($run.WallMs) ms"
        Assert ($run.WallMs -lt 5000) "starting again took $($run.WallMs) ms"
        Assert ((Read-LogSince $at) -notmatch 'already running') 'the new copy must not take the put-back for a running dock'
        Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
        Watch-Stall $until 'off'
        Wait-Until -TimeoutMs 30000 -What "the user's off back, the journal gone" -Condition {
            ([KaleoCi.Quiet]::Get() -eq $Off) -and ((Get-QuietJournal) -eq 'missing')
        } | Out-Null
        Stop-Dock $dock $run.Process
        Assert ([KaleoCi.Quiet]::Get() -eq $Off) "the user's off should stay after the second quit (has $([KaleoCi.Quiet]::Get()))"
        $log = Join-Path $script:DataDir 'logs\watchdog.log'
        if (Test-Path $log) { Get-Content $log -Tail 6 | ForEach-Object { Write-Host "  watchdog: $_" } }
    }
}

if ($Stall -eq 'uninstall') {
    Record 'Do Not Disturb: uninstall during a 120 s stall finishes in bounded time and puts it back' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock
        Open-ControlCenter
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Wait-Until -TimeoutMs 5000 -What 'priority-only' -Condition { [KaleoCi.Quiet]::Get() -eq $Priority } | Out-Null
        Close-Panel
        $until = Start-QuietStall 120
        $timer = [Diagnostics.Stopwatch]::StartNew()
        Start-Process -FilePath (Join-Path $installDir 'uninstall.exe') -ArgumentList '/S' -Wait
        # The uninstaller runs from a copy of itself (Au_.exe): it is done once
        # that copy has ended and the app's files are gone.
        Wait-Until -TimeoutMs 200000 -What 'the uninstaller done' -Condition {
            -not (Test-Path $dock) -and @(Get-Process -Name 'Au_*' -ErrorAction SilentlyContinue).Count -eq 0
        } | Out-Null
        $uninstallMs = $timer.ElapsedMilliseconds
        Write-Host "  uninstall took $([int]($uninstallMs / 1000)) s ($([int](($until - (Get-UnixMs)) / 1000)) s of the stall left)"
        Assert ($uninstallMs -lt 180000) "uninstall took $uninstallMs ms"
        Assert ($run.Process.HasExited) 'the dock should be gone'
        Assert ([KaleoCi.Quiet]::Get() -eq $Off) "the user's off should be back once uninstall finishes (has $([KaleoCi.Quiet]::Get()))"
        Assert ((Get-QuietJournal) -eq 'missing') 'the journal should be gone'
        Set-Content -Path $script:StallFile -Value 0 -NoNewline
        Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
        Assert ((Find-InstalledDock) -eq $dock) 'reinstalled in the same place'
    }
}

Remove-Item Env:\KALEO_CI_QUIET_STALL -ErrorAction SilentlyContinue

# Warm screen. An off-white card fills the screen; the tint makes it warm,
# and any ending of the dock takes the tint with it.
$card = [Drawing.ColorTranslator]::FromHtml('#F7F5F0')
function Get-Probe {
    $screen = Get-MonitorRect (Get-DockHwnd)
    return Get-ScreenPixel ([int](($screen.Left + $screen.Right) / 2)) ([int](($screen.Top + $screen.Bottom) / 3))
}
function Test-Warm($Pixel) {
    [math]::Abs($Pixel.R - $card.R) -le 6 -and [math]::Abs($Pixel.G - [math]::Round($card.G * 0.85)) -le 6 -and [math]::Abs($Pixel.B - [math]::Round($card.B * 0.6)) -le 6
}
function Test-Plain($Pixel) { (Get-ColourDistance $Pixel $card) -le 6 }

if (-not $Stall) {
    foreach ($ending in 'Quit', 'a crash') {
        Record "Warm screen: on, then gone after $ending" {
            $backdrop = Start-Backdrop '#F7F5F0'
            try {
                $run = Start-QuietDock
                Assert (Test-Plain (Get-Probe)) "the card should read $(Format-Colour $card) before ($(Format-Colour (Get-Probe)))"
                Open-ControlCenter
                $tile = Wait-Button (Get-PanelHwnd) '^Warm screen'
                Click-Element $tile
                Close-Panel
                Wait-Until -TimeoutMs 3000 -What 'the warm tint' -Condition { Test-Warm (Get-Probe) } | Out-Null
                Write-Host "  warm: $(Format-Colour (Get-Probe))"
                Save-Screen "warm-on-$($ending -replace '\W+', '-')"
                if ($ending -eq 'Quit') { Stop-Dock $dock $run.Process } else { Stop-Process -Id $run.Process.Id -Force }
                Wait-Until -TimeoutMs 3000 -What 'the tint gone' -Condition { Test-Plain (Get-Probe) } | Out-Null
                Write-Host "  after ${ending}: $(Format-Colour (Get-Probe))"
            } finally {
                Stop-Process -Id $backdrop.Id -Force -ErrorAction SilentlyContinue
            }
        }
    }
}

[KaleoCi.Quiet]::Set($runnerProfile)
# Every slow helper call, split into its wait for a turn and its wait for
# Windows (watchdog.log keeps them even when the dock was ended mid-call).
$helperLog = Join-Path $script:DataDir 'logs\watchdog.log'
if (Test-Path $helperLog) {
    Select-String -Path $helperLog -Pattern 'Do Not Disturb helper' | ForEach-Object { Write-Host "  slow helper: $($_.Line)" }
}
$results | Format-Table -AutoSize | Out-String | Write-Host
$table = ($results | ForEach-Object { "| $($_.Test) | $($_.Result) | $($_.Detail) |" }) -join "`n"
"### Do Not Disturb $(if ($Stall) { "while Windows stalls ($Stall)" } else { 'and Warm screen' })`n`n| Test | Result | Detail |`n|---|---|---|`n$table`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
$results | ConvertTo-Json | Out-File (Join-Path $OutDir 'quiet.json')
if ($results | Where-Object Result -ne 'pass') { exit 1 }
