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
# Then Quit in Settings, General ends the dock as the menu's Quit does: exit
# code 0 and the taskbar back.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$WithinMs = 2000
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing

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
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $dock = Find-InstalledDock
}

$library = 'Search widgets'
$general = 'How Kaleo Dock starts and quits.'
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
        Assert ((Test-SettingsShown) -and (Test-InSettings $library)) "$entry, then $($case.Then): the open window is at the library"
        Assert ([regex]::Matches((Read-LogSince $since), 'settings window: made').Count -eq 1) "$entry, then $($case.Then): one window made"
    } catch {
        Assert $false "$entry`: $($_.Exception.Message)"
    } finally {
        if ($script:failures) { (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'menus:|surfaces:|settings window' } | ForEach-Object { Write-Host "    log | $($_.Trim())" } }
        Stop-Dock $dock $run.Process
    }
    Assert (Test-TaskbarVisible) "$entry`: the taskbar is back after Quit"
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
