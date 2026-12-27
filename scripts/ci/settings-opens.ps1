# The Settings window opens from the dock's menu, at the page asked for, on
# every PR (the smoke job) and in the full tier. Only real Windows can show
# this: the choice arrives inside the menu's own web view call, and a web
# view made in there is never finished. It once shipped like that: a click
# on Settings or Widgets did nothing at all.
#
# On a fresh dock each time: Widgets shows the widget library, Scenes the
# Scenes, Settings shows General. On screen means visible, clipped to the whole rounded card
# (while it waits for its page it is clipped to one pixel) and what a click
# in its middle reaches.
#
# Then, with Settings open behind another program's window that has the
# keyboard, the menu brings it forward ten times, and it stays there. The
# dock used to give the keyboard back to that program as the menu closed, on
# another thread: where that came second, Settings ended up behind it
# (KD-362). And from there, a menu closed with Esc leaves Settings in front
# (KD-367).
#
# Then a change that can't be saved (KD-163): the user is told once, the page
# keeps showing it, and it is in the file once that can be written. The build
# before only wrote a log line, and the change was gone.
#
# Then Quit in Settings, General ends the dock as the menu's Quit does: exit
# code 0 and the taskbar back.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$WithinMs = 2000
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace KaleoCi -Name SettingsKeys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
'@

$script:failures = 0
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures++ }
}

function Get-SettingsHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings') }

function Test-SettingsShown {
    $hwnd = Get-SettingsHwnd
    if (-not (Test-PanelShown $hwnd)) { return $false }
    $r = Get-WindowRect $hwnd
    return (Get-WindowAtPoint ([int](($r.Left + $r.Right) / 2)) ([int](($r.Top + $r.Bottom) / 2))) -eq $hwnd
}

# Whether the window holds an element with this name.
function Test-InSettings([string]$Name) {
    $named = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Name)
    $null -ne [Windows.Automation.AutomationElement]::FromHandle((Get-SettingsHwnd)).FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
}

# What a click in the middle of the Settings window reaches, for a red line.
function Get-SettingsMiddle {
    $hwnd = Get-SettingsHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return 'there is no Settings window' }
    $r = Get-WindowRect $hwnd
    $at = Get-WindowAtPoint ([int](($r.Left + $r.Right) / 2)) ([int](($r.Top + $r.Bottom) / 2))
    if ($at -eq $hwnd) { return 'in its middle: itself' }
    $class = New-Object System.Text.StringBuilder 128
    [void][KaleoCi.Layers]::GetClassNameW($at, $class, 128)
    [uint32]$owner = 0
    [void][KaleoCi.Layers]::GetWindowThreadProcessId($at, [ref]$owner)
    $process = if ($owner -ne 0) { Get-Process -Id $owner -ErrorAction SilentlyContinue }
    return "in its middle: a window of $(if ($process) { $process.ProcessName } else { 'no known program' }), class $class"
}

# When the first line matching $Pattern was logged, or nothing.
function Get-LogTime([string]$Text, [string]$Pattern) {
    $line = $Text -split "`n" | Where-Object { $_ -match $Pattern } | Select-Object -First 1
    if ($line) { return [DateTimeOffset]::Parse(($line.Trim() -split '\s+')[0], [Globalization.CultureInfo]::InvariantCulture) }
}

function Select-FromDockMenu([string]$Name) {
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    Invoke-MenuItem $Name
}

