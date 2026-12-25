# Do Not Disturb and Warm screen on a real Windows desktop. The exit rule
# (owner, 2026-12-22, docs/decisions.md): a switch the user makes by hand
# (the Control Center tile, Windows' own button or Settings) stays as they
# left it on Quit, crash, End task and uninstall; only a change Kaleo made
# on its own is put back, and only if the user hasn't switched it by hand
# since. The warm tint must never outlive the dock.
#
# The tiles are clicked with the mouse in the real Control Center of the
# installed dock. Nothing in the shipped app changes Do Not Disturb on its
# own yet, so Kaleo's own change comes from the bench build on cue
# (`quiet-auto`, src-tauri/src/bench.rs). Windows' setting is read back
# through the same shell object Windows' own button uses. Exits non-zero on
# any failure.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    # The bench build (kaleo-dock-bench.exe and its watchdog).
    [Parameter(Mandatory)] [string]$BenchDir,
    # One "Windows stalls" case, each on a fresh runner (see below); none
    # runs the exit cases and Warm screen.
    [ValidateSet('', 'start', 'quit', 'uninstall', 'switch', 'away')] [string]$Stall = ''
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# Windows' quiet-hours setting, as a user's own toggle would change it.
Add-Type -Path (Join-Path $PSScriptRoot 'Quiet.cs')
. "$PSScriptRoot\SavedQuiet.ps1"

$Off = 'Microsoft.QuietHoursProfile.Unrestricted'
$Priority = 'Microsoft.QuietHoursProfile.PriorityOnly'
$Alarms = 'Microsoft.QuietHoursProfile.AlarmsOnly'
$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]

$results = [System.Collections.Generic.List[object]]::new()
function Record([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    $script:SetupTimer = [Diagnostics.Stopwatch]::StartNew()
    $script:SetupAllowanceMs = $SetupAllowance
    try {
        & $Body
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'pass'; Detail = '' })
        Write-Host "PASS $Name"
    } catch {
        # This script's own question to Windows went unanswered after every
        # try (Quiet.cs): nothing Kaleo did was judged. Not a failure of the
        # app, and never a pass: it is counted and named at the end.
        $own = $null
        for ($e = $_.Exception; $null -ne $e -and $null -eq $own; $e = $e.InnerException) { if ($e -is [KaleoCi.QuietUnreadable]) { $own = $e } }
        if ($null -ne $own) {
            $results.Add([pscustomobject]@{ Test = $Name; Result = 'NOT JUDGED'; Detail = $own.Message })
            Write-Host "::error::NOT JUDGED $Name : $($own.Message)"
        } else {
            $results.Add([pscustomobject]@{ Test = $Name; Result = 'FAIL'; Detail = "$_" })
            Write-Host "::error::FAIL $Name : $_"
        }
        if (Test-Path $script:LogFile) { Get-Content $script:LogFile -Tail 30 | ForEach-Object { Write-Host "  log: $_" } }
    } finally {
        Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 500
        if (Test-Path $script:Watchdog) { Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow }
        Write-Host '::endgroup::'
    }
}

function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }

# Read from the disk, not through the watchdog: the uninstall test removes
# the watchdog.
function Get-QuietJournal { if (Test-Path (Join-Path $script:DataDir 'quiet-journal.json')) { 'present' } else { 'missing' } }

# Who made the last change, as the journal says: manual, auto, or missing.
function Get-QuietOrigin {
    $path = Join-Path $script:DataDir 'quiet-journal.json'
    if (-not (Test-Path $path)) { return 'missing' }
    try { return [string](Get-Content $path -Raw | ConvertFrom-Json).last } catch { return 'unreadable' }
}

# Runner-only allowance (owner, 2026-12-22). On GitHub's runner, Windows'
# Do Not Disturb service sometimes takes about 120 s to answer a new
# process; on the owner's Windows 11 PC every helper call answered in 33 to
# 189 ms (11 dock switches, Read, Check, the put-back on Quit 102 ms) and a
# fresh start after Quit checked Windows in 38 ms. So on a CI runner, and
# only in the exit cases (not the stall cases, whose timing is the test),
# the waits for "quiet ready", for a helper's answer and for the put-back
# may each run up to 2 minutes 15 seconds in all (the orchestrator,
# 2026-12-25: Windows took up to 122 s, so 5 s plus 2 minutes left only
# 3 s to spare). How long each took is written down, a switch that never
# comes still fails, and every check after a wait is as strict as ever.
#
# In the stall cases (owner, 2026-12-24) only the setup, before the staged
# stall, may take up to 2 minutes longer, all its waits together: Windows
# took 121 s to answer there once, and the case never came to its test.
# From the stall on (Close-Setup) nothing is allowed.
$script:RunnerLimitMs = if ($env:GITHUB_ACTIONS -eq 'true' -and -not $Stall) { 135000 } else { 0 }
$SetupAllowance = if ($env:GITHUB_ACTIONS -eq 'true' -and $Stall) { 120000 } else { 0 }
$script:SetupAllowanceMs = 0

function Wait-Quiet([string]$What, [int]$TimeoutMs, [scriptblock]$Condition) {
    $allowance = [Math]::Max(0, $script:RunnerLimitMs - $TimeoutMs) + $script:SetupAllowanceMs
    $timer = [Diagnostics.Stopwatch]::StartNew()
    try {
        Wait-Until -TimeoutMs ($TimeoutMs + $allowance) -What $What -Condition $Condition | Out-Null
    } catch {
        Write-Host "  not in time: $What"
        Show-Quiet
        throw
    }
    $ms = $timer.ElapsedMilliseconds
    if ($ms -gt $TimeoutMs) {
        Write-Host "  runner-only allowance used: $What took $ms ms (limit $TimeoutMs ms, plus up to $allowance ms on a CI runner)"
        $script:SetupAllowanceMs = [Math]::Max(0, $script:SetupAllowanceMs - ($ms - $TimeoutMs))
    } elseif ($allowance -gt 0) {
        Write-Host "  $What in $ms ms (runner-only allowance not needed)"
    }
}

