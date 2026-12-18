# Do Not Disturb and Warm screen on a real Windows desktop. Every way the
# dock can end must leave Windows' Do Not Disturb exactly as the user had
# it, and the warm tint must never outlive the dock.
#
# The tiles are clicked with the mouse in the real Control Center (not the
# bench build), and Windows' setting is read back through the same shell
# object Windows' own button uses. Exits non-zero on any failure.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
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
        Wait-WebViewsGone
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
    try {
        Wait-Until -TimeoutMs 30000 -What 'quiet ready' -Condition { (Read-LogSince $at) -match 'quiet: ready' } | Out-Null
    } catch {
        # Is it Windows' server stalling for any new process, or the dock?
        # The same call from a brand-new process, and the dock's answer if
        # it comes within two more minutes.
        $probe = Join-Path $env:RUNNER_TEMP 'quiet-probe.ps1'
        "Add-Type -Path '$PSScriptRoot/Quiet.cs'; `$t = [Diagnostics.Stopwatch]::StartNew(); `$p = [KaleoCi.Quiet]::Get(); Write-Output `"`$(`$t.ElapsedMilliseconds) ms (`$p)`"" | Set-Content $probe
        $fresh = Start-Job { param($Path) pwsh -NoProfile -File $Path } -ArgumentList $probe
        $answer = Wait-Job $fresh -Timeout 120 | Receive-Job
        Write-Host "  a new process asked Windows meanwhile: $(if ($answer) { $answer } else { 'no answer in 120 s' })"
        Remove-Job $fresh -Force -ErrorAction SilentlyContinue
        $line = ((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'quiet: ready' } | Select-Object -First 1)
        Write-Host "  the dock by then: $(if ($line) { "$line".Trim() } else { 'still waiting' })"
        throw
    }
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
# How Windows registers the quiet-hours object: in or out of process, and
# which COM apartment it needs.
$clsid = 'Registry::HKEY_CLASSES_ROOT\CLSID\{f53321fa-34f8-4b7f-b9a3-361877cb94cf}'
foreach ($sub in '', '\InprocServer32', '\LocalServer32') {
    $key = Get-Item "$clsid$sub" -ErrorAction SilentlyContinue
    if ($key) { Write-Host "  class$sub`: $(($key.GetValueNames() | ForEach-Object { "$(if ($_) { $_ } else { '(default)' })=$($key.GetValue($_))" }) -join '; ')" }
    else { Write-Host "  class$sub`: none" }
}
Write-Host "The runner's own profile: $runnerProfile"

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
    # A power loss leaves no web view behind either.
    Get-DockWebViews | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Wait-WebViewsGone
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

[KaleoCi.Quiet]::Set($runnerProfile)
$results | Format-Table -AutoSize | Out-String | Write-Host
$table = ($results | ForEach-Object { "| $($_.Test) | $($_.Result) | $($_.Detail) |" }) -join "`n"
"### Do Not Disturb and Warm screen`n`n| Test | Result | Detail |`n|---|---|---|`n$table`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
$results | ConvertTo-Json | Out-File (Join-Path $OutDir 'quiet.json')
if ($results | Where-Object Result -ne 'pass') { exit 1 }