function Write-SettingsShot([string]$Name) {
    $r = Get-WindowRect (Get-SettingsHwnd)
    $bitmap = New-Object Drawing.Bitmap ($r.Right - $r.Left), ($r.Bottom - $r.Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($r.Left, $r.Top, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $stream = New-Object IO.MemoryStream
    $bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $data = [Convert]::ToBase64String($stream.ToArray())
    $count = [Math]::Ceiling($data.Length / 12000)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
    }
}

try { $dock = Find-InstalledDock } catch { $dock = $null }
if (-not $dock) {
    $null = Install-Dock $Installer
    $dock = Find-InstalledDock
}

$library = 'Search widgets'
$general = 'How Kaleo Dock starts and quits, and the calendar it reads.'
$scenes = 'Focus options'
foreach ($case in @(
        @{ Entry = 'Widgets'; Page = $library; Then = 'Settings' },
        @{ Entry = 'Scenes'; Page = $scenes; Then = 'Widgets' },
        @{ Entry = 'Settings'; Page = $general; Then = 'Widgets' })) {
    $entry = $case.Entry
    Write-Host "== $entry in the dock's menu"
    $since = Get-LogLength
    $run = Start-Dock $dock
    try {
        Wait-Until -What 'menus ready' -Condition { (Read-LogSince $since) -match 'menus ready' } | Out-Null
        $since = Get-LogLength
        Select-FromDockMenu $entry
        try { Wait-Until -TimeoutMs 10000 -What 'the Settings window' -Condition { Test-SettingsShown } | Out-Null } catch { }
        Assert (Test-SettingsShown) "$entry`: the Settings window is on screen"
        # The dock writes the line just after the window shows.
        try { Wait-Until -TimeoutMs 2000 -What 'its log line' -Condition { (Read-LogSince $since) -match 'settings window: shown ms' } | Out-Null } catch { }
        $log = Read-LogSince $since
        # By the log's own times: this script's clicks and looks take longer.
        $clicked = Get-LogTime $log 'menus: closed choice'
        $shown = Get-LogTime $log 'settings window: shown'
        $ms = if ($clicked -and $shown) { [int]($shown - $clicked).TotalMilliseconds } else { -1 }
        Assert ($ms -ge 0 -and $ms -le $WithinMs) "$entry`: on screen $(if ($ms -ge 0) { "$ms ms" } else { 'never' }) after the click (at most $WithinMs ms)"
        Assert ($log -notmatch 'shown before its page') "$entry`: its page had drawn by then"
        if (-not (Test-SettingsShown)) { throw 'nothing more to look at' }
        try { Wait-Until -TimeoutMs 5000 -What $case.Page -Condition { Test-InSettings $case.Page } | Out-Null } catch { }
        Assert (Test-InSettings $case.Page) "$entry`: it opened at its page ('$($case.Page)')"
        Start-Sleep -Milliseconds 300
        Write-SettingsShot "settings-opens-$($entry.ToLowerInvariant())"

        # Open already, the menu brings it forward: Widgets at the library,
        # Settings at the page it was on.
        Select-FromDockMenu $case.Then
        try { Wait-Until -TimeoutMs 5000 -What $library -Condition { (Test-SettingsShown) -and (Test-InSettings $library) } | Out-Null } catch { }
        # Two questions, so a red line says which one it is.
        Assert (Test-SettingsShown) "$entry, then $($case.Then): the open window is in front ($(Get-SettingsMiddle))"
        Assert (Test-InSettings $library) "$entry, then $($case.Then): the open window is at the library"
        if (-not (Test-SettingsShown) -or -not (Test-InSettings $library)) {
            Write-SettingsShot "settings-opens-$($entry.ToLowerInvariant())-then-$($case.Then.ToLowerInvariant())-red"
        }
        Assert ([regex]::Matches((Read-LogSince $since), 'settings window: made').Count -eq 1) "$entry, then $($case.Then): one window made"
    } catch {
        Assert $false "$entry`: $($_.Exception.Message)"
    } finally {
        if ($script:failures) { (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'menus:|surfaces:|settings window|apps: ' } | ForEach-Object { Write-Host "    log | $($_.Trim())" } }
        Stop-Dock $dock $run.Process
    }
    Assert (Test-TaskbarVisible) "$entry`: the taskbar is back after Quit"
}

Write-Host "== Settings comes in front of another program's window, and stays"
$since = Get-LogLength
$run = Start-Dock $dock
$other = $null
$rounds = 10
$behind = @()
try {
    Wait-Until -What 'menus ready' -Condition { (Read-LogSince $since) -match 'menus ready' } | Out-Null
    Select-FromDockMenu 'Settings'
    Wait-Until -TimeoutMs 10000 -What 'Settings at General' -Condition { (Test-SettingsShown) -and (Test-InSettings $general) } | Out-Null
    $other = Start-Backdrop '#D8D4CC'
    $program = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop')
    $given = 0
    for ($round = 1; $round -le $rounds; $round++) {
        # The person works in the other program: it is in front of Settings,
        # with the keyboard.
        $box = Get-WindowRect $program
        Send-Click ($box.Left + 3) ($box.Bottom - 3)
        Wait-Until -TimeoutMs 5000 -What 'the other program in front of Settings' -Condition {
            [KaleoCi.Native]::GetForegroundWindow() -eq $program -and -not (Test-SettingsShown)
        } | Out-Null
        Start-Sleep -Milliseconds 300
        $from = Get-LogLength
        $entry, $page = if ($round % 2) { 'Widgets', $library } else { 'Scenes', $scenes }
        Select-FromDockMenu $entry
        try { Wait-Until -TimeoutMs 5000 -What $page -Condition { (Test-SettingsShown) -and (Test-InSettings $page) } | Out-Null } catch { }
        # What comes late would come now.
        Start-Sleep -Milliseconds 700
        $log = Read-LogSince $from
        if ($log -match 'apps: keyboard (given back|not taken back)') { $given++ }
        if (-not (Test-SettingsShown) -or -not (Test-InSettings $page)) {
            $behind += "$round ($entry; $(Get-SettingsMiddle); at its page: $(Test-InSettings $page))"
            Write-SettingsShot "settings-opens-over-another-program-$round-red"
            $log -split "`n" | Where-Object { $_ -match 'menus:|settings window|apps: ' } | ForEach-Object { Write-Host "    log | $($_.Trim())" }
        }
    }
    Assert ($behind.Count -eq 0) "Settings is in front at its page after the menu's choice, $($rounds - $behind.Count) of $rounds times$(if ($behind) { ": not in round $($behind -join ', ')" })"
    # True or false whichever of the two came second that time.
    Assert ($given -eq 0) "the other program isn't given the keyboard while Settings comes forward (it was, $given of $rounds times)"

    # Now Settings is in front, over the other program. The menu opened and
    # closed with Esc gives the keyboard back to Settings, not to the window
    # behind it, which would then cover it.
    $behind = @()
    for ($round = 1; $round -le $rounds; $round++) {
        $settingsHwnd = Get-SettingsHwnd
        Wait-Until -TimeoutMs 5000 -What 'Settings in front, with the keyboard' -Condition {
            (Test-SettingsShown) -and [KaleoCi.Native]::GetForegroundWindow() -eq $settingsHwnd
        } | Out-Null
        $from = Get-LogLength
        $at = Get-DockEmptyPoint
        [void](Open-ContextMenu $at.X $at.Y)
        Start-Sleep -Milliseconds 200
        [KaleoCi.SettingsKeys]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero) # Esc
        [KaleoCi.SettingsKeys]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
        Wait-Until -TimeoutMs 3000 -What 'the menu closed with Esc' -Condition { -not (Test-MenuShown) } | Out-Null
        Start-Sleep -Milliseconds 700
        $front = [KaleoCi.Native]::GetForegroundWindow() -eq $settingsHwnd
        if (-not $front -or -not (Test-SettingsShown)) {
            $behind += "$round ($(Get-SettingsMiddle); it has the keyboard: $front)"
            (Read-LogSince $from) -split "`n" | Where-Object { $_ -match 'menus:|settings window|apps: ' } | ForEach-Object { Write-Host "    log | $($_.Trim())" }
            break
        }
    }
    Assert ($behind.Count -eq 0) "Settings keeps its place after a menu closed with Esc, $rounds times$(if ($behind) { ": not in round $($behind -join ', ')" })"
} catch {
    Assert $false "Settings in front of another program: $($_.Exception.Message)"
    (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'menus:|settings window|apps: ' } | Select-Object -Last 20 | ForEach-Object { Write-Host "    log | $($_.Trim())" }
} finally {
    if ($other -and -not $other.HasExited) { Stop-Process -Id $other.Id -Force -ErrorAction SilentlyContinue }
    Stop-Dock $dock $run.Process
}
Assert (Test-TaskbarVisible) 'Settings in front of another program: the taskbar is back after Quit'