# The setup of a stall case ends here, and with it its allowance.
function Close-Setup {
    Write-Host "  the setup before the staged hang took $($script:SetupTimer.ElapsedMilliseconds) ms"
    $script:SetupAllowanceMs = 0
}

# The bench build, which makes Kaleo's own change on cue.
$script:BenchDock = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$script:AutoCue = 'renderer-limit,quiet-auto'
# "Keep it on" in a Smart moment's toast, by the bench cue: Do Not Disturb
# on as the user's own wish.
function Send-QuietKeep {
    $name = 'Local\KaleoBench.QuietKeep'
    $script:cue = $null
    Wait-Until -TimeoutMs 5000 -What "the bench cue $name" -Condition {
        try { $script:cue = [Threading.EventWaitHandle]::OpenExisting($name); $true } catch { $false }
    } | Out-Null
    try { [void]$script:cue.Set() } finally { $script:cue.Dispose() }
    Write-Host '  the user keeps Do Not Disturb on (bench cue)'
}
function Send-QuietCue([bool]$On) {
    $name = if ($On) { 'Local\KaleoBench.QuietAuto.On' } else { 'Local\KaleoBench.QuietAuto.Off' }
    $script:cue = $null
    Wait-Until -TimeoutMs 5000 -What "the bench cue $name" -Condition {
        try { $script:cue = [Threading.EventWaitHandle]::OpenExisting($name); $true } catch { $false }
    } | Out-Null
    try { [void]$script:cue.Set() } finally { $script:cue.Dispose() }
    Write-Host "  Kaleo switches Do Not Disturb $(if ($On) { 'on' } else { 'off' }) on its own (bench cue)"
}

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

# Starts the dock (the installed one, or the bench build with $Bench) and
# waits until Do Not Disturb is read and the panels can open. The run says
# which program it is, for Stop-Dock.
function Start-QuietDock([string]$Exe = $script:dock, [string]$Bench = '') {
    # How long Windows' quiet-hours object takes to answer this script, to
    # tell a slow Windows from a slow dock.
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $profileNow = [KaleoCi.Quiet]::Get()
    Write-Host "  Windows answered this script in $($timer.ElapsedMilliseconds) ms ($profileNow)"
    $at = Get-LogLength
    $run = Start-Dock $Exe $Bench
    $run | Add-Member -NotePropertyName Exe -NotePropertyValue $Exe
    Wait-Quiet 'quiet ready' 30000 { (Read-LogSince $at) -match 'quiet: ready' }
    Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
    $line = ((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'quiet: ready' } | Select-Object -First 1)
    Write-Host "  log | $("$line".Trim())"
    if ($line -notmatch 'windows=true') {
        # Windows' object didn't answer at start-up (its server can fail to
        # start here): the dock tries again when the Control Center opens.
        Open-ControlCenter
        Wait-Quiet 'quiet reached later' 30000 { (Read-LogSince $at) -match "quiet: Windows' Do Not Disturb reached" }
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

# A Do not disturb widget (M) on the desktop from the next start, or with
# $false none. The settings are the installed dock's own from an earlier case.
function Set-QuietWidget([bool]$There) {
    $file = Join-Path $script:DataDir 'settings.json'
    if (-not $There -and -not (Test-Path $file)) { return }
    Assert (Test-Path $file) 'an earlier case should have left settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    $items = @(if ($There) { [pscustomobject]@{ id = 1; kind = 'doNotDisturb'; size = 'M'; x = 24; y = 24 } })
    $settings.widgets.items = $items
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
}

# A button of the widget by its name, once it can be pressed: while Windows
# hasn't answered they are all disabled.
function Wait-WidgetButton([string]$Name) {
    $wanted = New-Object Windows.Automation.AndCondition(
        (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)),
        (New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
    $script:found = $null
    Wait-Quiet "the widget's $Name button" 15000 {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
        if ($hwnd -eq [IntPtr]::Zero) { return $false }
        $script:found = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $wanted)
        $null -ne $script:found -and $script:found.Current.IsEnabled
    }
    return $script:found
}

# The user's own setting, one change, then an ending. The change is a click
# on the tile (by hand, in the installed dock), Kaleo's own (the bench cue),
# a press in the Do not disturb widget (its switch by hand, or "30 min",
# which Kaleo owes an end) or the user's own switch in Windows; $Sets is the
# profile it should leave. Afterwards the exit rule has
# run (the journal is gone) and Windows must hold $After, and still hold it
# a moment later.
function Test-Ending([string]$How, [string]$UserProfile, [ValidateSet('tile', 'auto', 'widget switch', 'widget 30 min', 'Windows')] [string]$Change, [string]$Sets, [string]$After, [scriptblock]$End) {
    [KaleoCi.Quiet]::Set($UserProfile)
    Assert ([KaleoCi.Quiet]::Get() -eq $UserProfile) "the user's profile should read back as $UserProfile"
    $run = if ($Change -eq 'auto') { Start-QuietDock $script:BenchDock $script:AutoCue } else { Start-QuietDock }
    $clock = Wait-Button (Get-DockHwnd) '^\d{1,2}:\d{2}\b'
    $quietNow = $UserProfile -ne $Off
    Assert (($clock.Current.Name -match 'Do not disturb is on') -eq $quietNow) "the clock should say Do not disturb is $quietNow ($($clock.Current.Name))"
    if ($Change -eq 'tile') {
        Open-ControlCenter
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
    } elseif ($Change -like 'widget *') {
        # The widgets sit under every app, the runner's terminal included.
        (New-Object -ComObject Shell.Application).MinimizeAll()
        Start-Sleep -Milliseconds 800
        Click-Element (Wait-WidgetButton $(if ($Change -eq 'widget switch') { 'Do not disturb' } else { '30 min' }))
        Move-Pointer 0 0
    } elseif ($Change -eq 'Windows') {
        [KaleoCi.Quiet]::Set($Sets)
    } else {
        Send-QuietCue (-not $quietNow)
    }
    Wait-Quiet "Windows' profile $Sets" 5000 { [KaleoCi.Quiet]::Get() -eq $Sets }
    # A switch in Windows reaches the dock, and its journal, a moment later. If
    # Kaleo has changed nothing, there may be no journal: nothing to put back.
    $origin = if ($Change -in 'auto', 'widget 30 min') { @('auto') } elseif ($Change -eq 'Windows') { @('manual', 'missing') } else { @('manual') }
    Assert ((Get-QuietOrigin) -in $origin) "the journal should say the last change was $($origin -join ' or ') before ${How} (says $(Get-QuietOrigin))"
    Wait-Quiet 'the clock follows' 5000 {
        $name = (Wait-Button (Get-DockHwnd) '^\d{1,2}:\d{2}\b').Current.Name
        ($name -match 'Do not disturb is on') -ne $quietNow
    }
    Save-Screen "dnd-$($How -replace '\W+', '-')-switched"
    Close-Panel
    & $End $run
    $log = Join-Path $script:DataDir 'logs\watchdog.log'
    try {
        Wait-Quiet "Windows' $After after ${How}, the journal gone" 20000 {
            ([KaleoCi.Quiet]::Get() -eq $After) -and ((Get-QuietJournal) -eq 'missing')
        }
    } catch {
        if (Test-Path $log) { Get-Content $log -Tail 3 | ForEach-Object { Write-Host "  watchdog: $_" } }
        throw "after ${How} Windows has $([KaleoCi.Quiet]::Get()), journal $(Get-QuietJournal); it should have $After"
    }
    Start-Sleep -Seconds 2
    Assert ([KaleoCi.Quiet]::Get() -eq $After) "after ${How} Windows should keep $After (has $([KaleoCi.Quiet]::Get()))"
    if (Test-Path $log) { Get-Content $log -Tail 3 | ForEach-Object { Write-Host "  watchdog: $_" } }
}

# Ends the dock the way Task Manager's End task does.
$script:EndTask = {
    param($run)
    & taskkill.exe /F /PID $run.Process.Id | Out-Null
    Wait-Until -What 'the dock gone' -Condition { $run.Process.HasExited } | Out-Null
}
$script:Quit = { param($run) Stop-Dock $run.Exe $run.Process }

# Power loss: the watchdog first, then the dock, so nothing applies the rule.
function Stop-Everything($run) {
    Get-WatchdogProcesses | Stop-Process -Force
    Stop-Process -Id $run.Process.Id -Force
    Start-Sleep -Seconds 2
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

# The tile's state while the Control Center is open, once it isn't waiting.
function Wait-TileSettled([string]$State) {
    Wait-Quiet "the tile $State" 5000 { (Get-QuietTileState) -eq $State }
}

# Install, the way a user would (per-user, no admin prompt).
Write-Host "Installing $Installer"
$null = Install-Dock $Installer
$dock = Find-InstalledDock
$installDir = Split-Path $dock
$script:Watchdog = Join-Path $installDir 'kaleo-watchdog.exe'
Assert (Test-Path $script:Watchdog) 'watchdog is installed next to the app'
Assert (Test-Path $script:BenchDock) 'the bench build is there'
$runnerProfile = [KaleoCi.Quiet]::Get()
Write-Host "The runner's own profile: $runnerProfile"

if (-not $Stall) {
    # (a) A switch by hand is the user's: every ending leaves it.
    Record 'Do Not Disturb: switched on by hand, it stays on after Quit' {
        Test-Ending 'Quit after a switch by hand' $Off 'tile' $Priority $Priority $script:Quit
        [KaleoCi.Quiet]::Set($Off)
    }

    Record 'Do Not Disturb: switched on by hand, it stays on after End task (watchdog)' {
        Test-Ending 'End task after a switch by hand' $Off 'tile' $Priority $Priority $script:EndTask
        [KaleoCi.Quiet]::Set($Off)
    }

    # (b) Kaleo's own change is put back, to the exact profile from before.
    Record 'Do Not Disturb: Kaleo''s own on is put back on Quit' {
        Test-Ending 'Quit after an automatic on' $Off 'auto' $Priority $Off $script:Quit
    }

    Record 'Do Not Disturb: Kaleo''s own on is put back on End task (watchdog)' {
        Test-Ending 'End task after an automatic on' $Off 'auto' $Priority $Off $script:EndTask
    }

    Record 'Do Not Disturb: a crash puts the user''s alarms-only back after Kaleo''s own off (watchdog)' {
        Test-Ending 'a crash after an automatic off' $Alarms 'auto' $Off $Alarms { param($run) Stop-Process -Id $run.Process.Id -Force }
    }

    Record 'Do Not Disturb: the menu''s Quit puts the user''s priority-only back after Kaleo''s own off' {
        Test-Ending 'the menu Quit after an automatic off' $Priority 'auto' $Off $Priority {
            param($run)
            Invoke-DockMenuQuit
            Wait-Until -What 'the dock quitting' -Condition { $run.Process.HasExited } | Out-Null
        }
    }

    Record 'Do Not Disturb: uninstall while running keeps a switch by hand' {
        Test-Ending 'uninstall after a switch by hand' $Off 'tile' $Priority $Priority {
            param($run)
            Start-Process -FilePath (Join-Path $installDir 'uninstall.exe') -ArgumentList '/S' -Wait
            Wait-Until -TimeoutMs 30000 -What 'app gone' -Condition { $run.Process.HasExited } | Out-Null
        }
        [KaleoCi.Quiet]::Set($Off)
        $null = Install-Dock $Installer
        Assert ((Find-InstalledDock) -eq $dock) 'reinstalled in the same place'
    }

    Record 'Do Not Disturb: uninstall while running puts Kaleo''s own on back' {
        Test-Ending 'uninstall after an automatic on' $Off 'auto' $Priority $Off {
            param($run)
            Start-Process -FilePath (Join-Path $installDir 'uninstall.exe') -ArgumentList '/S' -Wait
            Wait-Until -TimeoutMs 30000 -What 'app gone' -Condition { $run.Process.HasExited } | Out-Null
        }
        $null = Install-Dock $Installer
        Assert ((Find-InstalledDock) -eq $dock) 'reinstalled in the same place'
    }

    # The Do not disturb widget: with an end ("30 min") the switch is Kaleo's
    # own, because nothing would be left to end it, so the watchdog puts it
    # back when the dock is killed. Its plain switch, and the user's own
    # switch in Windows, stay.
    Record 'Do Not Disturb: the widget''s "30 min" is put back when the dock is killed (watchdog)' {
        Set-QuietWidget $true
        Test-Ending 'End task after the widget 30 min' $Off 'widget 30 min' $Priority $Off $script:EndTask
    }

    Record 'Do Not Disturb: the widget''s "30 min" is put back on Quit' {
        Set-QuietWidget $true
        Test-Ending 'Quit after the widget 30 min' $Off 'widget 30 min' $Priority $Off $script:Quit
    }

    Record 'Do Not Disturb: the widget''s own switch stays on when the dock is killed (watchdog)' {
        Set-QuietWidget $true
        Test-Ending 'End task after the widget switch' $Off 'widget switch' $Priority $Priority $script:EndTask
        [KaleoCi.Quiet]::Set($Off)
    }

    Record 'Do Not Disturb: switched on in Windows, it stays on when the dock is killed (watchdog)' {
        Set-QuietWidget $true
        Test-Ending 'End task after a switch in Windows' $Off 'Windows' $Priority $Priority $script:EndTask
        [KaleoCi.Quiet]::Set($Off)
    }
    Set-QuietWidget $false

    # (c) A switch by hand after Kaleo's own change takes it over: the tile
    # off and on again ends where a put-back would not.
    Record 'Do Not Disturb: Kaleo''s own on, then switched by hand, is kept on Quit' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Send-QuietCue $true
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        Assert ((Get-QuietOrigin) -eq 'auto') "the journal should say auto (says $(Get-QuietOrigin))"
        Open-ControlCenter
        Wait-TileSettled 'on'
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Wait-Quiet 'off by hand' 5000 { [KaleoCi.Quiet]::Get() -eq $Off }
        Wait-TileSettled 'off'
        Assert ((Get-QuietOrigin) -eq 'manual') "the journal should say manual after the tile (says $(Get-QuietOrigin))"
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Wait-Quiet 'on again by hand' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        Wait-TileSettled 'on'
        Close-Panel
        & $script:Quit $run
        Wait-Quiet 'the journal gone after Quit' 20000 { (Get-QuietJournal) -eq 'missing' }
        Start-Sleep -Seconds 2
        Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "the user's own on should stay; a put-back would have turned it off (has $([KaleoCi.Quiet]::Get()))"
        [KaleoCi.Quiet]::Set($Off)
    }

    # KD-108: "Keep it on" in a Smart moment's toast. Kaleo's own on is
    # already what Windows shows, so there is nothing to switch, but it is
    # the user's from then on: the journal says so and Quit leaves it on.
    # The cue makes the call the toast's button makes.
    Record 'Do Not Disturb: Kaleo''s own on, then Keep it on, stays on after Quit' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Send-QuietCue $true
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        Assert ((Get-QuietOrigin) -eq 'auto') "the journal should say auto (says $(Get-QuietOrigin))"
        Send-QuietKeep
        Wait-Quiet 'the journal says it is the user''s' 10000 { (Get-QuietOrigin) -eq 'manual' }
        Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "Keep it on switches nothing (has $([KaleoCi.Quiet]::Get()))"
        & $script:Quit $run
        Wait-Quiet 'the journal gone after Quit' 20000 { (Get-QuietJournal) -eq 'missing' }
        Start-Sleep -Seconds 2
        Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "what the user kept should stay on; a put-back would have turned it off (has $([KaleoCi.Quiet]::Get()))"
        [KaleoCi.Quiet]::Set($Off)
    }

    # The same with Windows' own switch: the dock reads each change Windows
    # reports and journals it as the user's, even one that ends on the very
    # profile Kaleo had set.
    Record 'Do Not Disturb: Kaleo''s own on, then switched in Windows, is kept on Quit' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Send-QuietCue $true
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        # The user picks alarms-only in Windows, then off; the clock keeps up
        # without a click on the dock (the watcher on Windows' saved setting).
        [KaleoCi.Quiet]::Set($Alarms)
        [KaleoCi.Quiet]::Set($Off)
        Wait-Quiet 'the clock sees Windows'' own switch' 5000 {
            (Wait-Button (Get-DockHwnd) '^\d{1,2}:\d{2}\b').Current.Name -notmatch 'Do not disturb is on'
        }
        Wait-Quiet 'the journal says manual' 5000 { (Get-QuietOrigin) -eq 'manual' }
        [KaleoCi.Quiet]::Set($Priority)
        Wait-Quiet 'the clock sees it on again' 5000 {
            (Wait-Button (Get-DockHwnd) '^\d{1,2}:\d{2}\b').Current.Name -match 'Do not disturb is on'
        }
        & $script:Quit $run
        Wait-Quiet 'the journal gone after Quit' 20000 { (Get-QuietJournal) -eq 'missing' }
        Start-Sleep -Seconds 2
        Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "the user's own on from Windows should stay (has $([KaleoCi.Quiet]::Get()))"
        [KaleoCi.Quiet]::Set($Off)
    }

    Record 'Do Not Disturb: when the watchdog dies too, the next start puts Kaleo''s own on back' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Send-QuietCue $true
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        Show-SavedQuiet 'while it is on'
        Stop-Everything $run
        Show-SavedQuiet 'with Kaleo gone'
        Assert ([KaleoCi.Quiet]::Get() -eq $Priority) 'nothing should have restored yet'
        Assert ((Get-QuietOrigin) -eq 'auto') 'the journal should still say Kaleo made the change'
        $at = Get-LogLength
        $run = Start-QuietDock
        Assert ([KaleoCi.Quiet]::Get() -eq $Off) "the next start should put the user's off back (has $([KaleoCi.Quiet]::Get()))"
        Assert ((Get-QuietJournal) -eq 'missing') 'the journal should be gone'
        Assert ((Read-LogSince $at) -match 'quiet: the user''s Do Not Disturb setting is back') 'the start should log the restore'
        Stop-Dock $dock $run.Process
    }

    # Windows' object can go on saying a few stray characters for the
    # profile (seen in the case above, run 51529172648). Staged here: the
    # helpers read garbage, so only the name Windows saved is left.
    Record 'Do Not Disturb: while Windows says garbage, the name it saved still puts Kaleo''s own on back' {
        $words = Join-Path $env:RUNNER_TEMP 'kaleo-quiet-garbled.txt'
        Set-Content -Path $words -Value 0 -NoNewline
        $env:KALEO_CI_QUIET_STALL = $words
        try {
            [KaleoCi.Quiet]::Set($Off)
            $run = Start-QuietDock $script:BenchDock $script:AutoCue
            Send-QuietCue $true
            Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
            Stop-Everything $run
            Assert ((Get-QuietOrigin) -eq 'auto') 'the journal should still say Kaleo made the change'
            Show-SavedQuiet 'while it is on'
            Set-Content -Path $words -Value 'garbled' -NoNewline
            $run = Start-QuietDock
            Wait-Quiet 'off again, the journal gone' 30000 {
                ([KaleoCi.Quiet]::Get() -eq $Off) -and ((Get-QuietJournal) -eq 'missing')
            }
            # The staged word is "stray": the case judged what it says.
            $log = Join-Path $script:DataDir 'logs\watchdog.log'
            Assert ((Get-Content $log -Raw) -match '5 characters: 0073 0074 0072 0061 0079') 'the log should say what the helpers read'
            # A switch by hand lands too, and is read back as what it is.
            Open-ControlCenter
            Wait-TileSettled 'off'
            Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
            Wait-Quiet 'on by hand' 30000 { [KaleoCi.Quiet]::Get() -eq $Priority }
            Wait-Quiet 'the journal says the user''s' 30000 { (Get-QuietOrigin) -eq 'manual' }
            Close-Panel
            Stop-Dock $dock $run.Process
            [KaleoCi.Quiet]::Set($Off)
        } finally {
            Remove-Item Env:KALEO_CI_QUIET_STALL -ErrorAction SilentlyContinue
            Remove-Item $words -ErrorAction SilentlyContinue
        }
    }

    # The same garbage at Quit: taskbar first, then this, within two seconds.
    Record 'Do Not Disturb: Quit while Windows says garbage puts Kaleo''s own on back in time' {
        $words = Join-Path $env:RUNNER_TEMP 'kaleo-quiet-garbled.txt'
        Set-Content -Path $words -Value 0 -NoNewline
        $env:KALEO_CI_QUIET_STALL = $words
        try {
            [KaleoCi.Quiet]::Set($Off)
            $run = Start-QuietDock $script:BenchDock $script:AutoCue
            Send-QuietCue $true
            Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
            Wait-Quiet 'the journal says Kaleo''s own' 5000 { (Get-QuietOrigin) -eq 'auto' }
            Set-Content -Path $words -Value 'garbled' -NoNewline
            $at = Get-LogLength
            Stop-Dock $script:BenchDock $run.Process
            $said = Read-LogSince $at
            Assert ($said -match 'quiet: the user''s Do Not Disturb setting is back') 'Quit itself should have put it back, within its two seconds'
            Assert ([KaleoCi.Quiet]::Get() -eq $Off) "Windows should have the user's off (has $([KaleoCi.Quiet]::Get()))"
            Assert (Test-TaskbarVisible) 'the taskbar should be back'
        } finally {
            Remove-Item Env:KALEO_CI_QUIET_STALL -ErrorAction SilentlyContinue
            Remove-Item $words -ErrorAction SilentlyContinue
        }
    }

    # KD-380, as job 160232837013 had it: Windows takes the put-back's name
    # and has only garbage for it, saved too. Staged in the watchdog's
    # helper: garbage from the start, the first name it sends is lost, the
    # second lands.
    Record 'Do Not Disturb: a put-back Windows makes garbage of is sent again when the dock is killed (watchdog, KD-380)' {
        $words = Join-Path $env:RUNNER_TEMP 'kaleo-quiet-garbled.txt'
        Set-Content -Path $words -Value 0 -NoNewline
        $env:KALEO_CI_QUIET_STALL = $words
        try {
            [KaleoCi.Quiet]::Set($Off)
            $run = Start-QuietDock $script:BenchDock $script:AutoCue
            Send-QuietCue $true
            Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
            Wait-Quiet 'the journal says Kaleo''s own' 5000 { (Get-QuietOrigin) -eq 'auto' }
            $log = Join-Path $script:DataDir 'logs\watchdog.log'
            $lines = 'Windows has no name that can be read; Kaleo''s own last switch stands in', 'sent again \(try 2\)'
            $before = foreach ($line in $lines) { [regex]::Matches((Get-Content $log -Raw), $line).Count }
            Set-Content -Path $words -Value 'mangled' -NoNewline
            & $script:EndTask $run
            Wait-Quiet 'off again, the journal gone' 5000 {
                ([KaleoCi.Quiet]::Get() -eq $Off) -and ((Get-QuietJournal) -eq 'missing')
            }
            $said = Get-Content $log -Raw
            for ($i = 0; $i -lt $lines.Count; $i++) {
                $count = [regex]::Matches($said, $lines[$i]).Count
                Assert ($count -eq $before[$i] + 1) "the watchdog's log should say once: $($lines[$i]) (says it $($count - $before[$i]) times)"
            }
            Assert (Test-TaskbarVisible) 'the taskbar should be back'
        } finally {
            Remove-Item Env:KALEO_CI_QUIET_STALL -ErrorAction SilentlyContinue
            Remove-Item $words -ErrorAction SilentlyContinue
        }
    }

    Record 'Do Not Disturb: when the watchdog dies too, the next start keeps a switch by hand' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock
        Open-ControlCenter
        Click-Element (Wait-Button (Get-PanelHwnd) '^Do not disturb')
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        Close-Panel
        Stop-Everything $run
        Assert ((Get-QuietOrigin) -eq 'manual') 'the journal should say the user made the change'
        $at = Get-LogLength
        $run = Start-QuietDock
        Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "the next start should keep the user's on (has $([KaleoCi.Quiet]::Get()))"
        Assert ((Get-QuietJournal) -eq 'missing') 'the journal should be gone'
        Assert ((Read-LogSince $at) -match 'quiet: Do Not Disturb left as the user has it') 'the start should log that it kept it'
        Stop-Dock $dock $run.Process
        [KaleoCi.Quiet]::Set($Off)
    }

    # KD-091: a journal another program holds is not a damaged one. Held while
    # Kaleo switches on its own, nothing switches and nothing is journaled
    # over it; held at Quit, Windows is left as it is and the journal stays,
    # so the next start puts Kaleo's own on back.
    Record 'Do Not Disturb: the journal held during a switch and at Quit is kept, and the next start puts Kaleo''s own on back (KD-091)' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Send-QuietCue $true
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        Assert ((Get-QuietOrigin) -eq 'auto') 'the journal should say Kaleo made the change'
        $path = Join-Path $script:DataDir 'quiet-journal.json'
        $at = Get-LogLength
        $held = [System.IO.File]::Open($path, 'Open', 'Read', 'None')
        try {
            Send-QuietCue $false
            Wait-Quiet 'the refused switch logged' 10000 { (Read-LogSince $at) -match 'quiet: Do Not Disturb not switched.*journal is there but can''t be read' }
            Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "a switch with the journal held should change nothing (has $([KaleoCi.Quiet]::Get()))"
            & $script:Quit $run
            Start-Sleep -Seconds 3
            Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "Quit with the journal held should leave Windows as it is (has $([KaleoCi.Quiet]::Get()))"
            Assert (Test-Path $path) 'the journal should stay for the next try'
            Assert ((Read-LogSince $at) -match 'quiet: could not put Do Not Disturb back.*journal is there but can''t be read') 'Quit should log that the journal could not be read'
            # The watchdog tries once more after the dock has gone; it must be
            # done before the journal is let go, so the next start is the one
            # that finishes.
            Wait-Until -TimeoutMs 20000 -What 'the watchdog gone' -Condition { -not (Get-WatchdogProcesses) } | Out-Null
            Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "the watchdog should leave Windows as it is too (has $([KaleoCi.Quiet]::Get()))"
        } finally {
            $held.Dispose()
        }
        Assert ((Get-QuietOrigin) -eq 'auto') 'the journal should still say Kaleo made the change'
        $at = Get-LogLength
        $run = Start-QuietDock
        Assert ([KaleoCi.Quiet]::Get() -eq $Off) "the next start should put the user's off back (has $([KaleoCi.Quiet]::Get()))"
        Assert ((Get-QuietJournal) -eq 'missing') 'the journal should be gone'
        Assert ((Read-LogSince $at) -match 'quiet: the user''s Do Not Disturb setting is back') 'the start should log the restore'
        Stop-Dock $dock $run.Process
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
    Close-Setup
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
        # A click while waiting switches nothing meanwhile: it is kept and
        # sent after Windows' answer (KD-106). It asks for on, which
        # Windows already has.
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