# A button of the Settings window by its name, once it is there.
function Get-SettingsButton([string]$Name) {
    $named = New-Object Windows.Automation.AndCondition(
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Name)),
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
    $script:button = $null
    Wait-Until -TimeoutMs 10000 -What "the button '$Name'" -Condition {
        $script:button = [Windows.Automation.AutomationElement]::FromHandle((Get-SettingsHwnd)).FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
        $null -ne $script:button
    } | Out-Null
    return $script:button
}

Write-Host "== A change that can't be saved is said once, stays, and is saved later"
$settings = Join-Path $script:DataDir 'settings.json'
$seconds = 'Show seconds on the clock'
$toggle = [Windows.Automation.TogglePattern]::Pattern
$told = "the user was told that they aren't saved yet"
$since = Get-LogLength
$run = Start-Dock $dock
$held = $null
try {
    Wait-Until -What 'menus ready' -Condition { (Read-LogSince $since) -match 'menus ready' } | Out-Null
    Select-FromDockMenu 'Settings'
    Wait-Until -TimeoutMs 10000 -What 'Settings at General' -Condition { (Test-SettingsShown) -and (Test-InSettings $general) } | Out-Null
    (Get-SettingsButton 'Dock').GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    $was = (Get-SettingsButton $seconds).GetCurrentPattern($toggle).Current.ToggleState
    $hash = (Get-FileHash $settings).Hash
    # Held open like this, the file can be read but not replaced: to the
    # writer it is as a full disk.
    $held = [IO.File]::Open($settings, 'Open', 'Read', 'Read')
    (Get-SettingsButton $seconds).GetCurrentPattern($toggle).Toggle()
    Wait-Until -TimeoutMs 40000 -What 'the toast' -Condition { (Read-LogSince $since) -match $told } | Out-Null
    Start-Sleep -Milliseconds 700
    Assert ((Get-SettingsButton $seconds).GetCurrentPattern($toggle).Current.ToggleState -ne $was) 'Not saved: the page still shows the change'
    Assert ((Get-FileHash $settings).Hash -eq $hash) 'Not saved: the file is as it was'
    $held.Dispose()
    $held = $null
    Wait-Until -TimeoutMs 45000 -What 'the change saved' -Condition { (Read-LogSince $since) -match 'settings: what waited is saved' } | Out-Null
    $now = [bool](Get-Content $settings -Raw | ConvertFrom-Json).dock.clockSeconds
    Assert ($now -eq ($was -eq [Windows.Automation.ToggleState]::Off)) 'Not saved: once the file is free, the change is in it'
    $times = [regex]::Matches((Read-LogSince $since), $told).Count
    Assert ($times -eq 1) "Not saved: it is said once (was: $times)"
} catch {
    Assert $false "Not saved: $($_.Exception.Message)"
    (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'settings|saved' } | ForEach-Object { Write-Host "    log | $($_.Trim())" }
} finally {
    if ($held) { $held.Dispose() }
    Stop-Dock $dock $run.Process
}