if ($Stall -eq 'switch') {
    # KD-106: a Smart moment begins and ends before Windows has answered
    # to its beginning. Kaleo's own on (the bench cue), then its own off
    # while the on still waits. The off used to be dropped, and Do Not
    # Disturb stayed on for good.
    Record 'Do Not Disturb: Kaleo''s own on, then off before Windows answered, ends off' {
        [KaleoCi.Quiet]::Set($Off)
        $at = Get-LogLength
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Wait-Until -TimeoutMs 30000 -What 'Do Not Disturb read at start' -Condition { (Read-LogSince $at) -match 'quiet: ready' } | Out-Null
        $at = Get-LogLength
        $until = Start-QuietStall 60
        Send-QuietCue $true
        Start-Sleep -Seconds 2
        Send-QuietCue $false
        Wait-Until -TimeoutMs 5000 -What 'the off kept for after the answer' -Condition {
            (Read-LogSince $at) -match 'the switch is sent after its answer'
        } | Out-Null
        Assert ([KaleoCi.Quiet]::Get() -eq $Off) 'nothing reaches Windows during the stall'
        Test-Responsive 'with a switch waiting and one kept'
        Wait-Until -TimeoutMs ([int]($until - (Get-UnixMs)) + 30000) -What 'the off sent once the on had landed' -Condition {
            $log = Read-LogSince $at
            ($log -match 'the switch asked for meanwhile is sent') -and
                ([regex]::Matches($log, 'quiet: Do Not Disturb switched').Count -ge 2)
        } | Out-Null
        Write-Host "  both switches had landed $([int]((Get-UnixMs) - $until)) ms after the stall ended"
        Assert ([KaleoCi.Quiet]::Get() -eq $Off) "Do Not Disturb should end off (has $([KaleoCi.Quiet]::Get()))"
        # And nothing switches it on again later.
        Start-Sleep -Seconds 5
        Assert ([KaleoCi.Quiet]::Get() -eq $Off) "Do Not Disturb should stay off (has $([KaleoCi.Quiet]::Get()))"
        Write-Host "  journal: $(Get-QuietJournal)"
        (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'quiet: ' } | Select-Object -Last 8 | ForEach-Object { Write-Host "  log | $("$_".Trim())" }
        Stop-Dock $run.Exe $run.Process
    }
}

if ($Stall -eq 'away') {
    # KD-200: Windows' Do Not Disturb isn't there at the start, as after a
    # slow sign-in, so quiet is Kaleo Dock's own. What is switched then is
    # sent to Windows once it is there, as whoever switched it: it used to
    # be read as off and was lost. With nothing switched, Windows' own state
    # counts.
    $cases = @(
        @{ Name = 'the user''s on is sent and stays after Quit'; Windows = $Off; Switch = { Send-QuietKeep }; By = 'manual'; Then = $Priority; After = $Priority }
        @{ Name = 'Kaleo''s own on is sent and is put back at Quit'; Windows = $Off; Switch = { Send-QuietCue $true }; By = 'auto'; Then = $Priority; After = $Off }
        @{ Name = 'Kaleo''s own on, and Windows had it on: the user''s, and it stays'; Windows = $Priority; Switch = { Send-QuietCue $true }; By = $null; Then = $Priority; After = $Priority }
        @{ Name = 'nothing switched: on in Windows shows as on'; Windows = $Priority; Switch = $null; By = $null; Then = $Priority; After = $Priority }
    )
    foreach ($case in $cases) {
        Record "Do Not Disturb out of reach at the start: $($case.Name)" {
            Set-Content -Path $script:StallFile -Value 0 -NoNewline
            [KaleoCi.Quiet]::Set($case.Windows)
            Close-Setup
            Set-Content -Path $script:StallFile -Value 'away' -NoNewline
            $at = Get-LogLength
            $run = Start-Dock $script:BenchDock $script:AutoCue
            Wait-Until -TimeoutMs 30000 -What 'the start without Windows' -Condition { (Read-LogSince $at) -match 'quiet: ready windows=false' } | Out-Null
            # A click on a tile before that does nothing, and the start is over
            # sooner than the Control Center's window is made.
            Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
            $since = Get-LogLength
            if ($case.Switch) {
                & $case.Switch
                Wait-Until -TimeoutMs 5000 -What 'Kaleo-only quiet on' -Condition { (Read-LogSince $since) -match 'quiet: Kaleo-only quiet switched on=true' } | Out-Null
                Assert ([KaleoCi.Quiet]::Get() -eq $case.Windows) 'nothing reaches Windows meanwhile'
            }
            # Windows is there: the next try finds it, the Control Center's
            # at the latest.
            Set-Content -Path $script:StallFile -Value 0 -NoNewline
            Open-ControlCenter
            Wait-Until -TimeoutMs 30000 -What 'Windows reached' -Condition { (Read-LogSince $since) -match "quiet: Windows' Do Not Disturb reached" } | Out-Null
            Wait-Until -TimeoutMs 30000 -What 'the tile on' -Condition { (Get-QuietTileState) -eq 'on' } | Out-Null
            Close-Panel
            Assert ([KaleoCi.Quiet]::Get() -eq $case.Then) "Windows should have $($case.Then) (has $([KaleoCi.Quiet]::Get()))"
            $log = Read-LogSince $since
            $sent = [regex]::Match($log, 'switched while Windows was out of reach; sent now on=true origin=(\w+)')
            if ($case.By) {
                Assert ($sent.Success -and $sent.Groups[1].Value -eq $case.By) "it should be sent as $($case.By) (log: '$($sent.Value)')"
                Assert ((Get-QuietOrigin) -eq $case.By) "the journal should say $($case.By) (says $(Get-QuietOrigin))"
            } else {
                Assert (-not $sent.Success) 'nothing should be sent'
            }
            if ($case.Switch) {
                Assert ($log -notmatch 'tray: Do Not Disturb changed on=false') 'nobody should hear off in between'
            }
            Stop-Dock $script:BenchDock $run.Process
            Wait-Quiet "$($case.After) after Quit" 10000 { [KaleoCi.Quiet]::Get() -eq $case.After }
        }
    }
}