Write-Host '== Quit in Settings, General'
$since = Get-LogLength
$run = Start-Dock $dock
try {
    $null = $run.Process.Handle # or its exit code can't be read later
    Wait-Until -What 'menus ready' -Condition { (Read-LogSince $since) -match 'menus ready' } | Out-Null
    Select-FromDockMenu 'Settings'
    Wait-Until -TimeoutMs 10000 -What 'Settings at General' -Condition { (Test-SettingsShown) -and (Test-InSettings $general) } | Out-Null
    Assert (-not (Test-TaskbarVisible)) 'Quit: the taskbar is hidden before it'
    $named = New-Object Windows.Automation.AndCondition(
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, 'Quit Kaleo Dock')),
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
    $quit = [Windows.Automation.AutomationElement]::FromHandle((Get-SettingsHwnd)).FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
    if (-not $quit) { throw 'no Quit button' }
    $quit.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Wait-Until -TimeoutMs 15000 -What 'the dock gone' -Condition { $run.Process.HasExited } | Out-Null
    Assert ($run.Process.ExitCode -eq 0) "Quit: the dock ended with $($run.Process.ExitCode), 0 expected"
    Assert ((Read-LogSince $since) -match 'quit from Settings') 'Quit: it was the button'
} catch {
    Assert $false "Quit: $($_.Exception.Message)"
} finally {
    if (-not $run.Process.HasExited) { Stop-Dock $dock $run.Process }
}
Assert (Test-TaskbarVisible) 'Quit: the taskbar is back'
if ($script:failures) { throw "$($script:failures) check(s) failed" }