if ($Stall -eq 'quit') {
    # Kaleo's own on (the bench cue), so the exit owes a put-back; then a
    # switch by hand that Windows doesn't answer before the quit.
    Record 'Do Not Disturb: a switch during a 120 s stall, then quit, puts Kaleo''s own change back' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Send-QuietCue $true
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        Assert ((Get-QuietOrigin) -eq 'auto') "the journal should say auto (says $(Get-QuietOrigin))"
        Open-ControlCenter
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
        Stop-Dock $run.Exe $run.Process
        $quitMs = $timer.ElapsedMilliseconds
        Write-Host "  quit took $quitMs ms"
        Assert ($quitMs -lt 6000) "quit took $quitMs ms with Windows stalled"
        if ((Get-UnixMs) -lt $until - 5000) {
            Assert ([KaleoCi.Quiet]::Get() -eq $Priority) 'nothing reaches Windows during the stall'
            Assert ((Get-QuietOrigin) -eq 'auto') 'the journal should still owe the put-back during the stall'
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
    # The taskbar comes back first on every way out (owner's rule, KD Tester
    # on #194): a quit while Windows doesn't answer Do not disturb gives the
    # taskbar back at once, and only then waits for the put-back, at most
    # 2 s. Before, the put-back came first and held the taskbar 2 s or more.
    Record 'Do Not Disturb: a quit during a 30 s stall gives the taskbar back first' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Send-QuietCue $true
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        $tray = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
        Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not [KaleoCi.Native]::IsWindowVisible($tray) } | Out-Null
        $until = Start-QuietStall 30
        $at = Get-LogLength
        $null = $run.Process.Handle
        $timer = [Diagnostics.Stopwatch]::StartNew()
        Start-Process -FilePath $run.Exe -ArgumentList '--quit' -NoNewWindow
        Wait-Until -TimeoutMs 10000 -What 'the taskbar back' -Condition { [KaleoCi.Native]::IsWindowVisible($tray) } | Out-Null
        $backMs = $timer.ElapsedMilliseconds
        Wait-Until -TimeoutMs 15000 -What 'dock exit' -Condition { $run.Process.HasExited } | Out-Null
        $quitMs = $timer.ElapsedMilliseconds
        Write-Host "  the taskbar was back $backMs ms after the quit; the dock ended at $quitMs ms"
        Assert ($run.Process.ExitCode -eq 0) ('Quit ended the dock with 0x{0:x8}, not 0' -f $run.Process.ExitCode)
        $log = Read-LogSince $at
        $taskbar = $log.IndexOf('exit: the taskbar')
        $rest = $log.IndexOf('exit: Do not disturb and the wallpaper')
        Assert ($taskbar -ge 0 -and $rest -gt $taskbar) "the exit should give the taskbar back before Do not disturb (taskbar at $taskbar, the rest at $rest)"
        Assert ($backMs -lt 1500) "the taskbar came back $backMs ms after the quit, with only Do not disturb slow"
        Assert ($quitMs -lt 6000) "quit took $quitMs ms with Windows stalled"
        Wait-Until -TimeoutMs ([int]($until - (Get-UnixMs)) + 30000) -What "the user's off back after the stall" -Condition {
            ([KaleoCi.Quiet]::Get() -eq $Off) -and ((Get-QuietJournal) -eq 'missing')
        } | Out-Null
    }
    # Started again straight after that Quit, Windows still stalled: the
    # dock starts at once (the put-back waiting on Windows used to keep the
    # instance lock, and a copy started within 5 s gave up as "already
    # running"), its tile waits, and Kaleo's own change is still put back
    # once Windows answers. The bench build makes the change; the installed
    # dock starts again.
    Record 'Do Not Disturb: starting again right after a quit during a 120 s stall starts at once' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Send-QuietCue $true
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        Open-ControlCenter
        Wait-Until -TimeoutMs 5000 -What 'the tile on' -Condition { (Get-QuietTileState) -eq 'on' } | Out-Null
        Close-Panel
        $until = Start-QuietStall 120
        Stop-Dock $run.Exe $run.Process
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
    # Kaleo's own on (the bench cue), so the uninstall owes a put-back.
    Record 'Do Not Disturb: uninstall during a 120 s stall finishes in bounded time and puts Kaleo''s own change back' {
        [KaleoCi.Quiet]::Set($Off)
        $run = Start-QuietDock $script:BenchDock $script:AutoCue
        Send-QuietCue $true
        Wait-Quiet 'priority-only' 5000 { [KaleoCi.Quiet]::Get() -eq $Priority }
        Assert ((Get-QuietOrigin) -eq 'auto') "the journal should say auto (says $(Get-QuietOrigin))"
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
        $null = Install-Dock $Installer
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
$unjudged = @($results | Where-Object Result -eq 'NOT JUDGED')
$failed = @($results | Where-Object Result -eq 'FAIL')
Write-Host "Do Not Disturb: $(@($results | Where-Object Result -eq 'pass').Count) case(s) passed, $($failed.Count) failed, $($unjudged.Count) judged nothing$(if ($unjudged.Count) { ": $(($unjudged | ForEach-Object Test) -join '; ')" })"
# A case that judged nothing is not a pass.
if ($results | Where-Object Result -ne 'pass') { exit 1 }
